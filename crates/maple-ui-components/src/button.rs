use std::any::Any;

use maple_ui_core::{
    Color, Component, ComponentId, ComponentSize, Easing, FontWeight, Painter, Rect, Size,
    TextAlign, TextStyle, Transition, UiContext, UiEvent,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonStyle {
    Primary,
    Subtle,
    Outline,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InteractionState {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub selected: bool,
    pub disabled: bool,
}

/// Mouse- and keyboard-activatable button, sized by text content and theme tokens.
pub struct Button {
    id: ComponentId,
    bounds: Rect,
    label: String,
    visual_label: Option<String>,
    status: String,
    disabled: bool,
    pressed: bool,
    hovered: bool,
    focused: bool,
    selected: bool,
    activations: u32,
    style: ButtonStyle,
    size: ComponentSize,
    hover: Transition,
    press: Transition,
    focus: Transition,
}

impl Button {
    pub fn new(id: ComponentId, label: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            visual_label: None,
            status: String::new(),
            disabled: false,
            pressed: false,
            hovered: false,
            focused: false,
            selected: false,
            activations: 0,
            style: ButtonStyle::Primary,
            size: ComponentSize::Standard,
            hover: Transition::new(0.0),
            press: Transition::new(0.0),
            focus: Transition::new(0.0),
        }
    }
    pub fn with_style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    pub fn size(&self) -> ComponentSize {
        self.size
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        self.pressed = false;
    }
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }
    pub fn activation_count(&self) -> u32 {
        self.activations
    }
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn state(&self) -> InteractionState {
        InteractionState {
            hovered: self.hovered,
            pressed: self.pressed,
            focused: self.focused,
            selected: self.selected,
            disabled: self.disabled,
        }
    }
    fn visible_label(&self) -> &str {
        self.visual_label.as_deref().unwrap_or(&self.label)
    }
    fn set_transition(transition: &mut Transition, target: bool, context: &UiContext) {
        if (transition.target() > 0.5) != target {
            transition.set_target(
                if target { 1.0 } else { 0.0 },
                context.time_seconds(),
                0.14,
                Easing::EaseOutCubic,
            );
        }
    }
    fn activate(&mut self) {
        if self.disabled {
            return;
        }
        self.activations = self.activations.saturating_add(1);
        self.status = format!(
            "Activated {} time{}",
            self.activations,
            if self.activations == 1 { "" } else { "s" }
        );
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
    fn measure(&self, _: Size, context: &UiContext) -> Size {
        let theme = context.theme();
        let width = context
            .measure_text(self.visible_label(), TextStyle::body())
            .advance
            + theme.button_padding_for(self.size) * 2.0;
        Size::new(
            width.max(theme.button_min_width_for(self.size)),
            theme.control_height_for(self.size),
        )
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::PointerMoved { .. } => {
                self.hovered = self.bounds.contains(context.pointer()) && !self.disabled;
                Self::set_transition(&mut self.hover, self.hovered, context);
                self.hovered
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } => {
                self.pressed = self.bounds.contains(position) && !self.disabled;
                Self::set_transition(&mut self.press, self.pressed, context);
                self.pressed
            }
            UiEvent::PointerUp {
                position,
                button: 0,
            } => {
                let activate = self.pressed && self.bounds.contains(position) && !self.disabled;
                self.pressed = false;
                Self::set_transition(&mut self.press, false, context);
                if activate {
                    self.activate();
                }
                activate
            }
            UiEvent::FocusChanged { focused } => {
                self.focused = focused && !self.disabled;
                Self::set_transition(&mut self.focus, self.focused, context);
                true
            }
            UiEvent::KeyDown {
                key: maple_ui_core::Key::Enter | maple_ui_core::Key::Space,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.activate();
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let colors = theme.colors;
        let hover = self.hover.value(context.time_seconds());
        let press = self.press.value(context.time_seconds());
        let focused = self.focus.value(context.time_seconds());
        let (base, hot, down) = match self.style {
            ButtonStyle::Primary => (colors.primary, colors.primary_hover, colors.primary_pressed),
            ButtonStyle::Subtle => (colors.raised, colors.surface, colors.background),
            ButtonStyle::Outline => (colors.surface, colors.raised, colors.background),
        };
        let fill = if self.disabled {
            colors.disabled
        } else {
            mix(mix(base, hot, hover), down, press * 0.75)
        };
        let border = if focused > 0.01 || self.selected {
            colors.border_focus
        } else if self.style == ButtonStyle::Outline {
            colors.border
        } else {
            Color::TRANSPARENT
        };
        painter.rounded_rect(self.bounds, theme.corner_radius(1), fill, border);
        let label_style = TextStyle::body()
            .with_color(if self.disabled {
                colors.muted
            } else {
                colors.text
            })
            .with_align(TextAlign::Center)
            .with_weight(if self.style == ButtonStyle::Primary {
                FontWeight::Bold
            } else {
                FontWeight::Medium
            });
        painter.push_clip(Rect::new(
            self.bounds.x + 4.0,
            self.bounds.y,
            (self.bounds.width - 8.0).max(0.0),
            self.bounds.height,
        ));
        painter.styled_text(
            self.visible_label(),
            self.bounds.x + self.bounds.width / 2.0,
            self.bounds.y + (self.bounds.height - label_style.line_height) / 2.0,
            label_style,
        );
        painter.pop_clip();
        if !self.status.is_empty() {
            painter.styled_text(
                &self.status,
                self.bounds.x + self.bounds.width / 2.0,
                self.bounds.y + self.bounds.height + 4.0,
                TextStyle::small()
                    .with_color(colors.muted)
                    .with_align(TextAlign::Center),
            );
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Icon button preserves the accessible label while painting the compact icon glyph.
pub struct IconButton {
    button: Button,
}
impl IconButton {
    pub fn new(
        id: ComponentId,
        icon: impl Into<String>,
        accessible_label: impl Into<String>,
    ) -> Self {
        let mut button = Button::new(id, accessible_label).with_style(ButtonStyle::Subtle);
        button.visual_label = Some(icon.into());
        Self { button }
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.button = self.button.with_size(size);
        self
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
    fn measure(&self, _: Size, context: &UiContext) -> Size {
        Size::new(
            context.theme().icon_button_extent_for(self.button.size()),
            context.theme().control_height_for(self.button.size()),
        )
    }
    fn focusable(&self) -> bool {
        self.button.focusable()
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        self.button.handle_event(event, context)
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        self.button.paint(painter, context);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn mix(a: Color, b: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let mut result = 0u32;
    for shift in [0, 8, 16, 24] {
        let aa = ((a.0 >> shift) & 0xFF) as f32;
        let bb = ((b.0 >> shift) & 0xFF) as f32;
        result |= ((aa + (bb - aa) * amount).round() as u32) << shift;
    }
    Color(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_core::{Key, Point, UiTree};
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
        assert!(!output.commands().is_empty());
    }

    #[test]
    fn selected_state_is_distinct_from_keyboard_focus() {
        let mut button = Button::new(ComponentId(9), "Selected");
        button.set_selected(true);
        assert!(button.state().selected);
        assert!(!button.state().focused);
    }

    #[test]
    fn named_sizes_change_intrinsic_geometry_without_changing_interaction() {
        let context = UiContext::new(400.0, 200.0, 1.0);
        let compact = Button::new(ComponentId(12), "Play").with_size(ComponentSize::Compact);
        let standard = Button::new(ComponentId(13), "Play");
        let large = Button::new(ComponentId(14), "Play").with_size(ComponentSize::Large);
        let compact_size = compact.measure(Size::INFINITY, &context);
        let standard_size = standard.measure(Size::INFINITY, &context);
        let large_size = large.measure(Size::INFINITY, &context);
        assert!(compact_size.width < standard_size.width);
        assert!(standard_size.width < large_size.width);
        assert_eq!(compact_size.height, 24.0);
        assert_eq!(standard_size.height, 28.0);
        assert_eq!(large_size.height, 36.0);

        let compact_icon =
            IconButton::new(ComponentId(15), "X", "Close").with_size(ComponentSize::Compact);
        assert_eq!(
            compact_icon.measure(Size::INFINITY, &context),
            Size::new(24.0, 24.0)
        );
    }

    #[test]
    fn intrinsic_button_measurement_uses_the_host_text_provider() {
        struct FixedMetrics;
        impl maple_ui_core::TextMeasurer for FixedMetrics {
            fn measure(&self, _: &str, style: TextStyle) -> maple_ui_core::FontMetrics {
                maple_ui_core::FontMetrics {
                    advance: 120.0,
                    line_height: style.line_height,
                }
            }
        }
        let mut context = UiContext::new(400.0, 200.0, 1.0);
        context.set_text_measurer(std::sync::Arc::new(FixedMetrics));
        let button = Button::new(ComponentId(11), "Host sized");
        assert_eq!(
            button.measure(Size::new(400.0, 200.0), &context).width,
            144.0
        );
    }
}
