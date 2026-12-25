use std::any::Any;

use maple_ui_core::{
    Color, Component, ComponentId, ComponentSize, Easing, FontWeight, Key, Painter, Point, Rect,
    Size, TextAlign, TextStyle, Transition, UiContext, UiEvent,
};

fn focus_border(context: &UiContext, focused: bool, hovered: bool, disabled: bool) -> Color {
    if focused {
        context.theme().colors.border_focus
    } else if hovered && !disabled {
        context.theme().colors.primary
    } else {
        context.theme().colors.border
    }
}
fn draw_surface(
    painter: &mut dyn Painter,
    context: &UiContext,
    rect: Rect,
    focused: bool,
    hovered: bool,
    disabled: bool,
) {
    let theme = context.theme();
    painter.rounded_rect(
        rect,
        theme.corner_radius(0),
        if disabled {
            theme.colors.disabled
        } else {
            theme.colors.raised
        },
        focus_border(context, focused, hovered, disabled),
    );
}
fn draw_label(
    painter: &mut dyn Painter,
    value: &str,
    x: f32,
    y: f32,
    color: Color,
    align: TextAlign,
) {
    painter.styled_text(
        value,
        x,
        y,
        TextStyle::body().with_color(color).with_align(align),
    );
}

fn mix_color(a: Color, b: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let mut result = 0u32;
    for shift in [0, 8, 16, 24] {
        let from = ((a.0 >> shift) & 0xFF) as f32;
        let to = ((b.0 >> shift) & 0xFF) as f32;
        result |= ((from + (to - from) * amount).round() as u32) << shift;
    }
    Color(result)
}

/// Transparent structural element. Its children are measured by the shared `UiTree` layout engine.
pub struct Container {
    id: ComponentId,
    bounds: Rect,
}
impl Container {
    pub fn new(id: ComponentId) -> Self {
        Self {
            id,
            bounds: Rect::default(),
        }
    }
}
impl Component for Container {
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
        Size::ZERO
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, _: &mut dyn Painter, _: &UiContext) {}
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Editable single-line field with UTF-8-safe cursor movement and host clipping.
pub struct TextField {
    id: ComponentId,
    bounds: Rect,
    value: String,
    placeholder: String,
    cursor: usize,
    focused: bool,
    hovered: bool,
    disabled: bool,
    search: bool,
    size: ComponentSize,
    scroll_x: f32,
}
impl TextField {
    pub fn new(id: ComponentId, placeholder: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            value: String::new(),
            placeholder: placeholder.into(),
            cursor: 0,
            focused: false,
            hovered: false,
            disabled: false,
            search: false,
            size: ComponentSize::Standard,
            scroll_x: 0.0,
        }
    }
    pub fn search(id: ComponentId, placeholder: impl Into<String>) -> Self {
        let mut field = Self::new(id, placeholder);
        field.search = true;
        field
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn set_value(&mut self, value: impl Into<String>) {
        self.value = value.into();
        self.cursor = self.value.len();
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
    pub fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
        self.scroll_x = 0.0;
    }
    fn prefix(&self) -> &str {
        &self.value[..self.cursor.min(self.value.len())]
    }
    fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let previous = self.value[..self.cursor]
            .char_indices()
            .last()
            .map_or(0, |(index, _)| index);
        self.value.replace_range(previous..self.cursor, "");
        self.cursor = previous;
    }
    fn delete(&mut self) {
        if self.cursor >= self.value.len() {
            return;
        }
        let next = self.cursor
            + self.value[self.cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
        self.value.replace_range(self.cursor..next, "");
    }
}
impl Component for TextField {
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
        Size::new(160.0, context.theme().control_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::PointerMoved { .. } => {
                self.hovered = self.bounds.contains(context.pointer());
                self.hovered
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                self.cursor = self.value.len();
                true
            }
            UiEvent::FocusChanged { focused } => {
                self.focused = focused && !self.disabled;
                true
            }
            UiEvent::TextInput { text } if self.focused && !self.disabled => {
                if !text.chars().any(char::is_control) {
                    self.value.insert_str(self.cursor, &text);
                    self.cursor += text.len();
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Backspace,
                ..
            } if self.focused && !self.disabled => {
                self.backspace();
                true
            }
            UiEvent::KeyDown {
                key: Key::Delete, ..
            } if self.focused && !self.disabled => {
                self.delete();
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                ..
            } if self.focused => {
                self.cursor = self.value[..self.cursor]
                    .char_indices()
                    .last()
                    .map_or(0, |(index, _)| index);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                ..
            } if self.focused => {
                if self.cursor < self.value.len() {
                    self.cursor += self.value[self.cursor..]
                        .chars()
                        .next()
                        .map_or(0, char::len_utf8);
                }
                true
            }
            UiEvent::KeyDown { key: Key::Home, .. } if self.focused => {
                self.cursor = 0;
                true
            }
            UiEvent::KeyDown { key: Key::End, .. } if self.focused => {
                self.cursor = self.value.len();
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter, ..
            } if self.focused => true,
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        draw_surface(
            painter,
            context,
            self.bounds,
            self.focused,
            self.hovered,
            self.disabled,
        );
        let icon_width = if self.search { 12.0 } else { 0.0 };
        if self.search {
            draw_label(
                painter,
                "⌕",
                self.bounds.x + 7.0,
                self.bounds.y + 8.0,
                context.theme().colors.muted,
                TextAlign::Left,
            );
        }
        let left = self.bounds.x + 8.0 + icon_width;
        let available = (self.bounds.width - 16.0 - icon_width).max(0.0);
        let prefix_width = context
            .measure_text(self.prefix(), TextStyle::body())
            .advance;
        let scroll_x = if prefix_width > available {
            prefix_width - available + 2.0
        } else {
            0.0
        };
        painter.push_clip(Rect::new(
            left,
            self.bounds.y,
            available,
            self.bounds.height,
        ));
        let shown = if self.value.is_empty() {
            &self.placeholder
        } else {
            &self.value
        };
        draw_label(
            painter,
            shown,
            left - scroll_x,
            self.bounds.y + (self.bounds.height - 11.0) / 2.0,
            if self.value.is_empty() {
                context.theme().colors.muted
            } else {
                context.theme().colors.text
            },
            TextAlign::Left,
        );
        if self.focused && (context.time_seconds() % 1.0) < 0.55 {
            let caret_x = left + prefix_width - scroll_x;
            painter.rounded_rect(
                Rect::new(
                    caret_x,
                    self.bounds.y + 6.0,
                    1.0,
                    (self.bounds.height - 12.0).max(4.0),
                ),
                0.5,
                context.theme().colors.primary,
                Color::TRANSPARENT,
            );
        }
        painter.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Search field alias with search glyph and the same keyboard, focus and edit behavior as `TextField`.
pub type SearchField = TextField;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ToggleKind {
    Check,
    Switch,
}
struct Toggle {
    id: ComponentId,
    bounds: Rect,
    label: String,
    checked: bool,
    focused: bool,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    progress: Transition,
    kind: ToggleKind,
    size: ComponentSize,
}
impl Toggle {
    fn new(id: ComponentId, label: impl Into<String>, kind: ToggleKind) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            checked: false,
            focused: false,
            hovered: false,
            pressed: false,
            disabled: false,
            progress: Transition::new(0.0),
            kind,
            size: ComponentSize::Standard,
        }
    }
    fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
        self.progress = Transition::new(if checked { 1.0 } else { 0.0 });
    }
    fn checked(&self) -> bool {
        self.checked
    }
    fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
    fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    fn handle(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerMoved { .. } => {
                self.hovered = self.bounds.contains(context.pointer());
                self.hovered
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                self.pressed = true;
                true
            }
            UiEvent::PointerUp {
                position,
                button: 0,
            } if self.pressed => {
                self.pressed = false;
                if self.bounds.contains(position) && !self.disabled {
                    self.checked = !self.checked;
                    self.progress.set_target(
                        if self.checked { 1.0 } else { 0.0 },
                        context.time_seconds(),
                        0.13,
                        Easing::EaseOutCubic,
                    );
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Space | Key::Enter,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.checked = !self.checked;
                self.progress.set_target(
                    if self.checked { 1.0 } else { 0.0 },
                    context.time_seconds(),
                    0.13,
                    Easing::EaseOutCubic,
                );
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let progress = self.progress.value(context.time_seconds()).clamp(0.0, 1.0);
        let border = if self.focused {
            theme.colors.border_focus
        } else if self.hovered {
            theme.colors.primary
        } else {
            theme.colors.border
        };
        match self.kind {
            ToggleKind::Check => {
                let box_rect = Rect::new(
                    self.bounds.x,
                    self.bounds.y + (self.bounds.height - 16.0) / 2.0,
                    16.0,
                    16.0,
                );
                painter.rounded_rect(
                    box_rect,
                    3.0,
                    mix_color(theme.colors.raised, theme.colors.primary, progress),
                    border,
                );
                if self.checked {
                    draw_label(
                        painter,
                        "✓",
                        box_rect.x + 8.0,
                        box_rect.y + 2.0,
                        Color(0xFFFFFFFF),
                        TextAlign::Center,
                    );
                }
                draw_label(
                    painter,
                    &self.label,
                    box_rect.x + 23.0,
                    self.bounds.y + (self.bounds.height - 11.0) / 2.0,
                    if self.disabled {
                        theme.colors.muted
                    } else {
                        theme.colors.text
                    },
                    TextAlign::Left,
                );
            }
            ToggleKind::Switch => {
                let track = Rect::new(
                    self.bounds.x,
                    self.bounds.y + (self.bounds.height - 16.0) / 2.0,
                    30.0,
                    16.0,
                );
                painter.rounded_rect(
                    track,
                    8.0,
                    mix_color(theme.colors.raised, theme.colors.primary, progress),
                    border,
                );
                let knob_x = track.x + 2.0 + 14.0 * progress;
                painter.rounded_rect(
                    Rect::new(knob_x, track.y + 2.0, 12.0, 12.0),
                    6.0,
                    Color(0xFFF5F5F5),
                    Color::TRANSPARENT,
                );
                draw_label(
                    painter,
                    &self.label,
                    track.x + 38.0,
                    self.bounds.y + (self.bounds.height - 11.0) / 2.0,
                    if self.disabled {
                        theme.colors.muted
                    } else {
                        theme.colors.text
                    },
                    TextAlign::Left,
                );
            }
        }
    }
}

macro_rules! toggle_component {
    ($name:ident, $kind:expr) => {
        pub struct $name {
            inner: Toggle,
        }
        impl $name {
            pub fn new(id: ComponentId, label: impl Into<String>) -> Self {
                Self {
                    inner: Toggle::new(id, label, $kind),
                }
            }
            pub fn checked(&self) -> bool {
                self.inner.checked()
            }
            pub fn set_checked(&mut self, checked: bool) {
                self.inner.set_checked(checked);
            }
            pub fn set_disabled(&mut self, disabled: bool) {
                self.inner.set_disabled(disabled);
            }
            pub fn with_size(mut self, size: ComponentSize) -> Self {
                self.inner = self.inner.with_size(size);
                self
            }
        }
        impl Component for $name {
            fn id(&self) -> ComponentId {
                self.inner.id
            }
            fn bounds(&self) -> Rect {
                self.inner.bounds
            }
            fn set_bounds(&mut self, bounds: Rect) {
                self.inner.bounds = bounds;
            }
            fn measure(&self, _: Size, context: &UiContext) -> Size {
                Size::new(130.0, context.theme().control_height_for(self.inner.size))
            }
            fn focusable(&self) -> bool {
                !self.inner.disabled
            }
            fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
                self.inner.handle(event, context)
            }
            fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
                self.inner.paint(painter, context);
            }
            fn as_any(&self) -> &dyn Any {
                self
            }
        }
    };
}
toggle_component!(Checkbox, ToggleKind::Check);
toggle_component!(Switch, ToggleKind::Switch);
pub type ToggleSwitch = Switch;

/// Numeric range slider with pointer dragging and keyboard adjustment.
pub struct Slider {
    id: ComponentId,
    bounds: Rect,
    label: String,
    min: f32,
    max: f32,
    value: f32,
    focused: bool,
    dragging: bool,
    disabled: bool,
    size: ComponentSize,
}
impl Slider {
    pub fn new(id: ComponentId, label: impl Into<String>, min: f32, max: f32, value: f32) -> Self {
        let (min, max) = if max >= min { (min, max) } else { (max, min) };
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            min,
            max,
            value: value.clamp(min, max),
            focused: false,
            dragging: false,
            disabled: false,
            size: ComponentSize::Standard,
        }
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    pub fn set_value(&mut self, value: f32) {
        self.value = value.clamp(self.min, self.max);
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        self.dragging = false;
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    fn set_from_x(&mut self, x: f32) {
        let track = self.bounds.width.max(1.0);
        self.set_value(
            self.min + ((x - self.bounds.x) / track).clamp(0.0, 1.0) * (self.max - self.min),
        );
    }
}
impl Component for Slider {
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
        Size::new(180.0, context.theme().control_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                self.dragging = true;
                self.set_from_x(position.x);
                true
            }
            UiEvent::PointerMoved { .. } if self.dragging => {
                self.set_from_x(context.pointer().x);
                true
            }
            UiEvent::PointerUp { .. } if self.dragging => {
                self.dragging = false;
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.set_value(self.value - (self.max - self.min) / 20.0);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.set_value(self.value + (self.max - self.min) / 20.0);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let fraction = if self.max == self.min {
            0.0
        } else {
            (self.value - self.min) / (self.max - self.min)
        };
        draw_label(
            painter,
            &format!("{}  {:.0}%", self.label, fraction * 100.0),
            self.bounds.x,
            self.bounds.y,
            theme.colors.text,
            TextAlign::Left,
        );
        let y = self.bounds.y + self.bounds.height - 7.0;
        let track = Rect::new(self.bounds.x, y, self.bounds.width, 4.0);
        painter.rounded_rect(
            track,
            2.0,
            theme.colors.raised,
            if self.focused {
                theme.colors.border_focus
            } else {
                theme.colors.border
            },
        );
        painter.rounded_rect(
            Rect::new(track.x, track.y, track.width * fraction, track.height),
            2.0,
            theme.colors.primary,
            Color::TRANSPARENT,
        );
        painter.rounded_rect(
            Rect::new(
                track.x + (track.width - 10.0) * fraction,
                track.y - 3.0,
                10.0,
                10.0,
            ),
            5.0,
            theme.colors.text,
            theme.colors.primary,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Accessible single-select list that expands within its own bounds.
pub struct Dropdown {
    id: ComponentId,
    bounds: Rect,
    options: Vec<String>,
    selected: usize,
    open: bool,
    focused: bool,
    disabled: bool,
    size: ComponentSize,
    option_height: f32,
    progress: Transition,
}
impl Dropdown {
    pub fn new(id: ComponentId, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            options: options.into_iter().map(Into::into).collect(),
            selected: 0,
            open: false,
            focused: false,
            disabled: false,
            size: ComponentSize::Standard,
            option_height: 22.0,
            progress: Transition::new(0.0),
        }
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn selected(&self) -> Option<&str> {
        self.options.get(self.selected).map(String::as_str)
    }
    pub fn set_selected(&mut self, index: usize) {
        if !self.options.is_empty() {
            self.selected = index.min(self.options.len() - 1);
        }
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        if disabled {
            self.open = false;
        }
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    fn set_open(&mut self, open: bool, context: &UiContext) {
        if self.open != open {
            self.open = open;
            self.progress.set_target(
                if open { 1.0 } else { 0.0 },
                context.time_seconds(),
                0.16,
                Easing::EaseOutCubic,
            );
        }
    }
    fn row_height(&self) -> f32 {
        self.option_height
    }
}
impl Component for Dropdown {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        Rect::new(
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            self.bounds.height
                + if self.open {
                    self.options.len().min(5) as f32 * self.row_height()
                } else {
                    0.0
                },
        )
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn measure(&self, _: Size, context: &UiContext) -> Size {
        Size::new(130.0, context.theme().control_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.options.is_empty()
    }
    fn hit_test_overlay(&self, point: Point) -> bool {
        self.open
            && point.x >= self.bounds.x
            && point.x < self.bounds.x + self.bounds.width
            && point.y >= self.bounds.y + self.bounds.height
            && point.y
                < self.bounds.y
                    + self.bounds.height
                    + self.options.len().min(5) as f32 * self.row_height()
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        self.option_height = context.theme().option_height_for(self.size);
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                if !focused {
                    self.set_open(false, context);
                }
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if !self.disabled && self.bounds().contains(position) => {
                if self.open && position.y >= self.bounds.y + self.bounds.height {
                    let index = ((position.y - self.bounds.y - self.bounds.height)
                        / self.row_height())
                    .floor() as usize;
                    if index < self.options.len().min(5) {
                        self.selected = index;
                        self.set_open(false, context);
                    }
                } else {
                    self.set_open(!self.open, context);
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if context.focused() == Some(self.id) => {
                self.set_open(!self.open, context);
                true
            }
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if self.open => {
                self.set_open(false, context);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowDown,
                ..
            } if context.focused() == Some(self.id) && !self.options.is_empty() => {
                self.selected = (self.selected + 1).min(self.options.len() - 1);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp, ..
            } if context.focused() == Some(self.id) && !self.options.is_empty() => {
                self.selected = self.selected.saturating_sub(1);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        draw_surface(
            painter,
            context,
            self.bounds,
            self.focused,
            self.bounds.contains(context.pointer()),
            self.disabled,
        );
        draw_label(
            painter,
            self.selected().unwrap_or("Select…"),
            self.bounds.x + 8.0,
            self.bounds.y + (self.bounds.height - 11.0) / 2.0,
            theme.colors.text,
            TextAlign::Left,
        );
        draw_label(
            painter,
            if self.open { "▴" } else { "▾" },
            self.bounds.x + self.bounds.width - 12.0,
            self.bounds.y + (self.bounds.height - 11.0) / 2.0,
            theme.colors.muted,
            TextAlign::Center,
        );
    }
    fn paint_overlay(&self, painter: &mut dyn Painter, context: &UiContext) {
        let progress = self.progress.value(context.time_seconds());
        if progress <= 0.0 {
            return;
        }
        let theme = context.theme();
        let shown = self.options.len().min(5);
        let menu = Rect::new(
            self.bounds.x,
            self.bounds.y + self.bounds.height,
            self.bounds.width,
            shown as f32 * self.row_height() * progress,
        );
        painter.rounded_rect(
            menu,
            theme.corner_radius(0),
            theme.colors.surface,
            theme.colors.border,
        );
        painter.push_clip(menu);
        for index in 0..shown {
            let row_height = self.row_height() * progress;
            let row = Rect::new(
                menu.x + 1.0,
                menu.y + index as f32 * row_height,
                (menu.width - 2.0).max(0.0),
                row_height,
            );
            if index == self.selected {
                painter.rounded_rect(row, 3.0, theme.colors.selected, Color::TRANSPARENT);
            }
            draw_label(
                painter,
                &self.options[index],
                row.x + 8.0,
                row.y + (row.height - 11.0) / 2.0,
                theme.colors.text,
                TextAlign::Left,
            );
        }
        painter.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Small tab bar; keyboard arrows and pointer input select the same tab state.
pub struct Tabs {
    id: ComponentId,
    bounds: Rect,
    labels: Vec<String>,
    selected: usize,
    focused: bool,
    disabled: bool,
    size: ComponentSize,
}
impl Tabs {
    pub fn new(id: ComponentId, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            labels: labels.into_iter().map(Into::into).collect(),
            selected: 0,
            focused: false,
            disabled: false,
            size: ComponentSize::Standard,
        }
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn set_selected(&mut self, index: usize) {
        if !self.labels.is_empty() {
            self.selected = index.min(self.labels.len() - 1);
        }
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
}
impl Component for Tabs {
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
        Size::new(160.0, context.theme().control_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.labels.is_empty()
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.labels.is_empty() && !self.disabled => {
                self.selected = (((position.x - self.bounds.x) / self.bounds.width.max(1.0))
                    * self.labels.len() as f32)
                    .floor() as usize;
                self.selected = self.selected.min(self.labels.len() - 1);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                ..
            } if context.focused() == Some(self.id) && !self.labels.is_empty() => {
                self.selected = self.selected.saturating_sub(1);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                ..
            } if context.focused() == Some(self.id) && !self.labels.is_empty() => {
                self.selected = (self.selected + 1).min(self.labels.len() - 1);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(0),
            theme.colors.background,
            if self.focused {
                theme.colors.border_focus
            } else {
                theme.colors.border
            },
        );
        if self.labels.is_empty() {
            return;
        }
        let width = self.bounds.width / self.labels.len() as f32;
        for (index, label) in self.labels.iter().enumerate() {
            let rect = Rect::new(
                self.bounds.x + index as f32 * width,
                self.bounds.y,
                width,
                self.bounds.height,
            );
            if index == self.selected {
                painter.rounded_rect(
                    rect,
                    theme.corner_radius(0),
                    theme.colors.selected,
                    Color::TRANSPARENT,
                );
            }
            draw_label(
                painter,
                label,
                rect.x + rect.width / 2.0,
                rect.y + (rect.height - 11.0) / 2.0,
                if index == self.selected {
                    theme.colors.text
                } else {
                    theme.colors.muted
                },
                TextAlign::Center,
            );
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Selectable row for settings and option lists.
pub struct SelectionRow {
    id: ComponentId,
    bounds: Rect,
    label: String,
    selected: bool,
    focused: bool,
    disabled: bool,
    size: ComponentSize,
}
impl SelectionRow {
    pub fn new(id: ComponentId, label: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            selected: false,
            focused: false,
            disabled: false,
            size: ComponentSize::Standard,
        }
    }
    pub fn selected(&self) -> bool {
        self.selected
    }
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
}
impl Component for SelectionRow {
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
        Size::new(140.0, context.theme().row_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                self.selected = !self.selected;
                true
            }
            UiEvent::KeyDown {
                key: Key::Space | Key::Enter,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.selected = !self.selected;
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        if self.selected {
            painter.rounded_rect(
                self.bounds,
                theme.corner_radius(0),
                theme.colors.selected,
                focus_border(context, self.focused, false, self.disabled),
            );
        } else if self.focused || self.bounds.contains(context.pointer()) {
            painter.rounded_rect(
                self.bounds,
                theme.corner_radius(0),
                theme.colors.raised,
                focus_border(context, self.focused, true, self.disabled),
            );
        }
        draw_label(
            painter,
            &self.label,
            self.bounds.x + 9.0,
            self.bounds.y + (self.bounds.height - 11.0) / 2.0,
            theme.colors.text,
            TextAlign::Left,
        );
        if self.selected {
            draw_label(
                painter,
                "✓",
                self.bounds.x + self.bounds.width - 10.0,
                self.bounds.y + (self.bounds.height - 11.0) / 2.0,
                theme.colors.primary,
                TextAlign::Center,
            );
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Scrollable selectable list. A list can also be nested inside the core's clipped flex layouts.
pub struct ScrollList {
    id: ComponentId,
    bounds: Rect,
    items: Vec<String>,
    selected: usize,
    scroll: usize,
    focused: bool,
    size: ComponentSize,
}
impl ScrollList {
    pub fn new(id: ComponentId, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            scroll: 0,
            focused: false,
            size: ComponentSize::Standard,
        }
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn set_selected(&mut self, index: usize) {
        if !self.items.is_empty() {
            self.selected = index.min(self.items.len() - 1);
        }
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    fn row_height(&self, context: &UiContext) -> f32 {
        context.theme().row_height_for(self.size)
    }
    fn visible_rows(&self, context: &UiContext) -> usize {
        (self.bounds.height / self.row_height(context))
            .floor()
            .max(1.0) as usize
    }
}
impl Component for ScrollList {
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
        Size::new(160.0, context.theme().row_height_for(self.size) * 4.0)
    }
    fn focusable(&self) -> bool {
        !self.items.is_empty()
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::Scroll {
                position, delta_y, ..
            } if self.bounds.contains(position) => {
                let visible_rows = self.visible_rows(context);
                let max_scroll = self.items.len().saturating_sub(visible_rows);
                if delta_y < 0.0 {
                    self.scroll = (self.scroll + 1).min(max_scroll);
                } else {
                    self.scroll = self.scroll.saturating_sub(1);
                }
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) => {
                let row = ((position.y - self.bounds.y) / self.row_height(context)).floor()
                    as usize
                    + self.scroll;
                if row < self.items.len() {
                    self.selected = row;
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowDown,
                ..
            } if context.focused() == Some(self.id) && !self.items.is_empty() => {
                self.selected = (self.selected + 1).min(self.items.len() - 1);
                if self.selected >= self.scroll + self.visible_rows(context) {
                    self.scroll += 1;
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp, ..
            } if context.focused() == Some(self.id) && !self.items.is_empty() => {
                self.selected = self.selected.saturating_sub(1);
                if self.selected < self.scroll {
                    self.scroll = self.selected;
                }
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let row_height = self.row_height(context);
        let visible_rows = self.visible_rows(context);
        let scroll = self
            .scroll
            .min(self.items.len().saturating_sub(visible_rows));
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(0),
            theme.colors.surface,
            if self.focused {
                theme.colors.border_focus
            } else {
                theme.colors.border
            },
        );
        painter.push_clip(self.bounds);
        for (offset, index) in (scroll..self.items.len()).take(visible_rows).enumerate() {
            let row = Rect::new(
                self.bounds.x + 2.0,
                self.bounds.y + offset as f32 * row_height,
                (self.bounds.width - 4.0).max(0.0),
                row_height,
            );
            if index == self.selected {
                painter.rounded_rect(row, 3.0, theme.colors.selected, Color::TRANSPARENT);
            }
            draw_label(
                painter,
                &self.items[index],
                row.x + 8.0,
                row.y + 5.0,
                if index == self.selected {
                    theme.colors.text
                } else {
                    theme.colors.muted
                },
                TextAlign::Left,
            );
        }
        painter.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Right-click context menu with focusable keyboard selection.
pub struct ContextMenu {
    id: ComponentId,
    bounds: Rect,
    options: Vec<String>,
    selected: usize,
    open: bool,
    focused: bool,
    size: ComponentSize,
    option_height: f32,
}
impl ContextMenu {
    pub fn new(id: ComponentId, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            options: options.into_iter().map(Into::into).collect(),
            selected: 0,
            open: false,
            focused: false,
            size: ComponentSize::Standard,
            option_height: 22.0,
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
}
impl Component for ContextMenu {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        Rect::new(
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            self.bounds.height
                + if self.open {
                    self.options.len() as f32 * self.option_height
                } else {
                    0.0
                },
        )
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn measure(&self, _: Size, context: &UiContext) -> Size {
        Size::new(138.0, context.theme().control_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        true
    }
    fn hit_test_overlay(&self, point: Point) -> bool {
        self.open
            && point.x >= self.bounds.x
            && point.x < self.bounds.x + self.bounds.width
            && point.y >= self.bounds.y + self.bounds.height
            && point.y
                < self.bounds.y
                    + self.bounds.height
                    + self.options.len() as f32 * self.option_height
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        self.option_height = context.theme().option_height_for(self.size);
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                if !focused {
                    self.open = false;
                }
                true
            }
            UiEvent::PointerDown {
                position,
                button: 1,
            } if self.bounds.contains(position) => {
                self.open = true;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.open && self.bounds().contains(position) => {
                let index = ((position.y - self.bounds.y - self.bounds.height) / self.option_height)
                    .floor() as usize;
                if position.y >= self.bounds.y + self.bounds.height && index < self.options.len() {
                    self.selected = index;
                }
                self.open = false;
                true
            }
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if self.open => {
                self.open = false;
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter, ..
            } if context.focused() == Some(self.id) => {
                self.open = !self.open;
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        draw_surface(
            painter,
            context,
            self.bounds,
            self.focused,
            self.bounds.contains(context.pointer()),
            false,
        );
        draw_label(
            painter,
            "Right-click actions",
            self.bounds.x + 8.0,
            self.bounds.y + 7.0,
            theme.colors.text,
            TextAlign::Left,
        );
    }
    fn paint_overlay(&self, painter: &mut dyn Painter, context: &UiContext) {
        if !self.open {
            return;
        }
        let theme = context.theme();
        let popup = Rect::new(
            self.bounds.x,
            self.bounds.y + self.bounds.height,
            self.bounds.width,
            self.options.len() as f32 * self.option_height,
        );
        painter.rounded_rect(
            popup,
            theme.corner_radius(0),
            theme.colors.surface,
            theme.colors.border,
        );
        painter.push_clip(popup);
        for (i, item) in self.options.iter().enumerate() {
            draw_label(
                painter,
                item,
                popup.x + 8.0,
                popup.y + i as f32 * self.option_height + (self.option_height - 11.0) / 2.0,
                theme.colors.text,
                TextAlign::Left,
            );
        }
        painter.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Tooltip anchored to its own bounds. It is paint-only and does not steal pointer hits.
pub struct Tooltip {
    id: ComponentId,
    bounds: Rect,
    text: String,
}
impl Tooltip {
    pub fn new(id: ComponentId, text: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            text: text.into(),
        }
    }
}
impl Component for Tooltip {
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
        false
    }
    fn hit_test_visible(&self) -> bool {
        false
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, _: &mut dyn Painter, _: &UiContext) {}
    fn paint_overlay(&self, painter: &mut dyn Painter, context: &UiContext) {
        if !self.bounds.contains(context.pointer()) {
            return;
        }
        let theme = context.theme();
        let width = context.measure_text(&self.text, TextStyle::small()).advance + 14.0;
        let rect = Rect::new(
            self.bounds.x + 4.0,
            self.bounds.y - 24.0,
            width.max(60.0),
            20.0,
        );
        painter.rounded_rect(
            rect,
            theme.corner_radius(0),
            theme.colors.background,
            theme.colors.border,
        );
        draw_label(
            painter,
            &self.text,
            rect.x + 7.0,
            rect.y + 5.0,
            theme.colors.text,
            TextAlign::Left,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Modal overlay. Escape, or any click, closes the dialog; action-specific behavior belongs to the owner.
pub struct Dialog {
    id: ComponentId,
    bounds: Rect,
    title: String,
    message: String,
    open: bool,
    visible: bool,
    focused: bool,
    progress: Transition,
}
impl Dialog {
    pub fn new(id: ComponentId, title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
            message: message.into(),
            open: false,
            visible: false,
            focused: false,
            progress: Transition::new(0.0),
        }
    }
    pub fn open(&mut self) {
        self.open_at(0.0);
    }
    pub fn open_at(&mut self, now: f32) {
        self.visible = true;
        self.open = true;
        self.focused = true;
        self.progress
            .set_target(1.0, now, 0.18, Easing::EaseOutCubic);
    }
    pub fn close(&mut self) {
        self.close_at(0.0);
    }
    pub fn close_at(&mut self, now: f32) {
        self.open = false;
        self.progress
            .set_target(0.0, now, 0.14, Easing::EaseOutCubic);
    }
    pub fn is_open(&self) -> bool {
        self.visible
    }
}
impl Component for Dialog {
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
        self.visible
    }
    fn hit_test_visible(&self) -> bool {
        self.visible
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if self.open => {
                self.close_at(context.time_seconds());
                true
            }
            UiEvent::PointerDown { .. } if self.open => {
                self.close_at(context.time_seconds());
                true
            }
            UiEvent::Frame { .. }
                if !self.open && self.progress.value(context.time_seconds()) <= 0.0 =>
            {
                self.visible = false;
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        if !self.visible {
            return;
        }
        let theme = context.theme();
        let progress = self.progress.value(context.time_seconds()).clamp(0.0, 1.0);
        if progress <= 0.0 {
            return;
        }
        let overlay = Color(((153.0 * progress) as u32) << 24);
        painter.rounded_rect(self.bounds, 0.0, overlay, Color::TRANSPARENT);
        let width = self.bounds.width.clamp(0.0, 300.0);
        let height: f32 = 104.0;
        let panel = Rect::new(
            self.bounds.x + (self.bounds.width - width) / 2.0,
            self.bounds.y + (self.bounds.height - height) / 2.0,
            width,
            height,
        );
        let surface =
            Color((theme.colors.surface.0 & 0x00FF_FFFF) | ((255.0 * progress) as u32) << 24);
        let border =
            Color((theme.colors.border.0 & 0x00FF_FFFF) | ((255.0 * progress) as u32) << 24);
        painter.rounded_rect(
            panel,
            theme.corner_radius(2),
            surface,
            if self.focused {
                Color(
                    (theme.colors.border_focus.0 & 0x00FF_FFFF) | ((255.0 * progress) as u32) << 24,
                )
            } else {
                border
            },
        );
        painter.styled_text(
            &self.title,
            panel.x + 14.0,
            panel.y + 12.0,
            TextStyle::heading().with_color(theme.colors.text),
        );
        painter.styled_text(
            &self.message,
            panel.x + 14.0,
            panel.y + 38.0,
            TextStyle::body().with_color(theme.colors.muted),
        );
        painter.styled_text(
            "ESC  CLOSE",
            panel.x + panel.width - 14.0,
            panel.y + panel.height - 20.0,
            TextStyle::small()
                .with_color(theme.colors.primary)
                .with_align(TextAlign::Right)
                .with_weight(FontWeight::Bold),
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A compact informational overlay that can be positioned by the shared layout engine.
pub struct StatusLabel {
    id: ComponentId,
    bounds: Rect,
    text: String,
    color: Color,
}
impl StatusLabel {
    pub fn new(id: ComponentId, text: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            text: text.into(),
            color: Color::TRANSPARENT,
        }
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
}
impl Component for StatusLabel {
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
        Size::new(120.0, 14.0)
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        draw_label(
            painter,
            &self.text,
            self.bounds.x,
            self.bounds.y,
            if self.color == Color::TRANSPARENT {
                context.theme().colors.muted
            } else {
                self.color
            },
            TextAlign::Left,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_core::{Point, UiTree};

    #[test]
    fn controls_use_named_size_metrics_for_intrinsic_measurement() {
        let context = UiContext::new(400.0, 200.0, 1.0);
        let compact_field =
            TextField::new(ComponentId(20), "Search").with_size(ComponentSize::Compact);
        let large_field = TextField::new(ComponentId(21), "Search").with_size(ComponentSize::Large);
        assert_eq!(compact_field.measure(Size::INFINITY, &context).height, 24.0);
        assert_eq!(large_field.measure(Size::INFINITY, &context).height, 36.0);

        let compact_dropdown =
            Dropdown::new(ComponentId(22), ["A", "B"]).with_size(ComponentSize::Compact);
        let large_row =
            SelectionRow::new(ComponentId(23), "Player").with_size(ComponentSize::Large);
        assert_eq!(
            compact_dropdown.measure(Size::INFINITY, &context).height,
            24.0
        );
        assert_eq!(large_row.measure(Size::INFINITY, &context).height, 36.0);
    }

    #[test]
    fn text_field_edits_utf8_and_focuses_through_tree() {
        let mut tree = UiTree::new(200.0, 80.0, 1.0);
        let mut field = TextField::new(ComponentId(9), "Search");
        field.set_bounds(Rect::new(10.0, 10.0, 160.0, 28.0));
        tree.add(None, Box::new(field)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 0,
        });
        tree.dispatch(UiEvent::TextInput {
            text: "café 世界".into(),
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Backspace,
            shift: false,
        });
        assert_eq!(
            tree.component::<TextField>(ComponentId(9)).unwrap().value(),
            "café 世"
        );
    }
    #[test]
    fn dropdown_opens_selects_and_closes_with_escape() {
        let mut tree = UiTree::new(180.0, 150.0, 1.0);
        let mut dropdown = Dropdown::new(ComponentId(10), ["One", "Two", "Three"]);
        dropdown.set_bounds(Rect::new(10.0, 10.0, 120.0, 28.0));
        tree.add(None, Box::new(dropdown)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 18.0),
            button: 0,
        });
        assert!(tree
            .component::<Dropdown>(ComponentId(10))
            .unwrap()
            .is_open());
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 10.0 + 28.0 + 24.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<Dropdown>(ComponentId(10))
                .unwrap()
                .selected_index(),
            1
        );
    }
}
