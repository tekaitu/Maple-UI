use std::any::Any;

use maple_ui_core::{
    Color, Component, ComponentId, Painter, Rect, Size, TextAlign, TextStyle, TextureHandle,
    UiContext, UiEvent,
};

/// Surface container. Its children are laid out by `UiTree` and paint above it.
pub struct Panel {
    id: ComponentId,
    bounds: Rect,
    title: String,
    blur_radius: f32,
    icon: Option<TextureHandle>,
}
impl Panel {
    pub fn new(id: ComponentId, title: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
            blur_radius: 0.0,
            icon: None,
        }
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    /// Enables host backdrop blur beneath this panel. A zero radius keeps the fast solid surface.
    pub fn with_backdrop_blur(mut self, radius: f32) -> Self {
        self.blur_radius = if radius.is_finite() {
            radius.clamp(0.0, 32.0)
        } else {
            0.0
        };
        self
    }

    /// Adds a host-registered texture glyph to the panel heading.
    pub fn with_icon(mut self, texture: TextureHandle) -> Self {
        self.icon = Some(texture);
        self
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
        if self.blur_radius > 0.0 {
            painter.backdrop_blur(self.bounds, self.blur_radius);
        }
        painter.shadow(self.bounds, theme.corner_radius(2), 8.0, colors.shadow);
        let fill = if self.blur_radius > 0.0 {
            let alpha = ((colors.surface.0 >> 24) as f32 * 0.92).round() as u32;
            maple_ui_core::Color((colors.surface.0 & 0x00FF_FFFF) | (alpha << 24))
        } else {
            colors.surface
        };
        painter.rounded_rect(self.bounds, theme.corner_radius(2), fill, colors.border);
        let has_title = !self.title.is_empty();
        if let Some(icon) = self.icon {
            let icon_y = if has_title {
                self.bounds.y + 7.0
            } else {
                self.bounds.y + (self.bounds.height - 15.0) * 0.5
            };
            let icon_bounds = Rect::new(self.bounds.x + 12.0, icon_y, 15.0, 15.0);
            painter.texture(icon, icon_bounds, Color(0xFFFF_FFFF));
            if has_title {
                painter.styled_text(
                    &self.title,
                    icon_bounds.x + icon_bounds.width + 5.0,
                    self.bounds.y + theme.spacing(1),
                    TextStyle::heading()
                        .with_color(colors.text)
                        .with_align(TextAlign::Left),
                );
            }
        } else if has_title {
            painter.styled_text(
                &self.title,
                self.bounds.x + theme.spacing(2),
                self.bounds.y + theme.spacing(1),
                TextStyle::heading()
                    .with_color(colors.text)
                    .with_align(TextAlign::Left),
            );
        }
        if has_title {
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
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_render::{CommandBuffer, DrawCommand};

    #[test]
    fn panel_paints_elevation_before_its_surface() {
        let mut panel = Panel::new(ComponentId(1), "Surface").with_icon(TextureHandle(1));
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
        assert!(commands.commands().iter().any(|command| matches!(
            command,
            DrawCommand::Texture {
                handle: TextureHandle(1),
                ..
            }
        )));
    }
}
