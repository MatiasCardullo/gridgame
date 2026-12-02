use super::*;
use crate::core::ui::{
    UiButtonColors, draw_editor_action_button, draw_editor_list_row, draw_panel_frame,
    fit_status_text, ui_button,
};

const MAX_BLUEPRINT_SECTIONS: usize = 32;
const MAX_BLUEPRINT_FLOORS: u8 = 16;

/// Draws a CAD button and returns whether it was clicked.
pub(super) fn button(ctx: &FrameContext, rect: Rect, label: &str) -> bool {
    ui_button(rect, label, ctx.mouse, ctx.font_sm, ctx.button_colors).0
}

fn draw_checkbox(ctx: &FrameContext, rect: Rect, label: &str, checked: &mut bool) {
    let box_size = 14.0;
    let box_rect = Rect::new(rect.x, rect.y + 2.0, box_size, box_size);
    draw_rectangle(
        box_rect.x,
        box_rect.y,
        box_rect.w,
        box_rect.h,
        ctx.colors_rt.button_base,
    );
    draw_rectangle_lines(
        box_rect.x,
        box_rect.y,
        box_rect.w,
        box_rect.h,
        1.0,
        ctx.colors_rt.button_border,
    );
    if *checked {
        draw_line(
            box_rect.x + 3.0,
            box_rect.y + 7.0,
            box_rect.x + 6.0,
            box_rect.y + 11.0,
            2.0,
            ctx.colors_rt.text_primary,
        );
        draw_line(
            box_rect.x + 6.0,
            box_rect.y + 11.0,
            box_rect.x + 12.0,
            box_rect.y + 3.0,
            2.0,
            ctx.colors_rt.text_primary,
        );
    }
    draw_text(
        label,
        rect.x + box_size + 6.0,
        rect.y + 14.0,
        ctx.font_sm,
        ctx.colors_rt.text_primary,
    );
    if rect.contains(ctx.mouse) && is_mouse_button_pressed(MouseButton::Left) {
        *checked = !*checked;
    }
}

/// Reports whether a left-click occurred inside the supplied row rectangle.
pub(super) fn list_row_clicked(rect: Rect, mouse: Vec2) -> bool {
    rect.contains(mouse) && is_mouse_button_pressed(MouseButton::Left)
}

/// Draws a CAD list row with selected-state styling.
pub(super) fn draw_list_row(
    ctx: &FrameContext,
    rect: Rect,
    label: &str,
    selected: bool,
    selected_color: Color,
) {
    let _ = draw_editor_list_row(
        rect,
        label,
        ctx.mouse,
        ctx.font_sm,
        selected,
        selected_color,
        UiButtonColors {
            base: ctx.colors_rt.button_base,
            hover: ctx.colors_rt.button_hover,
            border: ctx.colors_rt.button_border,
            text: WHITE,
        },
    );
}

/// Draws a group-action button with its active state.
pub(super) fn draw_group_action_button(ctx: &FrameContext, rect: Rect, label: &str, active: bool) {
    let _ = draw_editor_action_button(
        rect,
        label,
        ctx.mouse,
        ctx.font_sm,
        active,
        Color::from_rgba(27, 119, 105, 255),
        UiButtonColors {
            base: ctx.colors_rt.button_base,
            hover: ctx.colors_rt.button_hover,
            border: ctx.colors_rt.button_border,
            text: WHITE,
        },
    );
}

/// Returns the fixed position and size of the numeric-transform panel.
pub(super) fn numeric_transform_panel_rect() -> Rect {
    Rect::new(SIDEBAR_WIDTH + 12.0, TOOLBAR_HEIGHT + 48.0, 260.0, 108.0)
}

/// Draws and handles the numeric transform panel when it is open.
pub(super) fn draw_numeric_transform_panel(
    ctx: &FrameContext,
    catalog: &mut ObjectCatalog,
    state: &mut CadSceneState,
) {
    if !state.numeric_transform_open {
        return;
    }
    let panel = numeric_transform_panel_rect();
    draw_panel_frame(
        panel,
        1.0,
        ctx.colors_rt.panel_bg,
        ctx.colors_rt.panel_border,
    );
    let mode_label = match state.transform_mode {
        TransformMode::Move => "Move by X, Y, Z",
        TransformMode::Rotate => "Rotate by degrees X, Y, Z",
        TransformMode::Scale => "Scale by X, Y, Z",
    };
    draw_text(
        mode_label,
        panel.x + 10.0,
        panel.y + 21.0,
        ctx.font_sm,
        ctx.colors_rt.text_primary,
    );
    let input = Rect::new(panel.x + 10.0, panel.y + 28.0, panel.w - 20.0, 28.0);
    draw_panel_frame(
        input,
        1.0,
        ctx.colors_rt.button_base,
        if state.numeric_transform_focused {
            Color::from_rgba(27, 119, 105, 255)
        } else {
            ctx.colors_rt.button_border
        },
    );
    if state.numeric_transform_selected {
        draw_rectangle(
            input.x + 6.0,
            input.y + 5.0,
            (state.numeric_transform_values.chars().count() as f32 * 9.0).min(input.w - 12.0),
            input.h - 10.0,
            Color::from_rgba(27, 119, 105, 90),
        );
    }
    draw_text(
        &state.numeric_transform_values,
        input.x + 9.0,
        input.y + 20.0,
        ctx.font_sm,
        ctx.colors_rt.text_primary,
    );
    if input.contains(ctx.mouse) && is_mouse_button_pressed(MouseButton::Left) {
        state.numeric_transform_focused = true;
        state.numeric_transform_selected = true;
        state.error = None;
    }
    let button_y = panel.y + 66.0;
    let apply_clicked = button(
        ctx,
        Rect::new(panel.x + 10.0, button_y, 110.0, 30.0),
        "Apply",
    );
    let close_clicked = button(
        ctx,
        Rect::new(panel.x + 140.0, button_y, 110.0, 30.0),
        "Close",
    );
    if apply_clicked {
        match apply_numeric_transform(catalog, state) {
            Ok(()) => {
                state.error = None;
            }
            Err(error) => state.error = Some(error),
        }
    } else if close_clicked {
        state.numeric_transform_open = false;
        state.numeric_transform_focused = false;
        state.numeric_transform_selected = false;
        state.error = None;
    }
}

/// Draws the object-snap popup and updates its enabled snap modes.
pub(super) fn draw_object_snap_panel(ctx: &FrameContext, panel: Rect, state: &mut CadSceneState) {
    if !state.snap_settings_open {
        return;
    }
    let popup = object_snap_panel_rect(panel);
    draw_panel_frame(
        popup,
        1.0,
        ctx.colors_rt.panel_bg,
        ctx.colors_rt.panel_border,
    );
    draw_text(
        "Object snap modes",
        popup.x + 8.0,
        popup.y + 19.0,
        ctx.font_sm,
        ctx.colors_rt.text_primary,
    );
    for (index, (kind, label)) in [
        (ObjectSnapKind::Endpoint, "End"),
        (ObjectSnapKind::Midpoint, "Mid"),
        (ObjectSnapKind::Center, "Center"),
        (ObjectSnapKind::Intersection, "Intersect"),
        (ObjectSnapKind::Quadrant, "Quad"),
        (ObjectSnapKind::Perpendicular, "Perp"),
        (ObjectSnapKind::Tangent, "Tangent"),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = object_snap_button_rect(panel, index);
        let enabled = state.object_snaps.enabled(kind);
        if button(ctx, rect, label) {
            state.object_snaps.set(kind, !enabled);
        }
        if enabled {
            draw_rectangle_lines(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                2.0,
                Color::from_rgba(27, 119, 105, 255),
            );
        }
    }
    for (index, label, enabled) in [
        (0, "Polar", state.polar_tracking),
        (1, "Grid Snap", state.grid_snap),
    ] {
        let rect = object_snap_tracking_button_rect(panel, index);
        if button(ctx, rect, label) {
            if index == 0 {
                state.polar_tracking = !state.polar_tracking;
            } else {
                state.grid_snap = !state.grid_snap;
            }
        }
        if enabled {
            draw_rectangle_lines(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                2.0,
                Color::from_rgba(27, 119, 105, 255),
            );
        }
    }
}

/// Selects the status message and error state shown by the CAD scene.
pub(super) fn status_bar_message(
    state: &CadSceneState,
    asset_error: Option<&str>,
) -> (String, bool) {
    if let Some(error) = &state.error {
        return (error.clone(), true);
    }
    if let Some(error) = asset_error {
        return (error.to_string(), true);
    }
    let message = if state.placing_radial_center {
        "Click the grid to place the UCS origin; Esc cancels."
    } else if let Some(placement) = &state.primitive_placement {
        if placement.center.is_some() {
            "Primitive placement: click the viewport to set its size; use Create to finish."
        } else {
            "Click the grid to place the primitive center; Esc cancels."
        }
    } else if state.trim_active && state.trim_phase == TrimPhase::Targets {
        "Trim 1/2: select target faces; Shift toggles; Enter for cutters."
    } else if state.trim_active && state.trim_path_active {
        "Trim path: click the target face; edge and object snaps are active; Enter finishes."
    } else if state.trim_active && !state.trim_path_points.is_empty() {
        "Trim 2/2: path ready; Enter to split or Draw Path to replace it."
    } else if state.trim_active {
        "Trim 2/2: select cutter faces or Draw Path; Enter to split."
    } else if state.mirror_active {
        "Mirror: click three plane points; Backspace removes the last; Enter applies."
    } else if state.fillet_active {
        "Fillet: select mesh edges, then set the radius and apply."
    } else if state.offset_active {
        "Offset: select faces, then set the distance and apply."
    } else if state.numeric_transform_open {
        "Enter X, Y, Z values; Enter applies the transform; Esc closes."
    } else if state.gizmo_drag.is_some() {
        "Drag to transform; hold Grid Snap to align the move."
    } else if state.editing {
        "Ready."
    } else {
        "Select an object to edit."
    };
    (message.to_string(), false)
}

/// Draws the CAD status bar, including asset errors and edit state.
pub(super) fn draw_status_bar(ctx: &FrameContext, catalog: &ObjectCatalog, state: &CadSceneState) {
    let height = STATUS_BAR_HEIGHT.min(screen_height());
    let y = screen_height() - height;
    draw_panel_frame(
        Rect::new(0.0, y, screen_width(), height),
        1.0,
        ctx.colors_rt.panel_bg,
        ctx.colors_rt.panel_border,
    );

    let asset_error = selected_entry(catalog, state.selected).and_then(|entry| {
        entry
            .metadata_error
            .as_deref()
            .or_else(|| {
                entry
                    .states
                    .iter()
                    .find_map(|state| state.metadata_error.as_deref())
            })
            .or_else(|| entry.states.iter().find_map(|state| state.error.as_deref()))
            .or(entry.variant_config_error.as_deref())
            .or(entry.states_error.as_deref())
            .or(entry.error.as_deref())
    });
    let (message, is_error) = status_bar_message(state, asset_error);
    let baseline = y + height * 0.68;
    let font_size = ctx.font_sm as u16;
    let object_label = selected_entry(catalog, state.selected)
        .map(|entry| entry.definition.label)
        .unwrap_or("Object");
    let details = if state.editing {
        format!(
            "{} | Grid Snap: {}{}",
            object_label,
            if state.grid_snap { "On" } else { "Off" },
            if state.dirty { " | Unsaved edits" } else { "" }
        )
    } else {
        object_label.to_string()
    };
    let details = fit_status_text(&details, screen_width() - 24.0, font_size);
    let details_width = measure_text(&details, None, font_size, 1.0).width;
    let message = fit_status_text(&message, screen_width() - details_width - 36.0, font_size);
    draw_text(
        &message,
        12.0,
        baseline,
        ctx.font_sm,
        if is_error {
            Color::from_rgba(255, 110, 110, 255)
        } else {
            ctx.colors_rt.text_primary
        },
    );
    draw_text(
        &details,
        (screen_width() - details_width - 12.0).max(12.0),
        baseline,
        ctx.font_sm,
        if state.dirty {
            Color::from_rgba(255, 220, 100, 255)
        } else {
            ctx.colors_rt.text_secondary
        },
    );
}

/// Draws and handles the multi-step building generator dialog when open.
pub(super) fn draw_building_generator_panel(
    ctx: &FrameContext,
    catalog: &mut ObjectCatalog,
    state: &mut CadSceneState,
) {
    if !state.building_generator_open {
        return;
    }
    let panel_width = (screen_width() - 32.0).min(980.0);
    let panel_height = (screen_height() - 48.0).min(680.0);
    let panel = Rect::new(
        (screen_width() - panel_width) * 0.5,
        (screen_height() - panel_height) * 0.5,
        panel_width,
        panel_height,
    );
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::from_rgba(0, 0, 0, 175),
    );
    draw_panel_frame(
        panel,
        1.5,
        ctx.colors_rt.panel_bg,
        ctx.colors_rt.panel_border,
    );
    draw_text(
        match state.building_generator_step {
            BuildingGeneratorStep::Footprint => "Smart Building - Footprint / Doors (1 of 2)",
            BuildingGeneratorStep::Windows => "Smart Building - Windows (2 of 2)",
        },
        panel.x + 16.0,
        panel.y + 28.0,
        ctx.font_md,
        ctx.colors_rt.text_primary,
    );
    let close = button(
        ctx,
        Rect::new(panel.x + panel.w - 94.0, panel.y + 9.0, 78.0, 30.0),
        "Close",
    );
    if close {
        state.building_generator_open = false;
        state.building_asset_name_focused = false;
        state.building_notice = None;
    }

    let canvas = Rect::new(
        panel.x + 14.0,
        panel.y + 52.0,
        panel.w * 0.48,
        panel.h - 68.0,
    );
    let controls = Rect::new(
        canvas.x + canvas.w + 14.0,
        canvas.y,
        panel.x + panel.w - (canvas.x + canvas.w) - 14.0,
        canvas.h,
    );
    draw_blueprint_canvas(ctx, canvas, state);
    draw_building_controls(ctx, controls, catalog, state);

    if let Some(error) = &state.error {
        draw_text(
            error,
            panel.x + 16.0,
            panel.y + panel.h - 8.0,
            ctx.font_sm,
            Color::from_rgba(255, 110, 110, 255),
        );
    }
    if let Some(notice) = &state.building_notice {
        draw_text(
            notice,
            panel.x + 16.0,
            panel.y + panel.h - 27.0,
            ctx.font_sm,
            Color::from_rgba(100, 220, 150, 255),
        );
    }
}

#[derive(Clone, Copy)]
struct BlueprintMapping {
    center: Vec2,
    scale: f32,
}

impl BlueprintMapping {
    fn to_screen(self, point: [f32; 2]) -> Vec2 {
        vec2(
            self.center.x + point[0] * self.scale,
            self.center.y + point[1] * self.scale,
        )
    }

    fn to_world(self, point: Vec2) -> [f32; 2] {
        [
            (point.x - self.center.x) / self.scale,
            (point.y - self.center.y) / self.scale,
        ]
    }
}

fn blueprint_mapping(parameters: &BuildingParameters, canvas: Rect) -> BlueprintMapping {
    let mut min = vec2(-4.0, -4.0);
    let mut max = vec2(4.0, 4.0);
    for section in &parameters.sections {
        for point in footprint_section_points(section) {
            min = min.min(vec2(point[0], point[1]));
            max = max.max(vec2(point[0], point[1]));
        }
    }
    let center_world = (min + max) * 0.5;
    let extent = max - min + vec2(3.0, 3.0);
    let scale = ((canvas.w - 28.0) / extent.x.max(1.0))
        .min((canvas.h - 28.0) / extent.y.max(1.0))
        .clamp(blueprint_minimum_scale(canvas), 42.0);
    BlueprintMapping {
        center: vec2(canvas.x + canvas.w * 0.5, canvas.y + canvas.h * 0.5) - center_world * scale,
        scale,
    }
}

fn blueprint_grid_interval_meters(pixels_per_meter: f32) -> f32 {
    match pixels_per_meter {
        scale if scale >= 20.0 => 1.0,
        scale if scale >= 10.0 => 2.0,
        scale if scale >= 4.0 => 5.0,
        scale if scale >= 2.0 => 10.0,
        _ => 20.0,
    }
}

fn blueprint_minimum_scale(grid_area: Rect) -> f32 {
    grid_area.w.max(grid_area.h) / 500.0
}

fn zoom_blueprint_mapping(
    mapping: BlueprintMapping,
    cursor: Vec2,
    wheel: f32,
    min_scale: f32,
) -> BlueprintMapping {
    let world_anchor = mapping.to_world(cursor);
    let scale = (mapping.scale * (wheel * 0.01).exp()).clamp(min_scale, 100.0);
    BlueprintMapping {
        center: cursor - vec2(world_anchor[0], world_anchor[1]) * scale,
        scale,
    }
}

fn blueprint_ruler_value(tick: usize, interval_meters: f32) -> f32 {
    tick as f32 * interval_meters
}

fn draw_blueprint_rulers(
    ctx: &FrameContext,
    canvas: Rect,
    grid_area: Rect,
    pixels_per_meter: f32,
    interval_meters: f32,
) {
    let step = pixels_per_meter * interval_meters;
    if step < 4.0 {
        return;
    }
    let bottom = canvas.y + canvas.h;
    let left = canvas.x + 34.0;
    let ruler_bottom = bottom - 24.0;
    draw_rectangle(
        canvas.x,
        ruler_bottom,
        canvas.w,
        24.0,
        Color::from_rgba(15, 36, 50, 230),
    );
    draw_rectangle(
        canvas.x,
        canvas.y,
        34.0,
        canvas.h,
        Color::from_rgba(15, 36, 50, 230),
    );
    draw_line(
        left,
        ruler_bottom,
        canvas.x + canvas.w,
        ruler_bottom,
        1.5,
        WHITE,
    );
    draw_line(left, canvas.y, left, ruler_bottom, 1.5, WHITE);

    let right = grid_area.x + grid_area.w;
    let horizontal_label_stride = (22.0 / step).ceil().max(1.0) as usize;
    let mut x = grid_area.x;
    let mut tick = 0usize;
    while x <= right {
        let labeled = tick % horizontal_label_stride == 0;
        let tick_height = if labeled { 8.0 } else { 4.0 };
        draw_line(x, ruler_bottom, x, ruler_bottom + tick_height, 1.0, WHITE);
        if labeled {
            let meter_value = blueprint_ruler_value(tick, interval_meters);
            let label = format!("{meter_value:.0}");
            draw_text(
                &label,
                (x + 2.0).min(canvas.x + canvas.w - 22.0),
                bottom - 5.0,
                ctx.font_sm,
                ctx.colors_rt.text_primary,
            );
        }
        x += step;
        tick += 1;
    }

    let vertical_label_stride = (22.0 / step).ceil().max(1.0) as usize;
    let mut y = ruler_bottom;
    let mut tick = 0usize;
    while y >= canvas.y {
        let labeled = tick % vertical_label_stride == 0;
        let tick_width = if labeled { 8.0 } else { 4.0 };
        draw_line(left - tick_width, y, left, y, 1.0, WHITE);
        if labeled {
            let meter_value = blueprint_ruler_value(tick, interval_meters);
            let label = format!("{meter_value:.0}");
            draw_text(
                &label,
                canvas.x + 2.0,
                (y - 2.0).max(canvas.y + ctx.font_sm),
                ctx.font_sm,
                ctx.colors_rt.text_primary,
            );
        }
        y -= step;
        tick += 1;
    }
}

fn preview_window_openings(parameters: &BuildingParameters) -> Vec<FacadeOpening> {
    let Ok(floor_perimeters) = perimeter_edges_by_floor(parameters) else {
        return Vec::new();
    };
    let section_edges = blueprint_section_edges(parameters);
    match parameters.windows.mode {
        WindowMode::None => Vec::new(),
        WindowMode::Custom => parameters
            .windows
            .custom
            .iter()
            .copied()
            .filter(|opening| {
                let Some(exterior_edges) = floor_perimeters.get(usize::from(opening.floor)) else {
                    return false;
                };
                section_edges.iter().any(|edge| {
                    edge.section_index == opening.section_index
                        && edge.edge_index == opening.edge_index
                        && (opening_overlaps_blueprint_perimeter(opening, &exterior_edges)
                            || roof_exposed_window_supported(
                                parameters,
                                opening.section_index,
                                opening.edge_index,
                                opening.floor,
                                &section_edges,
                            ))
                })
            })
            .collect(),
        WindowMode::Regular => {
            let mut openings = Vec::new();
            let width = parameters.windows.width;
            for edge in section_edges.iter().copied() {
                let section = &parameters.sections[edge.section_index];
                for floor in section.start_floor..section.start_floor + section.floors {
                    let exterior_edges = &floor_perimeters[usize::from(floor)];
                    let exterior_segments = exterior_edges
                        .iter()
                        .filter(|exterior| {
                            exterior.section_index == edge.section_index
                                && exterior.edge_index == edge.edge_index
                        })
                        .collect::<Vec<_>>();
                    if exterior_segments.is_empty()
                        && !roof_exposed_window_supported(
                            parameters,
                            edge.section_index,
                            edge.edge_index,
                            floor,
                            &section_edges,
                        )
                    {
                        continue;
                    }
                    for segment in exterior_segments
                        .iter()
                        .copied()
                        .chain(std::iter::once(&edge).filter(|_| exterior_segments.is_empty()))
                    {
                        for offset in regular_window_offsets(
                            segment.length,
                            width,
                            parameters.windows.spacing,
                        ) {
                            let candidate = FacadeOpening {
                                section_index: edge.section_index,
                                edge_index: edge.edge_index,
                                floor,
                                offset: segment.edge_offset + offset,
                                width,
                                height: parameters.windows.height,
                                sill: parameters.windows.sill,
                            };
                            let bottom = floor as f32 * parameters.floor_height + candidate.sill;
                            let top = bottom + candidate.height;
                            let overlaps_door = parameters.doors.iter().any(|door| {
                                if door.section_index != edge.section_index
                                    || door.edge_index != edge.edge_index
                                {
                                    return false;
                                }
                                let door_bottom =
                                    door.floor as f32 * parameters.floor_height + door.sill;
                                let door_top = door_bottom + door.height;
                                door.floor == floor
                                    && door.offset < candidate.offset + candidate.width
                                    && candidate.offset < door.offset + door.width
                                    && door_bottom < top
                                    && bottom < door_top
                            });
                            if !overlaps_door {
                                openings.push(candidate);
                            }
                        }
                    }
                }
            }
            openings
        }
    }
}

fn section_contains_blueprint_floor(section: &FootprintSection, floor: u8) -> bool {
    floor >= section.start_floor
        && u16::from(floor) < u16::from(section.start_floor) + u16::from(section.floors)
}

fn blueprint_section_floor_ranges_overlap(
    left: &FootprintSection,
    right: &FootprintSection,
) -> bool {
    u16::from(left.start_floor) < u16::from(right.start_floor) + u16::from(right.floors)
        && u16::from(right.start_floor) < u16::from(left.start_floor) + u16::from(left.floors)
}

fn selected_blueprint_sections(
    selected_sections: &[usize],
    primary_selection: Option<usize>,
    section_count: usize,
) -> Vec<usize> {
    let mut selected = selected_sections
        .iter()
        .copied()
        .filter(|&index| index < section_count)
        .collect::<Vec<_>>();
    if selected.is_empty()
        && let Some(index) = primary_selection.filter(|&index| index < section_count)
    {
        selected.push(index);
    }
    selected
}

fn select_blueprint_section(
    primary_selection: &mut Option<usize>,
    selected_sections: &mut Vec<usize>,
    index: usize,
) {
    *primary_selection = Some(index);
    selected_sections.clear();
    selected_sections.push(index);
}

fn toggle_blueprint_section_selection(
    primary_selection: &mut Option<usize>,
    selected_sections: &mut Vec<usize>,
    index: usize,
) {
    if selected_sections.is_empty()
        && let Some(selected) = *primary_selection
    {
        selected_sections.push(selected);
    }
    if let Some(selected_index) = selected_sections
        .iter()
        .position(|&selected| selected == index)
    {
        selected_sections.remove(selected_index);
        if *primary_selection == Some(index) {
            *primary_selection = selected_sections.last().copied();
        }
    } else {
        selected_sections.push(index);
        *primary_selection = Some(index);
    }
}

fn toggle_blueprint_transform_tool(
    active_tool: &mut BlueprintTransformTool,
    selected_tool: BlueprintTransformTool,
) {
    *active_tool = if *active_tool == selected_tool {
        BlueprintTransformTool::None
    } else {
        selected_tool
    };
}

fn blueprint_floor_navigation_rect(canvas: Rect) -> Rect {
    Rect::new(canvas.x + canvas.w - 174.0, canvas.y + 6.0, 174.0, 32.0)
}

fn opening_overlaps_blueprint_perimeter(
    opening: &FacadeOpening,
    perimeter: &[PerimeterEdge],
) -> bool {
    perimeter.iter().any(|edge| {
        edge.section_index == opening.section_index
            && edge.edge_index == opening.edge_index
            && opening.offset < edge.edge_offset + edge.length - 0.001
            && edge.edge_offset < opening.offset + opening.width - 0.001
    })
}

fn blueprint_section_edges(parameters: &BuildingParameters) -> Vec<PerimeterEdge> {
    parameters
        .sections
        .iter()
        .enumerate()
        .flat_map(|(section_index, section)| {
            let points = footprint_section_points(section);
            (0..points.len()).map(move |edge_index| {
                let start = Vec2::from_array(points[edge_index]);
                let end = Vec2::from_array(points[(edge_index + 1) % points.len()]);
                PerimeterEdge {
                    section_index,
                    edge_index,
                    start: [start.x, start.y],
                    end: [end.x, end.y],
                    length: start.distance(end),
                    edge_offset: 0.0,
                }
            })
        })
        .collect()
}

fn draw_blueprint_canvas(ctx: &FrameContext, canvas: Rect, state: &mut CadSceneState) {
    let Some(parameters) = state.building_parameters.as_mut() else {
        return;
    };
    draw_rectangle(
        canvas.x,
        canvas.y,
        canvas.w,
        canvas.h,
        Color::from_rgba(15, 36, 50, 255),
    );
    let grid_area = Rect::new(canvas.x + 34.0, canvas.y, canvas.w - 34.0, canvas.h - 24.0);
    let mapping = state
        .building_blueprint_view
        .map(|view| BlueprintMapping {
            center: view.center,
            scale: view.scale,
        })
        .unwrap_or_else(|| blueprint_mapping(parameters, grid_area));
    let mut mapping = mapping;
    let (_, wheel) = mouse_wheel();
    if canvas.contains(ctx.mouse) && wheel.abs() > 0.001 {
        mapping = zoom_blueprint_mapping(
            mapping,
            ctx.mouse,
            wheel,
            blueprint_minimum_scale(grid_area),
        );
    }
    let grid_interval = blueprint_grid_interval_meters(mapping.scale);
    if canvas.contains(ctx.mouse) && wheel.abs() > 0.001 {
        state.building_blueprint_view = Some(BlueprintView {
            center: mapping.center,
            scale: mapping.scale,
        });
    }
    let layout_valid = update_blueprint_drag(
        parameters,
        state.building_blueprint_drag,
        mapping,
        ctx.mouse,
    );
    if layout_valid {
        if state.error.as_deref() == Some("Sections cannot overlap or intersect") {
            state.error = None;
        }
    } else {
        state.error = Some("Sections cannot overlap or intersect".to_string());
    }
    let grid_step = mapping.scale * grid_interval;
    let mut x = grid_area.x;
    while x <= grid_area.x + grid_area.w {
        draw_line(
            x,
            grid_area.y,
            x,
            grid_area.y + grid_area.h,
            1.0,
            Color::from_rgba(40, 74, 91, 150),
        );
        x += grid_step;
    }
    let bottom = grid_area.y + grid_area.h;
    let mut y = bottom;
    while y >= grid_area.y {
        draw_line(
            grid_area.x,
            y,
            grid_area.x + grid_area.w,
            y,
            1.0,
            Color::from_rgba(40, 74, 91, 150),
        );
        y -= grid_step;
    }

    draw_blueprint_rulers(ctx, canvas, grid_area, mapping.scale, grid_interval);
    let window_markers = if state.building_generator_step == BuildingGeneratorStep::Windows {
        preview_window_openings(parameters)
    } else {
        Vec::new()
    };
    let selected_sections = selected_blueprint_sections(
        &state.building_selected_sections,
        state.building_selected_section,
        parameters.sections.len(),
    );
    for (index, section) in parameters.sections.iter().enumerate() {
        if !section_contains_blueprint_floor(section, state.building_selected_floor) {
            continue;
        }
        let points = footprint_section_points(section)
            .into_iter()
            .map(|point| mapping.to_screen(point))
            .collect::<Vec<_>>();
        let selected = selected_sections.contains(&index);
        let fill = if selected {
            Color::from_rgba(30, 145, 165, 130)
        } else {
            Color::from_rgba(55, 112, 132, 100)
        };
        for triangle in 1..points.len().saturating_sub(1) {
            draw_triangle(points[0], points[triangle], points[triangle + 1], fill);
        }
        for edge in 0..points.len() {
            let color = match (section.shape, edge) {
                (_, _) if state.building_opening_tool == OpeningTool::Door => {
                    Color::from_rgba(255, 185, 80, 255)
                }
                _ => Color::from_rgba(95, 220, 235, 255),
            };
            draw_line(
                points[edge].x,
                points[edge].y,
                points[(edge + 1) % points.len()].x,
                points[(edge + 1) % points.len()].y,
                if selected { 3.0 } else { 2.0 },
                color,
            );
        }
        let edge_records = parameters
            .doors
            .iter()
            .filter(|opening| opening.floor == state.building_selected_floor)
            .map(|opening| (opening, Color::from_rgba(255, 185, 80, 255)))
            .chain(
                window_markers
                    .iter()
                    .filter(|opening| opening.floor == state.building_selected_floor)
                    .filter(|opening| opening.section_index == index)
                    .map(|opening| (opening, Color::from_rgba(110, 230, 245, 255))),
            );
        for (opening, color) in edge_records.filter(|(opening, _)| opening.section_index == index) {
            if let Some(edge) = points
                .get(opening.edge_index)
                .zip(points.get((opening.edge_index + 1) % points.len()))
            {
                let edge_length = edge.0.distance(*edge.1);
                if edge_length > 0.0 {
                    let direction = (*edge.1 - *edge.0) / edge_length;
                    let offset = direction * opening.offset * mapping.scale;
                    let start = *edge.0 + offset;
                    let end = start + direction * opening.width * mapping.scale;
                    draw_line(start.x, start.y, end.x, end.y, 6.0, color);
                }
            }
        }
        let center = mapping.to_screen([section.x, section.z]);
        draw_text(
            &format!("{}", index + 1),
            center.x - 4.0,
            center.y + 5.0,
            ctx.font_sm,
            WHITE,
        );
        if state.building_generator_step == BuildingGeneratorStep::Footprint
            && selected
            && state.building_transform_tool == BlueprintTransformTool::Rotate
        {
            draw_rotation_arrow(blueprint_rotation_handle(section, mapping));
        }
        if state.building_generator_step == BuildingGeneratorStep::Footprint
            && selected
            && state.building_transform_tool == BlueprintTransformTool::Resize
        {
            for edge in 0..points.len() {
                let midpoint = (points[edge] + points[(edge + 1) % points.len()]) * 0.5;
                draw_circle(midpoint.x, midpoint.y, 4.0, SKYBLUE);
            }
        }
    }
    draw_rectangle_lines(
        canvas.x,
        canvas.y,
        canvas.w,
        canvas.h,
        1.0,
        ctx.colors_rt.panel_border,
    );
    if state.building_generator_step == BuildingGeneratorStep::Windows {
        draw_text(
            "Click an exterior wall to place or remove a custom window",
            canvas.x + 8.0,
            canvas.y + 18.0,
            ctx.font_sm,
            ctx.colors_rt.text_primary,
        );
    }
    let floor_navigation = blueprint_floor_navigation_rect(canvas);
    let floor_button_width = 48.0;
    let floor_label_width = 62.0;
    if button(
        ctx,
        Rect::new(
            floor_navigation.x,
            floor_navigation.y,
            floor_button_width,
            26.0,
        ),
        "Floor -",
    ) {
        state.building_selected_floor = state.building_selected_floor.saturating_sub(1);
    }
    draw_text(
        &format!("Plan {}", state.building_selected_floor + 1),
        floor_navigation.x + floor_button_width + 4.0,
        floor_navigation.y + 18.0,
        ctx.font_sm,
        ctx.colors_rt.text_primary,
    );
    if button(
        ctx,
        Rect::new(
            floor_navigation.x + floor_button_width + floor_label_width + 8.0,
            floor_navigation.y,
            floor_button_width,
            26.0,
        ),
        "Floor +",
    ) {
        state.building_selected_floor = state
            .building_selected_floor
            .saturating_add(1)
            .min(MAX_BLUEPRINT_FLOORS.saturating_sub(1));
    }

    if let Some(drag) = state.building_blueprint_drag
        && !is_mouse_button_down(MouseButton::Left)
    {
        let section_index = match drag {
            BlueprintDrag::Move { section_index, .. }
            | BlueprintDrag::Place { section_index, .. } => Some(section_index),
            _ => None,
        };
        if let Some(section_index) = section_index {
            snap_section_to_nearest_shared_edge(parameters, section_index, 14.0 / mapping.scale);
        }
        let changed = match drag {
            BlueprintDrag::Place { .. } | BlueprintDrag::PlaceAdjacent { .. } => true,
            BlueprintDrag::Move {
                section_index,
                origin,
                ..
            } => parameters
                .sections
                .get(section_index)
                .is_some_and(|section| {
                    (section.x - origin[0]).abs() > 0.001 || (section.z - origin[1]).abs() > 0.001
                }),
            BlueprintDrag::Resize {
                section_index,
                width,
                depth,
                rotation_degrees,
                center,
                ..
            } => parameters
                .sections
                .get(section_index)
                .is_some_and(|section| {
                    (section.width - width).abs() > 0.001
                        || (section.depth - depth).abs() > 0.001
                        || (section.rotation_degrees - rotation_degrees).abs() > 0.001
                        || (section.x - center[0]).abs() > 0.001
                        || (section.z - center[1]).abs() > 0.001
                }),
            BlueprintDrag::Rotate {
                section_index,
                rotation_degrees,
                ..
            } => parameters
                .sections
                .get(section_index)
                .is_some_and(|section| (section.rotation_degrees - rotation_degrees).abs() > 0.001),
        };
        state.building_blueprint_drag = None;
        if changed && state.building_autozoom {
            state.building_blueprint_view = None;
        }
    }

    if canvas.contains(ctx.mouse)
        && !floor_navigation.contains(ctx.mouse)
        && is_mouse_button_pressed(MouseButton::Left)
    {
        let world_point = mapping.to_world(ctx.mouse);
        if state.building_generator_step == BuildingGeneratorStep::Footprint
            && let Some(shape) = state.building_pending_shape
        {
            if parameters.sections.len() >= MAX_BLUEPRINT_SECTIONS {
                state.error = Some(format!(
                    "A building can have at most {MAX_BLUEPRINT_SECTIONS} sections"
                ));
            } else {
                let source = nearest_blueprint_perimeter_edge(
                    parameters,
                    mapping,
                    ctx.mouse,
                    14.0,
                    state.building_selected_floor,
                )
                .map(|(edge, _)| edge);
                let placement = if let Some(source) = source {
                    match create_attached_section(shape, source) {
                        Ok((mut section, edge_index, width_unit, depth_unit, resize_depth)) => {
                            section.start_floor = state.building_selected_floor;
                            let base_width = section.width;
                            let base_depth = section.depth;
                            try_add_blueprint_section(parameters, section).map(|section_index| {
                                (
                                    section_index,
                                    BlueprintDrag::PlaceAdjacent {
                                        start: world_point,
                                        section_index,
                                        source,
                                        edge_index,
                                        base_width,
                                        base_depth,
                                        width_unit,
                                        depth_unit,
                                        resize_depth,
                                    },
                                )
                            })
                        }
                        Err(error) => Err(error),
                    }
                } else {
                    let center = snap_blueprint_point(world_point);
                    let (width, depth) = default_footprint_dimensions(shape);
                    let section = FootprintSection {
                        shape,
                        x: center[0],
                        z: center[1],
                        width,
                        depth,
                        start_floor: state.building_selected_floor,
                        ..FootprintSection::default()
                    };
                    try_add_blueprint_section(parameters, section).map(|section_index| {
                        (
                            section_index,
                            BlueprintDrag::Place {
                                shape,
                                start: world_point,
                                section_index,
                            },
                        )
                    })
                };
                match placement {
                    Ok((section_index, drag)) => {
                        state.building_blueprint_drag = Some(drag);
                        select_blueprint_section(
                            &mut state.building_selected_section,
                            &mut state.building_selected_sections,
                            section_index,
                        );
                        state.building_selected_floor = state.building_selected_floor.clamp(
                            parameters.sections[section_index].start_floor,
                            parameters.sections[section_index]
                                .start_floor
                                .saturating_add(parameters.sections[section_index].floors)
                                .saturating_sub(1),
                        );
                        state.building_blueprint_view = Some(BlueprintView {
                            center: mapping.center,
                            scale: mapping.scale,
                        });
                        state.building_pending_shape = None;
                        state.building_opening_tool = OpeningTool::None;
                        state.building_notice = None;
                        state.error = None;
                    }
                    Err(error) => state.error = Some(error),
                }
            }
        } else if (state.building_opening_tool == OpeningTool::Door
            && state.building_generator_step == BuildingGeneratorStep::Footprint)
            || (state.building_opening_tool == OpeningTool::Window
                && state.building_generator_step == BuildingGeneratorStep::Windows)
        {
            if let Some(edge) = nearest_blueprint_edge(
                parameters,
                mapping,
                ctx.mouse,
                14.0,
                state.building_opening_tool,
                state.building_selected_floor,
            ) {
                add_blueprint_opening(state, edge);
            }
        } else if state.building_generator_step == BuildingGeneratorStep::Footprint {
            handle_blueprint_section_click(
                &mut state.building_selected_floor,
                &mut state.building_selected_section,
                &mut state.building_selected_sections,
                state.building_transform_tool,
                &mut state.building_blueprint_drag,
                &mut state.building_blueprint_view,
                &mut state.error,
                parameters,
                mapping,
                ctx.mouse,
                world_point,
            );
        }
    }
}

fn handle_blueprint_section_click(
    selected_floor: &mut u8,
    primary_selection: &mut Option<usize>,
    selected_sections: &mut Vec<usize>,
    transform_tool: BlueprintTransformTool,
    blueprint_drag: &mut Option<BlueprintDrag>,
    blueprint_view: &mut Option<BlueprintView>,
    error: &mut Option<String>,
    parameters: &mut BuildingParameters,
    mapping: BlueprintMapping,
    mouse: Vec2,
    world_point: [f32; 2],
) {
    let hit_section = parameters
        .sections
        .iter()
        .enumerate()
        .filter(|(_, section)| section_contains_blueprint_floor(section, *selected_floor))
        .find_map(|(index, section)| {
            let points = footprint_section_points(section)
                .into_iter()
                .map(|point| mapping.to_screen(point))
                .collect::<Vec<_>>();
            point_in_polygon(mouse, &points).then_some(index)
        });

    if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
        if let Some(index) = hit_section {
            toggle_blueprint_section_selection(primary_selection, selected_sections, index);
        }
        return;
    }

    let selected = selected_blueprint_sections(
        selected_sections,
        *primary_selection,
        parameters.sections.len(),
    );
    if transform_tool == BlueprintTransformTool::Rotate {
        if let Some(index) = selected.iter().copied().find(|&index| {
            mouse.distance(blueprint_rotation_handle(
                &parameters.sections[index],
                mapping,
            )) <= 9.0
        }) {
            *primary_selection = Some(index);
            begin_section_rotation(
                primary_selection,
                blueprint_drag,
                blueprint_view,
                index,
                &parameters.sections[index],
                mapping,
                mouse,
            );
            return;
        }
    }

    if transform_tool == BlueprintTransformTool::Resize
        && let Some((index, outward)) = parameters
            .sections
            .iter()
            .enumerate()
            .filter(|(_, section)| section_contains_blueprint_floor(section, *selected_floor))
            .filter_map(|(index, section)| {
                nearest_section_edge(section, mapping, mouse, 12.0)
                    .map(|(distance, _, outward)| (distance, index, outward))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0))
            .map(|(_, index, outward)| (index, outward))
    {
        if !selected.contains(&index) {
            select_blueprint_section(primary_selection, selected_sections, index);
        } else {
            *primary_selection = Some(index);
        }
        begin_section_resize(
            primary_selection,
            blueprint_drag,
            blueprint_view,
            index,
            &parameters.sections[index],
            outward,
            world_point,
            mapping,
        );
        return;
    }

    let Some(index) = hit_section else {
        if transform_tool == BlueprintTransformTool::None {
            *primary_selection = None;
            selected_sections.clear();
        }
        return;
    };

    if !selected.contains(&index) {
        select_blueprint_section(primary_selection, selected_sections, index);
    } else {
        *primary_selection = Some(index);
    }
    let section = &parameters.sections[index];
    *selected_floor = (*selected_floor).clamp(
        section.start_floor,
        section.start_floor + section.floors - 1,
    );

    match transform_tool {
        BlueprintTransformTool::None => {}
        BlueprintTransformTool::Move => {
            *blueprint_drag = Some(BlueprintDrag::Move {
                section_index: index,
                start: world_point,
                origin: [section.x, section.z],
            });
            *blueprint_view = Some(BlueprintView {
                center: mapping.center,
                scale: mapping.scale,
            });
            *error = None;
        }
        BlueprintTransformTool::Rotate => {}
        BlueprintTransformTool::Resize => {}
    }
}

fn begin_section_rotation(
    selected_section: &mut Option<usize>,
    blueprint_drag: &mut Option<BlueprintDrag>,
    blueprint_view: &mut Option<BlueprintView>,
    section_index: usize,
    section: &FootprintSection,
    mapping: BlueprintMapping,
    mouse: Vec2,
) {
    let center = mapping.to_screen([section.x, section.z]);
    let start_angle = (mouse.y - center.y).atan2(mouse.x - center.x);
    *selected_section = Some(section_index);
    *blueprint_drag = Some(BlueprintDrag::Rotate {
        section_index,
        start_angle,
        rotation_degrees: section.rotation_degrees,
    });
    *blueprint_view = Some(BlueprintView {
        center: mapping.center,
        scale: mapping.scale,
    });
}

fn begin_section_resize(
    selected_section: &mut Option<usize>,
    blueprint_drag: &mut Option<BlueprintDrag>,
    blueprint_view: &mut Option<BlueprintView>,
    section_index: usize,
    section: &FootprintSection,
    outward: [f32; 2],
    start: [f32; 2],
    mapping: BlueprintMapping,
) {
    let radians = section.rotation_degrees.to_radians();
    let local_outward = [
        outward[0] * radians.cos() + outward[1] * radians.sin(),
        -outward[0] * radians.sin() + outward[1] * radians.cos(),
    ];
    *selected_section = Some(section_index);
    *blueprint_drag = Some(BlueprintDrag::Resize {
        section_index,
        start,
        width: section.width,
        depth: section.depth,
        rotation_degrees: section.rotation_degrees,
        center: [section.x, section.z],
        outward,
        resize_width: local_outward[0].abs() >= local_outward[1].abs(),
    });
    *blueprint_view = Some(BlueprintView {
        center: mapping.center,
        scale: mapping.scale,
    });
}

fn snap_blueprint_point(point: [f32; 2]) -> [f32; 2] {
    [
        (point[0] * 2.0).round() * 0.5,
        (point[1] * 2.0).round() * 0.5,
    ]
}

fn blueprint_rotation_handle(section: &FootprintSection, mapping: BlueprintMapping) -> Vec2 {
    let points = footprint_section_points(section);
    let handle = points
        .iter()
        .copied()
        .max_by(|left, right| (left[0] - left[1]).total_cmp(&(right[0] - right[1])))
        .unwrap_or([section.x, section.z]);
    mapping.to_screen(handle)
}

fn draw_rotation_arrow(center: Vec2) {
    let radius = 8.0;
    let start_angle = -2.35_f32;
    let end_angle = 1.65_f32;
    let segments = 10;
    let mut previous = center + vec2(start_angle.cos(), start_angle.sin()) * radius;
    for step in 1..=segments {
        let angle = start_angle + (end_angle - start_angle) * step as f32 / segments as f32;
        let next = center + vec2(angle.cos(), angle.sin()) * radius;
        draw_line(previous.x, previous.y, next.x, next.y, 2.0, SKYBLUE);
        previous = next;
    }
    let tangent = vec2(-end_angle.sin(), end_angle.cos());
    let back = previous - tangent * 5.0;
    let side = vec2(-tangent.y, tangent.x) * 3.0;
    draw_triangle(previous, back + side, back - side, SKYBLUE);
}

fn nearest_section_edge(
    section: &FootprintSection,
    mapping: BlueprintMapping,
    point: Vec2,
    tolerance: f32,
) -> Option<(f32, usize, [f32; 2])> {
    let points = footprint_section_points(section)
        .into_iter()
        .map(|point| mapping.to_screen(point))
        .collect::<Vec<_>>();
    (0..points.len())
        .filter_map(|index| {
            let start = points[index];
            let end = points[(index + 1) % points.len()];
            let (distance, _) = point_segment_distance(point, start, end);
            let direction = (end - start).normalize_or_zero();
            let outward = vec2(direction.y, -direction.x);
            (distance <= tolerance).then_some((distance, index, [outward.x, outward.y]))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .map(|(distance, index, outward)| (distance, index, outward))
}

fn create_attached_section(
    shape: FootprintShape,
    source: PerimeterEdge,
) -> Result<(FootprintSection, usize, f32, f32, bool), String> {
    let (width, depth) = default_footprint_dimensions(shape);
    let mut section = FootprintSection {
        shape,
        width,
        depth,
        ..FootprintSection::default()
    };
    let points = footprint_section_points(&section);
    let source_direction =
        (Vec2::from_array(source.end) - Vec2::from_array(source.start)).normalize_or_zero();
    let edge_index = (0..points.len())
        .min_by(|left, right| {
            let edge_score = |index: usize| {
                let start = Vec2::from_array(points[index]);
                let end = Vec2::from_array(points[(index + 1) % points.len()]);
                let direction = (end - start).normalize_or_zero();
                (
                    1.0 - direction.dot(source_direction).abs(),
                    (start.distance(end) - source.length).abs(),
                )
            };
            let left_score = edge_score(*left);
            let right_score = edge_score(*right);
            left_score
                .0
                .total_cmp(&right_score.0)
                .then_with(|| left_score.1.total_cmp(&right_score.1))
        })
        .ok_or_else(|| "Unable to find a matching edge for the new section".to_string())?;
    let edge_start = Vec2::from_array(points[edge_index]);
    let edge_end = Vec2::from_array(points[(edge_index + 1) % points.len()]);
    let edge_length = edge_start.distance(edge_end);
    if edge_length <= f32::EPSILON || source.length <= f32::EPSILON {
        return Err("Cannot attach a section to a zero-length edge".to_string());
    }
    let scale = source.length / edge_length;
    section.width *= scale;
    section.depth *= scale;
    if section.width > 500.0 || section.depth > 500.0 {
        return Err("The attached edge is too long for the selected footprint shape".to_string());
    }
    let local_points = footprint_section_points(&section);
    let local_start = Vec2::from_array(local_points[edge_index]);
    let local_end = Vec2::from_array(local_points[(edge_index + 1) % local_points.len()]);
    let local_direction = local_end - local_start;
    let width_unit = local_direction.x / section.width;
    let depth_unit = local_direction.y / section.depth;
    let resize_depth = width_unit.abs() >= depth_unit.abs();
    attach_section_edge(&mut section, source, edge_index);
    Ok((section, edge_index, width_unit, depth_unit, resize_depth))
}

fn try_add_blueprint_section(
    parameters: &mut BuildingParameters,
    section: FootprintSection,
) -> Result<usize, String> {
    let mut candidate = parameters.clone();
    candidate.sections.push(section.clone());
    perimeter_edges(&candidate)?;
    parameters.sections.push(section);
    clamp_window_settings_to_sections(parameters);
    Ok(parameters.sections.len() - 1)
}

fn copy_blueprint_section(
    parameters: &BuildingParameters,
    section_index: usize,
) -> Option<BuildingSectionClipboard> {
    let section = parameters.sections.get(section_index)?.clone();
    let copy_openings = |openings: &[FacadeOpening]| {
        openings
            .iter()
            .filter(|opening| opening.section_index == section_index)
            .copied()
            .map(|mut opening| {
                opening.section_index = 0;
                opening
            })
            .collect()
    };

    Some(BuildingSectionClipboard {
        section,
        doors: copy_openings(&parameters.doors),
        windows: copy_openings(&parameters.windows.custom),
    })
}

fn paste_blueprint_section(
    parameters: &mut BuildingParameters,
    clipboard: &BuildingSectionClipboard,
) -> Result<usize, String> {
    if parameters.sections.len() >= MAX_BLUEPRINT_SECTIONS {
        return Err(format!(
            "A building can have at most {MAX_BLUEPRINT_SECTIONS} sections"
        ));
    }

    let mut section = clipboard.section.clone();
    if !parameters.sections.is_empty() {
        let rightmost_x = parameters
            .sections
            .iter()
            .flat_map(footprint_section_points)
            .map(|point| point[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let pasted_left_x = footprint_section_points(&section)
            .iter()
            .map(|point| point[0])
            .fold(f32::INFINITY, f32::min);
        section.x += rightmost_x + 2.0 - pasted_left_x;
    }

    let section_index = try_add_blueprint_section(parameters, section)?;
    parameters
        .doors
        .extend(clipboard.doors.iter().copied().map(|mut opening| {
            opening.section_index = section_index;
            opening
        }));
    parameters
        .windows
        .custom
        .extend(clipboard.windows.iter().copied().map(|mut opening| {
            opening.section_index = section_index;
            opening
        }));
    clamp_window_settings_to_sections(parameters);
    Ok(section_index)
}

fn clamp_window_settings_to_sections(parameters: &mut BuildingParameters) {
    let maximum_width = maximum_window_width(parameters);
    parameters.windows.width = parameters.windows.width.min(maximum_width);
    parameters.windows.spacing = parameters
        .windows
        .spacing
        .clamp(0.0, maximum_window_gap(parameters));
    parameters.windows.sill = parameters
        .windows
        .sill
        .clamp(0.0, (parameters.floor_height - 0.25).max(0.0));
    parameters.windows.height = parameters.windows.height.clamp(
        0.25,
        (parameters.floor_height - parameters.windows.sill).max(0.25),
    );

    let edges = blueprint_section_edges(parameters);
    for (opening, is_window) in parameters
        .windows
        .custom
        .iter_mut()
        .map(|opening| (opening, true))
        .chain(parameters.doors.iter_mut().map(|opening| (opening, false)))
    {
        let Some(section) = parameters.sections.get(opening.section_index) else {
            continue;
        };
        let Some(edge) = edges.iter().find(|edge| {
            edge.section_index == opening.section_index && edge.edge_index == opening.edge_index
        }) else {
            continue;
        };
        if !section_contains_blueprint_floor(section, opening.floor) {
            opening.floor = opening.floor.clamp(
                section.start_floor,
                section.start_floor + section.floors - 1,
            );
        }
        if is_window {
            opening.width = opening.width.min(section.width).min(edge.length);
            opening.sill = opening
                .sill
                .clamp(0.0, (parameters.floor_height - 0.25).max(0.0));
        }
        opening.offset = opening
            .offset
            .clamp(0.0, (edge.length - opening.width).max(0.0));
        opening.height = opening
            .height
            .clamp(0.25, (parameters.floor_height - opening.sill).max(0.25));
    }
}

fn shift_section_openings(
    parameters: &mut BuildingParameters,
    section_index: usize,
    old_start: u8,
    new_start: u8,
    floors: u8,
) {
    for opening in parameters
        .doors
        .iter_mut()
        .chain(parameters.windows.custom.iter_mut())
    {
        if opening.section_index == section_index {
            let relative_floor = opening.floor.saturating_sub(old_start).min(floors - 1);
            opening.floor = new_start + relative_floor;
        }
    }
}

fn default_footprint_dimensions(shape: FootprintShape) -> (f32, f32) {
    match shape {
        FootprintShape::Rectangle => (4.0, 4.0),
        FootprintShape::Triangle => (6.0, 3.0_f32.sqrt() * 3.0),
        FootprintShape::Hexagon => (4.0, 4.0),
    }
}

fn snap_section_to_nearest_shared_edge(
    parameters: &mut BuildingParameters,
    moving_index: usize,
    max_distance: f32,
) -> bool {
    if moving_index >= parameters.sections.len() {
        return false;
    }

    let moving_section = parameters.sections[moving_index].clone();
    let moving_points = footprint_section_points(&moving_section);
    let mut best: Option<(f32, [f32; 2])> = None;
    for (other_index, other_section) in parameters.sections.iter().enumerate() {
        if other_index == moving_index
            || !blueprint_section_floor_ranges_overlap(&moving_section, other_section)
        {
            continue;
        }
        let other_points = footprint_section_points(other_section);
        for moving_edge in 0..moving_points.len() {
            let moving_start = Vec2::from_array(moving_points[moving_edge]);
            let moving_end =
                Vec2::from_array(moving_points[(moving_edge + 1) % moving_points.len()]);
            let direction = (moving_end - moving_start).normalize_or_zero();
            let normal = vec2(-direction.y, direction.x);
            let moving_projection = [moving_start.dot(direction), moving_end.dot(direction)];
            let moving_min = moving_projection[0].min(moving_projection[1]);
            let moving_max = moving_projection[0].max(moving_projection[1]);
            for other_edge in 0..other_points.len() {
                let other_start = Vec2::from_array(other_points[other_edge]);
                let other_end =
                    Vec2::from_array(other_points[(other_edge + 1) % other_points.len()]);
                let other_direction = (other_end - other_start).normalize_or_zero();
                if direction.perp_dot(other_direction).abs() > 0.001 {
                    continue;
                }
                let other_projection = [other_start.dot(direction), other_end.dot(direction)];
                let overlap = moving_max.min(other_projection[0].max(other_projection[1]))
                    - moving_min.max(other_projection[0].min(other_projection[1]));
                if overlap <= 0.001 {
                    continue;
                }
                let delta = normal * (other_start - moving_start).dot(normal);
                let distance = delta.length();
                if distance > max_distance
                    || best.is_some_and(|(best_distance, _)| distance >= best_distance)
                {
                    continue;
                }
                let mut candidate = parameters.clone();
                candidate.sections[moving_index].x += delta.x;
                candidate.sections[moving_index].z += delta.y;
                if perimeter_edges(&candidate).is_ok() {
                    best = Some((distance, [delta.x, delta.y]));
                }
            }
        }
    }
    if let Some((_, delta)) = best {
        parameters.sections[moving_index].x += delta[0];
        parameters.sections[moving_index].z += delta[1];
        true
    } else {
        false
    }
}

fn attach_section_edge(section: &mut FootprintSection, source: PerimeterEdge, edge_index: usize) {
    let mut local_section = section.clone();
    local_section.x = 0.0;
    local_section.z = 0.0;
    local_section.rotation_degrees = 0.0;
    let local_points = footprint_section_points(&local_section);
    let start = Vec2::from_array(local_points[edge_index]);
    let end = Vec2::from_array(local_points[(edge_index + 1) % local_points.len()]);
    let source_direction = Vec2::from_array(source.end) - Vec2::from_array(source.start);
    let target_direction = -source_direction.normalize_or_zero();
    let angle =
        target_direction.y.atan2(target_direction.x) - (end.y - start.y).atan2(end.x - start.x);
    let (sin, cos) = angle.sin_cos();
    let midpoint = (start + end) * 0.5;
    let rotated_midpoint = vec2(
        midpoint.x * cos - midpoint.y * sin,
        midpoint.x * sin + midpoint.y * cos,
    );
    let source_midpoint = (Vec2::from_array(source.start) + Vec2::from_array(source.end)) * 0.5;
    section.rotation_degrees = angle.to_degrees().rem_euclid(360.0);
    section.x = source_midpoint.x - rotated_midpoint.x;
    section.z = source_midpoint.y - rotated_midpoint.y;
}

fn update_blueprint_drag(
    parameters: &mut BuildingParameters,
    drag: Option<BlueprintDrag>,
    mapping: BlueprintMapping,
    mouse: Vec2,
) -> bool {
    let Some(drag) = drag else {
        return true;
    };
    let section_index = match drag {
        BlueprintDrag::Place { section_index, .. }
        | BlueprintDrag::PlaceAdjacent { section_index, .. }
        | BlueprintDrag::Move { section_index, .. }
        | BlueprintDrag::Resize { section_index, .. }
        | BlueprintDrag::Rotate { section_index, .. } => section_index,
    };
    let previous_section = parameters.sections.get(section_index).cloned();
    let current = mapping.to_world(mouse);
    match drag {
        BlueprintDrag::Place {
            shape,
            start,
            section_index,
        } => {
            if let Some(section) = parameters.sections.get_mut(section_index) {
                let delta = [current[0] - start[0], current[1] - start[1]];
                let (default_width, default_depth) = default_footprint_dimensions(shape);
                let width = if delta[0].abs() < 1.0 {
                    default_width
                } else {
                    (delta[0].abs() * 2.0).clamp(2.0, 500.0)
                };
                let depth = if delta[1].abs() < 1.0 {
                    default_depth
                } else {
                    (delta[1].abs() * 2.0).clamp(2.0, 500.0)
                };
                let center = if delta[0].abs() < 1.0 && delta[1].abs() < 1.0 {
                    snap_blueprint_point(start)
                } else {
                    snap_blueprint_point([start[0] + delta[0] * 0.5, start[1] + delta[1] * 0.5])
                };
                section.x = center[0];
                section.z = center[1];
                if shape == FootprintShape::Hexagon {
                    let diameter = ((width + depth) * 0.5 * 2.0).round() * 0.5;
                    section.width = diameter;
                    section.depth = diameter;
                } else if shape == FootprintShape::Triangle {
                    let side = width.max(depth / (3.0_f32.sqrt() * 0.5)).min(500.0);
                    section.width = (side * 2.0).round() * 0.5;
                    section.depth = (side * 3.0_f32.sqrt() * 0.5 * 2.0).round() * 0.5;
                } else {
                    section.width = (width * 2.0).round() * 0.5;
                    section.depth = (depth * 2.0).round() * 0.5;
                }
            }
        }
        BlueprintDrag::PlaceAdjacent {
            start,
            section_index,
            source,
            edge_index,
            base_width,
            base_depth,
            width_unit,
            depth_unit,
            resize_depth,
        } => {
            let section = &mut parameters.sections[section_index];
            if matches!(
                section.shape,
                FootprintShape::Triangle | FootprintShape::Hexagon
            ) {
                attach_section_edge(section, source, edge_index);
            } else {
                let source_start = Vec2::from_array(source.start);
                let source_direction = Vec2::from_array(source.end) - source_start;
                let direction = source_direction.normalize_or_zero();
                let outward = vec2(direction.y, -direction.x);
                let delta = vec2(current[0] - start[0], current[1] - start[1]);
                let requested_depth = delta.dot(outward);
                if resize_depth {
                    let min_depth = 2.0_f32.min(source.length / depth_unit.abs().max(0.001));
                    let max_depth = (source.length / depth_unit.abs().max(0.001)).min(500.0);
                    let depth = if requested_depth <= 0.5 {
                        base_depth
                    } else {
                        (requested_depth * 2.0).round() * 0.5
                    }
                    .clamp(min_depth, max_depth);
                    let remaining = (source.length.powi(2) - (depth_unit * depth).powi(2))
                        .max(0.0)
                        .sqrt();
                    section.depth = depth;
                    section.width = (remaining / width_unit.abs().max(0.001)).clamp(0.5, 500.0);
                } else {
                    let min_width = 2.0_f32.min(source.length / width_unit.abs().max(0.001));
                    let max_width = (source.length / width_unit.abs().max(0.001)).min(500.0);
                    let width = if requested_depth <= 0.5 {
                        base_width
                    } else {
                        (requested_depth * 2.0).round() * 0.5
                    }
                    .clamp(min_width, max_width);
                    let remaining = (source.length.powi(2) - (width_unit * width).powi(2))
                        .max(0.0)
                        .sqrt();
                    section.width = width;
                    section.depth = (remaining / depth_unit.abs().max(0.001)).clamp(0.5, 500.0);
                }
                attach_section_edge(section, source, edge_index);
            }
        }
        BlueprintDrag::Move {
            section_index,
            start,
            origin,
        } => {
            if let Some(section) = parameters.sections.get_mut(section_index) {
                let moved = snap_blueprint_point([
                    origin[0] + current[0] - start[0],
                    origin[1] + current[1] - start[1],
                ]);
                section.x = moved[0];
                section.z = moved[1];
            }
        }
        BlueprintDrag::Resize {
            section_index,
            start,
            width,
            depth,
            rotation_degrees,
            center,
            outward,
            resize_width,
        } => {
            if let Some(section) = parameters.sections.get_mut(section_index) {
                let outward = Vec2::from_array(outward);
                let delta = Vec2::new(current[0] - start[0], current[1] - start[1]).dot(outward);
                if resize_width {
                    section.width = ((width + delta) * 2.0)
                        .round()
                        .mul_add(0.5, 0.0)
                        .clamp(2.0, 500.0);
                } else {
                    section.depth = ((depth + delta) * 2.0)
                        .round()
                        .mul_add(0.5, 0.0)
                        .clamp(2.0, 500.0);
                }
                let changed = if resize_width {
                    section.width - width
                } else {
                    section.depth - depth
                };
                section.x = center[0] + outward.x * changed * 0.5;
                section.z = center[1] + outward.y * changed * 0.5;
                section.rotation_degrees = rotation_degrees;
            }
        }
        BlueprintDrag::Rotate {
            section_index,
            start_angle,
            rotation_degrees,
        } => {
            if let Some(section) = parameters.sections.get_mut(section_index) {
                let center = mapping.to_screen([section.x, section.z]);
                let angle = (mouse.y - center.y).atan2(mouse.x - center.x);
                let delta = (angle - start_angle).to_degrees();
                section.rotation_degrees = ((rotation_degrees + delta) / 15.0)
                    .round()
                    .mul_add(15.0, 0.0)
                    .rem_euclid(360.0);
            }
        }
    }
    if let BlueprintDrag::Resize {
        section_index,
        width,
        depth,
        outward,
        resize_width,
        ..
    } = drag
    {
        let initial_size = if resize_width { width } else { depth };
        let max_distance = 24.0 / mapping.scale;
        snap_resized_rectangle_to_adjacent_edge(
            parameters,
            section_index,
            Vec2::from_array(outward),
            resize_width,
            initial_size,
            max_distance,
        );
    }
    if let BlueprintDrag::Move { section_index, .. } = drag {
        snap_section_to_nearest_shared_edge(parameters, section_index, 24.0 / mapping.scale);
    }

    let layout_valid = perimeter_edges(parameters).is_ok();
    if !layout_valid && let Some(previous_section) = previous_section {
        parameters.sections[section_index] = previous_section;
    } else {
        clamp_window_settings_to_sections(parameters);
    }
    layout_valid
}

fn snap_resized_rectangle_to_adjacent_edge(
    parameters: &mut BuildingParameters,
    section_index: usize,
    outward: Vec2,
    resize_width: bool,
    initial_size: f32,
    max_distance: f32,
) {
    let Some(section) = parameters.sections.get(section_index) else {
        return;
    };
    if section.shape != FootprintShape::Rectangle {
        return;
    }
    let current_size = if resize_width {
        section.width
    } else {
        section.depth
    };
    if (current_size - initial_size).abs() <= 0.001 {
        return;
    }

    let points = footprint_section_points(section)
        .into_iter()
        .map(Vec2::from_array)
        .collect::<Vec<_>>();
    let center = Vec2::new(section.x, section.z);
    let Some((edge_start, edge_end)) = (0..points.len())
        .map(|index| (points[index], points[(index + 1) % points.len()]))
        .max_by(|(left_start, left_end), (right_start, right_end)| {
            ((*left_start + *left_end) * 0.5 - center)
                .dot(outward)
                .total_cmp(&(((*right_start + *right_end) * 0.5 - center).dot(outward)))
        })
    else {
        return;
    };
    let tangent = (edge_end - edge_start).normalize_or_zero();
    let edge_midpoint = (edge_start + edge_end) * 0.5;
    let edge_projection = [edge_start.dot(tangent), edge_end.dot(tangent)];
    let edge_min = edge_projection[0].min(edge_projection[1]);
    let edge_max = edge_projection[0].max(edge_projection[1]);
    let mut best: Option<(f32, f32)> = None;

    for (other_index, other_section) in parameters.sections.iter().enumerate() {
        if other_index == section_index
            || !blueprint_section_floor_ranges_overlap(section, other_section)
        {
            continue;
        }
        let other_points = footprint_section_points(other_section)
            .into_iter()
            .map(Vec2::from_array)
            .collect::<Vec<_>>();
        let other_center = other_points.iter().copied().sum::<Vec2>() / other_points.len() as f32;
        for index in 0..other_points.len() {
            let other_start = other_points[index];
            let other_end = other_points[(index + 1) % other_points.len()];
            let other_direction = (other_end - other_start).normalize_or_zero();
            if tangent.perp_dot(other_direction).abs() > 0.001 {
                continue;
            }
            let other_midpoint = (other_start + other_end) * 0.5;
            if (other_center - other_midpoint).dot(outward) <= 0.0 {
                continue;
            }
            let distance = (other_midpoint - edge_midpoint).dot(outward);
            if distance.abs() > max_distance {
                continue;
            }
            let other_projection = [other_start.dot(tangent), other_end.dot(tangent)];
            let overlap = edge_max.min(other_projection[0].max(other_projection[1]))
                - edge_min.max(other_projection[0].min(other_projection[1]));
            if overlap <= 0.001
                || best.is_some_and(|(best_distance, _)| distance.abs() >= best_distance)
            {
                continue;
            }
            best = Some((distance.abs(), distance));
        }
    }

    let Some((_, distance)) = best else {
        return;
    };
    let Some(section) = parameters.sections.get_mut(section_index) else {
        return;
    };
    let size = if resize_width {
        &mut section.width
    } else {
        &mut section.depth
    };
    let snapped_size = *size + distance;
    if !(2.0..=500.0).contains(&snapped_size) {
        return;
    }
    *size = snapped_size;
    section.x += outward.x * distance * 0.5;
    section.z += outward.y * distance * 0.5;
}

fn nearest_blueprint_edge(
    parameters: &BuildingParameters,
    mapping: BlueprintMapping,
    point: Vec2,
    tolerance: f32,
    tool: OpeningTool,
    floor: u8,
) -> Option<FacadeOpening> {
    let exterior_edges = perimeter_edges_for_floor(parameters, floor).ok()?;
    let all_edges = blueprint_section_edges(parameters);
    let (edge, along) = all_edges
        .iter()
        .copied()
        .filter(|edge| {
            section_contains_blueprint_floor(&parameters.sections[edge.section_index], floor)
        })
        .filter_map(|edge| {
            let start = mapping.to_screen(edge.start);
            let end = mapping.to_screen(edge.end);
            let (distance, along) = point_segment_distance(point, start, end);
            if distance > tolerance {
                return None;
            }
            let offset = along * edge.length;
            let is_exterior_here = exterior_edges.iter().any(|exterior| {
                exterior.section_index == edge.section_index
                    && exterior.edge_index == edge.edge_index
                    && offset >= exterior.edge_offset - 0.001
                    && offset <= exterior.edge_offset + exterior.length + 0.001
            });
            let can_place = match tool {
                OpeningTool::Door => {
                    floor == 0
                        || roof_access_door_supported(
                            parameters,
                            edge.section_index,
                            edge.edge_index,
                            floor,
                        )
                }
                OpeningTool::Window => {
                    is_exterior_here
                        || roof_exposed_window_supported(
                            parameters,
                            edge.section_index,
                            edge.edge_index,
                            floor,
                            &all_edges,
                        )
                }
                OpeningTool::None => false,
            };
            can_place.then_some((distance, along, edge))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .map(|(_, along, edge)| (edge, along))?;
    Some(FacadeOpening {
        section_index: edge.section_index,
        edge_index: edge.edge_index,
        floor,
        offset: along * edge.length,
        width: 1.0,
        height: 1.2,
        sill: 0.9,
    })
}

fn nearest_blueprint_perimeter_edge(
    parameters: &BuildingParameters,
    mapping: BlueprintMapping,
    point: Vec2,
    tolerance: f32,
    floor: u8,
) -> Option<(PerimeterEdge, f32)> {
    perimeter_edges_for_floor(parameters, floor)
        .ok()?
        .into_iter()
        .filter_map(|edge| {
            let start = mapping.to_screen(edge.start);
            let end = mapping.to_screen(edge.end);
            let (distance, along) = point_segment_distance(point, start, end);
            (distance <= tolerance).then_some((distance, along, edge))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .map(|(_, along, edge)| (edge, along))
}

fn point_segment_distance(point: Vec2, start: Vec2, end: Vec2) -> (f32, f32) {
    let segment = end - start;
    let length_squared = segment.length_squared();
    if length_squared <= f32::EPSILON {
        return (point.distance(start), 0.0);
    }
    let t = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    (point.distance(start + segment * t), t)
}

fn point_in_polygon(point: Vec2, polygon: &[Vec2]) -> bool {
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

fn add_blueprint_opening(state: &mut CadSceneState, mut opening: FacadeOpening) {
    let Some(parameters) = state.building_parameters.as_mut() else {
        return;
    };
    if let Err(error) = perimeter_edges(parameters) {
        state.error = Some(error);
        return;
    }
    let edge = blueprint_section_edges(parameters)
        .into_iter()
        .find(|edge| {
            edge.section_index == opening.section_index && edge.edge_index == opening.edge_index
        });
    let Some(edge) = edge else {
        state.error = Some("Select a wall edge to place an opening".to_string());
        return;
    };
    let openings = if state.building_opening_tool == OpeningTool::Door {
        opening.width = 1.0;
        opening.floor = opening.floor.min(
            parameters.sections[opening.section_index]
                .floors
                .saturating_sub(1),
        );
        opening.height = 2.2_f32.min(parameters.floor_height);
        opening.sill = 0.0;
        &mut parameters.doors
    } else {
        opening.width = parameters.windows.width.min(edge.length);
        opening.height = parameters.windows.height;
        opening.sill = parameters.windows.sill;
        let section = &parameters.sections[edge.section_index];
        opening.floor = state.building_selected_floor.clamp(
            section.start_floor,
            section.start_floor + section.floors - 1,
        );
        if parameters.windows.mode != WindowMode::Custom {
            parameters.windows.mode = WindowMode::Custom;
        }
        &mut parameters.windows.custom
    };
    opening.offset =
        (opening.offset - opening.width * 0.5).clamp(0.0, (edge.length - opening.width).max(0.0));
    if let Some(index) = openings.iter().position(|existing| {
        existing.section_index == opening.section_index
            && existing.edge_index == opening.edge_index
            && existing.floor == opening.floor
            && (existing.offset - opening.offset).abs() <= 0.25
    }) {
        openings.remove(index);
    } else {
        openings.push(opening);
    }
    state.error = None;
}

/// Handles copy/paste shortcuts for blueprint sections in the footprint step.
pub(super) fn handle_building_generator_keys(state: &mut CadSceneState) {
    if state.building_generator_step != BuildingGeneratorStep::Footprint {
        return;
    }
    let Some(parameters) = state.building_parameters.as_mut() else {
        return;
    };
    let control = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
    if control && is_key_pressed(KeyCode::C) {
        let selected = state
            .building_selected_section
            .filter(|&index| index < parameters.sections.len());
        if let Some(index) = selected {
            state.building_section_clipboard = copy_blueprint_section(parameters, index);
            state.building_notice = Some("Section copied. Press Ctrl+V to paste.".to_string());
            state.error = None;
        } else {
            state.building_notice = Some("Select a section before copying.".to_string());
            state.error = None;
        }
        return;
    }
    if control && is_key_pressed(KeyCode::V) {
        let Some(clipboard) = state.building_section_clipboard.clone() else {
            state.building_notice = Some("Copy a section first with Ctrl+C.".to_string());
            state.error = None;
            return;
        };
        match paste_blueprint_section(parameters, &clipboard) {
            Ok(index) => {
                select_blueprint_section(
                    &mut state.building_selected_section,
                    &mut state.building_selected_sections,
                    index,
                );
                state.building_selected_floor = state.building_selected_floor.clamp(
                    clipboard.section.start_floor,
                    clipboard.section.start_floor + clipboard.section.floors - 1,
                );
                state.building_blueprint_drag = None;
                state.building_pending_shape = None;
                state.building_opening_tool = OpeningTool::None;
                state.building_notice = Some("Section pasted.".to_string());
                if state.building_autozoom {
                    state.building_blueprint_view = None;
                }
                state.error = None;
            }
            Err(error) => {
                state.building_notice = None;
                state.error = Some(error);
            }
        }
        return;
    }
    let Some(index) = state
        .building_selected_section
        .filter(|&index| index < parameters.sections.len())
    else {
        return;
    };
    if is_key_pressed(KeyCode::Delete) {
        let mut selected = selected_blueprint_sections(
            &state.building_selected_sections,
            state.building_selected_section,
            parameters.sections.len(),
        );
        selected.sort_unstable();
        let next_selection = selected.first().copied();
        for selected_index in selected.into_iter().rev() {
            if !remove_blueprint_section(parameters, selected_index) {
                state.error = Some("A selected footprint section no longer exists".to_string());
                return;
            }
        }
        if let Some(next_index) = next_selection.and_then(|next_index| {
            parameters
                .sections
                .len()
                .checked_sub(1)
                .map(|last| next_index.min(last))
        }) {
            select_blueprint_section(
                &mut state.building_selected_section,
                &mut state.building_selected_sections,
                next_index,
            );
        } else {
            state.building_selected_section = None;
            state.building_selected_sections.clear();
        }
        state.building_blueprint_drag = None;
        if state.building_autozoom {
            state.building_blueprint_view = None;
        }
        state.error = None;
        return;
    }

    let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
    let previous_section = parameters.sections[index].clone();
    let changed = {
        let section = &mut parameters.sections[index];
        match state.building_transform_tool {
            BlueprintTransformTool::Move if !control && !shift => {
                if is_key_pressed(KeyCode::Left) {
                    section.x -= 0.5;
                } else if is_key_pressed(KeyCode::Right) {
                    section.x += 0.5;
                } else if is_key_pressed(KeyCode::Up) {
                    section.z -= 0.5;
                } else if is_key_pressed(KeyCode::Down) {
                    section.z += 0.5;
                } else {
                    return;
                }
                true
            }
            BlueprintTransformTool::Rotate if control => {
                let delta = if is_key_pressed(KeyCode::Left) {
                    Some(-15.0)
                } else if is_key_pressed(KeyCode::Right) {
                    Some(15.0)
                } else {
                    None
                };
                if let Some(delta) = delta {
                    section.rotation_degrees = (section.rotation_degrees + delta).rem_euclid(360.0);
                    true
                } else {
                    false
                }
            }
            BlueprintTransformTool::Resize if shift => {
                if is_key_pressed(KeyCode::Left) {
                    section.width = (section.width - 0.5).max(2.0);
                } else if is_key_pressed(KeyCode::Right) {
                    section.width = (section.width + 0.5).min(500.0);
                } else if is_key_pressed(KeyCode::Up) {
                    section.depth = (section.depth - 0.5).max(2.0);
                } else if is_key_pressed(KeyCode::Down) {
                    section.depth = (section.depth + 0.5).min(500.0);
                } else {
                    return;
                }
                true
            }
            _ => false,
        }
    };
    if changed {
        if let Err(error) = perimeter_edges(parameters) {
            parameters.sections[index] = previous_section;
            state.error = Some(error);
        } else {
            clamp_window_settings_to_sections(parameters);
            if state.building_autozoom {
                state.building_blueprint_view = None;
            }
            state.error = None;
        }
    }
}

fn remove_blueprint_section(parameters: &mut BuildingParameters, index: usize) -> bool {
    if index >= parameters.sections.len() {
        return false;
    }

    parameters.sections.remove(index);
    parameters
        .doors
        .retain(|opening| opening.section_index != index);
    parameters
        .windows
        .custom
        .retain(|opening| opening.section_index != index);
    for opening in parameters
        .doors
        .iter_mut()
        .chain(parameters.windows.custom.iter_mut())
    {
        if opening.section_index > index {
            opening.section_index -= 1;
        }
    }
    true
}

fn advance_to_windows_step(state: &mut CadSceneState) -> Result<(), String> {
    let mode = {
        let parameters = state
            .building_parameters
            .as_ref()
            .ok_or_else(|| "Building generator settings are unavailable".to_string())?;
        if parameters.sections.is_empty() {
            return Err("Add at least one footprint section before continuing".to_string());
        }
        validate_building_door_coverage(parameters)?;
        parameters.windows.mode
    };
    state.building_generator_step = BuildingGeneratorStep::Windows;
    state.building_transform_tool = BlueprintTransformTool::None;
    state.building_pending_shape = None;
    state.building_opening_tool = if mode == WindowMode::Custom {
        OpeningTool::Window
    } else {
        OpeningTool::None
    };
    state.building_blueprint_drag = None;
    if state.building_autozoom {
        state.building_blueprint_view = None;
    }
    Ok(())
}

fn return_to_footprint_step(
    step: &mut BuildingGeneratorStep,
    opening_tool: &mut OpeningTool,
    pending_shape: &mut Option<FootprintShape>,
    drag: &mut Option<BlueprintDrag>,
    view: &mut Option<BlueprintView>,
    autozoom: bool,
    asset_name_focused: &mut bool,
    asset_name_selected: &mut bool,
) {
    *step = BuildingGeneratorStep::Footprint;
    *opening_tool = OpeningTool::None;
    *pending_shape = None;
    *drag = None;
    if autozoom {
        *view = None;
    }
    *asset_name_focused = false;
    *asset_name_selected = false;
}

fn button_grid_rect(
    controls: Rect,
    y: f32,
    index: usize,
    columns: usize,
    gap: f32,
    button_height: f32,
) -> Rect {
    let columns = columns.max(1);
    let button_width = (controls.w - gap * (columns - 1) as f32) / columns as f32;
    Rect::new(
        controls.x + (index % columns) as f32 * (button_width + gap),
        y + (index / columns) as f32 * (button_height + gap),
        button_width,
        button_height,
    )
}

fn button_grid_height(count: usize, columns: usize, button_height: f32, gap: f32) -> f32 {
    let rows = count.div_ceil(columns.max(1));
    rows as f32 * button_height + rows.saturating_sub(1) as f32 * gap
}

fn generator_step_navigation_rect(controls: Rect) -> Rect {
    Rect::new(
        controls.x + controls.w - 132.0,
        controls.y + controls.h - 42.0,
        132.0,
        34.0,
    )
}

fn draw_building_controls(
    ctx: &FrameContext,
    controls: Rect,
    catalog: &mut ObjectCatalog,
    state: &mut CadSceneState,
) {
    let Some(parameters) = state.building_parameters.as_mut() else {
        return;
    };
    let gap = 4.0;
    let button_height = 28.0;
    let small_width = ((controls.w - 2.0 * gap) / 3.0).max(42.0);
    let four_action_columns = if controls.w >= 240.0 { 4 } else { 2 };
    let mut y = controls.y + 2.0;
    let autozoom_was_enabled = state.building_autozoom;
    draw_checkbox(
        ctx,
        Rect::new(controls.x, y, controls.w, 18.0),
        "Autozoom after footprint edits",
        &mut state.building_autozoom,
    );
    if !autozoom_was_enabled && state.building_autozoom {
        state.building_blueprint_view = None;
    }
    y += 22.0;
    let footprint_step = state.building_generator_step == BuildingGeneratorStep::Footprint;
    if footprint_step {
        draw_text(
            &format!(
                "Select shape, then draw on Plan {}",
                state.building_selected_floor + 1
            ),
            controls.x,
            y + 16.0,
            ctx.font_sm,
            WHITE,
        );
        y += 22.0;
        for (index, (label, shape)) in [
            ("Rect", FootprintShape::Rectangle),
            ("Triangle", FootprintShape::Triangle),
            ("Hexagon", FootprintShape::Hexagon),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = Rect::new(
                controls.x + index as f32 * (small_width + gap),
                y,
                small_width,
                button_height,
            );
            if button(ctx, rect, label) {
                state.building_pending_shape = Some(shape);
                state.building_opening_tool = OpeningTool::None;
                state.building_transform_tool = BlueprintTransformTool::None;
                state.building_notice = None;
            }
        }

        y += button_height + 6.0;
        draw_text("Blueprint tool", controls.x, y + 16.0, ctx.font_sm, WHITE);
        y += 20.0;
        for (index, (label, tool)) in [
            ("Move", BlueprintTransformTool::Move),
            ("Rotate", BlueprintTransformTool::Rotate),
            ("Resize", BlueprintTransformTool::Resize),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = Rect::new(
                controls.x + index as f32 * (small_width + gap),
                y,
                small_width,
                button_height,
            );
            let active = state.building_transform_tool == tool;
            if button(
                ctx,
                rect,
                &format!("{label}{}", if active { " [on]" } else { "" }),
            ) {
                toggle_blueprint_transform_tool(&mut state.building_transform_tool, tool);
                state.building_blueprint_drag = None;
                state.building_pending_shape = None;
                state.building_opening_tool = OpeningTool::None;
            }
        }
        y += button_height + 6.0;
        draw_text(
            "Shift-click sections to add or remove them.",
            controls.x,
            y + 14.0,
            ctx.font_sm,
            ctx.colors_rt.text_secondary,
        );
        y += 18.0;

        draw_text(
            "Selected section floors and floor height",
            controls.x,
            y + 16.0,
            ctx.font_sm,
            WHITE,
        );
        y += 20.0;
        let selected_sections = selected_blueprint_sections(
            &state.building_selected_sections,
            state.building_selected_section,
            parameters.sections.len(),
        );
        let selected_section_index = state
            .building_selected_section
            .filter(|index| selected_sections.contains(index))
            .or_else(|| selected_sections.first().copied());
        for (index, label) in [
            "Start floor -",
            "Start floor +",
            "Floors -",
            "Floors +",
            "H (m) -",
            "H (m) +",
        ]
        .into_iter()
        .enumerate()
        {
            if index < 4 && selected_sections.is_empty() {
                continue;
            }
            let button_index = if selected_sections.is_empty() {
                index - 4
            } else {
                index
            };
            if button(
                ctx,
                button_grid_rect(
                    controls,
                    y,
                    button_index,
                    four_action_columns,
                    gap,
                    button_height,
                ),
                label,
            ) {
                if index < 4 && !selected_sections.is_empty() {
                    for &section_index in &selected_sections {
                        if index < 2 {
                            let (old_start, new_start, floors) = {
                                let section = &mut parameters.sections[section_index];
                                let old_start = section.start_floor;
                                let start_limit = MAX_BLUEPRINT_FLOORS - section.floors;
                                section.start_floor = if index == 0 {
                                    section.start_floor.saturating_sub(1)
                                } else {
                                    section.start_floor.saturating_add(1).min(start_limit)
                                };
                                (old_start, section.start_floor, section.floors)
                            };
                            shift_section_openings(
                                parameters,
                                section_index,
                                old_start,
                                new_start,
                                floors,
                            );
                        } else {
                            let section = &mut parameters.sections[section_index];
                            section.floors = if index == 2 {
                                section.floors.saturating_sub(1).max(1)
                            } else {
                                section
                                    .floors
                                    .saturating_add(1)
                                    .min(MAX_BLUEPRINT_FLOORS - section.start_floor)
                            };
                        }
                        let section = &parameters.sections[section_index];
                        let floor_end = section.start_floor + section.floors;
                        parameters.doors.retain(|opening| {
                            opening.section_index != section_index
                                || (opening.floor >= section.start_floor
                                    && opening.floor < floor_end)
                        });
                        parameters.windows.custom.retain(|opening| {
                            opening.section_index != section_index
                                || (opening.floor >= section.start_floor
                                    && opening.floor < floor_end)
                        });
                    }
                    if let Some(section_index) = selected_section_index {
                        let section = &parameters.sections[section_index];
                        state.building_selected_floor = state.building_selected_floor.clamp(
                            section.start_floor,
                            section.start_floor + section.floors - 1,
                        );
                    }
                } else if index >= 4 {
                    let delta = if index == 4 { -0.25 } else { 0.25 };
                    parameters.floor_height = (parameters.floor_height + delta).clamp(1.0, 20.0);
                    clamp_window_settings_to_sections(parameters);
                }
            }
        }
        let action_count = if !selected_sections.is_empty() { 6 } else { 2 };
        y += button_grid_height(action_count, four_action_columns, button_height, gap) + 4.0;
        if let Some(selected_section_index) = selected_section_index {
            let section = &parameters.sections[selected_section_index];
            let first_floor = section.start_floor + 1;
            let last_floor = section.start_floor + section.floors;
            draw_text(
                &format!(
                    "{} section{} selected | Section {} floors {}-{} | {:.2} m each",
                    selected_sections.len(),
                    if selected_sections.len() == 1 {
                        ""
                    } else {
                        "s"
                    },
                    selected_section_index + 1,
                    first_floor,
                    last_floor,
                    parameters.floor_height
                ),
                controls.x,
                y + 14.0,
                ctx.font_sm,
                ctx.colors_rt.text_secondary,
            );
        } else {
            draw_text(
                "No sections. Select a shape and click the blueprint to add one.",
                controls.x,
                y + 14.0,
                ctx.font_sm,
                ctx.colors_rt.text_secondary,
            );
        }
        y += 20.0;
        if let Some(section_index) = selected_section_index {
            let selected_columns = parameters.sections[section_index].columns;
            let selected_roof = parameters.sections[section_index].roof;
            let columns_mixed = selected_sections
                .iter()
                .any(|&index| parameters.sections[index].columns != selected_columns);
            let roofs_mixed = selected_sections
                .iter()
                .any(|&index| parameters.sections[index].roof != selected_roof);
            if button(
                ctx,
                Rect::new(controls.x, y, controls.w * 0.48, button_height),
                &format!(
                    "Columns: {}",
                    if columns_mixed {
                        "Mixed".to_string()
                    } else {
                        format!("{selected_columns:?}")
                    }
                ),
            ) {
                let style = match selected_columns {
                    ColumnStyle::None => ColumnStyle::Square,
                    ColumnStyle::Square => ColumnStyle::Round,
                    ColumnStyle::Round => ColumnStyle::None,
                };
                for &index in &selected_sections {
                    parameters.sections[index].columns = style;
                }
            }
            if button(
                ctx,
                Rect::new(
                    controls.x + controls.w * 0.52,
                    y,
                    controls.w * 0.48,
                    button_height,
                ),
                &format!(
                    "Roof: {}",
                    if roofs_mixed {
                        "Mixed".to_string()
                    } else {
                        format!("{selected_roof:?}")
                    }
                ),
            ) {
                let roof = match selected_roof {
                    RoofType::Flat => RoofType::Gable,
                    RoofType::Gable => RoofType::Hip,
                    RoofType::Hip => RoofType::Flat,
                };
                for &index in &selected_sections {
                    parameters.sections[index].roof = roof;
                }
            }
        }
        y += button_height + 6.0;

        if button(
            ctx,
            Rect::new(controls.x, y, controls.w * 0.58, button_height),
            if state.building_opening_tool == OpeningTool::Door {
                "Cancel door placement"
            } else {
                "Place doors on blueprint"
            },
        ) {
            state.building_opening_tool = if state.building_opening_tool == OpeningTool::Door {
                OpeningTool::None
            } else {
                OpeningTool::Door
            };
            state.building_transform_tool = BlueprintTransformTool::None;
            state.building_pending_shape = None;
        }
        if button(ctx, generator_step_navigation_rect(controls), "Next") {
            match advance_to_windows_step(state) {
                Ok(()) => state.error = None,
                Err(error) => state.error = Some(error),
            }
        }
        return;
    }

    if button(ctx, generator_step_navigation_rect(controls), "Back") {
        return_to_footprint_step(
            &mut state.building_generator_step,
            &mut state.building_opening_tool,
            &mut state.building_pending_shape,
            &mut state.building_blueprint_drag,
            &mut state.building_blueprint_view,
            state.building_autozoom,
            &mut state.building_asset_name_focused,
            &mut state.building_asset_name_selected,
        );
    }
    y += button_height + 5.0;
    draw_text("Windows", controls.x, y + 16.0, ctx.font_sm, WHITE);
    y += 20.0;
    for (index, (label, mode)) in [
        ("None", WindowMode::None),
        ("Spaced", WindowMode::Regular),
        ("Custom", WindowMode::Custom),
    ]
    .into_iter()
    .enumerate()
    {
        let width = ((controls.w - 2.0 * gap) / 3.0).max(52.0);
        if button(
            ctx,
            Rect::new(
                controls.x + index as f32 * (width + gap),
                y,
                width,
                button_height,
            ),
            label,
        ) {
            parameters.windows.mode = mode;
            state.building_opening_tool = if mode == WindowMode::Custom {
                OpeningTool::Window
            } else {
                OpeningTool::None
            };
        }
    }
    y += button_height + 4.0;
    for (index, (label, delta)) in [
        ("Gap -", -0.5),
        ("Gap +", 0.5),
        ("Width -", -0.2),
        ("Width +", 0.2),
    ]
    .into_iter()
    .enumerate()
    {
        if button(
            ctx,
            button_grid_rect(controls, y, index, four_action_columns, gap, button_height),
            label,
        ) {
            if index < 2 {
                parameters.windows.spacing =
                    (parameters.windows.spacing + delta).clamp(0.0, maximum_window_gap(parameters));
            } else {
                parameters.windows.width = (parameters.windows.width + delta)
                    .clamp(0.25, maximum_window_width(parameters));
            }
        }
    }
    y += button_grid_height(4, four_action_columns, button_height, gap) + 4.0;
    draw_text(
        &format!(
            "Gap {:.1} m | Window {:.1} x {:.1} m | sill {:.1} m",
            parameters.windows.spacing,
            parameters.windows.width,
            parameters.windows.height,
            parameters.windows.sill
        ),
        controls.x,
        y + 14.0,
        ctx.font_sm,
        ctx.colors_rt.text_secondary,
    );
    y += 18.0;
    for (index, (label, delta)) in [
        ("H (m) -", -0.2),
        ("H (m) +", 0.2),
        ("Sill (m) -", -0.2),
        ("Sill (m) +", 0.2),
    ]
    .into_iter()
    .enumerate()
    {
        if button(
            ctx,
            button_grid_rect(controls, y, index, four_action_columns, gap, button_height),
            label,
        ) {
            if index < 2 {
                parameters.windows.height = (parameters.windows.height + delta).clamp(
                    0.25,
                    (parameters.floor_height - parameters.windows.sill).max(0.25),
                );
            } else {
                parameters.windows.sill = (parameters.windows.sill + delta).clamp(
                    0.0,
                    (parameters.floor_height - parameters.windows.height).max(0.0),
                );
            }
        }
    }
    y += button_grid_height(4, four_action_columns, button_height, gap) + 4.0;
    draw_text(
        "Use the blueprint floor controls to select the window floor.",
        controls.x,
        y + 14.0,
        ctx.font_sm,
        ctx.colors_rt.text_secondary,
    );
    y += 20.0;

    let name_rect = Rect::new(controls.x, y, controls.w, button_height);
    draw_rectangle(
        name_rect.x,
        name_rect.y,
        name_rect.w,
        name_rect.h,
        ctx.colors_rt.button_base,
    );
    draw_rectangle_lines(
        name_rect.x,
        name_rect.y,
        name_rect.w,
        name_rect.h,
        1.0,
        if state.building_asset_name_focused {
            Color::from_rgba(27, 119, 105, 255)
        } else {
            ctx.colors_rt.button_border
        },
    );
    draw_text(
        &format!("Asset name: {}", state.building_asset_name),
        name_rect.x + 8.0,
        name_rect.y + 19.0,
        ctx.font_sm,
        ctx.colors_rt.text_primary,
    );
    if is_mouse_button_pressed(MouseButton::Left) {
        if name_rect.contains(ctx.mouse) {
            state.building_asset_name_focused = true;
            state.building_asset_name_selected = true;
        } else {
            state.building_asset_name_focused = false;
            state.building_asset_name_selected = false;
        }
    }
    y += button_height + 6.0;
    if button(
        ctx,
        Rect::new(controls.x, y, controls.w * 0.49, 34.0),
        "Generate Preview",
    ) {
        match preview_building_generator(catalog, state) {
            Ok(()) => state.building_notice = None,
            Err(error) => state.error = Some(error),
        }
    }
    if button(
        ctx,
        Rect::new(controls.x + controls.w * 0.51, y, controls.w * 0.49, 34.0),
        "Save Separately",
    ) {
        match save_building_generator_separately(state) {
            Ok(()) => state.error = None,
            Err(error) => state.error = Some(error),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/scenes/cad/ui.rs"]
mod tests;
