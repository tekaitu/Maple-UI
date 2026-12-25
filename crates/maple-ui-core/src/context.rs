use crate::{Point, Size};

#[derive(Clone, Debug)]
pub struct UiContext {
    viewport: Size,
    scale_factor: f32,
    pointer: Point,
    focused: Option<crate::ComponentId>,
}

impl UiContext {
    pub fn new(width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            viewport: Size::new(width.max(0.0), height.max(0.0)),
            scale_factor: safe_scale(scale_factor),
            pointer: Point::default(),
            focused: None,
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
}

fn safe_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}
