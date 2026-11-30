use macroquad::prelude::*;

use crate::core::{FrameContext, RuntimeColors};

use super::{draw_panel_frame, ui_button};

pub const WINDOW_TITLE_HEIGHT: f32 = 28.0;

#[derive(Clone, Copy, Debug)]
pub struct WindowStyle {
    pub bg: Color,
    pub border: Color,
    pub title: Color,
    pub title_bg: Color,
}

#[derive(Clone, Debug)]
pub struct WindowFrame {
    pub title: String,
    pub rect: Rect,
    pub open: bool,
    pub modal: bool,
    pub dragging: bool,
    pub drag_offset: Vec2,
    pub z_order: u64,
}

impl WindowFrame {
    /// Creates a closed, non-modal window at the supplied rectangle.
    pub fn new(title: impl Into<String>, rect: Rect) -> Self {
        Self {
            title: title.into(),
            rect,
            open: false,
            modal: false,
            dragging: false,
            drag_offset: Vec2::ZERO,
            z_order: 0,
        }
    }

    /// Closes the window and cancels any in-progress drag.
    pub fn close(&mut self) {
        self.open = false;
        self.dragging = false;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WindowRouting {
    pub captured: bool,
    pub modal_capture: bool,
    pub active_index: Option<usize>,
    pub closed_index: Option<usize>,
}

impl WindowRouting {
    /// Reports whether this window received pointer routing for the current frame.
    pub fn window_is_interactive(self, index: usize) -> bool {
        self.active_index == Some(index)
    }
}

#[derive(Default)]
pub struct WindowStack {
    next_z_order: u64,
}

impl WindowStack {
    /// Routes pointer input to the topmost or modal window and updates its drag state.
    pub fn route(
        &mut self,
        frames: &mut [&mut WindowFrame],
        mouse: Vec2,
        left_pressed: bool,
        left_down: bool,
        left_released: bool,
    ) -> WindowRouting {
        let modal_index = frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| frame.open && frame.modal)
            .max_by_key(|(_, frame)| frame.z_order)
            .map(|(index, _)| index);
        let topmost_index = frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| frame.open && (frame.rect.contains(mouse) || frame.dragging))
            .max_by_key(|(_, frame)| frame.z_order)
            .map(|(index, _)| index);
        let active_index = modal_index.or(topmost_index);
        let mut routing = WindowRouting {
            captured: modal_index.is_some() || topmost_index.is_some(),
            modal_capture: modal_index.is_some(),
            active_index,
            closed_index: None,
        };

        if let Some(index) = active_index {
            let max_order = frames.iter().map(|frame| frame.z_order).max().unwrap_or(0);
            let frame = &mut frames[index];
            if left_pressed && frame.open {
                frame.z_order = self.next_order(max_order);
                let close = window_close_rect(frame);
                if close.contains(mouse) {
                    frame.close();
                    routing.closed_index = Some(index);
                } else if window_title_rect(frame).contains(mouse) {
                    frame.dragging = true;
                    frame.drag_offset = mouse - vec2(frame.rect.x, frame.rect.y);
                }
            }
            if frame.dragging && left_down {
                frame.rect.x = (mouse.x - frame.drag_offset.x)
                    .clamp(0.0, (screen_width() - frame.rect.w).max(0.0));
                frame.rect.y = (mouse.y - frame.drag_offset.y)
                    .clamp(0.0, (screen_height() - frame.rect.h).max(0.0));
            }
            if left_released {
                frame.dragging = false;
            }
        } else if left_released {
            for frame in frames.iter_mut() {
                frame.dragging = false;
            }
        }

        routing
    }

    fn next_order(&mut self, current_max: u64) -> u64 {
        self.next_z_order = self.next_z_order.max(current_max).wrapping_add(1);
        self.next_z_order
    }
}

pub trait WindowContent {
    type Action;

    /// Draws the window's content and returns its action.
    fn draw(&mut self, frame: &WindowFrame, ctx: &FrameContext) -> Self::Action;
}

impl<F, A> WindowContent for F
where
    F: FnMut(&WindowFrame, &FrameContext) -> A,
{
    type Action = A;

    fn draw(&mut self, frame: &WindowFrame, ctx: &FrameContext) -> Self::Action {
        self(frame, ctx)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmAction {
    None,
    Cancel,
    Confirm,
}

#[derive(Clone, Copy, Debug)]
pub struct ConfirmDialogConfig<'a> {
    pub message: &'a str,
    pub cancel_label: &'a str,
    pub confirm_label: &'a str,
    pub button_width: f32,
    pub button_height: f32,
    pub button_gap: f32,
}

impl<'a> ConfirmDialogConfig<'a> {
    /// Creates a confirmation dialog with standard button labels and dimensions.
    pub fn new(message: &'a str, confirm_label: &'a str) -> Self {
        Self {
            message,
            cancel_label: "Cancel",
            confirm_label,
            button_width: 90.0,
            button_height: 28.0,
            button_gap: 10.0,
        }
    }
}

pub struct ConfirmDialog<'a> {
    pub config: ConfirmDialogConfig<'a>,
}

impl WindowContent for ConfirmDialog<'_> {
    type Action = ConfirmAction;

    fn draw(&mut self, frame: &WindowFrame, ctx: &FrameContext) -> Self::Action {
        draw_text(
            self.config.message,
            frame.rect.x + 10.0,
            frame.rect.y + WINDOW_TITLE_HEIGHT + 22.0,
            ctx.font_sm,
            ctx.colors_rt.text_secondary,
        );
        let y = frame.rect.y + WINDOW_TITLE_HEIGHT + 42.0;
        let cancel_rect = Rect::new(
            frame.rect.x + 10.0,
            y,
            self.config.button_width,
            self.config.button_height,
        );
        let confirm_rect = Rect::new(
            cancel_rect.x + self.config.button_width + self.config.button_gap,
            y,
            self.config.button_width,
            self.config.button_height,
        );
        let (cancelled, _) = ui_button(
            cancel_rect,
            self.config.cancel_label,
            ctx.mouse,
            ctx.font_sm,
            ctx.button_colors,
        );
        let (confirmed, _) = ui_button(
            confirm_rect,
            self.config.confirm_label,
            ctx.mouse,
            ctx.font_sm,
            ctx.button_colors,
        );
        if cancelled {
            ConfirmAction::Cancel
        } else if confirmed {
            ConfirmAction::Confirm
        } else {
            ConfirmAction::None
        }
    }
}

/// Draws an open window's shell, including its title and close button.
pub fn draw_window_shell(
    frame: &WindowFrame,
    style: WindowStyle,
    font_title: f32,
    line_thickness: f32,
) {
    if !frame.open {
        return;
    }
    draw_rectangle(
        frame.rect.x,
        frame.rect.y,
        frame.rect.w,
        frame.rect.h,
        style.bg,
    );
    draw_rectangle_lines(
        frame.rect.x,
        frame.rect.y,
        frame.rect.w,
        frame.rect.h,
        line_thickness.max(1.0),
        style.border,
    );
    let title_rect = window_title_rect(frame);
    draw_rectangle(
        title_rect.x,
        title_rect.y,
        title_rect.w,
        title_rect.h,
        style.title_bg,
    );
    draw_text(
        &frame.title,
        frame.rect.x + 8.0,
        frame.rect.y + WINDOW_TITLE_HEIGHT - 8.0,
        font_title,
        style.title,
    );
    let close_rect = window_close_rect(frame);
    draw_rectangle(
        close_rect.x,
        close_rect.y,
        close_rect.w,
        close_rect.h,
        style.border,
    );
    draw_text(
        "x",
        close_rect.x + 5.0,
        close_rect.y + 14.0,
        font_title,
        style.title,
    );
}

/// Draws a full-screen dimmer and a centered-dialog panel background.
pub fn draw_modal_shell(rect: Rect, colors: &RuntimeColors) {
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::from_rgba(0, 0, 0, 190),
    );
    draw_panel_frame(rect, 1.5, colors.panel_bg, colors.panel_border);
}

/// Returns a rectangle of the requested size centered in the current screen.
pub fn centered_modal_rect(size: Vec2) -> Rect {
    Rect::new(
        (screen_width() - size.x) * 0.5,
        (screen_height() - size.y) * 0.5,
        size.x,
        size.y,
    )
}

/// Draws an open window and its content, returning the content action.
pub fn draw_window<C: WindowContent>(
    frame: &WindowFrame,
    content: &mut C,
    style: WindowStyle,
    font_title: f32,
    line_thickness: f32,
    ctx: &FrameContext,
) -> Option<C::Action> {
    if !frame.open {
        return None;
    }
    draw_window_shell(frame, style, font_title, line_thickness);
    Some(content.draw(frame, ctx))
}

/// Builds the standard window palette from runtime UI colors.
pub fn window_style(colors: &RuntimeColors) -> WindowStyle {
    WindowStyle {
        bg: colors.panel_bg,
        border: colors.panel_border,
        title: colors.text_primary,
        title_bg: colors.button_base,
    }
}

/// Returns the title-bar rectangle for a window.
pub fn window_title_rect(frame: &WindowFrame) -> Rect {
    Rect::new(
        frame.rect.x,
        frame.rect.y,
        frame.rect.w,
        WINDOW_TITLE_HEIGHT,
    )
}

/// Returns the close-button rectangle for a window.
pub fn window_close_rect(frame: &WindowFrame) -> Rect {
    Rect::new(
        frame.rect.x + frame.rect.w - 24.0,
        frame.rect.y + 4.0,
        18.0,
        18.0,
    )
}
