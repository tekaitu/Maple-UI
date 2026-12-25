use std::any::Any;

use maple_ui_core::{
    Color, Component, ComponentId, Painter, Rect, TextAlign, TextSize, UiContext, UiEvent,
};

/// Lightweight surface container. Children are separate tree nodes and paint above it.
pub struct Panel {
    id: ComponentId,
    bounds: Rect,
    title: String,
}

impl Panel {
    pub fn new(id: ComponentId, title: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
        }
    }
}

impl Component for Panel {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, _: &UiContext) {
        painter.rounded_rect(self.bounds, 10.0, Color(0xE81B1F25), Color(0xFF40464F));
        painter.text(
            &self.title,
            self.bounds.x + 15.0,
            self.bounds.y + 12.0,
            Color(0xFFF2F3F5),
            TextAlign::Left,
            TextSize::Heading,
        );
        let divider_y = self.bounds.y + 29.0;
        painter.rounded_rect(
            Rect::new(
                self.bounds.x + 14.0,
                divider_y,
                (self.bounds.width - 28.0).max(0.0),
                1.0,
            ),
            0.5,
            Color(0xFF3A3F47),
            Color::TRANSPARENT,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
