use std::any::Any;

use maple_ui_core::{
    Component, ComponentId, Painter, Rect, Size, TextAlign, TextStyle, UiContext, UiEvent,
};

/// Surface container. Its children are laid out by `UiTree` and paint above it.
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
    pub fn title(&self) -> &str {
        &self.title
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
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(240.0, 120.0)
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let colors = theme.colors;
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(2),
            colors.surface,
            colors.border,
        );
        painter.styled_text(
            &self.title,
            self.bounds.x + theme.spacing(2),
            self.bounds.y + theme.spacing(1),
            TextStyle::heading()
                .with_color(colors.text)
                .with_align(TextAlign::Left),
        );
        let divider_y = self.bounds.y + theme.spacing(2) + 16.0;
        painter.rounded_rect(
            Rect::new(
                self.bounds.x + theme.spacing(2),
                divider_y,
                (self.bounds.width - theme.spacing(2) * 2.0).max(0.0),
                1.0,
            ),
            0.5,
            colors.border,
            colors.border,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
