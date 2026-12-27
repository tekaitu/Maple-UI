use std::any::Any;

use maple_ui_core::{
    Component, ComponentId, FontWeight, Painter, Rect, Size, TextStyle, UiContext, UiEvent,
};

/// Compact two-line label/value row for settings and session summaries.
pub struct InfoRow {
    id: ComponentId,
    bounds: Rect,
    label: String,
    value: String,
}

impl InfoRow {
    pub fn new(id: ComponentId, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            value: value.into(),
        }
    }
}

impl Component for InfoRow {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(120.0, 30.0)
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        painter.push_clip(Rect::new(
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            29.0,
        ));
        painter.styled_text(
            &self.label,
            self.bounds.x,
            self.bounds.y,
            TextStyle::small()
                .with_weight(FontWeight::Medium)
                .with_color(theme.colors.muted),
        );
        painter.styled_text(
            &self.value,
            self.bounds.x,
            self.bounds.y + 13.0,
            TextStyle::body()
                .with_weight(FontWeight::Medium)
                .with_color(theme.colors.text),
        );
        painter.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
