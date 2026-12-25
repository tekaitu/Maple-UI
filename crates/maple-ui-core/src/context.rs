use crate::{Point, Size, Theme};

#[derive(Clone, Debug)]
pub struct UiContext {
    viewport: Size,
    scale_factor: f32,
    pointer: Point,
    focused: Option<crate::ComponentId>,
    time_seconds: f32,
    theme: Theme,
}

impl UiContext {
    pub fn new(width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            viewport: Size::new(width.max(0.0), height.max(0.0)),
            scale_factor: safe_scale(scale_factor),
            pointer: Point::default(),
            focused: None,
            time_seconds: 0.0,
            theme: Theme::default(),
        }
    }

    pub fn viewport(&self) -> Size {
        self.viewport
    }
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }
    pub fn pointer(&self) -> Point {
        self.pointer
    }
    pub fn focused(&self) -> Option<crate::ComponentId> {
        self.focused
    }
    pub fn time_seconds(&self) -> f32 {
        self.time_seconds
    }
    pub fn theme(&self) -> &Theme {
        &self.theme
    }
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    pub(crate) fn resize(&mut self, width: f32, height: f32, scale_factor: f32) {
        self.viewport = Size::new(width.max(0.0), height.max(0.0));
        self.scale_factor = safe_scale(scale_factor);
    }

    pub(crate) fn move_pointer(&mut self, point: Point) {
        self.pointer = point;
    }
    pub(crate) fn set_focus(&mut self, focused: Option<crate::ComponentId>) {
        self.focused = focused;
    }
    pub(crate) fn advance(&mut self, delta_seconds: f32) {
        if delta_seconds.is_finite() {
            self.time_seconds += delta_seconds.clamp(0.0, 0.1);
        }
    }
}

fn safe_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}
