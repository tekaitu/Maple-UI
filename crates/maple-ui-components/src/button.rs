use std::any::Any;

use maple_ui_core::{
    AccessibilityNode, AccessibilityRole, Color, Component, ComponentId, ComponentSize, Easing,
    FontWeight, Painter, Rect, Size, TextAlign, TextStyle, Transition, UiContext, UiEvent,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonStyle {
    Primary,
    Tonal,
    Subtle,
    Outline,
    Text,
    Danger,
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
    atlas_icon: Option<u32>,
    atlas_icon_extent: Option<f32>,
    atlas_icon_color: Option<Color>,
    atlas_icon_hover_color: Option<Color>,
    leading_icon: Option<String>,
    trailing_icon: Option<String>,
    primary_fill_color: Option<Color>,
    primary_text_color: Option<Color>,
    primary_border_color: Option<Color>,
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
            atlas_icon: None,
            atlas_icon_extent: None,
            atlas_icon_color: None,
            atlas_icon_hover_color: None,
            leading_icon: None,
            trailing_icon: None,
            primary_fill_color: None,
            primary_text_color: None,
            primary_border_color: None,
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
    /// Paints a host-provided atlas glyph while preserving this button's accessible label and interaction states.
    pub fn with_atlas_icon(mut self, glyph: u32) -> Self {
        self.atlas_icon = Some(glyph);
        self
    }
    /// Sets an optical glyph extent for compact icon controls while keeping the hit target unchanged.
    pub fn with_atlas_icon_extent(mut self, extent: f32) -> Self {
        self.atlas_icon_extent = Some(extent.max(1.0));
        self
    }
    /// Changes the host atlas glyph for stateful icon buttons such as visibility and lock controls.
    pub fn set_atlas_icon(&mut self, glyph: u32) {
        self.atlas_icon = Some(glyph);
    }
    /// Sets the idle tint for the atlas glyph. Hover transitions toward the normal button text color.
    pub fn set_atlas_icon_color(&mut self, color: Color) {
        self.atlas_icon_color = Some(color);
    }
    /// Sets the tint used at full hover, useful for destructive actions.
    pub fn set_atlas_icon_hover_color(&mut self, color: Color) {
        self.atlas_icon_hover_color = Some(color);
    }
    pub fn with_leading_icon(mut self, icon: impl Into<String>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }
    pub fn with_trailing_icon(mut self, icon: impl Into<String>) -> Self {
        self.trailing_icon = Some(icon.into());
        self
    }
    /// Overrides the idle fill of a primary button to match the host's shared design tokens.
    pub fn with_primary_fill_color(mut self, color: Color) -> Self {
        self.primary_fill_color = Some(color);
        self
    }
    /// Overrides the ink used by a primary button, preserving host contrast rules.
    pub fn with_primary_text_color(mut self, color: Color) -> Self {
        self.primary_text_color = Some(color);
        self
    }
    /// Adds the host's primary-button rim without changing other button variants.
    pub fn with_primary_border_color(mut self, color: Color) -> Self {
        self.primary_border_color = Some(color);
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
        if self.atlas_icon.is_some() {
            return Size::new(
                theme.icon_button_extent_for(self.size),
                theme.control_height_for(self.size),
            );
        }
        let mut width = context
            .measure_text(self.visible_label(), TextStyle::body())
            .advance
            + theme.button_padding_for(self.size) * 2.0;
        for icon in [&self.leading_icon, &self.trailing_icon]
            .into_iter()
            .flatten()
        {
            width += context.measure_text(icon, TextStyle::body()).advance + 6.0;
        }
        Size::new(
            width.max(theme.button_min_width_for(self.size)),
            theme.control_height_for(self.size),
        )
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Button,
            label: self.label.clone(),
            value: None,
            hint: None,
            enabled: !self.disabled,
            selected: self.selected,
            expanded: false,
        })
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
            UiEvent::PointerCancelled { button: 0 } if self.pressed => {
                self.pressed = false;
                Self::set_transition(&mut self.press, false, context);
                true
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
            ButtonStyle::Primary => (
                self.primary_fill_color.unwrap_or(colors.primary),
                colors.primary_hover,
                colors.primary_pressed,
            ),
            ButtonStyle::Tonal => (colors.raised, colors.surface, colors.background),
            ButtonStyle::Subtle => (Color::TRANSPARENT, colors.surface, colors.raised),
            ButtonStyle::Outline => (colors.surface, colors.raised, colors.background),
            ButtonStyle::Text => (Color::TRANSPARENT, colors.raised, colors.surface),
            ButtonStyle::Danger => (colors.danger, Color(0xFFF05E5E), Color(0xFFB92F38)),
        };
        let fill = if self.disabled {
            colors.disabled
        } else if self.style == ButtonStyle::Primary {
            mix(mix(base, hot, hover * 0.35), down, press)
        } else {
            mix(mix(base, hot, hover), down, press * 0.75)
        };
        let border = if focused > 0.01 || self.selected {
            if self.style == ButtonStyle::Primary {
                self.primary_border_color.unwrap_or(Color::TRANSPARENT)
            } else {
                colors.border_focus
            }
        } else if self.style == ButtonStyle::Outline {
            colors.border
        } else if self.style == ButtonStyle::Primary {
            self.primary_border_color.unwrap_or(Color::TRANSPARENT)
        } else {
            Color::TRANSPARENT
        };
        if self.style != ButtonStyle::Text
            || self.state().hovered
            || self.state().pressed
            || focused > 0.01
            || self.selected
        {
            painter.rounded_rect(self.bounds, theme.corner_radius(1), fill, border);
        }
        if self.style == ButtonStyle::Primary && (focused > 0.01 || self.selected) {
            painter.rounded_rect(
                Rect::new(
                    self.bounds.x + 1.0,
                    self.bounds.y + 1.0,
                    (self.bounds.width - 2.0).max(1.0),
                    (self.bounds.height - 2.0).max(1.0),
                ),
                (theme.corner_radius(1) - 1.0).max(1.0),
                Color::TRANSPARENT,
                colors.primary_hover,
            );
        }
        let label_style = TextStyle::body()
            .with_color(if self.disabled {
                colors.muted
            } else if self.style == ButtonStyle::Primary {
                self.primary_text_color.unwrap_or(colors.text)
            } else {
                colors.text
            })
            .with_align(TextAlign::Center)
            .with_weight(if self.style == ButtonStyle::Primary {
                FontWeight::Bold
            } else {
                FontWeight::Medium
            });
        let icon_style = label_style.with_weight(FontWeight::Regular);
        if let Some(glyph) = self.atlas_icon {
            let available = (self.bounds.width.min(self.bounds.height) - 4.0).max(1.0);
            let extent = self.atlas_icon_extent.unwrap_or(available).min(available);
            let x = self.bounds.x + (self.bounds.width - extent) * 0.5;
            let y = self.bounds.y + (self.bounds.height - extent) * 0.5;
            let idle = self.atlas_icon_color.unwrap_or(label_style.color);
            let hot = self.atlas_icon_hover_color.unwrap_or(label_style.color);
            let icon_color = if self.disabled {
                colors.muted
            } else {
                mix(idle, hot, hover)
            };
            painter.icon(glyph, Rect::new(x, y, extent, extent), icon_color);
            return;
        }
        let label_width = context
            .measure_text(self.visible_label(), label_style)
            .advance;
        let leading_width = self.leading_icon.as_deref().map_or(0.0, |icon| {
            context.measure_text(icon, icon_style).advance + 6.0
        });
        let trailing_width = self.trailing_icon.as_deref().map_or(0.0, |icon| {
            context.measure_text(icon, icon_style).advance + 6.0
        });
        let content_width = leading_width + label_width + trailing_width;
        let content_left = self.bounds.x + (self.bounds.width - content_width) / 2.0;
        let center_y = self.bounds.y + (self.bounds.height - label_style.line_height) / 2.0;
        painter.push_clip(Rect::new(
            self.bounds.x + 4.0,
            self.bounds.y,
            (self.bounds.width - 8.0).max(0.0),
            self.bounds.height,
        ));
        let mut text_x = content_left;
        if let Some(icon) = &self.leading_icon {
            painter.styled_text(
                icon,
                text_x,
                center_y,
                icon_style.with_color(label_style.color),
            );
            text_x += leading_width;
        }
        painter.styled_text(
            self.visible_label(),
            text_x,
            center_y,
            label_style.with_align(TextAlign::Left),
        );
        text_x += label_width
            + if self.trailing_icon.is_some() {
                6.0
            } else {
                0.0
            };
        if let Some(icon) = &self.trailing_icon {
            painter.styled_text(
                icon,
                text_x,
                center_y,
                icon_style.with_color(label_style.color),
            );
        }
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
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
    pub fn with_style(mut self, style: ButtonStyle) -> Self {
        self.button = self.button.with_style(style);
        self
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.button.set_disabled(disabled);
    }
    pub fn set_selected(&mut self, selected: bool) {
        self.button.set_selected(selected);
    }
    pub fn state(&self) -> InteractionState {
        self.button.state()
    }
    pub fn activation_count(&self) -> u32 {
        self.button.activation_count()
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
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
    fn pointer_cancellation_clears_press_without_activating() {
        let mut button = Button::new(ComponentId(99), "Cancel");
        button.set_bounds(Rect::new(0.0, 0.0, 90.0, 28.0));
        let context = UiContext::new(120.0, 80.0, 1.0);
        assert!(button.handle_event(
            UiEvent::PointerDown {
                position: Point::new(5.0, 5.0),
                button: 0
            },
            &context
        ));
        assert!(button.handle_event(UiEvent::PointerCancelled { button: 0 }, &context));
        button.handle_event(
            UiEvent::PointerUp {
                position: Point::new(5.0, 5.0),
                button: 0,
            },
            &context,
        );
        assert_eq!(button.activation_count(), 0);
        assert!(!button.pressed);
    }

    #[test]
    fn subtle_buttons_have_an_idle_surface_command_but_text_buttons_do_not() {
        let context = UiContext::new(200.0, 80.0, 1.0);
        let mut subtle = Button::new(ComponentId(10), "Subtle").with_style(ButtonStyle::Subtle);
        subtle.set_bounds(Rect::new(8.0, 8.0, 100.0, 28.0));
        let mut text = Button::new(ComponentId(11), "Text").with_style(ButtonStyle::Text);
        text.set_bounds(Rect::new(8.0, 40.0, 100.0, 28.0));
        let mut subtle_output = CommandBuffer::new();
        let mut text_output = CommandBuffer::new();
        subtle.paint(&mut subtle_output, &context);
        text.paint(&mut text_output, &context);
        assert!(matches!(
            subtle_output.commands().first(),
            Some(maple_ui_render::DrawCommand::RoundedRect { fill, .. }) if *fill == Color::TRANSPARENT
        ));
        assert!(!text_output
            .commands()
            .iter()
            .any(|command| matches!(command, maple_ui_render::DrawCommand::RoundedRect { .. })));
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

    #[test]
    fn icon_slots_affect_intrinsic_width_and_icon_buttons_expose_state() {
        let context = UiContext::new(400.0, 200.0, 1.0);
        let plain = Button::new(ComponentId(18), "Play");
        let decorated = Button::new(ComponentId(19), "Play")
            .with_leading_icon("▶")
            .with_trailing_icon("↗");
        assert!(
            decorated.measure(Size::INFINITY, &context).width
                > plain.measure(Size::INFINITY, &context).width
        );
        let mut icon = IconButton::new(ComponentId(20), "★", "Favorite");
        icon.set_selected(true);
        assert!(icon.state().selected);
        icon.set_disabled(true);
        assert!(icon.state().disabled);
        assert_eq!(icon.activation_count(), 0);
    }

    #[test]
    fn atlas_icon_button_paints_host_glyph_and_keeps_its_accessible_label() {
        let context = UiContext::new(100.0, 80.0, 1.0);
        let mut button = Button::new(ComponentId(21), "Widget settings")
            .with_atlas_icon(8)
            .with_style(ButtonStyle::Subtle);
        button.set_bounds(Rect::new(20.0, 20.0, 13.0, 13.0));
        let mut output = CommandBuffer::new();
        button.paint(&mut output, &context);
        assert!(matches!(
            output.commands().iter().find(|command| matches!(command, maple_ui_render::DrawCommand::Icon { .. })),
            Some(maple_ui_render::DrawCommand::Icon { id: 8, rect, .. })
                if (rect.width - 9.0).abs() < f32::EPSILON && (rect.height - 9.0).abs() < f32::EPSILON
        ));
        assert_eq!(button.accessibility().unwrap().label, "Widget settings");
    }

    #[test]
    fn atlas_icon_extent_changes_optical_size_without_changing_control_bounds() {
        let context = UiContext::new(100.0, 80.0, 1.0);
        let mut button = Button::new(ComponentId(22), "Friends")
            .with_atlas_icon(7)
            .with_atlas_icon_extent(10.0);
        button.set_bounds(Rect::new(20.0, 20.0, 22.0, 22.0));
        let mut output = CommandBuffer::new();
        button.paint(&mut output, &context);
        assert_eq!(button.bounds(), Rect::new(20.0, 20.0, 22.0, 22.0));
        assert!(matches!(
            output.commands().iter().find(|command| matches!(command, maple_ui_render::DrawCommand::Icon { .. })),
            Some(maple_ui_render::DrawCommand::Icon { id: 7, rect, .. })
                if (rect.width - 10.0).abs() < f32::EPSILON && (rect.height - 10.0).abs() < f32::EPSILON
        ));
    }
}
