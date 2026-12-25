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
        painter.shadow(self.bounds, theme.corner_radius(2), 8.0, colors.shadow);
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

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_render::{CommandBuffer, DrawCommand};

    #[test]
    fn panel_paints_elevation_before_its_surface() {
        let mut panel = Panel::new(ComponentId(1), "Surface");
        panel.set_bounds(Rect::new(10.0, 12.0, 180.0, 96.0));
        let mut commands = CommandBuffer::new();
        panel.paint(&mut commands, &UiContext::new(240.0, 160.0, 1.0));

        assert!(matches!(
            commands.commands().first(),
            Some(DrawCommand::Shadow { rect, spread, color, .. })
                if *rect == panel.bounds()
                    && *spread == 8.0
                    && *color == maple_ui_core::Theme::default().colors.shadow
        ));
        assert!(matches!(
            commands.commands().get(1),
            Some(DrawCommand::RoundedRect { rect, .. }) if *rect == panel.bounds()
        ));
    }
}
