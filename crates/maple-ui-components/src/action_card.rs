use std::any::Any;

use maple_ui_core::{
    Color, Component, ComponentId, Easing, FontWeight, Painter, Rect, Size, TextStyle, Transition,
    UiContext, UiEvent,
};

/// Compact icon-and-copy navigation card with button-style keyboard and pointer activation.
pub struct ActionCard {
    id: ComponentId,
    bounds: Rect,
    icon: u32,
    title: String,
    description: String,
    hovered: bool,
    pressed: bool,
    focused: bool,
    disabled: bool,
    activations: u32,
    hover: Transition,
    press: Transition,
    focus: Transition,
}

impl ActionCard {
    pub fn new(
        id: ComponentId,
        icon: u32,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            icon,
            title: title.into(),
            description: description.into(),
            hovered: false,
            pressed: false,
            focused: false,
            disabled: false,
            activations: 0,
            hover: Transition::new(0.0),
            press: Transition::new(0.0),
            focus: Transition::new(0.0),
        }
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        if disabled {
            self.pressed = false;
        }
    }

    pub fn activation_count(&self) -> u32 {
        self.activations
    }

    fn target(transition: &mut Transition, active: bool, context: &UiContext) {
        if (transition.target() > 0.5) != active {
            transition.set_target(
                if active { 1.0 } else { 0.0 },
                context.time_seconds(),
                context.transition(0.14),
                Easing::EaseOutCubic,
            );
        }
    }
}

impl Component for ActionCard {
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
        Size::new(180.0, 54.0)
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::PointerMoved { .. } => {
                self.hovered = self.bounds.contains(context.pointer()) && !self.disabled;
                Self::target(&mut self.hover, self.hovered, context);
                self.hovered
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } => {
                self.pressed = self.bounds.contains(position) && !self.disabled;
                Self::target(&mut self.press, self.pressed, context);
                self.pressed
            }
            UiEvent::PointerUp {
                position,
                button: 0,
            } => {
                let activate = self.pressed && self.bounds.contains(position) && !self.disabled;
                self.pressed = false;
                Self::target(&mut self.press, false, context);
                if activate {
                    self.activations = self.activations.saturating_add(1);
                }
                activate
            }
            UiEvent::FocusChanged { focused } => {
                self.focused = focused && !self.disabled;
                Self::target(&mut self.focus, self.focused, context);
                true
            }
            UiEvent::KeyDown {
                key: maple_ui_core::Key::Enter | maple_ui_core::Key::Space,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.activations = self.activations.saturating_add(1);
                true
            }
            UiEvent::Frame { .. } => true,
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let hover = self.hover.value(context.time_seconds()).clamp(0.0, 1.0);
        let press = self.press.value(context.time_seconds()).clamp(0.0, 1.0);
        let focus = self.focus.value(context.time_seconds()).clamp(0.0, 1.0);
        let fill = if self.disabled {
            theme.colors.disabled
        } else if press > 0.0 {
            blend(
                theme.colors.raised,
                theme.colors.primary_pressed,
                press * 0.12,
            )
        } else if self.hovered || self.focused {
            theme.colors.raised
        } else {
            theme.colors.surface
        };
        let border = if self.disabled {
            theme.colors.border
        } else if focus > 0.0 {
            theme.colors.border_focus
        } else if hover > 0.0 {
            theme.colors.border
        } else {
            Color::TRANSPARENT
        };
        if !self.disabled && hover > 0.01 {
            let shadow_alpha =
                (((theme.colors.shadow.0 >> 24) & 0xFF) as f32 * hover * 0.32).round() as u32;
            painter.shadow(
                self.bounds,
                theme.corner_radius(1),
                4.0,
                Color((theme.colors.shadow.0 & 0x00FF_FFFF) | (shadow_alpha << 24)),
            );
        }
        painter.rounded_rect(self.bounds, theme.corner_radius(1), fill, border);
        let icon_size = (self.bounds.height - 12.0).clamp(1.0, 28.0);
        let icon_x = self.bounds.x + 8.0;
        let icon_y = self.bounds.y + (self.bounds.height - icon_size) / 2.0;
        painter.rounded_rect(
            Rect::new(icon_x, icon_y, icon_size, icon_size),
            theme.corner_radius(1),
            theme.colors.background,
            Color::TRANSPARENT,
        );
        let glyph_size = (icon_size - 6.0).clamp(8.0, 15.0);
        painter.icon(
            self.icon,
            Rect::new(
                icon_x + (icon_size - glyph_size) / 2.0,
                icon_y + (icon_size - glyph_size) / 2.0,
                glyph_size,
                glyph_size,
            ),
            if self.disabled {
                theme.colors.muted
            } else if self.hovered || self.focused {
                theme.colors.primary_hover
            } else {
                theme.colors.muted
            },
        );
        let text_x = icon_x + icon_size + 8.0;
        let available = (self.bounds.x + self.bounds.width - text_x - 10.0).max(8.0);
        let text_height = 23.0;
        let title_y = self.bounds.y + (self.bounds.height - text_height) / 2.0;
        let clip = Rect::new(text_x, title_y - 1.0, available, text_height + 2.0);
        painter.push_clip(clip);
        painter.styled_text(
            &self.title,
            text_x,
            title_y,
            TextStyle::body()
                .with_weight(FontWeight::Medium)
                .with_color(if self.disabled {
                    theme.colors.muted
                } else {
                    theme.colors.text
                }),
        );
        painter.styled_text(
            &self.description,
            text_x,
            title_y + 12.0,
            TextStyle::small()
                .with_weight(FontWeight::Medium)
                .with_color(theme.colors.muted),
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

fn blend(from: Color, to: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let mut value = 0_u32;
    for shift in [0, 8, 16, 24] {
        let a = ((from.0 >> shift) & 0xFF) as f32;
        let b = ((to.0 >> shift) & 0xFF) as f32;
        value |= ((a + (b - a) * amount).round() as u32) << shift;
    }
    Color(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_core::{Key, Point, UiTree};

    #[test]
    fn action_card_activates_by_pointer_and_keyboard() {
        let mut tree = UiTree::new(200.0, 80.0, 1.0);
        tree.add(
            None,
            Box::new(ActionCard::new(ComponentId(1), 3, "Wardrobe", "Cosmetics")),
        )
        .unwrap();
        tree.set_bounds(ComponentId(1), Rect::new(10.0, 10.0, 180.0, 54.0));
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 0,
        });
        tree.dispatch(UiEvent::PointerUp {
            position: Point::new(20.0, 20.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<ActionCard>(ComponentId(1))
                .unwrap()
                .activation_count(),
            1
        );
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Tab,
            shift: false,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Enter,
            shift: false,
        });
        assert_eq!(
            tree.component::<ActionCard>(ComponentId(1))
                .unwrap()
                .activation_count(),
            2
        );
    }
}
