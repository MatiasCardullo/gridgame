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
    pub start_floor: u8,
    pub floors: u8,
    pub columns: ColumnStyle,
    pub roof: RoofType,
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
            start_floor: 0,
            floors: 1,
            columns: ColumnStyle::None,
            roof: RoofType::Flat,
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
    pub windows: WindowSettings,
    pub doors: Vec<FacadeOpening>,
}

impl Default for BuildingParameters {
    fn default() -> Self {
        Self {
            sections: vec![FootprintSection::default()],
            floor_height: 3.2,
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

/// Returns the narrowest footprint width, which limits generated opening width.
pub fn maximum_window_width(parameters: &BuildingParameters) -> f32 {
    parameters
        .sections
        .iter()
        .map(|section| section.width)
        .fold(f32::INFINITY, f32::min)
}

/// Returns the maximum regular-window gap based on the narrowest section.
pub fn maximum_window_gap(parameters: &BuildingParameters) -> f32 {
    maximum_window_width(parameters) * 0.5
}

/// Checks whether an upper-floor door can open onto an adjoining flat roof.
pub fn roof_access_door_supported(
    parameters: &BuildingParameters,
    section_index: usize,
    edge_index: usize,
    floor: u8,
) -> bool {
    let Some(section) = parameters.sections.get(section_index) else {
        return false;
    };
    if !section_contains_floor(section, floor) {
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
            && parameters.sections[neighbor.section_index].roof == RoofType::Flat
            && section_floor_end(&parameters.sections[neighbor.section_index]) == u16::from(floor)
    })
}

/// Checks whether an upper-floor window is exposed beside an adjoining flat roof.
pub fn roof_exposed_window_supported(
    parameters: &BuildingParameters,
    section_index: usize,
    edge_index: usize,
    floor: u8,
    edges: &[PerimeterEdge],
) -> bool {
    let Some(section) = parameters.sections.get(section_index) else {
        return false;
    };
    if !section_contains_floor(section, floor) {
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
            && parameters.sections[neighbor.section_index].roof == RoofType::Flat
            && section_floor_end(&parameters.sections[neighbor.section_index]) <= u16::from(floor)
            && segments_share_boundary(
                Vec2::from_array(edge.start),
                Vec2::from_array(edge.end),
                Vec2::from_array(neighbor.start),
                Vec2::from_array(neighbor.end),
            )
    })
}

fn section_floor_end(section: &FootprintSection) -> u16 {
    u16::from(section.start_floor) + u16::from(section.floors)
}

fn section_contains_floor(section: &FootprintSection, floor: u8) -> bool {
    u16::from(floor) >= u16::from(section.start_floor)
        && u16::from(floor) < section_floor_end(section)
}

fn section_floor_ranges_overlap(left: &FootprintSection, right: &FootprintSection) -> bool {
    u16::from(left.start_floor) < section_floor_end(right)
        && u16::from(right.start_floor) < section_floor_end(left)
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

/// Validates a complete building design, including exterior door coverage.
///
/// Returns an error describing the first invalid dimension, layout, or opening.
pub fn validate_building_parameters(parameters: &BuildingParameters) -> Result<(), String> {
    validate_building_parameters_internal(parameters, true)
}

fn validate_building_draft_parameters(parameters: &BuildingParameters) -> Result<(), String> {
    validate_building_parameters_internal(parameters, false)
}

/// Validates dimensions, section layout, openings, and optionally door coverage.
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
        if section_floor_end(section) > u16::from(MAX_FLOORS) {
            return Err(format!(
                "Floor range for section {} must end by floor {MAX_FLOORS}",
                index + 1
            ));
        }
    }
    if !parameters
        .sections
        .iter()
        .any(|section| section.start_floor == 0)
    {
        return Err("At least one section must begin on floor 1".to_string());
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

    let floor_perimeters = perimeter_edges_by_floor(parameters)?;
    let all_edges = all_section_edges(parameters);
    if require_complete_door_coverage {
        validate_door_coverage(parameters, &floor_perimeters[0])?;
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
                (parameters.sections[edge.section_index].start_floor
                    ..parameters.sections[edge.section_index].start_floor
                        + parameters.sections[edge.section_index].floors)
                    .filter(|&floor| {
                        let is_exterior =
                            floor_perimeters[usize::from(floor)].iter().any(|exterior| {
                                exterior.section_index == edge.section_index
                                    && exterior.edge_index == edge.edge_index
                            });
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
        if !section_contains_floor(section, opening.floor) {
            return Err(format!(
                "Opening floor {} is outside section {}'s floor range",
                opening.floor + 1,
                opening.section_index + 1
            ));
        }
        let is_exterior_edge =
            opening_overlaps_perimeter(opening, &floor_perimeters[usize::from(opening.floor)]);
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

/// Verifies that every connected group of sections has an exterior ground-floor door.
pub fn validate_building_door_coverage(parameters: &BuildingParameters) -> Result<(), String> {
    let edges = perimeter_edges_for_floor(parameters, 0)?;
    validate_door_coverage(parameters, &edges)
}

/// Ensures every section and connected section group has a ground-floor exit.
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
        if section.start_floor != 0 {
            continue;
        }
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
                && parameters.sections[edge.section_index].start_floor == 0
                && parameters.sections[other.section_index].start_floor == 0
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
        if visited[root] || parameters.sections[root].start_floor != 0 {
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

/// Returns evenly spaced regular-window offsets that fit an edge and its minimum gaps.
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

/// Computes the exterior perimeter edges after validating the section layout.
pub fn perimeter_edges(parameters: &BuildingParameters) -> Result<Vec<PerimeterEdge>, String> {
    validate_section_layout(&parameters.sections)?;
    let edges = split_section_edges(parameters);
    let mut perimeter = Vec::new();
    for edge in &edges {
        let section = &parameters.sections[edge.section_index];
        let matching = edges
            .iter()
            .filter(|other| {
                other.section_index != edge.section_index
                    && section_floor_ranges_overlap(
                        &parameters.sections[other.section_index],
                        section,
                    )
                    && same_edge(
                        Vec2::from_array(edge.start),
                        Vec2::from_array(edge.end),
                        Vec2::from_array(other.start),
                        Vec2::from_array(other.end),
                    )
            })
            .collect::<Vec<_>>();
        for floor in u16::from(section.start_floor)..section_floor_end(section) {
            let matching_on_floor = matching
                .iter()
                .filter(|other| {
                    let other_section = &parameters.sections[other.section_index];
                    u16::from(other_section.start_floor) <= floor
                        && section_floor_end(other_section) > floor
                })
                .count();
            if matching_on_floor > 1 {
                return Err("Three or more footprint sections share the same edge".to_string());
            }
        }
        if matching.is_empty() {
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

/// Computes exterior perimeter edges on a single floor plan.
pub fn perimeter_edges_for_floor(
    parameters: &BuildingParameters,
    floor: u8,
) -> Result<Vec<PerimeterEdge>, String> {
    if floor >= MAX_FLOORS {
        return Ok(Vec::new());
    }
    validate_section_layout(&parameters.sections)?;
    let edges = split_section_edges(parameters);
    perimeter_edges_for_floor_with_edges(parameters, &edges, floor)
}

/// Computes exterior perimeter edges for every supported floor plan.
pub fn perimeter_edges_by_floor(
    parameters: &BuildingParameters,
) -> Result<Vec<Vec<PerimeterEdge>>, String> {
    validate_section_layout(&parameters.sections)?;
    let edges = split_section_edges(parameters);
    (0..MAX_FLOORS)
        .map(|floor| perimeter_edges_for_floor_with_edges(parameters, &edges, floor))
        .collect()
}

fn perimeter_edges_for_floor_with_edges(
    parameters: &BuildingParameters,
    edges: &[PerimeterEdge],
    floor: u8,
) -> Result<Vec<PerimeterEdge>, String> {
    let mut perimeter = Vec::new();
    for edge in edges {
        let section = &parameters.sections[edge.section_index];
        if !section_contains_floor(section, floor) {
            continue;
        }
        let matching = edges
            .iter()
            .filter(|other| {
                other.section_index != edge.section_index
                    && section_contains_floor(&parameters.sections[other.section_index], floor)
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

/// Splits section edges at shared boundaries to build matching wall segments.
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

/// Returns the rotated and translated footprint vertices for a section.
pub fn footprint_section_points(section: &FootprintSection) -> Vec<[f32; 2]> {
    section_points(section)
        .into_iter()
        .map(|point| [point.x, point.y])
        .collect()
}

/// Generates a building mesh and face metadata from the supplied parameters.
///
/// Returns an error for invalid parameters or overlapping openings.
pub fn generate_building(parameters: &BuildingParameters) -> Result<GeneratedBuilding, String> {
    validate_building_parameters(parameters)?;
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
        let floor_y = f32::from(section.start_floor) * parameters.floor_height;
        let roof_y = section_floor_end(section) as f32 * parameters.floor_height;
        builder.set_group(&format!("Section {} Floor", section_index + 1));
        add_horizontal_polygon(&mut builder, &points, floor_y, WALL_COLOR);
        add_exposed_roof(
            &mut builder,
            parameters,
            section_index,
            section,
            &points,
            roof_y,
        );
    }

    let mut column_vertices = BTreeMap::<(PointKey, usize, u16, u16), (Vec3, ColumnStyle)>::new();
    for (edge, owners) in wall_groups {
        let mut floor_levels = owners
            .iter()
            .flat_map(|owner| {
                let section = &parameters.sections[owner.section_index];
                [u16::from(section.start_floor), section_floor_end(section)]
            })
            .collect::<Vec<_>>();
        floor_levels.sort_unstable();
        floor_levels.dedup();
        for floor_pair in floor_levels.windows(2) {
            let bottom_floor = floor_pair[0];
            let top_floor = floor_pair[1];
            let active_owners = owners
                .iter()
                .copied()
                .filter(|owner| {
                    let section = &parameters.sections[owner.section_index];
                    u16::from(section.start_floor) <= bottom_floor
                        && section_floor_end(section) >= top_floor
                })
                .collect::<Vec<_>>();
            if active_owners.is_empty() || top_floor <= bottom_floor {
                continue;
            }

            let is_exterior = active_owners.len() == 1;
            let openings = if is_exterior {
                openings_for_edge(parameters, &active_owners[0])
            } else {
                interior_openings(parameters, &edge, &active_owners)
            };
            let mut openings = openings
                .into_iter()
                .filter(|opening| {
                    opening.top > bottom_floor as f32 * parameters.floor_height
                        && opening.bottom < top_floor as f32 * parameters.floor_height
                })
                .collect::<Vec<_>>();
            openings.sort_by(|a, b| a.start.total_cmp(&b.start));
            validate_opening_overlaps(&openings)?;
            if is_exterior {
                builder.set_group(&format!(
                    "Section {} Walls",
                    active_owners[0].section_index + 1
                ));
            } else {
                builder.set_group("Interior Walls");
            }
            let wall_bottom = bottom_floor as f32 * parameters.floor_height;
            let wall_top = top_floor as f32 * parameters.floor_height;
            add_wall(&mut builder, &edge, wall_bottom, wall_top, &openings);
            for opening in openings.iter().filter(|opening| {
                opening.window && opening.bottom >= wall_bottom && opening.top <= wall_top
            }) {
                add_window_pane(&mut builder, &edge, opening);
            }
            if is_exterior {
                let owner = active_owners[0];
                let section = &parameters.sections[owner.section_index];
                for point in [edge.start, edge.end] {
                    let key = (
                        point_key(Vec2::from_array(point)),
                        owner.section_index,
                        bottom_floor,
                        top_floor,
                    );
                    column_vertices
                        .entry(key)
                        .or_insert((Vec3::new(point[0], wall_bottom, point[1]), section.columns));
                }
            }
        }
    }

    builder.set_group("Columns");
    let width = 0.28_f32.min(parameters.floor_height * 0.2);
    for ((_, _, bottom_floor, top_floor), (base, style)) in column_vertices {
        let height = f32::from(top_floor - bottom_floor) * parameters.floor_height;
        add_column(&mut builder, base, height, width, style);
    }
    builder.finish()
}

/// Returns the sidecar path used to persist building-generator settings.
pub fn generator_settings_path(mesh_path: &Path) -> PathBuf {
    mesh_path.with_extension("building.json")
}

/// Loads and validates saved generator settings for a mesh.
///
/// Returns `Ok(None)` when no settings sidecar exists.
pub fn load_generator_settings(mesh_path: &Path) -> Result<Option<BuildingParameters>, String> {
    let path = generator_settings_path(mesh_path);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    let legacy_columns = value.get("columns").cloned();
    let legacy_roof = value.get("roof").cloned();
    if let Some(sections) = value
        .get_mut("sections")
        .and_then(serde_json::Value::as_array_mut)
    {
        for section in sections {
            let Some(section) = section.as_object_mut() else {
                continue;
            };
            if !section.contains_key("columns")
                && let Some(columns) = &legacy_columns
            {
                section.insert("columns".to_string(), columns.clone());
            }
            if !section.contains_key("roof")
                && let Some(roof) = &legacy_roof
            {
                section.insert("roof".to_string(), roof.clone());
            }
        }
    }
    let parameters: BuildingParameters =
        serde_json::from_value(value).map_err(|error| format!("{}: {error}", path.display()))?;
    validate_building_draft_parameters(&parameters)?;
    Ok(Some(parameters))
}

/// Validates and writes generator settings next to the mesh.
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

/// Saves a generated building mesh and its settings under the generated-assets directory.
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
            if !section_floor_ranges_overlap(&sections[left_index], &sections[right_index]) {
                continue;
            }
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

/// Creates openings on shared walls, including supported upper-floor windows.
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
                (section.start_floor..section.start_floor + section.floors).map(move |floor| {
                    FacadeOpening {
                        section_index: owner.section_index,
                        edge_index: owner.edge_index,
                        floor,
                        offset: owner.edge_offset + offset,
                        width: parameters.windows.width,
                        height: parameters.windows.height,
                        sill: parameters.windows.sill,
                    }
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

/// Collects custom or regular openings that overlap an exterior perimeter edge.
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
            let section = &parameters.sections[edge.section_index];
            for floor in section.start_floor..section.start_floor + section.floors {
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

/// Rejects overlapping openings on the same generated wall segment.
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

/// Builds wall geometry around door and window openings.
fn add_wall(
    builder: &mut MeshBuilder,
    edge: &PerimeterEdge,
    wall_bottom: f32,
    wall_top: f32,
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
        let mut vertical = vec![wall_bottom, wall_top];
        for opening in &active_openings {
            vertical.push(opening.bottom);
            vertical.push(opening.top);
        }
        vertical.sort_by(f32::total_cmp);
        vertical.dedup_by(|a, b| (*a - *b).abs() <= EDGE_EPSILON);
        for y_pair in vertical.windows(2) {
            let y0 = y_pair[0].clamp(wall_bottom, wall_top);
            let y1 = y_pair[1].clamp(wall_bottom, wall_top);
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
            vec3(a.x, base.y, a.y),
            vec3(b.x, base.y, b.y),
            vec3(b.x, base.y + height, b.y),
            vec3(a.x, base.y + height, a.y),
            COLUMN_COLOR,
        );
    }
    add_horizontal_polygon(builder, &corners, base.y + height, COLUMN_COLOR);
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

fn add_exposed_roof(
    builder: &mut MeshBuilder,
    parameters: &BuildingParameters,
    section_index: usize,
    section: &FootprintSection,
    points: &[Vec2],
    roof_y: f32,
) {
    let mut roof = MeshBuilder::default();
    add_roof(&mut roof, section, points, roof_y, section.roof);

    let roof_floor = section_floor_end(section);
    let blockers = parameters
        .sections
        .iter()
        .enumerate()
        .filter(|(index, other)| {
            *index != section_index
                && u16::from(other.start_floor) <= roof_floor
                && section_floor_end(other) > roof_floor
        })
        .map(|(_, other)| section_points(other))
        .collect::<Vec<_>>();
    builder.set_group(&format!("Section {} Roof", section_index + 1));

    for triangle in roof.mesh.indices.chunks_exact(3) {
        let mut fragments = vec![
            triangle
                .iter()
                .map(|index| roof.mesh.vertices[*index as usize].position)
                .collect::<Vec<_>>(),
        ];
        for blocker in &blockers {
            fragments = fragments
                .into_iter()
                .flat_map(|fragment| subtract_convex_polygon(&fragment, blocker))
                .collect();
        }
        for fragment in fragments {
            for index in 1..fragment.len().saturating_sub(1) {
                let a = fragment[0];
                let b = fragment[index];
                let c = fragment[index + 1];
                if (b - a).cross(c - a).length_squared() > EDGE_EPSILON * EDGE_EPSILON {
                    builder.triangle(a, b, c, ROOF_COLOR);
                }
            }
        }
    }
}

fn subtract_convex_polygon(subject: &[Vec3], clip: &[Vec2]) -> Vec<Vec<Vec3>> {
    let mut remaining = subject.to_vec();
    let mut outside_parts = Vec::new();
    for edge_index in 0..clip.len() {
        let start = clip[edge_index];
        let end = clip[(edge_index + 1) % clip.len()];
        let outside = clip_polygon_half_plane(&remaining, start, end, false);
        if outside.len() >= 3 {
            outside_parts.push(outside);
        }
        remaining = clip_polygon_half_plane(&remaining, start, end, true);
        if remaining.len() < 3 {
            break;
        }
    }
    outside_parts
}

fn clip_polygon_half_plane(
    polygon: &[Vec3],
    edge_start: Vec2,
    edge_end: Vec2,
    keep_inside: bool,
) -> Vec<Vec3> {
    let mut clipped = Vec::new();
    let Some(mut previous) = polygon.last().copied() else {
        return clipped;
    };
    let mut previous_distance =
        (edge_end - edge_start).perp_dot(vec2(previous.x, previous.z) - edge_start);
    let mut previous_inside = if keep_inside {
        previous_distance >= -EDGE_EPSILON
    } else {
        previous_distance <= EDGE_EPSILON
    };

    for current in polygon.iter().copied() {
        let current_distance =
            (edge_end - edge_start).perp_dot(vec2(current.x, current.z) - edge_start);
        let current_inside = if keep_inside {
            current_distance >= -EDGE_EPSILON
        } else {
            current_distance <= EDGE_EPSILON
        };
        if current_inside != previous_inside {
            let denominator = previous_distance - current_distance;
            if denominator.abs() > f32::EPSILON {
                let amount = (previous_distance / denominator).clamp(0.0, 1.0);
                clipped.push(previous + (current - previous) * amount);
            }
        }
        if current_inside {
            clipped.push(current);
        }
        previous = current;
        previous_distance = current_distance;
        previous_inside = current_inside;
    }
    clipped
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
#[path = "../../tests/core/building_generator.rs"]
mod tests;
