use crate::HEX_RADIUS;
use crate::core::ui::{
    ConfirmDialog, ConfirmDialogConfig, WindowFrame, WindowRouting, WindowStack, draw_window,
    draw_window_shell, window_style,
};
use crate::core::{AppConfig, Axial, FrameContext, RuntimeColors, hex_distance};
use macroquad::prelude::*;

pub use crate::core::ui::ConfirmAction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapOutline {
    Hexagon,
}

#[derive(Clone, Copy, Debug)]
pub struct PanelLayout {
    pub pos: Vec2,
    pub size: Vec2,
    pub rect: Rect,
}

/// Checks whether an axial coordinate lies inside the selected map outline.
pub fn in_bounds(hex: Axial, outline: MapOutline) -> bool {
    match outline {
        MapOutline::Hexagon => hex_distance(hex, Axial { q: 0, r: 0 }) <= HEX_RADIUS,
    }
}

/// Draws the shared HUD hints and current coordinate/rotation labels.
pub fn draw_common_hud(
    ctx: &FrameContext,
    colors: &RuntimeColors,
    placement_rotation: u8,
    hover_hex: Axial,
) {
    draw_text(
        "Right click: place  |  Wheel: zoom  |  Middle mouse: pan  |  R: rotate  |  Esc: menu",
        16.0,
        28.0,
        ctx.font_md,
        colors.text_primary,
    );

    let coord_text = format!("Hex: q={} r={}", hover_hex.q, hover_hex.r);
    draw_text(&coord_text, 16.0, 52.0, ctx.font_sm, colors.text_secondary);

    let rot_text = format!("Rotation: {}", placement_rotation);
    draw_text(&rot_text, 16.0, 74.0, ctx.font_sm, colors.text_secondary);
}

/// Computes the position, size, and hit rectangle for a build panel.
pub fn build_panel_layout(button_count: usize, panel_collapsed: bool) -> PanelLayout {
    let button_size = 52.0;
    let gap = 8.0;
    let panel_pad_x = 12.0;
    let panel_pad_y = 16.0;
    let toggle_space = 36.0;
    let button_count = button_count as f32;
    let panel_width = panel_pad_x * 2.0
        + (button_size * button_count)
        + (gap * (button_count - 1.0))
        + toggle_space;
    let panel_height = panel_pad_y * 2.0 + button_size;
    let panel_size = if panel_collapsed {
        vec2(170.0, 36.0)
    } else {
        vec2(panel_width, panel_height)
    };
    let panel_pos = vec2(16.0, screen_height() - panel_size.y - 16.0);
    let panel_rect = Rect::new(panel_pos.x, panel_pos.y, panel_size.x, panel_size.y);
    PanelLayout {
        pos: panel_pos,
        size: panel_size,
        rect: panel_rect,
    }
}

/// Reports whether the pointer is over the panel or captured by a window.
pub fn is_ui_capturing(panel_rect: Rect, routing: WindowRouting, mouse: Vec2) -> bool {
    panel_rect.contains(mouse) || routing.captured
}

/// Draws a window shell and returns whether its body handled the frame.
pub fn draw_window_frame(
    window: &mut WindowFrame,
    ctx: &FrameContext,
    config: &AppConfig,
    colors: &RuntimeColors,
) -> bool {
    draw_window_shell(
        window,
        window_style(colors),
        ctx.font_sm,
        config.line_thickness,
    );
    false
}

/// Draws an open confirmation window and returns the selected action.
pub fn run_confirm_window(
    confirm_window: &mut WindowFrame,
    ctx: &FrameContext,
    config: &AppConfig,
    colors: &RuntimeColors,
    dialog: ConfirmDialogConfig<'_>,
) -> ConfirmAction {
    if !confirm_window.open {
        return ConfirmAction::None;
    }

    let mut content = ConfirmDialog { config: dialog };
    draw_window(
        confirm_window,
        &mut content,
        window_style(colors),
        ctx.font_sm,
        config.line_thickness,
        ctx,
    )
    .unwrap_or(ConfirmAction::None)
}

/// Builds the confirmation label for a target using the supplied label lookup.
pub fn confirm_label_for_target<F>(target: Option<Axial>, label_fn: F) -> String
where
    F: FnOnce(Axial) -> Option<String>,
{
    if let Some(target) = target {
        if let Some(label) = label_fn(target) {
            format!("Demolish {}?", label)
        } else {
            "Block not found".to_string()
        }
    } else {
        "Block not found".to_string()
    }
}

/// Places a popup near the pointer while keeping it within the screen margins.
pub fn popup_rect_near_mouse(mouse: Vec2, win_w: f32, win_h: f32) -> Rect {
    let mut x = mouse.x + 12.0;
    let mut y = mouse.y + 12.0;
    if x + win_w > screen_width() {
        x = screen_width() - win_w - 8.0;
    }
    if y + win_h > screen_height() {
        y = screen_height() - win_h - 8.0;
    }
    Rect::new(x.max(8.0), y.max(8.0), win_w, win_h)
}

/// Routes pointer input across the supplied windows using the shared window stack.
pub fn route_windows(
    stack: &mut WindowStack,
    frames: &mut [&mut WindowFrame],
    ctx: &FrameContext,
) -> WindowRouting {
    stack.route(
        frames,
        ctx.mouse,
        is_mouse_button_pressed(MouseButton::Left),
        is_mouse_button_down(MouseButton::Left),
        is_mouse_button_released(MouseButton::Left),
    )
}

#[cfg(test)]
#[path = "../../tests/core/map_common.rs"]
mod tests;
