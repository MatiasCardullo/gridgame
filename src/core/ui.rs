use macroquad::prelude::*;
use std::cell::Cell;

use crate::core::{RuntimeColors, draw_hex_filled, draw_hex_outline};

mod editor;
mod palette;
mod window;

pub use editor::{
    UiValueStepperLayout, UiValueStepperStyle, draw_editor_action_button, draw_editor_list_row,
    draw_value_stepper_row,
};
pub use palette::*;
pub use window::{
    ConfirmAction, ConfirmDialog, ConfirmDialogConfig, WINDOW_TITLE_HEIGHT, WindowContent,
    WindowFrame, WindowRouting, WindowStack, centered_modal_rect, draw_modal_shell, draw_window,
    draw_window_shell, window_style,
};

thread_local! {
    static UI_CLICKS_ENABLED: Cell<bool> = const { Cell::new(true) };
}

/// Reports whether shared UI click handling is currently enabled.
pub(crate) fn ui_clicks_enabled() -> bool {
    UI_CLICKS_ENABLED.with(Cell::get)
}

pub struct UiClickScope(bool);

impl UiClickScope {
    /// Temporarily enables or suppresses UI click handling until this scope drops.
    pub fn new(enabled: bool) -> Self {
        let previous = UI_CLICKS_ENABLED.with(|current| current.replace(enabled));
        Self(previous)
    }
}

impl Drop for UiClickScope {
    fn drop(&mut self) {
        UI_CLICKS_ENABLED.with(|current| current.set(self.0));
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UiButtonColors {
    pub base: Color,
    pub hover: Color,
    pub border: Color,
    pub text: Color,
}

pub trait UiComponent {
    type Response;

    /// Draws the component and returns its interaction result.
    fn draw(&self, mouse: Vec2) -> Self::Response;
}

pub struct UiButton<'a> {
    pub rect: Rect,
    pub label: &'a str,
    pub font_size: f32,
    pub colors: UiButtonColors,
}

impl<'a> UiButton<'a> {
    /// Creates a button with its rectangle, label, font size, and palette.
    pub fn new(rect: Rect, label: &'a str, font_size: f32, colors: UiButtonColors) -> Self {
        Self {
            rect,
            label,
            font_size,
            colors,
        }
    }
}

impl UiComponent for UiButton<'_> {
    type Response = (bool, bool);

    fn draw(&self, mouse: Vec2) -> Self::Response {
        let (clicked, hovered) = draw_control_background(
            self.rect,
            self.rect,
            mouse,
            self.colors.base,
            self.colors.hover,
            self.colors.border,
            1.5,
        );
        let text_dim = measure_text(self.label, None, self.font_size as u16, 1.0);
        draw_text(
            self.label,
            self.rect.x + (self.rect.w - text_dim.width) * 0.5,
            self.rect.y + (self.rect.h + text_dim.height) * 0.5 - 4.0,
            self.font_size,
            self.colors.text,
        );
        (clicked, hovered)
    }
}

pub struct UiCheckbox<'a> {
    pub rect: Rect,
    pub checked: bool,
    pub label: &'a str,
    pub font_size: f32,
    pub colors: UiButtonColors,
}

impl<'a> UiCheckbox<'a> {
    /// Creates a checkbox with its initial checked state and display style.
    pub fn new(
        rect: Rect,
        checked: bool,
        label: &'a str,
        font_size: f32,
        colors: UiButtonColors,
    ) -> Self {
        Self {
            rect,
            checked,
            label,
            font_size,
            colors,
        }
    }
}

impl UiComponent for UiCheckbox<'_> {
    type Response = (bool, bool);

    fn draw(&self, mouse: Vec2) -> Self::Response {
        let box_rect = Rect::new(self.rect.x, self.rect.y, 20.0, 20.0);
        let (clicked, hovered) = draw_control_background(
            box_rect,
            self.rect,
            mouse,
            self.colors.base,
            self.colors.hover,
            self.colors.border,
            1.5,
        );
        if self.checked {
            draw_line(
                box_rect.x + 4.0,
                box_rect.y + 10.0,
                box_rect.x + 9.0,
                box_rect.y + 15.0,
                2.0,
                self.colors.text,
            );
            draw_line(
                box_rect.x + 9.0,
                box_rect.y + 15.0,
                box_rect.x + 16.0,
                box_rect.y + 5.0,
                2.0,
                self.colors.text,
            );
        }
        let text_dim = measure_text(self.label, None, self.font_size as u16, 1.0);
        draw_text(
            self.label,
            box_rect.x + 28.0,
            self.rect.y + (20.0 + text_dim.height) * 0.5 - 3.0,
            self.font_size,
            self.colors.text,
        );
        (clicked, hovered)
    }
}

/// Draws a UI component and returns its component-specific response.
pub fn draw_component<T: UiComponent>(component: &T, mouse: Vec2) -> T::Response {
    component.draw(mouse)
}

/// Draws the control background and returns whether it was clicked and hovered.
pub(super) fn draw_control_background(
    rect: Rect,
    hit_rect: Rect,
    mouse: Vec2,
    base: Color,
    hover_color: Color,
    border: Color,
    line_thickness: f32,
) -> (bool, bool) {
    let hovered = hit_rect.contains(mouse);
    draw_rectangle(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        if hovered { hover_color } else { base },
    );
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, line_thickness, border);
    (
        hovered && ui_clicks_enabled() && is_mouse_button_pressed(MouseButton::Left),
        hovered,
    )
}

// UI result from a panel template.
#[derive(Clone, Copy, Debug)]
pub struct PanelResult {
    pub toggled: bool,
    #[allow(dead_code)]
    pub selected_changed: bool,
}

// Result for the build panel content area.
#[derive(Clone, Debug)]
pub struct BuildPanelResult<T: Copy> {
    pub toggled: bool,
    pub clicked_option: Option<Option<T>>,
    pub hovered_tip: Option<&'static str>,
}

/// Draws a button and returns whether it was clicked and hovered.
pub fn ui_button(
    rect: Rect,
    label: &str,
    mouse: Vec2,
    font_size: f32,
    colors: UiButtonColors,
) -> (bool, bool) {
    draw_component(&UiButton::new(rect, label, font_size, colors), mouse)
}

/// Draws a checkbox and returns whether it was clicked and hovered.
pub fn ui_checkbox(
    rect: Rect,
    checked: bool,
    label: &str,
    mouse: Vec2,
    font_size: f32,
    colors: UiButtonColors,
) -> (bool, bool) {
    draw_component(
        &UiCheckbox::new(rect, checked, label, font_size, colors),
        mouse,
    )
}

/// Draws a horizontal progress bar, clamping progress to the range 0–1.
pub fn draw_progress_bar(rect: Rect, progress: f32, fg: Color, bg: Color) {
    let clamped = progress.clamp(0.0, 1.0);
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, bg);
    draw_rectangle(rect.x, rect.y, rect.w * clamped, rect.h, fg);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.2, fg);
}

/// Draws a bordered panel containing as many log lines as fit.
pub fn draw_log_panel(
    rect: Rect,
    lines: &[String],
    font_size: f32,
    bg: Color,
    border: Color,
    text: Color,
) {
    draw_panel_frame(rect, 1.2, bg, border);
    let line_height = font_size + 4.0;
    let mut y = rect.y + font_size + 6.0;
    for line in lines.iter() {
        if y > rect.y + rect.h - 4.0 {
            break;
        }
        draw_text(line, rect.x + 8.0, y, font_size, text);
        y += line_height;
    }
}

/// Draws a filled panel with a border of at least one pixel.
pub fn draw_panel_frame(rect: Rect, line_thickness: f32, bg: Color, border: Color) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, bg);
    draw_rectangle_lines(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        line_thickness.max(1.0),
        border,
    );
}

/// Draws a tooltip near the mouse and returns its on-screen rectangle.
///
/// Empty text returns a zero-sized rectangle at the mouse position.
pub fn draw_tooltip(
    text: &str,
    mouse: Vec2,
    font_size: f32,
    pad: f32,
    colors: &RuntimeColors,
) -> Rect {
    let mut max_width: f32 = 0.0;
    let mut line_count = 0usize;
    for line in text.lines() {
        let dim = measure_text(line, None, font_size as u16, 1.0);
        max_width = max_width.max(dim.width);
        line_count += 1;
    }
    if line_count == 0 {
        return Rect::new(mouse.x, mouse.y, 0.0, 0.0);
    }

    let line_height = font_size;
    let height = line_height * line_count as f32;
    let rect = Rect::new(
        (mouse.x + 14.0).min((screen_width() - max_width - pad * 2.0).max(0.0)),
        (mouse.y + 16.0).min((screen_height() - height - pad * 2.0).max(0.0)),
        max_width + pad * 2.0,
        height + pad * 2.0,
    );
    draw_panel_frame(rect, 1.0, colors.tooltip_bg, colors.tooltip_border);

    let mut y = rect.y + pad + font_size - 2.0;
    for line in text.lines() {
        draw_text(line, rect.x + pad, y, font_size, colors.text_primary);
        y += line_height;
    }
    rect
}

/// Fits text to a maximum width, appending an ellipsis when truncation is needed.
pub fn fit_status_text(text: &str, max_width: f32, font_size: u16) -> String {
    if measure_text(text, None, font_size, 1.0).width <= max_width {
        return text.to_string();
    }
    let ellipsis = "...";
    if max_width <= measure_text(ellipsis, None, font_size, 1.0).width {
        return String::new();
    }

    let mut fitted = String::new();
    for character in text.chars() {
        let mut candidate = fitted.clone();
        candidate.push(character);
        candidate.push_str(ellipsis);
        if measure_text(&candidate, None, font_size, 1.0).width > max_width {
            break;
        }
        fitted.push(character);
    }
    fitted.push_str(ellipsis);
    fitted
}

/// Draws a game panel shell and reports whether its collapse toggle was clicked.
pub fn draw_game_panel(
    panel_pos: Vec2,
    panel_size: Vec2,
    mouse: Vec2,
    font_sm: f32,
    line_thickness: f32,
    colors: &RuntimeColors,
) -> PanelResult {
    let mut toggled = false;

    draw_rectangle(
        panel_pos.x,
        panel_pos.y,
        panel_size.x,
        panel_size.y,
        colors.panel_bg,
    );
    draw_rectangle_lines(
        panel_pos.x,
        panel_pos.y,
        panel_size.x,
        panel_size.y,
        line_thickness.max(1.0),
        colors.panel_border,
    );

    let toggle_rect = Rect::new(
        panel_pos.x + panel_size.x - 32.0,
        panel_pos.y + 6.0,
        26.0,
        24.0,
    );
    let toggle_hovered = toggle_rect.contains(mouse);
    let toggle_color = if toggle_hovered {
        colors.button_hover
    } else {
        colors.button_base
    };
    draw_rectangle(
        toggle_rect.x,
        toggle_rect.y,
        toggle_rect.w,
        toggle_rect.h,
        toggle_color,
    );
    draw_rectangle_lines(
        toggle_rect.x,
        toggle_rect.y,
        toggle_rect.w,
        toggle_rect.h,
        line_thickness.max(1.0),
        colors.button_border,
    );

    let toggle_label = if panel_size.y < 60.0 { ">>" } else { "<<" };
    let toggle_dim = measure_text(toggle_label, None, font_sm as u16, 1.0);
    draw_text(
        toggle_label,
        toggle_rect.x + (toggle_rect.w - toggle_dim.width) * 0.5,
        toggle_rect.y + (toggle_rect.h + toggle_dim.height) * 0.5 - 2.0,
        font_sm,
        colors.button_text,
    );

    if toggle_hovered && is_mouse_button_pressed(MouseButton::Left) {
        toggled = true;
    }

    PanelResult {
        toggled,
        selected_changed: false,
    }
}

/// Draws a build panel and reports selection, toggle, and hover interactions.
pub fn draw_build_panel<T: Copy + PartialEq>(
    panel_pos: Vec2,
    panel_size: Vec2,
    collapsed: bool,
    mouse: Vec2,
    line_thickness: f32,
    colors: &RuntimeColors,
    buttons: &[(Option<T>, &'static str)],
    selected: Option<T>,
    color_fn: impl Fn(T) -> Color,
) -> BuildPanelResult<T> {
    let panel_result = draw_game_panel(panel_pos, panel_size, mouse, 18.0, line_thickness, colors);
    let mut hovered_tip: Option<&'static str> = None;
    let mut clicked_option: Option<Option<T>> = None;

    if !collapsed {
        let button_size = 52.0;
        let gap = 3.0;
        let mut bx = panel_pos.x + 12.0;
        let by = panel_pos.y + 16.0;

        for (option, tip) in buttons {
            let rect = Rect::new(bx, by, button_size, button_size);
            let hover = rect.contains(mouse);
            if hover {
                hovered_tip = Some(*tip);
            }
            let selected_now = selected == *option;

            let base_color = if selected_now {
                colors.button_hover
            } else {
                colors.button_base
            };
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, base_color);
            draw_rectangle_lines(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                line_thickness.max(1.0),
                colors.button_border,
            );

            if hover && is_mouse_button_pressed(MouseButton::Left) {
                clicked_option = Some(*option);
            }

            if let Some(kind) = *option {
                let icon_center = vec2(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
                draw_hex_filled(icon_center, 16.0, color_fn(kind));
                draw_hex_outline(
                    icon_center,
                    16.0,
                    colors.panel_border,
                    line_thickness.max(1.0),
                );
            } else {
                let pad = 10.0;
                draw_line(
                    rect.x + pad,
                    rect.y + pad,
                    rect.x + rect.w - pad,
                    rect.y + rect.h - pad,
                    3.0,
                    colors.port_out,
                );
                draw_line(
                    rect.x + rect.w - pad,
                    rect.y + pad,
                    rect.x + pad,
                    rect.y + rect.h - pad,
                    3.0,
                    colors.port_out,
                );
            }

            if hover {
                draw_rectangle_lines(
                    rect.x - 1.0,
                    rect.y - 1.0,
                    rect.w + 2.0,
                    rect.h + 2.0,
                    line_thickness.max(1.0),
                    colors.hover,
                );
            }

            bx += button_size + gap;
        }
    }

    BuildPanelResult {
        toggled: panel_result.toggled,
        clicked_option,
        hovered_tip,
    }
}
