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
    icon_tint: Color,
    surface: Option<Color>,
    border_color: Option<Color>,
    radius: Option<f32>,
    shadow_spread: f32,
    title_style: Option<TextStyle>,
    title_y: Option<f32>,
    title_x: Option<f32>,
    divider_y: Option<f32>,
}
impl Panel {
    pub fn new(id: ComponentId, title: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
            blur_radius: 0.0,
            icon: None,
            icon_tint: Color(0xFFFF_FFFF),
            surface: None,
            border_color: None,
            radius: None,
            shadow_spread: 8.0,
            title_style: None,
            title_y: None,
            title_x: None,
            divider_y: None,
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

    /// Colors the heading's texture, for marks drawn in white.
    pub fn with_icon_tint(mut self, tint: Color) -> Self {
        self.icon_tint = tint;
        self
    }

    /// Sets the surface fill and logical corner radius. The host theme still supplies the border color.
    pub fn with_surface(mut self, fill: Color, radius: f32) -> Self {
        self.surface = Some(fill);
        self.radius = Some(radius.max(0.0));
        self
    }

    /// Overrides the surface border; transparent removes the stroke while preserving its rounded fill.
    pub fn with_border_color(mut self, color: Color) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Sets shadow spread in logical coordinates. Zero removes the shadow draw command.
    pub fn with_shadow_spread(mut self, spread: f32) -> Self {
        self.shadow_spread = if spread.is_finite() {
            spread.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Distance from the panel's top edge to its title.
    pub fn with_title_y(mut self, title_y: f32) -> Self {
        self.title_y = Some(title_y.max(0.0));
        self
    }

    /// Lines the title and the divider up with content that starts `inset` from the panel's sides,
    /// below a header that is `height` tall.
    pub fn with_header(mut self, inset: f32, height: f32) -> Self {
        self.title_x = Some(inset.max(0.0));
        // A title is drawn about 3 units below the position it is given.
        self.title_y = Some((height * 0.5 - 3.0).max(0.0));
        self.divider_y = Some((height - 1.0).max(0.0));
        self
    }

    /// Uses a compact section heading and explicit title/divider offsets for dense dashboard panels.
    pub fn with_section_heading(mut self, style: TextStyle, title_y: f32, divider_y: f32) -> Self {
        self.title_style = Some(style);
        self.title_y = Some(title_y.max(0.0));
        self.divider_y = Some(divider_y.max(0.0));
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
        let radius = self.radius.unwrap_or_else(|| theme.corner_radius(2));
        if self.blur_radius > 0.0 {
            painter.backdrop_blur(self.bounds, self.blur_radius, radius);
        }
        if self.shadow_spread > 0.0 {
            painter.shadow(self.bounds, radius, self.shadow_spread, colors.shadow);
        }
        let fill = if self.blur_radius > 0.0 {
            let source = self.surface.unwrap_or(colors.surface);
            let alpha = ((source.0 >> 24) as f32 * 0.92).round() as u32;
            maple_ui_core::Color((source.0 & 0x00FF_FFFF) | (alpha << 24))
        } else {
            self.surface.unwrap_or(colors.surface)
        };
        painter.rounded_rect(
            self.bounds,
            radius,
            fill,
            self.border_color.unwrap_or(colors.border),
        );
        let has_title = !self.title.is_empty();
        let title_style = self
            .title_style
            .unwrap_or_else(|| TextStyle::heading().with_color(colors.text));
        let title_x = self.title_x.unwrap_or_else(|| theme.spacing(2));
        let title_y = self.title_y.unwrap_or_else(|| theme.spacing(1));
        if let Some(icon) = self.icon {
            let icon_y = if has_title {
                // Level with the capitals of the title.
                self.bounds.y + title_y - 4.5
            } else {
                self.bounds.y + (self.bounds.height - 15.0) * 0.5
            };
            let icon_bounds = Rect::new(self.bounds.x + 12.0, icon_y, 15.0, 15.0);
            painter.texture(icon, icon_bounds, self.icon_tint);
            if has_title {
                painter.styled_text(
                    &self.title,
                    icon_bounds.x + icon_bounds.width + 5.0,
                    self.bounds.y + title_y,
                    title_style.with_align(TextAlign::Left),
                );
            }
        } else if has_title {
            painter.styled_text(
                &self.title,
                self.bounds.x + title_x,
                self.bounds.y + title_y,
                title_style.with_align(TextAlign::Left),
            );
        }
        if has_title {
            let divider_y =
                self.bounds.y + self.divider_y.unwrap_or_else(|| theme.spacing(2) + 16.0);
            painter.rounded_rect(
                Rect::new(
                    self.bounds.x + title_x,
                    divider_y,
                    (self.bounds.width - title_x * 2.0).max(0.0),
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
