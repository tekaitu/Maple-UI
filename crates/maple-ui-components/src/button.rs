use std::any::Any;

use maple_ui_core::{
    Color, Component, ComponentId, Key, Painter, Point, Rect, TextAlign, TextSize, UiContext,
    UiEvent,
};

const MAPLE: Color = Color(0xFFE2_5303);
const MAPLE_HOVER: Color = Color(0xFFF0_6418);
const MAPLE_PRESS: Color = Color(0xFFB9_4000);
const TEXT: Color = Color(0xFFFF_FFFF);
const DARK_BORDER: Color = Color(0xFF7B_320B);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonStyle {
    Primary,
    Subtle,
}

/// Mouse- and keyboard-activatable button with shared hover, pressed and focus state.
pub struct Button {
    id: ComponentId,
    bounds: Rect,
    label: String,
    status: String,
    disabled: bool,
    pressed: bool,
    activations: u32,
    style: ButtonStyle,
}

impl Button {
    pub fn new(id: ComponentId, label: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            status: String::new(),
            disabled: false,
            pressed: false,
            activations: 0,
            style: ButtonStyle::Primary,
        }
    }

    pub fn with_style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        self.pressed = false;
    }
    pub fn activation_count(&self) -> u32 {
        self.activations
    }
    pub fn label(&self) -> &str {
        &self.label
    }

    fn activate(&mut self) {
        self.activations = self.activations.saturating_add(1);
        self.status = format!(
            "Activated {} time{}",
            self.activations,
            if self.activations == 1 { "" } else { "s" }
        );
    }

    fn contains(&self, point: Point) -> bool {
        self.bounds.contains(point)
    }
}

impl Component for Button {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::PointerMoved { .. } => self.contains(context.pointer()),
            UiEvent::PointerDown {
                button: 0,
                position,
            } if !self.disabled => {
                self.pressed = self.contains(position);
                self.pressed
            }
            UiEvent::PointerDown { .. } => false,
            UiEvent::PointerUp {
                button: 0,
                position,
            } => {
                let activate = self.pressed && !self.disabled && self.contains(position);
                self.pressed = false;
                if activate {
                    self.activate();
                }
                activate
            }
            UiEvent::PointerUp { .. } => false,
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.activate();
                true
            }
            _ => false,
        }
    }

    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let hovered = self.contains(context.pointer());
        let focused = context.focused() == Some(self.id);
        let fill = match (self.disabled, self.pressed, self.style, hovered || focused) {
            (true, _, _, _) => Color(0xFF4A4D52),
            (_, true, ButtonStyle::Primary, _) => MAPLE_PRESS,
            (_, _, ButtonStyle::Primary, true) => MAPLE_HOVER,
            (_, _, ButtonStyle::Primary, false) => MAPLE,
            (_, true, ButtonStyle::Subtle, _) => Color(0xFF373D45),
            (_, _, ButtonStyle::Subtle, true) => Color(0xFF31373F),
            (_, _, ButtonStyle::Subtle, false) => Color(0xFF252A31),
        };
        let border = if focused {
            Color(0xFFFFBB7E)
        } else {
            DARK_BORDER
        };
        let radius = (self.bounds.height * 0.22).clamp(4.0, 8.0);
        painter.rounded_rect(self.bounds, radius, fill, border);
        painter.text(
            &self.label,
            self.bounds.x + self.bounds.width / 2.0,
            self.bounds.y + (self.bounds.height - 9.0) / 2.0,
            TEXT,
            TextAlign::Center,
            TextSize::Body,
        );
        if !self.status.is_empty() {
            painter.text(
                &self.status,
                self.bounds.x + self.bounds.width / 2.0,
                self.bounds.y + self.bounds.height + 7.0,
                Color(0xFFB8BCC3),
                TextAlign::Center,
                TextSize::Small,
            );
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Icon button shares all focus, input and state behavior with `Button`.
pub struct IconButton {
    button: Button,
    icon: String,
}

impl IconButton {
    pub fn new(
        id: ComponentId,
        icon: impl Into<String>,
        accessible_label: impl Into<String>,
    ) -> Self {
        Self {
            button: Button::new(id, accessible_label).with_style(ButtonStyle::Subtle),
            icon: icon.into(),
        }
    }
}

impl Component for IconButton {
    fn id(&self) -> ComponentId {
        self.button.id()
    }
    fn bounds(&self) -> Rect {
        self.button.bounds()
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.button.set_bounds(bounds);
    }
    fn focusable(&self) -> bool {
        self.button.focusable()
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        self.button.handle_event(event, context)
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let bounds = self.bounds();
        let hovered = bounds.contains(context.pointer());
        let focused = context.focused() == Some(self.id());
        let fill = if self.button.disabled {
            Color(0xFF4A4D52)
        } else if self.button.pressed {
            Color(0xFF373D45)
        } else if hovered || focused {
            Color(0xFF31373F)
        } else {
            Color(0xFF252A31)
        };
        let border = if focused {
            Color(0xFFFFBB7E)
        } else {
            Color(0xFF4B525D)
        };
        painter.rounded_rect(bounds, (bounds.height * 0.22).clamp(4.0, 8.0), fill, border);
        painter.text(
            &self.icon,
            bounds.x + bounds.width / 2.0,
            bounds.y + (bounds.height - 9.0) / 2.0,
            TEXT,
            TextAlign::Center,
            TextSize::Body,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_core::UiTree;
    use maple_ui_render::CommandBuffer;

    #[test]
    fn button_activates_with_pointer_and_focused_keyboard_input() {
        let mut tree = UiTree::new(240.0, 120.0, 1.0);
        let mut button = Button::new(ComponentId(7), "Activate");
        button.set_bounds(Rect::new(40.0, 40.0, 160.0, 32.0));
        tree.add(None, Box::new(button)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(70.0, 50.0),
            button: 0,
        });
        tree.dispatch(UiEvent::PointerUp {
            position: Point::new(70.0, 50.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<Button>(ComponentId(7))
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
            tree.component::<Button>(ComponentId(7))
                .unwrap()
                .activation_count(),
            2
        );
        let mut output = CommandBuffer::new();
        tree.paint(&mut output);
        assert!(output.commands().len() >= 3);
    }
}
