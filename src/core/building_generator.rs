use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use macroquad::prelude::{Color, Vec2, Vec3, Vertex, vec3};
use serde::{Deserialize, Serialize};

use super::object_assets::{EditableMesh, FaceMetadata, save_mesh_with_metadata};

const MAX_SECTIONS: usize = 32;
const MAX_FLOORS: u8 = 16;
const MAX_GENERATED_OPENINGS: usize = 512;
const MAX_DIMENSION: f32 = 100.0;
const MAX_FOOTPRINT_DIMENSION: f32 = 500.0;
const EDGE_EPSILON: f32 = 0.001;
const WALL_COLOR: Color = Color::from_rgba(205, 190, 160, 255);
const ROOF_COLOR: Color = Color::from_rgba(110, 108, 104, 255);
const COLUMN_COLOR: Color = Color::from_rgba(155, 145, 128, 255);
const WINDOW_COLOR: Color = Color::from_rgba(110, 175, 205, 190);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FootprintShape {
    #[default]
    #[serde(alias = "square")]
    Rectangle,
    Triangle,
    Hexagon,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnStyle {
    #[default]
    None,
    Square,
    Round,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoofType {
    #[default]
    Flat,
    Gable,
    Hip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    None,
    #[default]
    Regular,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FootprintSection {
    pub shape: FootprintShape,
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    pub rotation_degrees: f32,
    pub floors: u8,
}

impl Default for FootprintSection {
    fn default() -> Self {
        Self {
            shape: FootprintShape::Rectangle,
            x: 0.0,
            z: 0.0,
            width: 4.0,
            depth: 4.0,
            rotation_degrees: 0.0,
            floors: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacadeOpening {
    pub section_index: usize,
    pub edge_index: usize,
    pub floor: u8,
    pub offset: f32,
    pub width: f32,
    pub height: f32,
    pub sill: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    pub mode: WindowMode,
    pub spacing: f32,
    pub width: f32,
    pub height: f32,
    pub sill: f32,
    pub custom: Vec<FacadeOpening>,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            mode: WindowMode::Regular,
            spacing: 1.0,
            width: 1.0,
            height: 1.2,
            sill: 0.9,
            custom: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BuildingParameters {
    pub sections: Vec<FootprintSection>,
    pub floor_height: f32,
    pub columns: ColumnStyle,
    pub roof: RoofType,
    pub windows: WindowSettings,
    pub doors: Vec<FacadeOpening>,
}

impl Default for BuildingParameters {
    fn default() -> Self {
        Self {
            sections: vec![FootprintSection::default()],
            floor_height: 3.2,
            columns: ColumnStyle::None,
            roof: RoofType::Flat,
            windows: WindowSettings::default(),
            doors: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerimeterEdge {
    pub section_index: usize,
    pub edge_index: usize,
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub length: f32,
    pub edge_offset: f32,
}

pub fn maximum_window_width(parameters: &BuildingParameters) -> f32 {
    parameters
        .sections
        .iter()
        .map(|section| section.width)
        .fold(f32::INFINITY, f32::min)
}

pub fn maximum_window_gap(parameters: &BuildingParameters) -> f32 {
    maximum_window_width(parameters) * 0.5
}

pub fn roof_access_door_supported(
    parameters: &BuildingParameters,
    section_index: usize,
    edge_index: usize,
    floor: u8,
) -> bool {
    if parameters.roof != RoofType::Flat
        || parameters
            .sections
            .get(section_index)
            .is_none_or(|section| section.floors <= floor)
    {
        return false;
    }
    let edges = all_section_edges(parameters);
    let Some(edge) = edges
        .iter()
        .find(|edge| edge.section_index == section_index && edge.edge_index == edge_index)
    else {
        return false;
    };
    edges.iter().any(|neighbor| {
        neighbor.section_index != section_index
            && segments_share_boundary(
                Vec2::from_array(edge.start),
                Vec2::from_array(edge.end),
                Vec2::from_array(neighbor.start),
                Vec2::from_array(neighbor.end),
            )
            && parameters.sections[neighbor.section_index].floors == floor
    })
}

pub fn roof_exposed_window_supported(
    parameters: &BuildingParameters,
    section_index: usize,
    edge_index: usize,
    floor: u8,
    edges: &[PerimeterEdge],
) -> bool {
    if parameters.roof != RoofType::Flat
        || parameters
            .sections
            .get(section_index)
            .is_none_or(|section| section.floors <= floor)
    {
        return false;
    }
    let Some(edge) = edges
        .iter()
        .find(|edge| edge.section_index == section_index && edge.edge_index == edge_index)
    else {
        return false;
    };
    edges.iter().any(|neighbor| {
        neighbor.section_index != section_index
            && parameters.sections[neighbor.section_index].floors <= floor
            && segments_share_boundary(
                Vec2::from_array(edge.start),
                Vec2::from_array(edge.end),
                Vec2::from_array(neighbor.start),
                Vec2::from_array(neighbor.end),
            )
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct PointKey(i64, i64);

#[derive(Clone, Debug)]
pub struct GeneratedBuilding {
    pub mesh: EditableMesh,
    pub metadata: FaceMetadata,
}

#[derive(Clone, Copy)]
struct Opening {
    start: f32,
    end: f32,
    bottom: f32,
    top: f32,
    window: bool,
}

struct MeshBuilder {
    mesh: EditableMesh,
    groups: BTreeMap<String, Vec<usize>>,
    group: String,
}

impl Default for MeshBuilder {
    fn default() -> Self {
        Self {
            mesh: EditableMesh {
                vertices: Vec::new(),
                indices: Vec::new(),
            },
            groups: BTreeMap::new(),
            group: String::new(),
        }
    }
}

impl MeshBuilder {
    fn set_group(&mut self, group: &str) {
        self.group.clear();
        self.group.push_str(group);
    }

    fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Color) {
        let face = self.mesh.indices.len() / 3;
        let first = self.mesh.vertices.len() as u32;
        self.mesh.vertices.extend([
            Vertex::new2(a, Vec2::ZERO, color),
            Vertex::new2(b, Vec2::ZERO, color),
            Vertex::new2(c, Vec2::ZERO, color),
        ]);
        self.mesh
            .indices
            .extend_from_slice(&[first, first + 1, first + 2]);
        self.groups
            .entry(self.group.clone())
            .or_default()
            .push(face);
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Color) {
        self.triangle(a, b, c, color);
        self.triangle(a, c, d, color);
    }

    fn finish(self) -> Result<GeneratedBuilding, String> {
        if self.mesh.vertices.len() > u16::MAX as usize + 1 {
            return Err("Generated building exceeds the mesh vertex limit".to_string());
        }
        let mut metadata = FaceMetadata::for_face_count(self.mesh.face_count());
        for (name, faces) in self.groups {
            if faces.is_empty() {
                continue;
            }
            let group_id = metadata.create_group_under(&faces, None)?;
            metadata.rename_group(group_id, name)?;
        }
        Ok(GeneratedBuilding {
            mesh: self.mesh,
            metadata,
        })
    }
}

pub fn validate_building_parameters(parameters: &BuildingParameters) -> Result<(), String> {
    validate_building_parameters_internal(parameters, true)
}

fn validate_building_draft_parameters(parameters: &BuildingParameters) -> Result<(), String> {
    validate_building_parameters_internal(parameters, false)
}

fn validate_building_parameters_internal(
    parameters: &BuildingParameters,
    require_complete_door_coverage: bool,
) -> Result<(), String> {
    if parameters.sections.is_empty() || parameters.sections.len() > MAX_SECTIONS {
        return Err(format!(
            "A building needs between 1 and {MAX_SECTIONS} footprint sections"
        ));
    }
    validate_dimension(parameters.floor_height, "Floor height")?;
    if parameters.floor_height < 1.0 {
        return Err("Floor height must be at least 1".to_string());
    }

    for (index, section) in parameters.sections.iter().enumerate() {
        if !section.x.is_finite()
            || !section.z.is_finite()
            || !section.rotation_degrees.is_finite()
            || section.x.abs() > MAX_DIMENSION * 10.0
            || section.z.abs() > MAX_DIMENSION * 10.0
        {
            return Err(format!(
                "Footprint section {} has invalid coordinates",
                index + 1
            ));
        }
        validate_footprint_dimension(section.width, "Footprint width")?;
        validate_footprint_dimension(section.depth, "Footprint depth")?;
        if !(1..=MAX_FLOORS).contains(&section.floors) {
            return Err(format!(
                "Floor count for section {} must be between 1 and {MAX_FLOORS}",
                index + 1
            ));
        }
    }

    if !parameters.windows.spacing.is_finite()
        || parameters.windows.spacing < 0.0
        || parameters.windows.spacing > maximum_window_gap(parameters)
    {
        return Err("Window gap must be between 0 and half the section width".to_string());
    }
    if !parameters.windows.width.is_finite()
        || parameters.windows.width <= 0.0
        || parameters.windows.width > maximum_window_width(parameters)
    {
        return Err("Window width must be greater than 0 and no wider than a section".to_string());
    }
    validate_dimension(parameters.windows.height, "Window height")?;
    if !parameters.windows.sill.is_finite() || parameters.windows.sill < 0.0 {
        return Err("Window sill height must be finite and non-negative".to_string());
    }
    if parameters.windows.sill + parameters.windows.height > parameters.floor_height {
        return Err("Window dimensions do not fit within the selected floor".to_string());
    }

    let edges = perimeter_edges(parameters)?;
    let all_edges = all_section_edges(parameters);
    if require_complete_door_coverage {
        validate_door_coverage(parameters, &edges)?;
    }
    let regular_window_count = if parameters.windows.mode == WindowMode::Regular {
        all_edges
            .iter()
            .map(|edge| {
                let offset_count = regular_window_offsets(
                    edge.length,
                    parameters.windows.width,
                    parameters.windows.spacing,
                )
                .len();
                let is_exterior = edges.iter().any(|exterior| {
                    exterior.section_index == edge.section_index
                        && exterior.edge_index == edge.edge_index
                });
                (0..parameters.sections[edge.section_index].floors)
                    .filter(|&floor| {
                        is_exterior
                            || roof_exposed_window_supported(
                                parameters,
                                edge.section_index,
                                edge.edge_index,
                                floor,
                                &all_edges,
                            )
                    })
                    .count()
                    * offset_count
            })
            .sum::<usize>()
    } else {
        0
    };
    let opening_count = parameters.doors.len()
        + match parameters.windows.mode {
            WindowMode::None => 0,
            WindowMode::Regular => regular_window_count,
            WindowMode::Custom => parameters.windows.custom.len(),
        };
    if opening_count > MAX_GENERATED_OPENINGS {
        return Err(format!(
            "Building designs are limited to {MAX_GENERATED_OPENINGS} total windows and doors"
        ));
    }
    for (opening, opening_edges, is_window) in parameters
        .doors
        .iter()
        .map(|opening| (opening, all_edges.as_slice(), false))
        .chain(
            parameters
                .windows
                .custom
                .iter()
                .map(|opening| (opening, all_edges.as_slice(), true)),
        )
    {
        let section = parameters
            .sections
            .get(opening.section_index)
            .ok_or_else(|| {
                format!(
                    "Opening refers to missing section {}",
                    opening.section_index + 1
                )
            })?;
        if opening.floor >= section.floors {
            return Err(format!(
                "Opening floor {} is outside section {}'s floor count",
                opening.floor + 1,
                opening.section_index + 1
            ));
        }
        let is_exterior_edge = opening_overlaps_perimeter(opening, &edges);
        if is_window
            && !is_exterior_edge
            && !roof_exposed_window_supported(
                parameters,
                opening.section_index,
                opening.edge_index,
                opening.floor,
                &all_edges,
            )
        {
            return Err(
                "Windows on connected walls must be above the neighboring flat roof".to_string(),
            );
        }
        if !opening.offset.is_finite()
            || opening.offset < 0.0
            || !opening.sill.is_finite()
            || opening.sill < 0.0
        {
            return Err("Opening offsets and sill heights must be finite and non-negative".into());
        }
        if is_window {
            validate_footprint_dimension(opening.width, "Window width")?;
            if opening.width > section.width {
                return Err("Window width cannot exceed its section width".to_string());
            }
        } else {
            validate_dimension(opening.width, "Opening width")?;
        }
        validate_dimension(opening.height, "Opening height")?;
        if opening.sill + opening.height > parameters.floor_height {
            return Err("Opening height does not fit within its floor".to_string());
        }
        let edge = opening_edges
            .iter()
            .find(|edge| {
                edge.section_index == opening.section_index && edge.edge_index == opening.edge_index
            })
            .ok_or_else(|| {
                format!(
                    "Opening refers to non-perimeter edge {} on section {}",
                    opening.edge_index + 1,
                    opening.section_index + 1
                )
            })?;
        if opening.offset + opening.width > edge.length + EDGE_EPSILON {
            return Err("Opening extends beyond its selected wall".to_string());
        }
    }
    for door in &parameters.doors {
        if door.floor != 0
            && !roof_access_door_supported(
                parameters,
                door.section_index,
                door.edge_index,
                door.floor,
            )
        {
            return Err("Upper-floor doors must open onto an adjoining flat roof".to_string());
        }
    }
    if parameters.windows.custom.len() > 256 || parameters.doors.len() > 64 {
        return Err("Too many custom openings in the building design".to_string());
    }
    Ok(())
}

fn opening_overlaps_perimeter(opening: &FacadeOpening, perimeter: &[PerimeterEdge]) -> bool {
    perimeter.iter().any(|edge| {
        edge.section_index == opening.section_index
            && edge.edge_index == opening.edge_index
            && opening.offset < edge.edge_offset + edge.length - EDGE_EPSILON
            && edge.edge_offset < opening.offset + opening.width - EDGE_EPSILON
    })
}

pub fn validate_building_door_coverage(parameters: &BuildingParameters) -> Result<(), String> {
    let edges = perimeter_edges(parameters)?;
    validate_door_coverage(parameters, &edges)
}

fn validate_door_coverage(
    parameters: &BuildingParameters,
    perimeter: &[PerimeterEdge],
) -> Result<(), String> {
    let all_edges = all_section_edges(parameters);
    let door_edges = parameters
        .doors
        .iter()
        .filter(|door| door.floor == 0)
        .filter_map(|door| {
            all_edges
                .iter()
                .find(|edge| {
                    edge.section_index == door.section_index && edge.edge_index == door.edge_index
                })
                .copied()
        })
        .collect::<Vec<_>>();
    for (section_index, section) in parameters.sections.iter().enumerate() {
        let points = section_points(section);
        let has_door = (0..points.len()).any(|edge_index| {
            let start = points[edge_index];
            let end = points[(edge_index + 1) % points.len()];
            door_edges.iter().any(|door_edge| {
                same_edge(
                    start,
                    end,
                    Vec2::from_array(door_edge.start),
                    Vec2::from_array(door_edge.end),
                )
            })
        });
        if !has_door {
            return Err(format!(
                "Place at least one ground-floor door in section {}",
                section_index + 1
            ));
        }
    }

    let mut connected_sections = vec![Vec::new(); parameters.sections.len()];
    for (index, edge) in all_edges.iter().enumerate() {
        for other in &all_edges[index + 1..] {
            if edge.section_index != other.section_index
                && segments_share_boundary(
                    Vec2::from_array(edge.start),
                    Vec2::from_array(edge.end),
                    Vec2::from_array(other.start),
                    Vec2::from_array(other.end),
                )
            {
                connected_sections[edge.section_index].push(other.section_index);
                connected_sections[other.section_index].push(edge.section_index);
            }
        }
    }
    let mut visited = vec![false; parameters.sections.len()];
    for root in 0..parameters.sections.len() {
        if visited[root] {
            continue;
        }
        let mut component = vec![root];
        visited[root] = true;
        let mut cursor = 0;
        while cursor < component.len() {
            let current = component[cursor];
            cursor += 1;
            for &neighbor in &connected_sections[current] {
                if !visited[neighbor] {
                    visited[neighbor] = true;
                    component.push(neighbor);
                }
            }
        }
        let has_exterior_door = parameters.doors.iter().any(|door| {
            door.floor == 0
                && component.contains(&door.section_index)
                && all_edges
                    .iter()
                    .find(|edge| {
                        edge.section_index == door.section_index
                            && edge.edge_index == door.edge_index
                    })
                    .is_some_and(|edge| {
                        perimeter.iter().any(|exterior| {
                            exterior.section_index == edge.section_index
                                && exterior.edge_index == edge.edge_index
                                && door.offset
                                    < exterior.edge_offset + exterior.length - EDGE_EPSILON
                                && exterior.edge_offset < door.offset + door.width - EDGE_EPSILON
                        })
                    })
        });
        if !has_exterior_door {
            return Err(
                "Place at least one ground-floor exterior door in each connected group".to_string(),
            );
        }
    }
    Ok(())
}

fn validate_dimension(value: f32, label: &str) -> Result<(), String> {
    if !value.is_finite() || value <= 0.0 || value > MAX_DIMENSION {
        return Err(format!(
            "{label} must be greater than 0 and at most {MAX_DIMENSION}"
        ));
    }
    Ok(())
}

fn validate_footprint_dimension(value: f32, label: &str) -> Result<(), String> {
    if !value.is_finite() || value <= 0.0 || value > MAX_FOOTPRINT_DIMENSION {
        return Err(format!(
            "{label} must be greater than 0 and at most {MAX_FOOTPRINT_DIMENSION}"
        ));
    }
    Ok(())
}

pub(crate) fn regular_window_offsets(edge_length: f32, width: f32, minimum_gap: f32) -> Vec<f32> {
    if !edge_length.is_finite()
        || !width.is_finite()
        || !minimum_gap.is_finite()
        || edge_length <= 0.0
        || width <= 0.0
        || minimum_gap < 0.0
    {
        return Vec::new();
    }

    let count = (((edge_length - minimum_gap) / (width + minimum_gap))
        .floor()
        .max(0.0) as usize)
        .min(64);
    if count == 0 {
        return Vec::new();
    }
    let end_gap =
        (edge_length - count as f32 * width - count.saturating_sub(1) as f32 * minimum_gap) * 0.5;
    (0..count)
        .map(|index| end_gap + index as f32 * (width + minimum_gap))
        .collect()
}

pub fn perimeter_edges(parameters: &BuildingParameters) -> Result<Vec<PerimeterEdge>, String> {
    validate_section_layout(&parameters.sections)?;
    let edges = split_section_edges(parameters);
    let mut perimeter = Vec::new();
    for edge in &edges {
        let matching = edges
            .iter()
            .filter(|other| {
                other.section_index != edge.section_index
                    && same_edge(
                        Vec2::from_array(edge.start),
                        Vec2::from_array(edge.end),
                        Vec2::from_array(other.start),
                        Vec2::from_array(other.end),
                    )
            })
            .count();
        if matching > 1 {
            return Err("Three or more footprint sections share the same edge".to_string());
        }
        if matching == 0 {
            perimeter.push(*edge);
        }
    }
    perimeter.sort_by(|left, right| {
        (left.section_index, left.edge_index)
            .cmp(&(right.section_index, right.edge_index))
            .then_with(|| left.edge_offset.total_cmp(&right.edge_offset))
    });
    Ok(perimeter)
}

fn split_section_edges(parameters: &BuildingParameters) -> Vec<PerimeterEdge> {
    let edges = all_section_edges(parameters);
    let mut segments = Vec::new();
    for edge in &edges {
        let start = Vec2::from_array(edge.start);
        let end = Vec2::from_array(edge.end);
        let direction = (end - start) / edge.length;
        let mut offsets = vec![0.0, edge.length];
        for other in &edges {
            if other.section_index == edge.section_index
                || !segments_are_collinear(
                    start,
                    end,
                    Vec2::from_array(other.start),
                    Vec2::from_array(other.end),
                )
            {
                continue;
            }
            for point in [other.start, other.end].map(Vec2::from_array) {
                let offset = (point - start).dot(direction);
                if offset > EDGE_EPSILON
                    && offset < edge.length - EDGE_EPSILON
                    && point.distance(start + direction * offset) <= EDGE_EPSILON
                {
                    offsets.push(offset);
                }
            }
        }
        offsets.sort_by(f32::total_cmp);
        offsets.dedup_by(|left, right| (*left - *right).abs() <= EDGE_EPSILON);
        for pair in offsets.windows(2) {
            let edge_offset = pair[0];
            let length = pair[1] - edge_offset;
            if length <= EDGE_EPSILON {
                continue;
            }
            let segment_start = start + direction * edge_offset;
            let segment_end = start + direction * pair[1];
            segments.push(PerimeterEdge {
                section_index: edge.section_index,
                edge_index: edge.edge_index,
                start: [segment_start.x, segment_start.y],
                end: [segment_end.x, segment_end.y],
                length,
                edge_offset,
            });
        }
    }
    segments
}

fn all_section_edges(parameters: &BuildingParameters) -> Vec<PerimeterEdge> {
    parameters
        .sections
        .iter()
        .enumerate()
        .flat_map(|(section_index, section)| {
            let points = section_points(section);
            (0..points.len()).map(move |edge_index| {
                let start = points[edge_index];
                let end = points[(edge_index + 1) % points.len()];
                PerimeterEdge {
                    section_index,
                    edge_index,
                    start: [start.x, start.y],
                    end: [end.x, end.y],
                    length: (end - start).length(),
                    edge_offset: 0.0,
                }
            })
        })
        .collect()
}

pub fn footprint_section_points(section: &FootprintSection) -> Vec<[f32; 2]> {
    section_points(section)
        .into_iter()
        .map(|point| [point.x, point.y])
        .collect()
}

pub fn generate_building(parameters: &BuildingParameters) -> Result<GeneratedBuilding, String> {
    validate_building_parameters(parameters)?;
    let section_heights = parameters
        .sections
        .iter()
        .map(|section| section.floors as f32 * parameters.floor_height)
        .collect::<Vec<_>>();
    let mut wall_groups = Vec::<(PerimeterEdge, Vec<PerimeterEdge>)>::new();
    for edge in split_section_edges(parameters) {
        if let Some((_, owners)) = wall_groups.iter_mut().find(|(first, _)| {
            same_edge(
                Vec2::from_array(first.start),
                Vec2::from_array(first.end),
                Vec2::from_array(edge.start),
                Vec2::from_array(edge.end),
            )
        }) {
            owners.push(edge);
        } else {
            wall_groups.push((edge, vec![edge]));
        }
    }
    let mut builder = MeshBuilder::default();

    for (section_index, section) in parameters.sections.iter().enumerate() {
        let points = section_points(section);
        builder.set_group(&format!("Section {} Floor", section_index + 1));
        add_horizontal_polygon(&mut builder, &points, 0.0, WALL_COLOR);

        builder.set_group(&format!("Section {} Roof", section_index + 1));
        add_roof(
            &mut builder,
            section,
            &points,
            section_heights[section_index],
            parameters.roof,
        );
    }

    let mut edge_vertices = BTreeMap::<PointKey, (Vec3, f32)>::new();
    for (edge, owners) in wall_groups {
        let is_exterior = owners.len() == 1;
        if is_exterior {
            for point in [edge.start, edge.end] {
                let key = point_key(Vec2::from_array(point));
                let vertex = Vec3::new(point[0], 0.0, point[1]);
                let height = section_heights[edge.section_index];
                edge_vertices
                    .entry(key)
                    .and_modify(|(_, existing_height)| {
                        *existing_height = existing_height.max(height)
                    })
                    .or_insert((vertex, height));
            }
        }
        let mut openings = if is_exterior {
            openings_for_edge(parameters, &edge)
        } else {
            interior_openings(parameters, &edge, &owners)
        };
        openings.sort_by(|a, b| a.start.total_cmp(&b.start));
        validate_opening_overlaps(&openings)?;
        if is_exterior {
            builder.set_group(&format!("Section {} Walls", edge.section_index + 1));
        } else {
            builder.set_group("Interior Walls");
        }
        let wall_height = owners
            .iter()
            .map(|owner| section_heights[owner.section_index])
            .fold(0.0, f32::max);
        add_wall(&mut builder, &edge, wall_height, &openings);
        for opening in openings.iter().filter(|opening| opening.window) {
            add_window_pane(&mut builder, &edge, opening);
        }
    }

    builder.set_group("Columns");
    match parameters.columns {
        ColumnStyle::None => {}
        ColumnStyle::Square | ColumnStyle::Round => {
            let width = 0.28_f32.min(parameters.floor_height * 0.2);
            for (point, height) in edge_vertices.values() {
                add_column(&mut builder, *point, *height, width, parameters.columns);
            }
        }
    }
    builder.finish()
}

pub fn generator_settings_path(mesh_path: &Path) -> PathBuf {
    mesh_path.with_extension("building.json")
}

pub fn load_generator_settings(mesh_path: &Path) -> Result<Option<BuildingParameters>, String> {
    let path = generator_settings_path(mesh_path);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let parameters: BuildingParameters =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    validate_building_draft_parameters(&parameters)?;
    Ok(Some(parameters))
}

pub fn save_generator_settings(
    mesh_path: &Path,
    parameters: &BuildingParameters,
) -> Result<(), String> {
    validate_building_draft_parameters(parameters)?;
    let path = generator_settings_path(mesh_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let json = serde_json::to_vec_pretty(parameters).map_err(|error| error.to_string())?;
    fs::write(&path, json).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn save_generated_building_asset(
    name: &str,
    generated: &GeneratedBuilding,
    parameters: &BuildingParameters,
) -> Result<PathBuf, String> {
    save_generated_building_asset_at(
        Path::new("assets/objects/generated_buildings"),
        name,
        generated,
        parameters,
    )
}

fn save_generated_building_asset_at(
    directory: &Path,
    name: &str,
    generated: &GeneratedBuilding,
    parameters: &BuildingParameters,
) -> Result<PathBuf, String> {
    validate_building_parameters(parameters)?;
    let slug = asset_slug(name)?;
    fs::create_dir_all(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    let mesh_path = directory.join(format!("{slug}.glb"));
    let settings_path = generator_settings_path(&mesh_path);
    if mesh_path.exists() || settings_path.exists() || mesh_path.with_extension("cad.json").exists()
    {
        return Err(format!("Generated building asset '{slug}' already exists"));
    }
    save_mesh_with_metadata(&mesh_path, &generated.mesh, &generated.metadata)?;
    save_generator_settings(&mesh_path, parameters)?;
    Ok(mesh_path)
}

fn asset_slug(name: &str) -> Result<String, String> {
    let mut slug = String::new();
    let mut separator = false;
    for character in name.trim().chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
            separator = false;
        } else if (character.is_ascii_whitespace() || character == '-' || character == '_')
            && !slug.is_empty()
            && !separator
        {
            slug.push('_');
            separator = true;
        }
    }
    while slug.ends_with('_') {
        slug.pop();
    }
    if slug.is_empty() || slug.len() > 64 {
        return Err("Asset name must contain 1 to 64 ASCII letters or numbers".to_string());
    }
    Ok(slug)
}

fn section_points(section: &FootprintSection) -> Vec<Vec2> {
    let local_points = match section.shape {
        FootprintShape::Rectangle => vec![
            vec2(-section.width * 0.5, -section.depth * 0.5),
            vec2(section.width * 0.5, -section.depth * 0.5),
            vec2(section.width * 0.5, section.depth * 0.5),
            vec2(-section.width * 0.5, section.depth * 0.5),
        ],
        FootprintShape::Triangle => vec![
            vec2(-section.width * 0.5, -section.depth / 3.0),
            vec2(section.width * 0.5, -section.depth / 3.0),
            vec2(0.0, section.depth * 2.0 / 3.0),
        ],
        FootprintShape::Hexagon => (0..6)
            .map(|side| {
                let angle = std::f32::consts::TAU * side as f32 / 6.0 - std::f32::consts::FRAC_PI_2;
                vec2(
                    angle.cos() * section.width * 0.5,
                    angle.sin() * section.depth * 0.5,
                )
            })
            .collect(),
    };
    let rotation = section.rotation_degrees.to_radians();
    let (sin, cos) = rotation.sin_cos();
    local_points
        .into_iter()
        .map(|point| {
            vec2(
                section.x + point.x * cos - point.y * sin,
                section.z + point.x * sin + point.y * cos,
            )
        })
        .collect()
}

fn same_edge(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    (a.distance(c) <= EDGE_EPSILON && b.distance(d) <= EDGE_EPSILON)
        || (a.distance(d) <= EDGE_EPSILON && b.distance(c) <= EDGE_EPSILON)
}

fn segments_are_collinear(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let ab = b - a;
    let cd = d - c;
    ab.perp_dot(cd).abs() <= EDGE_EPSILON * ab.length() * cd.length()
        && ab.perp_dot(c - a).abs() <= EDGE_EPSILON * ab.length()
}

fn segments_share_boundary(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    segments_are_collinear(a, b, c, d) && collinear_overlap_length(a, b, c, d) > EDGE_EPSILON
}

fn point_key(point: Vec2) -> PointKey {
    PointKey(
        (point.x / EDGE_EPSILON).round() as i64,
        (point.y / EDGE_EPSILON).round() as i64,
    )
}

fn validate_section_layout(sections: &[FootprintSection]) -> Result<(), String> {
    let polygons = sections.iter().map(section_points).collect::<Vec<_>>();
    for left_index in 0..polygons.len() {
        for right_index in left_index + 1..polygons.len() {
            let left = &polygons[left_index];
            let right = &polygons[right_index];
            let same_shape = left.len() == right.len()
                && (0..left.len()).all(|left_edge| {
                    let a = left[left_edge];
                    let b = left[(left_edge + 1) % left.len()];
                    (0..right.len()).any(|right_edge| {
                        same_edge(
                            a,
                            b,
                            right[right_edge],
                            right[(right_edge + 1) % right.len()],
                        )
                    })
                })
                && (0..right.len()).all(|right_edge| {
                    let c = right[right_edge];
                    let d = right[(right_edge + 1) % right.len()];
                    (0..left.len()).any(|left_edge| {
                        same_edge(c, d, left[left_edge], left[(left_edge + 1) % left.len()])
                    })
                });
            if same_shape {
                return Err("Footprint sections cannot occupy the same space".to_string());
            }
            let shares_boundary = (0..left.len()).any(|left_edge| {
                (0..right.len()).any(|right_edge| {
                    segments_share_boundary(
                        left[left_edge],
                        left[(left_edge + 1) % left.len()],
                        right[right_edge],
                        right[(right_edge + 1) % right.len()],
                    )
                })
            });
            for point in left {
                if point_strictly_inside(*point, right) {
                    return Err("Footprint sections cannot overlap".to_string());
                }
            }
            for point in right {
                if point_strictly_inside(*point, left) {
                    return Err("Footprint sections cannot overlap".to_string());
                }
            }
            for left_edge in 0..left.len() {
                let a = left[left_edge];
                let b = left[(left_edge + 1) % left.len()];
                for right_edge in 0..right.len() {
                    let c = right[right_edge];
                    let d = right[(right_edge + 1) % right.len()];
                    if segments_properly_intersect(a, b, c, d) {
                        return Err("Footprint sections cannot overlap or cross".to_string());
                    }
                    if !shares_boundary
                        && !segments_are_collinear(a, b, c, d)
                        && (point_on_segment_interior(a, c, d)
                            || point_on_segment_interior(b, c, d)
                            || point_on_segment_interior(c, a, b)
                            || point_on_segment_interior(d, a, b))
                    {
                        return Err("Footprint sections cannot meet at T-junctions".to_string());
                    }
                }
            }
        }
    }
    Ok(())
}

fn point_strictly_inside(point: Vec2, polygon: &[Vec2]) -> bool {
    if (0..polygon.len())
        .any(|index| point_on_segment(point, polygon[index], polygon[(index + 1) % polygon.len()]))
    {
        return false;
    }
    let mut inside = false;
    for index in 0..polygon.len() {
        let current = polygon[index];
        let next = polygon[(index + 1) % polygon.len()];
        if (current.y > point.y) != (next.y > point.y)
            && point.x
                < (next.x - current.x) * (point.y - current.y) / (next.y - current.y) + current.x
        {
            inside = !inside;
        }
    }
    inside
}

fn point_on_segment(point: Vec2, start: Vec2, end: Vec2) -> bool {
    let segment = end - start;
    let relative = point - start;
    let tolerance = EDGE_EPSILON * segment.length().max(f32::EPSILON);
    segment.perp_dot(relative).abs() <= tolerance
        && relative.dot(segment) >= -tolerance
        && relative.dot(segment) <= segment.length_squared() + tolerance
}

fn point_on_segment_interior(point: Vec2, start: Vec2, end: Vec2) -> bool {
    point_on_segment(point, start, end)
        && point.distance(start) > EDGE_EPSILON
        && point.distance(end) > EDGE_EPSILON
}

fn segments_properly_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let cross = |first: Vec2, second: Vec2, third: Vec2| (second - first).perp_dot(third - first);
    let ab_c = cross(a, b, c);
    let ab_d = cross(a, b, d);
    let cd_a = cross(c, d, a);
    let cd_b = cross(c, d, b);
    let ab_tolerance = EDGE_EPSILON * (b - a).length().max(f32::EPSILON);
    let cd_tolerance = EDGE_EPSILON * (d - c).length().max(f32::EPSILON);
    ((ab_c > ab_tolerance && ab_d < -ab_tolerance) || (ab_c < -ab_tolerance && ab_d > ab_tolerance))
        && ((cd_a > cd_tolerance && cd_b < -cd_tolerance)
            || (cd_a < -cd_tolerance && cd_b > cd_tolerance))
}

fn collinear_overlap_length(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f32 {
    let ab = b - a;
    let tolerance = EDGE_EPSILON * ab.length().max(f32::EPSILON);
    if ab.perp_dot(c - a).abs() > tolerance || ab.perp_dot(d - a).abs() > tolerance {
        return 0.0;
    }
    let axis = if ab.x.abs() >= ab.y.abs() { 0 } else { 1 };
    let (a0, a1, c0, c1) = if axis == 0 {
        (a.x, b.x, c.x, d.x)
    } else {
        (a.y, b.y, c.y, d.y)
    };
    (a1.max(a0).min(c1.max(c0)) - a1.min(a0).max(c1.min(c0))).max(0.0)
}

fn interior_openings(
    parameters: &BuildingParameters,
    wall: &PerimeterEdge,
    owners: &[PerimeterEdge],
) -> Vec<Opening> {
    let mut openings = interior_door_openings(parameters, wall, owners);
    let all_edges = all_section_edges(parameters);
    for owner in owners {
        let Some(section) = parameters.sections.get(owner.section_index) else {
            continue;
        };
        let candidates = match parameters.windows.mode {
            WindowMode::None => Vec::new(),
            WindowMode::Regular => regular_window_offsets(
                owner.length,
                parameters.windows.width,
                parameters.windows.spacing,
            )
            .into_iter()
            .flat_map(|offset| {
                (0..section.floors).map(move |floor| FacadeOpening {
                    section_index: owner.section_index,
                    edge_index: owner.edge_index,
                    floor,
                    offset: owner.edge_offset + offset,
                    width: parameters.windows.width,
                    height: parameters.windows.height,
                    sill: parameters.windows.sill,
                })
            })
            .collect(),
            WindowMode::Custom => parameters
                .windows
                .custom
                .iter()
                .copied()
                .filter(|opening| {
                    opening.section_index == owner.section_index
                        && opening.edge_index == owner.edge_index
                })
                .collect(),
        };
        for candidate in candidates {
            if !roof_exposed_window_supported(
                parameters,
                candidate.section_index,
                candidate.edge_index,
                candidate.floor,
                &all_edges,
            ) {
                continue;
            }
            let Some((start, end)) = opening_interval_on_wall(&candidate, owner, wall) else {
                continue;
            };
            let opening = Opening {
                start,
                end,
                bottom: candidate.floor as f32 * parameters.floor_height + candidate.sill,
                top: candidate.floor as f32 * parameters.floor_height
                    + candidate.sill
                    + candidate.height,
                window: true,
            };
            if !openings
                .iter()
                .any(|existing| openings_overlap(existing, &opening))
            {
                openings.push(opening);
            }
        }
    }
    openings
}

fn openings_for_edge(parameters: &BuildingParameters, edge: &PerimeterEdge) -> Vec<Opening> {
    let mut openings = parameters
        .doors
        .iter()
        .filter(|opening| {
            opening.section_index == edge.section_index && opening.edge_index == edge.edge_index
        })
        .filter_map(|opening| {
            let (start, end) = opening_interval_on_wall(opening, edge, edge)?;
            Some(Opening {
                start,
                end,
                bottom: opening.floor as f32 * parameters.floor_height + opening.sill,
                top: opening.floor as f32 * parameters.floor_height + opening.sill + opening.height,
                window: false,
            })
        })
        .collect::<Vec<_>>();
    match parameters.windows.mode {
        WindowMode::None => {}
        WindowMode::Custom => openings.extend(
            parameters
                .windows
                .custom
                .iter()
                .filter(|opening| {
                    opening.section_index == edge.section_index
                        && opening.edge_index == edge.edge_index
                })
                .filter_map(|opening| {
                    let (start, end) = opening_interval_on_wall(opening, edge, edge)?;
                    Some(Opening {
                        start,
                        end,
                        bottom: opening.floor as f32 * parameters.floor_height + opening.sill,
                        top: opening.floor as f32 * parameters.floor_height
                            + opening.sill
                            + opening.height,
                        window: true,
                    })
                }),
        ),
        WindowMode::Regular => {
            let width = parameters.windows.width;
            let offsets = regular_window_offsets(edge.length, width, parameters.windows.spacing);
            for floor in 0..parameters.sections[edge.section_index].floors {
                for offset in offsets.iter().copied() {
                    let candidate = Opening {
                        start: offset,
                        end: offset + width,
                        bottom: floor as f32 * parameters.floor_height + parameters.windows.sill,
                        top: floor as f32 * parameters.floor_height
                            + parameters.windows.sill
                            + parameters.windows.height,
                        window: true,
                    };
                    if !openings
                        .iter()
                        .any(|opening| openings_overlap(opening, &candidate))
                    {
                        openings.push(candidate);
                    }
                }
            }
        }
    }
    openings
}

fn interior_door_openings(
    parameters: &BuildingParameters,
    wall: &PerimeterEdge,
    owners: &[PerimeterEdge],
) -> Vec<Opening> {
    parameters
        .doors
        .iter()
        .filter_map(|door| {
            let door_edge = owners.iter().find(|edge| {
                edge.section_index == door.section_index && edge.edge_index == door.edge_index
            })?;
            let (start, end) = opening_interval_on_wall(door, door_edge, wall)?;
            Some(Opening {
                start,
                end,
                bottom: door.floor as f32 * parameters.floor_height + door.sill,
                top: door.floor as f32 * parameters.floor_height + door.sill + door.height,
                window: false,
            })
        })
        .collect()
}

fn opening_interval_on_wall(
    opening: &FacadeOpening,
    owner: &PerimeterEdge,
    wall: &PerimeterEdge,
) -> Option<(f32, f32)> {
    let start = opening.offset.max(owner.edge_offset);
    let end = (opening.offset + opening.width).min(owner.edge_offset + owner.length);
    if end <= start + EDGE_EPSILON {
        return None;
    }

    let owner_start = Vec2::from_array(owner.start);
    let wall_start = Vec2::from_array(wall.start);
    let local_start = start - owner.edge_offset;
    let local_end = end - owner.edge_offset;
    if owner_start.distance(wall_start) <= EDGE_EPSILON {
        Some((local_start, local_end))
    } else {
        Some((wall.length - local_end, wall.length - local_start))
    }
}

fn validate_opening_overlaps(openings: &[Opening]) -> Result<(), String> {
    for (index, opening) in openings.iter().enumerate() {
        for other in &openings[index + 1..] {
            if openings_overlap(opening, other) {
                return Err("Door and window openings cannot overlap on the same wall".to_string());
            }
        }
    }
    Ok(())
}

fn openings_overlap(left: &Opening, right: &Opening) -> bool {
    left.start < right.end - EDGE_EPSILON
        && right.start < left.end - EDGE_EPSILON
        && left.bottom < right.top - EDGE_EPSILON
        && right.bottom < left.top - EDGE_EPSILON
}

fn add_wall(
    builder: &mut MeshBuilder,
    edge: &PerimeterEdge,
    wall_height: f32,
    openings: &[Opening],
) {
    let start = Vec2::from_array(edge.start);
    let end = Vec2::from_array(edge.end);
    let direction = (end - start).normalize_or_zero();
    let mut horizontal = vec![0.0, edge.length];
    for opening in openings {
        horizontal.push(opening.start);
        horizontal.push(opening.end);
    }
    horizontal.sort_by(f32::total_cmp);
    horizontal.dedup_by(|a, b| (*a - *b).abs() <= EDGE_EPSILON);

    for x_pair in horizontal.windows(2) {
        let x0 = x_pair[0].clamp(0.0, edge.length);
        let x1 = x_pair[1].clamp(0.0, edge.length);
        if x1 - x0 <= EDGE_EPSILON {
            continue;
        }
        let center_x = (x0 + x1) * 0.5;
        let active_openings = openings
            .iter()
            .filter(|opening| center_x > opening.start && center_x < opening.end)
            .collect::<Vec<_>>();
        let mut vertical = vec![0.0, wall_height];
        for opening in &active_openings {
            vertical.push(opening.bottom);
            vertical.push(opening.top);
        }
        vertical.sort_by(f32::total_cmp);
        vertical.dedup_by(|a, b| (*a - *b).abs() <= EDGE_EPSILON);
        for y_pair in vertical.windows(2) {
            let y0 = y_pair[0].clamp(0.0, wall_height);
            let y1 = y_pair[1].clamp(0.0, wall_height);
            if y1 - y0 <= EDGE_EPSILON {
                continue;
            }
            let center_y = (y0 + y1) * 0.5;
            if active_openings.iter().any(|opening| {
                center_x > opening.start
                    && center_x < opening.end
                    && center_y > opening.bottom
                    && center_y < opening.top
            }) {
                continue;
            }
            let p0 = start + direction * x0;
            let p1 = start + direction * x1;
            builder.quad(
                vec3(p0.x, y0, p0.y),
                vec3(p1.x, y0, p1.y),
                vec3(p1.x, y1, p1.y),
                vec3(p0.x, y1, p0.y),
                WALL_COLOR,
            );
        }
    }
}

fn add_window_pane(builder: &mut MeshBuilder, edge: &PerimeterEdge, opening: &Opening) {
    let start = Vec2::from_array(edge.start);
    let end = Vec2::from_array(edge.end);
    let direction = (end - start).normalize_or_zero();
    let normal = vec2(direction.y, -direction.x) * 0.015;
    let p0 = start + direction * opening.start + normal;
    let p1 = start + direction * opening.end + normal;
    builder.set_group("Windows");
    builder.quad(
        vec3(p0.x, opening.bottom + 0.02, p0.y),
        vec3(p1.x, opening.bottom + 0.02, p1.y),
        vec3(p1.x, opening.top - 0.02, p1.y),
        vec3(p0.x, opening.top - 0.02, p0.y),
        WINDOW_COLOR,
    );
}

fn add_column(builder: &mut MeshBuilder, base: Vec3, height: f32, width: f32, style: ColumnStyle) {
    let half = width * 0.5;
    let corners = match style {
        ColumnStyle::Square => vec![
            vec2(base.x - half, base.z - half),
            vec2(base.x + half, base.z - half),
            vec2(base.x + half, base.z + half),
            vec2(base.x - half, base.z + half),
        ],
        ColumnStyle::Round => (0..8)
            .map(|step| {
                let angle = std::f32::consts::TAU * step as f32 / 8.0;
                vec2(base.x + angle.cos() * half, base.z + angle.sin() * half)
            })
            .collect(),
        ColumnStyle::None => return,
    };
    for edge in 0..corners.len() {
        let a = corners[edge];
        let b = corners[(edge + 1) % corners.len()];
        builder.quad(
            vec3(a.x, 0.0, a.y),
            vec3(b.x, 0.0, b.y),
            vec3(b.x, height, b.y),
            vec3(a.x, height, a.y),
            COLUMN_COLOR,
        );
    }
    add_horizontal_polygon(builder, &corners, height, COLUMN_COLOR);
}

fn add_horizontal_polygon(builder: &mut MeshBuilder, points: &[Vec2], y: f32, color: Color) {
    if points.len() < 3 {
        return;
    }
    let origin = points[0];
    for index in 1..points.len() - 1 {
        let a = points[index];
        let b = points[index + 1];
        builder.triangle(
            vec3(origin.x, y, origin.y),
            vec3(a.x, y, a.y),
            vec3(b.x, y, b.y),
            color,
        );
    }
}

fn add_roof(
    builder: &mut MeshBuilder,
    section: &FootprintSection,
    points: &[Vec2],
    wall_height: f32,
    roof: RoofType,
) {
    let rise = (section.width.min(section.depth) * 0.2).clamp(0.25, 1.5);
    match roof {
        RoofType::Flat => add_horizontal_polygon(builder, points, wall_height + 0.08, ROOF_COLOR),
        RoofType::Hip => add_hip_roof(builder, points, wall_height, rise),
        RoofType::Gable if section.shape == FootprintShape::Rectangle => {
            let local = |x: f32, z: f32| {
                let angle = section.rotation_degrees.to_radians();
                let (sin, cos) = angle.sin_cos();
                vec2(section.x + x * cos - z * sin, section.z + x * sin + z * cos)
            };
            if section.width >= section.depth {
                let ridge_a = local(-section.width * 0.5, 0.0);
                let ridge_b = local(section.width * 0.5, 0.0);
                for z in [-section.depth * 0.5, section.depth * 0.5] {
                    let a = local(-section.width * 0.5, z);
                    let b = local(section.width * 0.5, z);
                    builder.quad(
                        vec3(a.x, wall_height, a.y),
                        vec3(b.x, wall_height, b.y),
                        vec3(ridge_b.x, wall_height + rise, ridge_b.y),
                        vec3(ridge_a.x, wall_height + rise, ridge_a.y),
                        ROOF_COLOR,
                    );
                }
                for x in [-section.width * 0.5, section.width * 0.5] {
                    let a = local(x, -section.depth * 0.5);
                    let b = local(x, section.depth * 0.5);
                    let ridge = local(x, 0.0);
                    builder.triangle(
                        vec3(a.x, wall_height, a.y),
                        vec3(b.x, wall_height, b.y),
                        vec3(ridge.x, wall_height + rise, ridge.y),
                        ROOF_COLOR,
                    );
                }
            } else {
                let ridge_a = local(0.0, -section.depth * 0.5);
                let ridge_b = local(0.0, section.depth * 0.5);
                for x in [-section.width * 0.5, section.width * 0.5] {
                    let a = local(x, -section.depth * 0.5);
                    let b = local(x, section.depth * 0.5);
                    builder.quad(
                        vec3(a.x, wall_height, a.y),
                        vec3(b.x, wall_height, b.y),
                        vec3(ridge_b.x, wall_height + rise, ridge_b.y),
                        vec3(ridge_a.x, wall_height + rise, ridge_a.y),
                        ROOF_COLOR,
                    );
                }
                for z in [-section.depth * 0.5, section.depth * 0.5] {
                    let a = local(-section.width * 0.5, z);
                    let b = local(section.width * 0.5, z);
                    let ridge = local(0.0, z);
                    builder.triangle(
                        vec3(a.x, wall_height, a.y),
                        vec3(b.x, wall_height, b.y),
                        vec3(ridge.x, wall_height + rise, ridge.y),
                        ROOF_COLOR,
                    );
                }
            }
        }
        RoofType::Gable => add_hip_roof(builder, points, wall_height, rise),
    }
}

fn add_hip_roof(builder: &mut MeshBuilder, points: &[Vec2], wall_height: f32, rise: f32) {
    let center = points.iter().copied().sum::<Vec2>() / points.len() as f32;
    let peak = vec3(center.x, wall_height + rise, center.y);
    for edge in 0..points.len() {
        let a = points[edge];
        let b = points[(edge + 1) % points.len()];
        builder.triangle(
            vec3(a.x, wall_height, a.y),
            vec3(b.x, wall_height, b.y),
            peak,
            ROOF_COLOR,
        );
    }
}

fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_square_footprints_load_as_rectangles() {
        let section: FootprintSection = serde_json::from_str(r#"{"shape":"square"}"#).unwrap();
        assert_eq!(section.shape, FootprintShape::Rectangle);
    }

    fn add_doors_for_uncovered_sections(parameters: &mut BuildingParameters) {
        let edges = perimeter_edges(parameters).unwrap();
        for section_index in 0..parameters.sections.len() {
            if parameters
                .doors
                .iter()
                .any(|door| door.section_index == section_index)
            {
                continue;
            }
            let edge = edges
                .iter()
                .rev()
                .find(|edge| edge.section_index == section_index)
                .unwrap();
            let width = edge.length.min(1.0);
            parameters.doors.push(FacadeOpening {
                section_index,
                edge_index: edge.edge_index,
                floor: 0,
                offset: edge.edge_offset + (edge.length - width) * 0.5,
                width,
                height: 2.2_f32.min(parameters.floor_height),
                sill: 0.0,
            });
        }
    }

    #[test]
    fn generates_all_supported_footprint_shapes() {
        for shape in [
            FootprintShape::Rectangle,
            FootprintShape::Triangle,
            FootprintShape::Hexagon,
        ] {
            let mut parameters = BuildingParameters {
                sections: vec![FootprintSection {
                    shape,
                    width: 6.0,
                    depth: 4.0,
                    ..FootprintSection::default()
                }],
                ..BuildingParameters::default()
            };
            add_doors_for_uncovered_sections(&mut parameters);
            let generated = generate_building(&parameters).unwrap();
            assert!(!generated.mesh.vertices.is_empty());
            assert!(generated.mesh.face_count() > 0);
        }
    }

    #[test]
    fn building_requires_an_exterior_door_even_with_multiple_sections() {
        let mut parameters = BuildingParameters::default();
        assert!(
            validate_building_parameters(&parameters)
                .unwrap_err()
                .contains("door in section 1")
        );
        assert!(generate_building(&parameters).is_err());

        parameters.doors.push(FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 1.0,
            width: 1.0,
            height: 2.2,
            sill: 0.0,
        });
        assert!(validate_building_parameters(&parameters).is_ok());

        let mut upper_floor_door = parameters.clone();
        upper_floor_door.doors[0].floor = 1;
        assert!(validate_building_door_coverage(&upper_floor_door).is_err());

        parameters.sections.push(FootprintSection {
            x: 4.0,
            ..FootprintSection::default()
        });
        parameters.doors.push(FacadeOpening {
            section_index: 1,
            edge_index: 3,
            floor: 0,
            offset: 1.0,
            width: 1.0,
            height: 2.2,
            sill: 0.0,
        });
        assert!(validate_building_door_coverage(&parameters).is_ok());
    }

    #[test]
    fn connected_sections_allow_internal_doors_but_each_group_needs_an_exterior_exit() {
        let mut parameters = BuildingParameters {
            sections: vec![
                FootprintSection::default(),
                FootprintSection {
                    x: 4.0,
                    ..FootprintSection::default()
                },
            ],
            windows: WindowSettings {
                mode: WindowMode::None,
                ..WindowSettings::default()
            },
            ..BuildingParameters::default()
        };
        parameters.doors.extend([
            FacadeOpening {
                section_index: 0,
                edge_index: 0,
                floor: 0,
                offset: 1.0,
                width: 1.0,
                height: 2.2,
                sill: 0.0,
            },
            FacadeOpening {
                section_index: 1,
                edge_index: 3,
                floor: 0,
                offset: 1.0,
                width: 1.0,
                height: 2.2,
                sill: 0.0,
            },
        ]);
        let generated = generate_building(&parameters).unwrap();
        let interior_walls = generated
            .metadata
            .groups
            .iter()
            .find(|group| group.name == "Interior Walls")
            .unwrap();
        assert!(interior_walls.faces.len() > 2);

        parameters.doors.remove(0);
        assert!(
            validate_building_parameters(&parameters)
                .unwrap_err()
                .contains("connected group")
        );
    }

    #[test]
    fn generator_settings_can_be_saved_before_all_sections_have_doors() {
        let directory =
            std::env::temp_dir().join(format!("gridgame-building-draft-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let mesh_path = directory.join("draft.glb");
        let parameters = BuildingParameters::default();

        save_generator_settings(&mesh_path, &parameters).unwrap();
        assert_eq!(
            load_generator_settings(&mesh_path).unwrap(),
            Some(parameters)
        );

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn adjacent_matching_edges_are_removed_from_the_perimeter() {
        let parameters = BuildingParameters {
            sections: vec![
                FootprintSection {
                    shape: FootprintShape::Rectangle,
                    x: -2.0,
                    width: 4.0,
                    depth: 4.0,
                    ..FootprintSection::default()
                },
                FootprintSection {
                    shape: FootprintShape::Rectangle,
                    x: 2.0,
                    width: 4.0,
                    depth: 4.0,
                    ..FootprintSection::default()
                },
            ],
            windows: WindowSettings {
                mode: WindowMode::None,
                ..WindowSettings::default()
            },
            ..BuildingParameters::default()
        };
        let edges = perimeter_edges(&parameters).unwrap();
        assert_eq!(edges.len(), 6);
        assert!(edges.iter().all(|edge| edge.length == 4.0));
    }

    #[test]
    fn openings_only_count_as_exterior_when_their_interval_reaches_the_exterior_wall() {
        let parameters = BuildingParameters {
            sections: vec![
                FootprintSection {
                    x: -2.0,
                    width: 4.0,
                    depth: 4.0,
                    ..FootprintSection::default()
                },
                FootprintSection {
                    x: 2.0,
                    z: 1.0,
                    width: 4.0,
                    depth: 2.0,
                    ..FootprintSection::default()
                },
            ],
            ..BuildingParameters::default()
        };
        let perimeter = perimeter_edges(&parameters).unwrap();
        let exterior_window = FacadeOpening {
            section_index: 0,
            edge_index: 1,
            floor: 0,
            offset: 0.5,
            width: 1.0,
            height: 1.0,
            sill: 1.0,
        };
        let interior_window = FacadeOpening {
            offset: 2.5,
            ..exterior_window
        };

        assert!(opening_overlaps_perimeter(&exterior_window, &perimeter));
        assert!(!opening_overlaps_perimeter(&interior_window, &perimeter));
    }

    #[test]
    fn a_triangle_can_join_a_rectangle_along_only_part_of_its_edge() {
        let parameters = BuildingParameters {
            sections: vec![
                FootprintSection {
                    width: 4.0,
                    depth: 4.0,
                    ..FootprintSection::default()
                },
                FootprintSection {
                    shape: FootprintShape::Triangle,
                    x: 3.732_051,
                    rotation_degrees: 270.0,
                    ..FootprintSection::default()
                },
            ],
            ..BuildingParameters::default()
        };

        assert!(validate_section_layout(&parameters.sections).is_ok());
        assert_eq!(perimeter_edges(&parameters).unwrap().len(), 7);
    }

    #[test]
    fn overlapping_sections_are_rejected_and_partial_edge_contacts_are_supported() {
        let overlap = BuildingParameters {
            sections: vec![
                FootprintSection {
                    x: 0.0,
                    ..FootprintSection::default()
                },
                FootprintSection {
                    x: 1.0,
                    ..FootprintSection::default()
                },
            ],
            ..BuildingParameters::default()
        };
        assert!(validate_building_parameters(&overlap).is_err());

        let partial_edge = BuildingParameters {
            sections: vec![
                FootprintSection {
                    x: -2.0,
                    width: 4.0,
                    depth: 4.0,
                    ..FootprintSection::default()
                },
                FootprintSection {
                    x: 2.0,
                    z: 1.0,
                    width: 4.0,
                    depth: 2.0,
                    shape: FootprintShape::Rectangle,
                    ..FootprintSection::default()
                },
            ],
            windows: WindowSettings {
                mode: WindowMode::None,
                ..WindowSettings::default()
            },
            ..BuildingParameters::default()
        };
        assert!(validate_section_layout(&partial_edge.sections).is_ok());
        let perimeter = perimeter_edges(&partial_edge).unwrap();
        assert_eq!(perimeter.len(), 8);
        assert!(perimeter.iter().any(|edge| {
            edge.section_index == 0
                && edge.edge_index == 1
                && (edge.edge_offset - 0.0).abs() < EDGE_EPSILON
                && (edge.length - 2.0).abs() < EDGE_EPSILON
        }));

        let mut partial_edge = partial_edge;
        add_doors_for_uncovered_sections(&mut partial_edge);
        let generated = generate_building(&partial_edge).unwrap();
        assert!(
            generated
                .metadata
                .groups
                .iter()
                .any(|group| group.name == "Interior Walls")
        );
    }

    #[test]
    fn rejects_invalid_openings_and_dimensions() {
        let mut parameters = BuildingParameters::default();
        parameters.windows.custom.push(FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 3.5,
            width: 1.0,
            height: 1.0,
            sill: 0.5,
        });
        assert!(validate_building_parameters(&parameters).is_err());

        parameters.windows.custom.clear();
        parameters.sections[0].width = f32::NAN;
        assert!(validate_building_parameters(&parameters).is_err());
    }

    #[test]
    fn footprint_dimensions_are_limited_by_the_500_meter_grid() {
        let parameters = BuildingParameters {
            sections: vec![FootprintSection {
                width: 500.0,
                depth: 500.0,
                ..FootprintSection::default()
            }],
            ..BuildingParameters::default()
        };
        assert!(validate_building_draft_parameters(&parameters).is_ok());

        let oversized = BuildingParameters {
            sections: vec![FootprintSection {
                width: 500.5,
                ..FootprintSection::default()
            }],
            ..BuildingParameters::default()
        };
        assert!(validate_building_draft_parameters(&oversized).is_err());
    }

    #[test]
    fn generated_mesh_preserves_roof_opening_and_column_choices() {
        let mut parameters = BuildingParameters {
            sections: vec![FootprintSection {
                floors: 2,
                ..FootprintSection::default()
            }],
            roof: RoofType::Gable,
            columns: ColumnStyle::Round,
            windows: WindowSettings {
                mode: WindowMode::None,
                ..WindowSettings::default()
            },
            ..BuildingParameters::default()
        };
        parameters.doors.push(FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 1.5,
            width: 1.0,
            height: 2.0,
            sill: 0.0,
        });
        let generated = generate_building(&parameters).unwrap();
        assert!(generated.mesh.face_count() > 40);
        assert_eq!(
            generated.metadata.face_names.len(),
            generated.mesh.face_count()
        );
    }

    #[test]
    fn custom_windows_are_added_only_at_the_selected_facade() {
        let mut parameters = BuildingParameters {
            windows: WindowSettings {
                mode: WindowMode::Custom,
                ..WindowSettings::default()
            },
            ..BuildingParameters::default()
        };
        parameters.windows.custom.push(FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 1.0,
            width: 1.0,
            height: 1.0,
            sill: 1.0,
        });
        add_doors_for_uncovered_sections(&mut parameters);
        let generated = generate_building(&parameters).unwrap();
        assert!(
            generated
                .metadata
                .groups
                .iter()
                .any(|group| group.name == "Windows")
        );
    }

    #[test]
    fn regular_windows_are_spaced_and_clear_of_doors() {
        let mut parameters = BuildingParameters::default();
        parameters.doors.push(FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 1.4,
            width: 1.2,
            height: 2.1,
            sill: 0.0,
        });
        let generated = generate_building(&parameters).unwrap();
        let windows = generated
            .metadata
            .groups
            .iter()
            .find(|group| group.name == "Windows")
            .unwrap();
        assert!(!windows.faces.is_empty());
    }

    #[test]
    fn regular_window_gap_is_measured_between_edges_and_wall_ends() {
        let offsets = regular_window_offsets(10.0, 2.0, 2.0);
        assert_eq!(offsets, vec![2.0, 6.0]);
        assert!((offsets[0] - 2.0).abs() < 1e-5);
        assert!((offsets[1] - (offsets[0] + 2.0 + 2.0)).abs() < 1e-5);
        assert!((10.0 - offsets[1] - 2.0 - 2.0).abs() < 1e-5);
        assert!(regular_window_offsets(4.9, 1.0, 2.0).is_empty());

        let centered_offsets = regular_window_offsets(11.0, 2.0, 2.0);
        assert_eq!(centered_offsets, vec![2.5, 6.5]);
        assert!((centered_offsets[1] - centered_offsets[0] - 4.0).abs() < 1e-5);
    }

    #[test]
    fn regular_windows_repeat_across_each_floor() {
        let mut parameters = BuildingParameters {
            sections: vec![FootprintSection {
                floors: 16,
                ..FootprintSection::default()
            }],
            ..BuildingParameters::default()
        };
        add_doors_for_uncovered_sections(&mut parameters);
        let generated = generate_building(&parameters).unwrap();
        let window_faces = generated
            .metadata
            .groups
            .iter()
            .find(|group| group.name == "Windows")
            .unwrap()
            .faces
            .len();
        assert_eq!(window_faces, 16 * 4 * 2 - 2);
    }

    #[test]
    fn regular_windows_use_each_sections_own_floor_count() {
        let parameters = BuildingParameters {
            sections: vec![
                FootprintSection::default(),
                FootprintSection {
                    x: 4.0,
                    floors: 3,
                    ..FootprintSection::default()
                },
            ],
            ..BuildingParameters::default()
        };
        let edges = perimeter_edges(&parameters).unwrap();
        let first_section_edge = edges.iter().find(|edge| edge.section_index == 0).unwrap();
        let taller_section_edge = edges.iter().find(|edge| edge.section_index == 1).unwrap();
        assert_eq!(
            openings_for_edge(&parameters, first_section_edge)
                .iter()
                .filter(|opening| opening.window)
                .count(),
            1
        );
        assert_eq!(
            openings_for_edge(&parameters, taller_section_edge)
                .iter()
                .filter(|opening| opening.window)
                .count(),
            3
        );
    }

    #[test]
    fn custom_windows_cannot_exceed_their_sections_floor_count() {
        let mut parameters = BuildingParameters {
            sections: vec![FootprintSection {
                floors: 2,
                ..FootprintSection::default()
            }],
            windows: WindowSettings {
                mode: WindowMode::Custom,
                custom: vec![FacadeOpening {
                    section_index: 0,
                    edge_index: 0,
                    floor: 1,
                    offset: 1.0,
                    width: 1.0,
                    height: 1.2,
                    sill: 0.9,
                }],
                ..WindowSettings::default()
            },
            ..BuildingParameters::default()
        };
        assert!(validate_building_draft_parameters(&parameters).is_ok());
        parameters.sections[0].floors = 1;
        assert!(validate_building_draft_parameters(&parameters).is_err());
    }

    #[test]
    fn taller_section_gets_windows_above_an_adjoining_flat_roof() {
        let parameters = BuildingParameters {
            sections: vec![
                FootprintSection::default(),
                FootprintSection {
                    x: 4.0,
                    floors: 3,
                    ..FootprintSection::default()
                },
            ],
            ..BuildingParameters::default()
        };
        let edges = all_section_edges(&parameters);
        let shared_edges = edges
            .iter()
            .enumerate()
            .find_map(|(index, edge)| {
                edges[index + 1..]
                    .iter()
                    .find(|other| {
                        other.section_index != edge.section_index
                            && same_edge(
                                Vec2::from_array(edge.start),
                                Vec2::from_array(edge.end),
                                Vec2::from_array(other.start),
                                Vec2::from_array(other.end),
                            )
                    })
                    .map(|other| vec![*edge, *other])
            })
            .unwrap();
        let openings = interior_openings(&parameters, &shared_edges[0], &shared_edges);
        let windows = openings
            .iter()
            .filter(|opening| opening.window)
            .collect::<Vec<_>>();
        assert_eq!(windows.len(), 2);
        assert!(
            windows
                .iter()
                .all(|opening| opening.bottom >= parameters.floor_height)
        );

        let upper_edge = shared_edges
            .iter()
            .find(|edge| edge.section_index == 1)
            .unwrap();
        assert!(roof_access_door_supported(
            &parameters,
            upper_edge.section_index,
            upper_edge.edge_index,
            1
        ));
        assert!(!roof_access_door_supported(
            &parameters,
            upper_edge.section_index,
            upper_edge.edge_index,
            0
        ));
    }

    #[test]
    fn upper_floor_door_can_open_onto_an_adjoining_flat_roof() {
        let mut parameters = BuildingParameters {
            sections: vec![
                FootprintSection::default(),
                FootprintSection {
                    x: 4.0,
                    floors: 2,
                    ..FootprintSection::default()
                },
            ],
            ..BuildingParameters::default()
        };
        add_doors_for_uncovered_sections(&mut parameters);
        let upper_edge = all_section_edges(&parameters)
            .into_iter()
            .find(|edge| {
                edge.section_index == 1
                    && roof_access_door_supported(
                        &parameters,
                        edge.section_index,
                        edge.edge_index,
                        1,
                    )
            })
            .unwrap();
        parameters.doors.push(FacadeOpening {
            section_index: upper_edge.section_index,
            edge_index: upper_edge.edge_index,
            floor: 1,
            offset: 1.0,
            width: 1.0,
            height: 2.2,
            sill: 0.0,
        });
        assert!(validate_building_parameters(&parameters).is_ok());
        parameters.roof = RoofType::Gable;
        assert!(validate_building_parameters(&parameters).is_err());
    }

    #[test]
    fn window_dimensions_follow_floor_height_and_section_width_limits() {
        let mut parameters = BuildingParameters {
            windows: WindowSettings {
                mode: WindowMode::None,
                spacing: 0.0,
                width: 4.0,
                ..WindowSettings::default()
            },
            ..BuildingParameters::default()
        };
        assert!(validate_building_draft_parameters(&parameters).is_ok());

        parameters.windows.spacing = 2.01;
        assert!(validate_building_draft_parameters(&parameters).is_err());
        parameters.windows.spacing = 0.0;
        parameters.windows.width = 4.01;
        assert!(validate_building_draft_parameters(&parameters).is_err());

        parameters.windows.width = 1.0;
        parameters.windows.mode = WindowMode::Regular;
        parameters.windows.height = parameters.floor_height;
        assert!(validate_building_draft_parameters(&parameters).is_err());
        parameters.windows.sill = 0.0;
        assert!(validate_building_draft_parameters(&parameters).is_ok());
    }

    #[test]
    fn generated_asset_saves_mesh_metadata_and_reopenable_settings() {
        let directory = std::env::temp_dir().join(format!(
            "gridgame-building-generator-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let mut parameters = BuildingParameters::default();
        add_doors_for_uncovered_sections(&mut parameters);
        let generated = generate_building(&parameters).unwrap();
        let path =
            save_generated_building_asset_at(&directory, "Small Building", &generated, &parameters)
                .unwrap();
        assert!(path.exists());
        assert!(path.with_extension("cad.json").exists());
        assert_eq!(
            load_generator_settings(&path).unwrap(),
            Some(parameters.clone())
        );
        assert!(
            save_generated_building_asset_at(&directory, "Small Building", &generated, &parameters)
                .is_err()
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn asset_names_reject_empty_and_long_names() {
        assert!(asset_slug("   ").is_err());
        assert!(asset_slug(&"a".repeat(65)).is_err());
        assert_eq!(asset_slug("My Building 2").unwrap(), "my_building_2");
    }
}
