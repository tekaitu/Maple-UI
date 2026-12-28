use std::any::Any;

use maple_ui_core::{
    AccessibilityNode, AccessibilityRole, Color, Component, ComponentId, ComponentSize, Easing,
    FontWeight, GradientAxis, GradientStop, Key, Modifiers, Painter, Point, Rect, Size, TextAlign,
    TextStyle, ThemePalette, Transition, UiContext, UiEvent,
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
pub(crate) fn draw_surface(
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
pub(crate) fn draw_label(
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

const ICON_CHECK: u32 = 20;
const ICON_CHEVRON_DOWN: u32 = 104;
const ICON_CHEVRON_UP: u32 = 105;

/// The arrow at the right end of a field that opens a list. An icon, because fonts draw such characters in very different sizes.
pub(crate) fn draw_list_arrow(painter: &mut dyn Painter, field: Rect, open: bool, color: Color) {
    painter.icon(
        if open {
            ICON_CHEVRON_UP
        } else {
            ICON_CHEVRON_DOWN
        },
        Rect::new(
            field.x + field.width - 17.0,
            field.y + (field.height - 10.0) / 2.0,
            10.0,
            10.0,
        ),
        color,
    );
}

/// The mark of something chosen, `extent` wide around `center`.
pub(crate) fn draw_check(painter: &mut dyn Painter, center: Point, extent: f32, color: Color) {
    painter.icon(
        ICON_CHECK,
        Rect::new(
            center.x - extent / 2.0,
            center.y - extent / 2.0,
            extent,
            extent,
        ),
        color,
    );
}

pub(crate) fn mix_color(a: Color, b: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let mut result = 0u32;
    for shift in [0, 8, 16, 24] {
        let from = ((a.0 >> shift) & 0xFF) as f32;
        let to = ((b.0 >> shift) & 0xFF) as f32;
        result |= ((from + (to - from) * amount).round() as u32) << shift;
    }
    Color(result)
}

pub(crate) fn fade_color(color: Color, opacity: f32) -> Color {
    let alpha = (((color.0 >> 24) & 0xFF) as f32 * opacity.clamp(0.0, 1.0)).round() as u32;
    Color((color.0 & 0x00FF_FFFF) | (alpha << 24))
}

/// Places a popup beside its anchor, flipping above when that side has more room and clamping
/// the result to the logical viewport. Rendering and hit testing share this geometry.
pub(crate) fn place_popup(anchor: Rect, desired_height: f32, viewport: Size) -> Rect {
    let margin = 5.0;
    let gap = 3.0;
    let width = anchor.width.min((viewport.width - margin * 2.0).max(0.0));
    let x = anchor
        .x
        .clamp(margin, (viewport.width - width - margin).max(margin));
    let below = (viewport.height - margin - anchor.y - anchor.height - gap).max(0.0);
    let above = (anchor.y - margin - gap).max(0.0);
    let use_above = desired_height > below && above > below;
    let available = if use_above { above } else { below };
    let height = desired_height.min(available);
    let y = if use_above {
        (anchor.y - gap - height).max(margin)
    } else {
        (anchor.y + anchor.height + gap).min(viewport.height - margin - height)
    };
    Rect::new(x, y, width, height)
}

pub(crate) fn ellipsize_text(
    text: &str,
    max_width: f32,
    style: TextStyle,
    context: &UiContext,
) -> String {
    let ellipsis = "…";
    if context.measure_text(text, style).advance <= max_width {
        return text.to_owned();
    }
    let mut fitted = text.to_owned();
    while !fitted.is_empty()
        && context
            .measure_text(&format!("{fitted}{ellipsis}"), style)
            .advance
            > max_width
    {
        fitted.pop();
    }
    format!("{fitted}{ellipsis}")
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
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
    anchor: usize,
    preedit: String,
    preedit_cursor: usize,
    max_chars: Option<usize>,
    focused: bool,
    hovered: bool,
    disabled: bool,
    search: bool,
    search_icon: Option<u32>,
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
            anchor: 0,
            preedit: String::new(),
            preedit_cursor: 0,
            max_chars: None,
            focused: false,
            hovered: false,
            disabled: false,
            search: false,
            search_icon: None,
            size: ComponentSize::Standard,
            scroll_x: 0.0,
        }
    }
    /// Uses a host icon for the magnifier of a search field instead of the text symbol.
    pub fn with_search_icon(mut self, icon: u32) -> Self {
        self.search_icon = Some(icon);
        self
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
    pub fn cursor_byte_index(&self) -> usize {
        self.cursor
    }
    pub fn set_value(&mut self, value: impl Into<String>) {
        let value = value.into();
        self.value = self.truncate_to_limit(&value);
        self.cursor = self.value.len();
        self.anchor = self.cursor;
        self.preedit.clear();
        self.preedit_cursor = 0;
    }
    pub fn with_max_chars(mut self, max_chars: usize) -> Self {
        self.max_chars = Some(max_chars);
        let value = std::mem::take(&mut self.value);
        self.set_value(value);
        self
    }
    pub fn set_max_chars(&mut self, max_chars: Option<usize>) {
        self.max_chars = max_chars;
        let value = std::mem::take(&mut self.value);
        self.set_value(value);
    }
    pub fn selection(&self) -> Option<std::ops::Range<usize>> {
        (self.cursor != self.anchor)
            .then(|| self.cursor.min(self.anchor)..self.cursor.max(self.anchor))
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
    pub fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
        self.anchor = 0;
        self.scroll_x = 0.0;
    }
    fn truncate_to_limit(&self, value: &str) -> String {
        self.max_chars.map_or_else(
            || value.to_owned(),
            |limit| value.chars().take(limit).collect(),
        )
    }
    fn delete_selection(&mut self) -> bool {
        let Some(range) = self.selection() else {
            return false;
        };
        self.value.replace_range(range.clone(), "");
        self.cursor = range.start;
        self.anchor = range.start;
        true
    }
    fn insert_text(&mut self, text: &str) {
        self.preedit.clear();
        self.preedit_cursor = 0;
        if text.chars().any(char::is_control) {
            return;
        }
        self.delete_selection();
        let remaining = self.max_chars.map_or(usize::MAX, |limit| {
            limit.saturating_sub(self.value.chars().count())
        });
        if remaining > 0 {
            let insert: String = text.chars().take(remaining).collect();
            self.value.insert_str(self.cursor, &insert);
            self.cursor += insert.len();
            self.anchor = self.cursor;
        }
    }
    fn set_preedit(&mut self, text: String, cursor: usize) {
        self.preedit = text.chars().filter(|ch| !ch.is_control()).collect();
        self.preedit_cursor = self
            .preedit
            .char_indices()
            .nth(cursor.min(self.preedit.chars().count()))
            .map_or(self.preedit.len(), |(index, _)| index);
    }
    fn prefix(&self) -> &str {
        &self.value[..self.cursor.min(self.value.len())]
    }
    fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let previous = self.value[..self.cursor]
            .char_indices()
            .last()
            .map_or(0, |(index, _)| index);
        self.value.replace_range(previous..self.cursor, "");
        self.cursor = previous;
        self.anchor = previous;
    }
    fn delete(&mut self) {
        if self.delete_selection() {
            return;
        }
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
    fn cursor_at_x(&self, position_x: f32, context: &UiContext) -> usize {
        if self.value.is_empty() {
            return 0;
        }
        let local_x = (position_x - self.bounds.x - 8.0).max(0.0);
        let mut boundaries: Vec<usize> =
            self.value.char_indices().map(|(index, _)| index).collect();
        boundaries.push(self.value.len());
        let mut low = 0;
        let mut high = boundaries.len();
        while low < high {
            let middle = low + (high - low) / 2;
            let width = context
                .measure_text(&self.value[..boundaries[middle]], TextStyle::body())
                .advance;
            if width < local_x {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if low == 0 {
            return 0;
        }
        if low >= boundaries.len() {
            return self.value.len();
        }
        let before = boundaries[low - 1];
        let after = boundaries[low];
        let before_width = context
            .measure_text(&self.value[..before], TextStyle::body())
            .advance;
        let after_width = context
            .measure_text(&self.value[..after], TextStyle::body())
            .advance;
        if local_x - before_width <= after_width - local_x {
            before
        } else {
            after
        }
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
    fn selected_text(&self) -> Option<String> {
        self.focused.then(|| {
            self.selection()
                .map_or_else(String::new, |range| self.value[range].to_owned())
        })
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::TextField,
            label: self.placeholder.clone(),
            value: Some(self.value.clone()),
            hint: self
                .focused
                .then(|| "Use arrow keys to move the cursor".into()),
            enabled: !self.disabled,
            selected: false,
            expanded: false,
        })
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
                self.cursor = self.cursor_at_x(position.x, context);
                self.anchor = self.cursor;
                true
            }
            UiEvent::FocusChanged { focused } => {
                self.focused = focused && !self.disabled;
                true
            }
            UiEvent::TextInput { text } if self.focused && !self.disabled => {
                self.insert_text(&text);
                true
            }
            UiEvent::CompositionUpdate { text, cursor } if self.focused && !self.disabled => {
                self.set_preedit(text, cursor);
                true
            }
            UiEvent::CompositionCommit { text } if self.focused && !self.disabled => {
                self.insert_text(&text);
                true
            }
            UiEvent::CompositionCancel if self.focused => {
                self.preedit.clear();
                self.preedit_cursor = 0;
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
            UiEvent::KeyDown { key: Key::Cut, .. } if self.focused && !self.disabled => {
                self.delete_selection();
                true
            }
            UiEvent::KeyDownWithModifiers {
                key: Key::Other(65),
                modifiers: Modifiers { control: true, .. },
            }
            | UiEvent::KeyDownWithModifiers {
                key: Key::Other(65),
                modifiers: Modifiers { meta: true, .. },
            } if self.focused && !self.disabled => {
                self.anchor = 0;
                self.cursor = self.value.len();
                self.preedit.clear();
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                shift,
            } if self.focused && !self.disabled => {
                if !shift && self.selection().is_some() {
                    self.cursor = self.selection().unwrap().start;
                    self.anchor = self.cursor;
                } else {
                    self.cursor = self.value[..self.cursor]
                        .char_indices()
                        .last()
                        .map_or(0, |(index, _)| index);
                    if !shift {
                        self.anchor = self.cursor;
                    }
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                shift,
            } if self.focused && !self.disabled => {
                if !shift && self.selection().is_some() {
                    self.cursor = self.selection().unwrap().end;
                    self.anchor = self.cursor;
                } else {
                    if self.cursor < self.value.len() {
                        self.cursor += self.value[self.cursor..]
                            .chars()
                            .next()
                            .map_or(0, char::len_utf8);
                    }
                    if !shift {
                        self.anchor = self.cursor;
                    }
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Home,
                shift,
            } if self.focused && !self.disabled => {
                self.cursor = 0;
                if !shift {
                    self.anchor = self.cursor;
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::End,
                shift,
            } if self.focused && !self.disabled => {
                self.cursor = self.value.len();
                if !shift {
                    self.anchor = self.cursor;
                }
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
        if let (true, Some(icon)) = (self.search, self.search_icon) {
            const SIZE: f32 = 9.0;
            painter.icon(
                icon,
                Rect::new(
                    self.bounds.x + 7.0,
                    self.bounds.y + (self.bounds.height - SIZE) / 2.0,
                    SIZE,
                    SIZE,
                ),
                context.theme().colors.muted,
            );
        } else if self.search {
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
        let baseline = self.bounds.y + (self.bounds.height - 11.0) / 2.0;
        let text_color = if self.value.is_empty() {
            context.theme().colors.muted
        } else {
            context.theme().colors.text
        };
        if self.preedit.is_empty() {
            draw_label(
                painter,
                shown,
                left - scroll_x,
                baseline,
                text_color,
                TextAlign::Left,
            );
        } else {
            painter.styled_text(
                self.prefix(),
                left - scroll_x,
                baseline,
                TextStyle::body().with_color(text_color),
            );
            let prefix_x = left + prefix_width - scroll_x;
            let preedit_width = context
                .measure_text(&self.preedit, TextStyle::body())
                .advance;
            painter.styled_text(
                &self.preedit,
                prefix_x,
                baseline,
                TextStyle::body().with_color(text_color),
            );
            painter.styled_text(
                &self.value[self.cursor..],
                prefix_x + preedit_width,
                baseline,
                TextStyle::body().with_color(text_color),
            );
        }
        if let Some(selection) = self.selection() {
            let before_width = context
                .measure_text(&self.value[..selection.start], TextStyle::body())
                .advance;
            let selected_width = context
                .measure_text(&self.value[selection.clone()], TextStyle::body())
                .advance;
            painter.rounded_rect(
                Rect::new(
                    left + before_width - scroll_x,
                    self.bounds.y + 5.0,
                    selected_width,
                    (self.bounds.height - 10.0).max(4.0),
                ),
                2.0,
                context.theme().colors.selected,
                Color::TRANSPARENT,
            );
            painter.styled_text(
                &self.value[selection],
                left + before_width - scroll_x,
                self.bounds.y + (self.bounds.height - 11.0) / 2.0,
                TextStyle::body().with_color(context.theme().colors.text),
            );
        }
        let composition_caret = if self.preedit.is_empty() {
            None
        } else {
            let x = left + prefix_width - scroll_x;
            painter.styled_text(
                &self.preedit,
                x,
                self.bounds.y + (self.bounds.height - 11.0) / 2.0,
                TextStyle::body().with_color(context.theme().colors.text),
            );
            let composition_width = context
                .measure_text(&self.preedit, TextStyle::body())
                .advance;
            painter.rounded_rect(
                Rect::new(
                    x,
                    self.bounds.y + self.bounds.height - 6.0,
                    composition_width,
                    1.0,
                ),
                0.5,
                context.theme().colors.primary,
                Color::TRANSPARENT,
            );
            Some(
                x + context
                    .measure_text(&self.preedit[..self.preedit_cursor], TextStyle::body())
                    .advance,
            )
        };
        if self.focused && (context.time_seconds() % 1.0) < 0.55 {
            let caret_x = composition_caret.unwrap_or(left + prefix_width - scroll_x);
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
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
/// The filled part of a control: pale while nothing can be changed, so that it does not look like a choice.
fn fill_color(colors: &ThemePalette, disabled: bool) -> Color {
    if disabled {
        mix_color(colors.raised, colors.primary, 0.35)
    } else {
        colors.primary
    }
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
    label_hidden: bool,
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
            label_hidden: false,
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
                        context.transition(0.13),
                        Easing::EaseOutCubic,
                    );
                }
                true
            }
            UiEvent::PointerCancelled { button: 0 } if self.pressed => {
                self.pressed = false;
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
                    context.transition(0.13),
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
        let on = fill_color(&theme.colors, self.disabled);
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
                    mix_color(theme.colors.raised, on, progress),
                    border,
                );
                if self.checked {
                    let center = Point::new(box_rect.x + 8.0, box_rect.y + 8.0);
                    draw_check(painter, center, 12.0, Color(0xFFFFFFFF));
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
                    mix_color(theme.colors.raised, on, progress),
                    border,
                );
                let knob_x = track.x + 2.0 + 14.0 * progress;
                painter.rounded_rect(
                    Rect::new(knob_x, track.y + 2.0, 12.0, 12.0),
                    6.0,
                    // White would disappear on the pale track of a light theme.
                    mix_color(theme.colors.muted, Color(0xFFF5F5F5), progress),
                    Color::TRANSPARENT,
                );
                if self.label_hidden {
                    return;
                }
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
            /// Keeps the label for narration only, where a row already shows it.
            pub fn with_hidden_label(mut self) -> Self {
                self.inner.label_hidden = true;
                self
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
            fn accessibility(&self) -> Option<AccessibilityNode> {
                Some(AccessibilityNode {
                    id: self.inner.id,
                    role: if self.inner.kind == ToggleKind::Check {
                        AccessibilityRole::Checkbox
                    } else {
                        AccessibilityRole::Switch
                    },
                    label: self.inner.label.clone(),
                    value: Some(if self.inner.checked { "On" } else { "Off" }.into()),
                    hint: None,
                    enabled: !self.inner.disabled,
                    selected: self.inner.checked,
                    expanded: false,
                })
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
            fn as_any_mut(&mut self) -> &mut dyn Any {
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
    step: Option<f32>,
    unit: Option<String>,
    label_hidden: bool,
}
impl Slider {
    pub fn new(id: ComponentId, label: impl Into<String>, min: f32, max: f32, value: f32) -> Self {
        let min = if min.is_finite() { min } else { 0.0 };
        let max = if max.is_finite() { max } else { min };
        let (min, max) = if max >= min { (min, max) } else { (max, min) };
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            min,
            max,
            value: if value.is_finite() {
                value.clamp(min, max)
            } else {
                min
            },
            focused: false,
            dragging: false,
            disabled: false,
            size: ComponentSize::Standard,
            step: None,
            unit: None,
            label_hidden: false,
        }
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    pub fn set_value(&mut self, value: f32) {
        if !value.is_finite() {
            return;
        }
        let value = if let Some(step) = self.step {
            self.min + ((value - self.min) / step).round() * step
        } else {
            value
        };
        self.value = value.clamp(self.min, self.max);
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        // Hosts repeat this with every value they send back, also in the middle of a drag.
        self.dragging &= !disabled;
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    pub fn with_step(mut self, step: f32) -> Self {
        self.step = (step.is_finite() && step > 0.0).then_some(step);
        self.set_value(self.value);
        self
    }
    /// Shows the value itself followed by this unit, instead of how far along the track it is.
    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }
    /// Keeps the label for narration only, where a row already shows it.
    pub fn with_hidden_label(mut self) -> Self {
        self.label_hidden = true;
        self
    }
    pub fn step(&self) -> Option<f32> {
        self.step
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
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Slider,
            label: self.label.clone(),
            value: Some(format!(
                "{}{}",
                (self.value * 100.0).round() / 100.0,
                self.unit.as_deref().unwrap_or_default()
            )),
            hint: Some("Use the left and right arrow keys to change the value".into()),
            enabled: !self.disabled,
            selected: false,
            expanded: false,
        })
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
            UiEvent::PointerCancelled { .. } if self.dragging => {
                self.dragging = false;
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                shift,
            } if context.focused() == Some(self.id) && !self.disabled => {
                let step = self
                    .step
                    .unwrap_or((self.max - self.min) / if shift { 10.0 } else { 100.0 });
                self.set_value(self.value - step);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                shift,
            } if context.focused() == Some(self.id) && !self.disabled => {
                let step = self
                    .step
                    .unwrap_or((self.max - self.min) / if shift { 10.0 } else { 100.0 });
                self.set_value(self.value + step);
                true
            }
            UiEvent::KeyDown { key: Key::Home, .. }
                if context.focused() == Some(self.id) && !self.disabled =>
            {
                self.set_value(self.min);
                true
            }
            UiEvent::KeyDown { key: Key::End, .. }
                if context.focused() == Some(self.id) && !self.disabled =>
            {
                self.set_value(self.max);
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
        let mut percent_buffer = [0; 3];
        let number;
        let shown = if let Some(unit) = &self.unit {
            number = format!("{}{unit}", (self.value * 100.0).round() / 100.0);
            &number
        } else {
            percent_text(fraction, &mut percent_buffer)
        };
        painter.push_clip(Rect::new(
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            (self.bounds.height - 3.0).max(0.0),
        ));
        if !self.label_hidden {
            painter.styled_text(
                &self.label,
                self.bounds.x,
                self.bounds.y,
                TextStyle::body().with_color(if self.disabled {
                    theme.colors.muted
                } else {
                    theme.colors.text
                }),
            );
        }
        painter.styled_text(
            shown,
            self.bounds.x + self.bounds.width,
            self.bounds.y,
            TextStyle::body()
                .with_color(theme.colors.muted)
                .with_align(TextAlign::Right),
        );
        painter.pop_clip();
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
            fill_color(&theme.colors, self.disabled),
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
            if self.disabled {
                theme.colors.muted
            } else {
                theme.colors.text
            },
            fill_color(&theme.colors, self.disabled),
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn percent_text(value: f32, buffer: &mut [u8; 3]) -> &str {
    let percent = (value.clamp(0.0, 1.0) * 100.0).round() as u32;
    let length = if percent >= 100 {
        buffer.copy_from_slice(b"100");
        3
    } else if percent >= 10 {
        buffer[0] = b'0' + (percent / 10) as u8;
        buffer[1] = b'0' + (percent % 10) as u8;
        2
    } else {
        buffer[0] = b'0' + percent as u8;
        1
    };
    std::str::from_utf8(&buffer[..length]).expect("percent digits are ASCII")
}

/// Accessible single-select list that expands within its own bounds.
pub struct Dropdown {
    id: ComponentId,
    bounds: Rect,
    options: Vec<String>,
    selected: usize,
    /// First option shown while open.
    scroll: usize,
    open: bool,
    focused: bool,
    disabled: bool,
    size: ComponentSize,
    option_height: f32,
    progress: Transition,
    label: String,
}
impl Dropdown {
    const MAX_ROWS: usize = 6;
    pub fn new(id: ComponentId, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            options: options.into_iter().map(Into::into).collect(),
            selected: 0,
            scroll: 0,
            open: false,
            focused: false,
            disabled: false,
            size: ComponentSize::Standard,
            option_height: 22.0,
            progress: Transition::new(0.0),
            label: "Selection".into(),
        }
    }
    /// What the choice is about, for narration.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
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
            self.scroll = self.scroll.min(self.selected);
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
            self.show_selected(context);
            self.progress.set_target(
                if open { 1.0 } else { 0.0 },
                context.time_seconds(),
                context.transition(0.16),
                Easing::EaseOutCubic,
            );
        }
    }
    fn show_selected(&mut self, context: &UiContext) {
        let rows = self.popup_rows(context).max(1);
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + rows {
            self.scroll = self.selected + 1 - rows;
        }
        self.scroll = self.scroll.min(self.options.len().saturating_sub(rows));
    }
    fn row_height(&self) -> f32 {
        self.option_height
    }
    fn popup(&self, context: &UiContext) -> Rect {
        place_popup(
            self.bounds,
            self.options.len().min(Self::MAX_ROWS) as f32 * self.row_height(),
            context.viewport(),
        )
    }
    fn popup_rows(&self, context: &UiContext) -> usize {
        ((self.popup(context).height / self.row_height()).floor() as usize).min(self.options.len())
    }
}
impl Component for Dropdown {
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
        Size::new(130.0, context.theme().control_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.options.is_empty()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::List,
            label: self.label.clone(),
            value: self.selected().map(str::to_owned),
            hint: Some("Use arrow keys to change the selection".into()),
            enabled: !self.disabled,
            selected: false,
            expanded: self.open,
        })
    }
    fn hit_test_overlay(&self, point: Point, context: &UiContext) -> bool {
        self.open && self.popup(context).contains(point)
    }
    fn dismiss_overlay(&mut self, point: Point, context: &UiContext) -> bool {
        if self.open && !self.popup(context).contains(point) && !self.bounds.contains(point) {
            self.set_open(false, context);
            true
        } else {
            false
        }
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
            } if !self.disabled && self.bounds.contains(position) => {
                self.set_open(!self.open, context);
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.open && self.popup(context).contains(position) => {
                let popup = self.popup(context);
                let rows = self.popup_rows(context);
                let row_height = popup.height / rows.max(1) as f32;
                let index = ((position.y - popup.y) / row_height).floor() as usize;
                if index < rows {
                    self.selected = self.scroll + index;
                    self.set_open(false, context);
                }
                true
            }
            UiEvent::Scroll {
                position, delta_y, ..
            } if self.open && self.popup(context).contains(position) => {
                let last = self.options.len().saturating_sub(self.popup_rows(context));
                self.scroll = if delta_y < 0.0 {
                    (self.scroll + 1).min(last)
                } else {
                    self.scroll.saturating_sub(1)
                };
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
                self.show_selected(context);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp, ..
            } if context.focused() == Some(self.id) && !self.options.is_empty() => {
                self.selected = self.selected.saturating_sub(1);
                self.show_selected(context);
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
        draw_list_arrow(painter, self.bounds, self.open, theme.colors.muted);
    }
    fn paint_overlay(&self, painter: &mut dyn Painter, context: &UiContext) {
        let progress = self.progress.value(context.time_seconds());
        if progress <= 0.0 {
            return;
        }
        let theme = context.theme();
        let shown = self.popup_rows(context);
        let full_menu = self.popup(context);
        let menu = Rect::new(
            full_menu.x,
            full_menu.y,
            full_menu.width,
            full_menu.height * progress,
        );
        painter.backdrop_blur(menu, 5.0, theme.corner_radius(0));
        painter.shadow(
            menu,
            theme.corner_radius(0),
            5.0,
            fade_color(theme.colors.shadow, progress),
        );
        painter.rounded_rect(
            menu,
            theme.corner_radius(0),
            // Opaque: not every host can blur what is behind.
            Color(theme.colors.surface.0 | 0xFF00_0000),
            theme.colors.border,
        );
        painter.push_clip(menu);
        for index in 0..shown {
            let row_height = menu.height / shown.max(1) as f32;
            let row = Rect::new(
                menu.x + 1.0,
                menu.y + index as f32 * row_height,
                (menu.width - 2.0).max(0.0),
                row_height,
            );
            let option = self.scroll + index;
            if option == self.selected {
                painter.rounded_rect(row, 3.0, theme.colors.selected, Color::TRANSPARENT);
            }
            draw_label(
                painter,
                &self.options[option],
                row.x + 8.0,
                row.y + (row.height - 11.0) / 2.0,
                theme.colors.text,
                TextAlign::Left,
            );
        }
        if self.options.len() > shown {
            let total = self.options.len() as f32;
            painter.rounded_rect(
                Rect::new(
                    menu.x + menu.width - 4.0,
                    menu.y + menu.height * self.scroll as f32 / total,
                    2.0,
                    menu.height * shown as f32 / total,
                ),
                1.0,
                theme.colors.muted,
                Color::TRANSPARENT,
            );
        }
        painter.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Editable dropdown for long option sets. Filtering and selection are owned by the component.
pub struct SearchableDropdown {
    id: ComponentId,
    bounds: Rect,
    options: Vec<String>,
    normalized: Vec<String>,
    query: String,
    normalized_query: String,
    selected: usize,
    active: usize,
    scroll_start: usize,
    open: bool,
    focused: bool,
    disabled: bool,
    size: ComponentSize,
    option_height: f32,
    progress: Transition,
}

impl SearchableDropdown {
    pub fn new(id: ComponentId, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let options: Vec<String> = options.into_iter().map(Into::into).collect();
        let normalized = options.iter().map(|item| item.to_lowercase()).collect();
        Self {
            id,
            bounds: Rect::default(),
            options,
            normalized,
            query: String::new(),
            normalized_query: String::new(),
            selected: 0,
            active: 0,
            scroll_start: 0,
            open: false,
            focused: false,
            disabled: false,
            size: ComponentSize::Standard,
            option_height: 22.0,
            progress: Transition::new(0.0),
        }
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        if disabled {
            self.open = false;
        }
    }
    pub fn set_selected(&mut self, index: usize) {
        if !self.options.is_empty() {
            self.selected = index.min(self.options.len() - 1);
        }
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn selected(&self) -> Option<&str> {
        self.options.get(self.selected).map(String::as_str)
    }
    pub fn query(&self) -> &str {
        &self.query
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn filtered_count(&self) -> usize {
        self.normalized
            .iter()
            .filter(|option| option.contains(&self.normalized_query))
            .count()
    }
    fn set_query(&mut self, query: String) {
        self.query = query;
        self.normalized_query = self.query.to_lowercase();
        self.active = 0;
        self.scroll_start = 0;
    }
    fn set_open(&mut self, open: bool, context: &UiContext) {
        if self.open != open {
            self.open = open;
            self.progress.set_target(
                if open { 1.0 } else { 0.0 },
                context.time_seconds(),
                context.transition(0.16),
                Easing::EaseOutCubic,
            );
            if open {
                self.active = 0;
                self.scroll_start = 0;
            }
        }
    }
    fn filtered_option_at(&self, row: usize) -> Option<usize> {
        self.normalized
            .iter()
            .enumerate()
            .filter(|(_, option)| option.contains(&self.normalized_query))
            .nth(row)
            .map(|(index, _)| index)
    }
    fn visible_rows(&self) -> usize {
        self.filtered_count().clamp(1, 5)
    }
    fn keep_active_visible(&mut self) {
        let count = self.filtered_count();
        if count == 0 {
            self.active = 0;
            self.scroll_start = 0;
            return;
        }
        self.active = self.active.min(count - 1);
        let visible = self.visible_rows();
        if self.active < self.scroll_start {
            self.scroll_start = self.active;
        } else if self.active >= self.scroll_start + visible {
            self.scroll_start = self.active + 1 - visible;
        }
    }
    fn move_active(&mut self, delta: isize) {
        let count = self.filtered_count();
        if count == 0 {
            return;
        }
        self.active = if delta < 0 {
            self.active.saturating_sub(delta.unsigned_abs())
        } else {
            (self.active + delta as usize).min(count - 1)
        };
        self.keep_active_visible();
    }
    fn popup(&self, context: &UiContext) -> Rect {
        place_popup(
            self.bounds,
            self.option_height * (1 + self.visible_rows()) as f32,
            context.viewport(),
        )
    }
    fn popup_visible_rows(&self, context: &UiContext) -> usize {
        let header = self.option_height.min(self.popup(context).height);
        (((self.popup(context).height - header) / self.option_height).floor() as usize)
            .min(self.visible_rows())
    }
}

impl Component for SearchableDropdown {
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
        Size::new(168.0, context.theme().control_height_for(self.size))
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.options.is_empty()
    }
    fn hit_test_overlay(&self, point: Point, context: &UiContext) -> bool {
        self.open && self.popup(context).contains(point)
    }
    fn dismiss_overlay(&mut self, point: Point, context: &UiContext) -> bool {
        if self.open && !self.popup(context).contains(point) && !self.bounds.contains(point) {
            self.set_open(false, context);
            true
        } else {
            false
        }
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
            } if !self.disabled && self.bounds.contains(position) => {
                self.set_open(!self.open, context);
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.open && self.popup(context).contains(position) => {
                let popup = self.popup(context);
                let header = self.option_height.min(popup.height);
                if position.y >= popup.y + header {
                    let row_height =
                        (popup.height - header) / self.popup_visible_rows(context).max(1) as f32;
                    let row = ((position.y - popup.y - header) / row_height).floor() as usize;
                    let filtered_row = self.scroll_start + row;
                    if let Some(index) = self.filtered_option_at(filtered_row) {
                        self.selected = index;
                        self.set_open(false, context);
                    }
                }
                true
            }
            UiEvent::Scroll {
                position, delta_y, ..
            } if self.open && self.popup(context).contains(position) => {
                let count = self.filtered_count();
                let max_start = count.saturating_sub(self.popup_visible_rows(context).max(1));
                self.scroll_start = if delta_y < 0.0 {
                    (self.scroll_start + 1).min(max_start)
                } else {
                    self.scroll_start.saturating_sub(1)
                };
                true
            }
            UiEvent::TextInput { text } if self.open && self.focused && !self.disabled => {
                if !text.chars().any(char::is_control) {
                    let mut query = self.query.clone();
                    query.push_str(&text);
                    self.set_query(query);
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Backspace,
                ..
            } if self.open && self.focused && !self.disabled => {
                if !self.query.is_empty() {
                    let previous = self
                        .query
                        .char_indices()
                        .last()
                        .map_or(0, |(index, _)| index);
                    let mut query = self.query.clone();
                    query.truncate(previous);
                    self.set_query(query);
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if self.open => {
                if self.query.is_empty() {
                    self.set_open(false, context);
                } else {
                    self.set_query(String::new());
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowDown,
                ..
            } if self.open && self.focused => {
                self.move_active(1);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp, ..
            } if self.open && self.focused => {
                self.move_active(-1);
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if self.focused && !self.disabled => {
                if !self.open {
                    self.set_open(true, context);
                } else if let Some(index) = self.filtered_option_at(self.active) {
                    self.selected = index;
                    self.set_open(false, context);
                }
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
            self.selected().unwrap_or("Select option…"),
            self.bounds.x + 8.0,
            self.bounds.y + (self.bounds.height - 11.0) / 2.0,
            if self.disabled {
                theme.colors.muted
            } else {
                theme.colors.text
            },
            TextAlign::Left,
        );
        draw_list_arrow(painter, self.bounds, self.open, theme.colors.muted);
    }
    fn paint_overlay(&self, painter: &mut dyn Painter, context: &UiContext) {
        let progress = self.progress.value(context.time_seconds()).clamp(0.0, 1.0);
        if progress <= 0.0 {
            return;
        }
        let theme = context.theme();
        let popup_bounds = self.popup(context);
        let visible = self.popup_visible_rows(context);
        let popup = Rect::new(
            popup_bounds.x,
            popup_bounds.y,
            popup_bounds.width,
            popup_bounds.height * progress,
        );
        painter.backdrop_blur(popup, 5.0, theme.corner_radius(0));
        painter.rounded_rect(
            popup,
            theme.corner_radius(0),
            fade_alpha(theme.colors.surface, 0.94),
            theme.colors.border,
        );
        let search_row = Rect::new(
            popup.x + 1.0,
            popup.y + 1.0,
            (popup.width - 2.0).max(0.0),
            (self.option_height.min(popup.height) - 1.0).max(0.0),
        );
        painter.rounded_rect(
            search_row,
            3.0,
            theme.colors.raised,
            if self.focused {
                theme.colors.border_focus
            } else {
                Color::TRANSPARENT
            },
        );
        draw_label(
            painter,
            if self.query.is_empty() {
                "⌕  Filter options"
            } else {
                &self.query
            },
            search_row.x + 8.0,
            search_row.y + (search_row.height - 11.0) / 2.0,
            if self.query.is_empty() {
                theme.colors.muted
            } else {
                theme.colors.text
            },
            TextAlign::Left,
        );
        painter.push_clip(popup);
        for visible_row in 0..visible {
            let filtered_row = self.scroll_start + visible_row;
            let Some(option_index) = self.filtered_option_at(filtered_row) else {
                if visible_row == 0 && self.filtered_count() == 0 {
                    draw_label(
                        painter,
                        "No matching options",
                        popup.x + 8.0,
                        popup.y + self.option_height * (1.0 + visible_row as f32) + 4.0,
                        theme.colors.muted,
                        TextAlign::Left,
                    );
                }
                continue;
            };
            let row = Rect::new(
                popup.x + 1.0,
                popup.y
                    + self.option_height.min(popup.height)
                    + visible_row as f32
                        * ((popup.height - self.option_height.min(popup.height))
                            / visible.max(1) as f32),
                (popup.width - 2.0).max(0.0),
                (popup.height - self.option_height.min(popup.height)) / visible.max(1) as f32,
            );
            if filtered_row == self.active {
                painter.rounded_rect(row, 3.0, theme.colors.selected, Color::TRANSPARENT);
            }
            draw_label(
                painter,
                &self.options[option_index],
                row.x + 8.0,
                row.y + (row.height - 11.0) / 2.0,
                if option_index == self.selected {
                    theme.colors.primary
                } else {
                    theme.colors.text
                },
                TextAlign::Left,
            );
        }
        painter.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// HUD configuration row with an enable switch, selection state and settings action.
pub struct HudWidgetRow {
    id: ComponentId,
    bounds: Rect,
    title: String,
    description: String,
    enabled: bool,
    selected: bool,
    focused: bool,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    size: ComponentSize,
    settings_activations: u32,
    enabled_progress: Transition,
}

impl HudWidgetRow {
    pub fn new(id: ComponentId, title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
            description: description.into(),
            enabled: true,
            selected: false,
            focused: false,
            hovered: false,
            pressed: false,
            disabled: false,
            size: ComponentSize::Standard,
            settings_activations: 0,
            enabled_progress: Transition::new(1.0),
        }
    }
    pub fn with_size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.enabled_progress = Transition::new(if enabled { 1.0 } else { 0.0 });
    }
    pub fn selected(&self) -> bool {
        self.selected
    }
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        self.pressed = false;
    }
    pub fn settings_activations(&self) -> u32 {
        self.settings_activations
    }
    fn toggle(&mut self, context: &UiContext) {
        self.enabled = !self.enabled;
        self.enabled_progress.set_target(
            if self.enabled { 1.0 } else { 0.0 },
            context.time_seconds(),
            context.transition(0.13),
            Easing::EaseOutCubic,
        );
    }
}

impl Component for HudWidgetRow {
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
        Size::new(260.0, context.theme().row_height_for(self.size) + 28.0)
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
                if !self.bounds.contains(position) || self.disabled {
                    return true;
                }
                let local_x = position.x - self.bounds.x;
                if local_x >= self.bounds.width - 40.0 {
                    self.settings_activations = self.settings_activations.saturating_add(1);
                } else if local_x >= self.bounds.width - 92.0 {
                    self.toggle(context);
                } else {
                    self.selected = true;
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Space, ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.toggle(context);
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter, ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.settings_activations = self.settings_activations.saturating_add(1);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let background = if self.pressed {
            theme.colors.background
        } else if self.hovered {
            theme.colors.surface
        } else {
            theme.colors.raised
        };
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(1),
            if self.disabled {
                theme.colors.disabled
            } else {
                background
            },
            if self.focused || self.selected {
                theme.colors.border_focus
            } else {
                theme.colors.border
            },
        );
        let text_color = if self.disabled {
            theme.colors.muted
        } else {
            theme.colors.text
        };
        let title_y = self.bounds.y + 10.0;
        let text_width = (self.bounds.width - 112.0).max(0.0);
        painter.push_clip(Rect::new(
            self.bounds.x + 10.0,
            self.bounds.y + 4.0,
            text_width,
            (self.bounds.height - 8.0).max(0.0),
        ));
        painter.styled_text(
            &self.title,
            self.bounds.x + 10.0,
            title_y,
            TextStyle::body()
                .with_color(text_color)
                .with_weight(FontWeight::Bold),
        );
        painter.styled_text(
            &self.description,
            self.bounds.x + 10.0,
            title_y + 17.0,
            TextStyle::small().with_color(theme.colors.muted),
        );
        painter.pop_clip();
        let progress = self
            .enabled_progress
            .value(context.time_seconds())
            .clamp(0.0, 1.0);
        let switch = Rect::new(
            self.bounds.x + self.bounds.width - 84.0,
            self.bounds.y + (self.bounds.height - 18.0) / 2.0,
            32.0,
            18.0,
        );
        painter.rounded_rect(
            switch,
            9.0,
            mix_color(theme.colors.raised, theme.colors.primary, progress),
            theme.colors.border,
        );
        painter.rounded_rect(
            Rect::new(switch.x + 2.0 + 14.0 * progress, switch.y + 2.0, 14.0, 14.0),
            7.0,
            theme.colors.text,
            Color::TRANSPARENT,
        );
        let edit = Rect::new(
            self.bounds.x + self.bounds.width - 42.0,
            self.bounds.y + (self.bounds.height - 28.0) / 2.0,
            32.0,
            28.0,
        );
        painter.rounded_rect(
            edit,
            theme.corner_radius(0),
            if self.hovered && context.pointer().x >= edit.x {
                theme.colors.surface
            } else {
                Color::TRANSPARENT
            },
            Color::TRANSPARENT,
        );
        draw_label(
            painter,
            "EDIT",
            edit.x + edit.width / 2.0,
            edit.y + (edit.height - 11.0) / 2.0,
            theme.colors.muted,
            TextAlign::Center,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
    hovered: Option<usize>,
    indicator: Transition,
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
            hovered: None,
            indicator: Transition::new(0.0),
        }
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn set_selected(&mut self, index: usize) {
        if !self.labels.is_empty() {
            self.selected = index.min(self.labels.len() - 1);
            self.indicator = Transition::new(self.selected as f32);
        }
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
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
            UiEvent::PointerMoved { position } => {
                self.hovered = (self.bounds.contains(position) && !self.labels.is_empty())
                    .then(|| self.tab_at(position.x, context));
                self.hovered.is_some()
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.labels.is_empty() && !self.disabled => {
                self.select(self.tab_at(position.x, context), context);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                ..
            } if context.focused() == Some(self.id)
                && !self.labels.is_empty()
                && !self.disabled =>
            {
                self.select(self.selected.saturating_sub(1), context);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                ..
            } if context.focused() == Some(self.id)
                && !self.labels.is_empty()
                && !self.disabled =>
            {
                self.select((self.selected + 1).min(self.labels.len() - 1), context);
                true
            }
            UiEvent::KeyDown { key: Key::Home, .. }
                if context.focused() == Some(self.id)
                    && !self.labels.is_empty()
                    && !self.disabled =>
            {
                self.select(0, context);
                true
            }
            UiEvent::KeyDown { key: Key::End, .. }
                if context.focused() == Some(self.id)
                    && !self.labels.is_empty()
                    && !self.disabled =>
            {
                self.select(self.labels.len() - 1, context);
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
        let edges = self.edges(context);
        let selected = self
            .indicator
            .value(context.time_seconds())
            .clamp(0.0, self.labels.len().saturating_sub(1) as f32);
        // Between two tabs while it moves, also in width.
        let (from, part) = (selected.floor() as usize, selected.fract());
        let to = (from + 1).min(self.labels.len() - 1);
        let left = edges[from] + (edges[to] - edges[from]) * part;
        let right = edges[from + 1] + (edges[to + 1] - edges[from + 1]) * part;
        let indicator = Rect::new(
            left + 1.0,
            self.bounds.y + 1.0,
            (right - left - 2.0).max(0.0),
            (self.bounds.height - 2.0).max(0.0),
        );
        painter.rounded_rect(
            indicator,
            theme.corner_radius(0),
            theme.colors.selected,
            Color::TRANSPARENT,
        );
        for (index, label) in self.labels.iter().enumerate() {
            if self.hovered == Some(index) && index != self.selected && !self.disabled {
                painter.rounded_rect(
                    Rect::new(
                        edges[index] + 1.0,
                        self.bounds.y + 1.0,
                        (edges[index + 1] - edges[index] - 2.0).max(0.0),
                        (self.bounds.height - 2.0).max(0.0),
                    ),
                    theme.corner_radius(0),
                    theme.colors.raised,
                    Color::TRANSPARENT,
                );
            }
            painter.styled_text(
                label,
                (edges[index] + edges[index + 1]) * 0.5,
                self.bounds.y + (self.bounds.height - 11.0) / 2.0,
                TextStyle::body()
                    .with_color(if self.disabled {
                        theme.colors.muted
                    } else if index == self.selected {
                        theme.colors.text
                    } else {
                        theme.colors.muted
                    })
                    .with_align(TextAlign::Center)
                    .with_weight(if index == self.selected {
                        FontWeight::Bold
                    } else {
                        FontWeight::Regular
                    }),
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

impl Tabs {
    /// Where the tabs begin, and the end of the last one. Every name gets the same room at its sides, so a long
    /// name does not touch its neighbour; if the names do not fit, all tabs are equally wide.
    fn edges(&self, context: &UiContext) -> Vec<f32> {
        let style = TextStyle::body().with_weight(FontWeight::Bold);
        let names: Vec<f32> = self
            .labels
            .iter()
            .map(|label| context.measure_text(label, style).advance)
            .collect();
        let count = self.labels.len().max(1) as f32;
        let spare = (self.bounds.width - names.iter().sum::<f32>()) / count;
        let mut edges = Vec::with_capacity(names.len() + 1);
        let mut x = self.bounds.x;
        edges.push(x);
        for name in names {
            x += if spare >= 4.0 {
                name + spare
            } else {
                self.bounds.width / count
            };
            edges.push(x);
        }
        edges
    }

    fn tab_at(&self, x: f32, context: &UiContext) -> usize {
        self.edges(context)
            .iter()
            .skip(1)
            .position(|edge| x < *edge)
            .unwrap_or(self.labels.len().saturating_sub(1))
    }

    fn select(&mut self, index: usize, context: &UiContext) {
        if self.labels.is_empty() {
            return;
        }
        self.selected = index.min(self.labels.len() - 1);
        self.indicator.set_target(
            self.selected as f32,
            context.time_seconds(),
            context.transition(0.15),
            Easing::EaseOutCubic,
        );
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
            let center = Point::new(
                self.bounds.x + self.bounds.width - 10.0,
                self.bounds.y + self.bounds.height / 2.0,
            );
            draw_check(painter, center, 10.0, theme.colors.primary);
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
    scroll: usize,
    hovered: Option<usize>,
    progress: Transition,
    activations: u32,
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
            scroll: 0,
            hovered: None,
            progress: Transition::new(0.0),
            activations: 0,
        }
    }
    /// Renames one entry, for actions that turn into their opposite.
    pub fn set_option(&mut self, index: usize, label: &str) {
        if let Some(option) = self.options.get_mut(index).filter(|old| *old != label) {
            *option = label.into();
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn activation_count(&self) -> u32 {
        self.activations
    }
    pub fn popup_bounds(&self, context: &UiContext) -> Rect {
        self.popup(context)
    }
    fn visible_rows(&self) -> usize {
        self.options.len().clamp(1, 6)
    }
    fn popup(&self, context: &UiContext) -> Rect {
        place_popup(
            self.bounds,
            self.visible_rows() as f32 * self.option_height,
            context.viewport(),
        )
    }
    fn popup_visible_rows(&self, context: &UiContext) -> usize {
        ((self.popup(context).height / self.option_height).floor() as usize).min(self.options.len())
    }
    fn set_open(&mut self, open: bool, context: &UiContext) {
        if self.open != open {
            self.open = open;
            self.progress.set_target(
                if open { 1.0 } else { 0.0 },
                context.time_seconds(),
                context.transition(0.12),
                Easing::EaseOutCubic,
            );
        }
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
        self.bounds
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
    fn hit_test_overlay(&self, point: Point, context: &UiContext) -> bool {
        self.open && self.popup(context).contains(point)
    }
    fn dismiss_overlay(&mut self, point: Point, context: &UiContext) -> bool {
        if self.open && !self.popup(context).contains(point) {
            self.set_open(false, context);
            true
        } else {
            false
        }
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
            UiEvent::PointerMoved { position } if self.open => {
                let popup = self.popup(context);
                self.hovered = if popup.contains(position) {
                    let row_height = popup.height / self.popup_visible_rows(context).max(1) as f32;
                    let row = ((position.y - popup.y) / row_height).floor() as usize;
                    Some(self.scroll + row)
                } else {
                    None
                };
                true
            }
            UiEvent::PointerDown {
                position,
                button: 1,
            } if self.bounds.contains(position) => {
                self.set_open(true, context);
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.open && self.popup(context).contains(position) => {
                let popup = self.popup(context);
                let row_height = popup.height / self.popup_visible_rows(context).max(1) as f32;
                let row = ((position.y - popup.y) / row_height).floor() as usize;
                let index = self.scroll + row;
                if index < self.options.len() {
                    self.selected = index;
                    self.activations = self.activations.saturating_add(1);
                }
                self.set_open(false, context);
                true
            }
            UiEvent::Scroll {
                position, delta_y, ..
            } if self.open && self.popup(context).contains(position) => {
                let max_scroll = self
                    .options
                    .len()
                    .saturating_sub(self.popup_visible_rows(context).max(1));
                self.scroll = if delta_y < 0.0 {
                    (self.scroll + 1).min(max_scroll)
                } else {
                    self.scroll.saturating_sub(1)
                };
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
            } if self.open && !self.options.is_empty() => {
                self.selected = (self.selected + 1).min(self.options.len() - 1);
                self.keep_selected_visible();
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp, ..
            } if self.open && !self.options.is_empty() => {
                self.selected = self.selected.saturating_sub(1);
                self.keep_selected_visible();
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter, ..
            } if context.focused() == Some(self.id) => {
                if self.open {
                    self.activations = self.activations.saturating_add(1);
                    self.set_open(false, context);
                } else {
                    self.set_open(true, context);
                }
                true
            }
            _ => false,
        }
    }
    fn paint(&self, _: &mut dyn Painter, _: &UiContext) {
        // A context menu has no persistent trigger surface. Its bounds describe the
        // invocation point, while the actual menu is drawn by paint_overlay only
        // while open. Drawing this anchor leaked a stray "Right-click actions" label
        // into production HUD previews after the menu had been dismissed.
    }
    fn paint_overlay(&self, painter: &mut dyn Painter, context: &UiContext) {
        let progress = self.progress.value(context.time_seconds()).clamp(0.0, 1.0);
        if progress <= 0.0 {
            return;
        }
        let theme = context.theme();
        let popup_bounds = self.popup(context);
        let visible_rows = self.popup_visible_rows(context);
        let popup = Rect::new(
            popup_bounds.x,
            popup_bounds.y,
            popup_bounds.width,
            popup_bounds.height * progress,
        );
        painter.backdrop_blur(popup, 5.0, theme.corner_radius(0));
        painter.shadow(
            popup,
            theme.corner_radius(0),
            5.0,
            fade_color(theme.colors.shadow, progress),
        );
        painter.rounded_rect(
            popup,
            theme.corner_radius(0),
            fade_alpha(theme.colors.surface, 0.94),
            theme.colors.border,
        );
        painter.push_clip(popup);
        for i in 0..visible_rows {
            let index = self.scroll + i;
            let Some(item) = self.options.get(index) else {
                continue;
            };
            let row = Rect::new(
                popup.x + 1.0,
                popup.y + i as f32 * (popup_bounds.height / visible_rows.max(1) as f32),
                (popup.width - 2.0).max(0.0),
                popup_bounds.height / visible_rows.max(1) as f32,
            );
            if self.selected == index {
                painter.rounded_rect(row, 3.0, theme.colors.selected, Color::TRANSPARENT);
            } else if self.hovered == Some(index) {
                painter.rounded_rect(row, 3.0, theme.colors.raised, Color::TRANSPARENT);
            }
            draw_label(
                painter,
                item,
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
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl ContextMenu {
    fn keep_selected_visible(&mut self) {
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + self.visible_rows() {
            self.scroll = self.selected + 1 - self.visible_rows();
        }
    }
}

/// Tooltip anchored to its own bounds. It is paint-only and does not steal pointer hits.
pub struct Tooltip {
    id: ComponentId,
    bounds: Rect,
    text: String,
    hovered: bool,
    focused_owner: Option<ComponentId>,
    active: bool,
    show_after: f32,
    progress: Transition,
}
impl Tooltip {
    pub fn new(id: ComponentId, text: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            text: text.into(),
            hovered: false,
            focused_owner: None,
            active: false,
            show_after: 0.0,
            progress: Transition::new(0.0),
        }
    }
    pub fn set_text(&mut self, text: &str) {
        if self.text != text {
            self.text = text.into();
        }
    }
    /// Shows this tooltip for the keyboard focus of its owning interactive component.
    pub fn for_focus(mut self, owner: ComponentId) -> Self {
        self.focused_owner = Some(owner);
        self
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
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Tooltip,
            label: self.text.clone(),
            value: None,
            hint: None,
            enabled: true,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::PointerMoved { .. } => {
                let hovered = self.bounds.contains(context.pointer());
                self.hovered = hovered;
                hovered
            }
            UiEvent::Frame { .. } => {
                let active = self.hovered
                    || self
                        .focused_owner
                        .is_some_and(|owner| context.focused() == Some(owner));
                if active && !self.active {
                    self.show_after = context.time_seconds() + 0.32;
                } else if !active && self.active {
                    self.progress.set_target(
                        0.0,
                        context.time_seconds(),
                        context.transition(0.1),
                        Easing::EaseOutCubic,
                    );
                }
                self.active = active;
                if active && context.time_seconds() >= self.show_after {
                    if self.progress.target() <= 0.0 {
                        self.progress.set_target(
                            1.0,
                            context.time_seconds(),
                            context.transition(0.12),
                            Easing::EaseOutCubic,
                        );
                    }
                    true
                } else {
                    active || self.progress.value(context.time_seconds()) > 0.0
                }
            }
            _ => false,
        }
    }
    fn paint(&self, _: &mut dyn Painter, _: &UiContext) {}
    fn paint_overlay(&self, painter: &mut dyn Painter, context: &UiContext) {
        let progress = self.progress.value(context.time_seconds()).clamp(0.0, 1.0);
        if progress <= 0.01 {
            return;
        }
        let theme = context.theme();
        let width = context.measure_text(&self.text, TextStyle::body()).advance + 14.0;
        let width = width.max(60.0).min(context.viewport().width);
        let x = (self.bounds.x + 4.0).min((context.viewport().width - width).max(0.0));
        let y = if self.bounds.y >= 28.0 {
            self.bounds.y - 24.0
        } else {
            (self.bounds.y + self.bounds.height + 4.0)
                .clamp(0.0, (context.viewport().height - 20.0).max(0.0))
        };
        let rect = Rect::new(x, y, width, 20.0);
        painter.backdrop_blur(rect, 3.0, theme.corner_radius(0));
        painter.rounded_rect(
            rect,
            theme.corner_radius(0),
            fade_alpha(theme.colors.background, progress),
            fade_alpha(theme.colors.border, progress),
        );
        draw_label(
            painter,
            &self.text,
            rect.x + 7.0,
            rect.y + 5.0,
            fade_alpha(theme.colors.text, progress),
            TextAlign::Left,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn fade_alpha(color: Color, amount: f32) -> Color {
    let alpha = (((color.0 >> 24) & 0xFF) as f32 * amount.clamp(0.0, 1.0)).round() as u32;
    Color((color.0 & 0x00FF_FFFF) | (alpha << 24))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialogAction {
    Confirmed,
    Cancelled,
}

/// Modal confirmation surface with explicit actions, Escape handling and outside-click cancel.
pub struct Dialog {
    id: ComponentId,
    bounds: Rect,
    title: String,
    message: String,
    open: bool,
    visible: bool,
    focused: bool,
    focused_action: DialogAction,
    action_focus: [Transition; 2],
    progress: Transition,
    confirm_label: String,
    cancel_label: String,
    pressed_action: Option<DialogAction>,
    result: Option<DialogAction>,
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
            focused_action: DialogAction::Confirmed,
            action_focus: [Transition::new(0.0), Transition::new(1.0)],
            progress: Transition::new(0.0),
            confirm_label: "Confirm".into(),
            cancel_label: "Cancel".into(),
            pressed_action: None,
            result: None,
        }
    }
    pub fn with_actions(
        mut self,
        confirm_label: impl Into<String>,
        cancel_label: impl Into<String>,
    ) -> Self {
        self.set_actions(confirm_label, cancel_label);
        self
    }
    pub fn set_actions(
        &mut self,
        confirm_label: impl Into<String>,
        cancel_label: impl Into<String>,
    ) {
        self.confirm_label = confirm_label.into();
        self.cancel_label = cancel_label.into();
    }
    pub fn set_content(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.title = title.into();
        self.message = message.into();
    }
    pub fn open(&mut self, context: &UiContext) {
        let now = context.time_seconds();
        self.visible = true;
        self.open = true;
        self.focused = true;
        self.focused_action = DialogAction::Confirmed;
        self.action_focus = [Transition::new(0.0), Transition::new(0.0)];
        self.action_focus[1].set_target(1.0, now, context.transition(0.12), Easing::EaseOutCubic);
        self.pressed_action = None;
        self.result = None;
        self.progress
            .set_target(1.0, now, context.transition(0.18), Easing::EaseOutCubic);
    }
    pub fn close(&mut self, context: &UiContext) {
        let now = context.time_seconds();
        self.open = false;
        self.progress
            .set_target(0.0, now, context.transition(0.14), Easing::EaseOutCubic);
    }
    pub fn is_open(&self) -> bool {
        self.visible
    }
    pub fn take_result(&mut self) -> Option<DialogAction> {
        self.result.take()
    }
    pub fn focused_action(&self) -> DialogAction {
        self.focused_action
    }
    pub fn confirm_bounds(&self, context: &UiContext) -> Rect {
        self.action_bounds(DialogAction::Confirmed, context)
    }
    fn set_focused_action(&mut self, action: DialogAction, context: &UiContext) {
        if self.focused_action == action {
            return;
        }
        let next = if action == DialogAction::Confirmed {
            1
        } else {
            0
        };
        let previous = 1 - next;
        let (now, duration) = (context.time_seconds(), context.transition(0.12));
        self.action_focus[previous].set_target(0.0, now, duration, Easing::EaseOutCubic);
        self.action_focus[next].set_target(1.0, now, duration, Easing::EaseOutCubic);
        self.focused_action = action;
    }
    fn panel_bounds(&self, context: &UiContext) -> Rect {
        let width = (self.bounds.width - 32.0).clamp(0.0, 320.0);
        let stacked = width < 204.0;
        let body_style = TextStyle::body().with_color(context.theme().colors.muted);
        let body = context.layout_text(&self.message, (width - 28.0).max(0.0), body_style);
        let desired_height = if stacked { 104.0 } else { 80.0 } + body.height;
        let max_height = (self.bounds.height - 24.0).clamp(0.0, 280.0);
        let min_height = 104.0_f32.min(max_height);
        let height = desired_height.clamp(min_height, max_height);
        Rect::new(
            self.bounds.x + (self.bounds.width - width) / 2.0,
            self.bounds.y + (self.bounds.height - height) / 2.0,
            width,
            height,
        )
    }
    fn action_bounds(&self, action: DialogAction, context: &UiContext) -> Rect {
        let panel = self.panel_bounds(context);
        let is_confirm = action == DialogAction::Confirmed;
        let stacked = panel.width < 204.0;
        if stacked {
            return Rect::new(
                panel.x + 14.0,
                panel.y + panel.height - if is_confirm { 32.0 } else { 60.0 },
                (panel.width - 28.0).max(0.0),
                24.0,
            );
        }
        let button_width = ((panel.width - 36.0) / 2.0).clamp(24.0, 78.0);
        let right = panel.x + panel.width - 14.0;
        Rect::new(
            if is_confirm {
                right - button_width
            } else {
                right - button_width * 2.0 - 8.0
            },
            panel.y + panel.height - 36.0,
            button_width,
            24.0,
        )
    }
    fn finish(&mut self, action: DialogAction, context: &UiContext) {
        self.result = Some(action);
        self.close(context);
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
    fn accessibility(&self) -> Option<AccessibilityNode> {
        self.visible.then(|| AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Dialog,
            label: self.title.clone(),
            value: Some(self.message.clone()),
            hint: Some("Tab changes action. Escape cancels.".into()),
            enabled: self.open,
            selected: false,
            expanded: self.open,
        })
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
                self.finish(DialogAction::Cancelled, context);
                true
            }
            UiEvent::KeyDown { key: Key::Tab, .. } if self.open => {
                let next = match self.focused_action {
                    DialogAction::Cancelled => DialogAction::Confirmed,
                    DialogAction::Confirmed => DialogAction::Cancelled,
                };
                self.set_focused_action(next, context);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                ..
            } if self.open => {
                self.set_focused_action(DialogAction::Cancelled, context);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                ..
            } if self.open => {
                self.set_focused_action(DialogAction::Confirmed, context);
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if self.open => {
                self.finish(self.focused_action, context);
                true
            }
            UiEvent::PointerDown { position, .. } if self.open => {
                if !self.panel_bounds(context).contains(position) {
                    self.finish(DialogAction::Cancelled, context);
                } else if self
                    .action_bounds(DialogAction::Confirmed, context)
                    .contains(position)
                {
                    self.set_focused_action(DialogAction::Confirmed, context);
                    self.pressed_action = Some(DialogAction::Confirmed);
                } else if self
                    .action_bounds(DialogAction::Cancelled, context)
                    .contains(position)
                {
                    self.set_focused_action(DialogAction::Cancelled, context);
                    self.pressed_action = Some(DialogAction::Cancelled);
                }
                true
            }
            UiEvent::PointerUp { position, .. } if self.open => {
                let action = self.pressed_action.take();
                if let Some(action) =
                    action.filter(|action| self.action_bounds(*action, context).contains(position))
                {
                    self.finish(action, context);
                }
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
        let panel = self.panel_bounds(context);
        painter.backdrop_blur(panel, 8.0, theme.corner_radius(2));
        painter.shadow(
            panel,
            theme.corner_radius(2),
            9.0,
            fade_color(theme.colors.shadow, progress),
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
        let title_rect = Rect::new(
            panel.x + 12.0,
            panel.y + 7.0,
            (panel.width - if panel.width >= 240.0 { 112.0 } else { 24.0 }).max(0.0),
            20.0,
        );
        painter.push_clip(title_rect);
        painter.styled_text(
            &self.title,
            title_rect.x + 2.0,
            panel.y + 12.0,
            TextStyle::heading().with_color(theme.colors.text),
        );
        painter.pop_clip();
        if panel.width >= 240.0 {
            painter.styled_text(
                "ESC  CANCEL",
                panel.x + panel.width - 14.0,
                panel.y + 12.0,
                TextStyle::small()
                    .with_color(theme.colors.primary)
                    .with_align(TextAlign::Right)
                    .with_weight(FontWeight::Bold),
            );
        }
        painter.linear_gradient(
            Rect::new(
                panel.x + 14.0,
                panel.y + 30.0,
                (panel.width - 28.0).max(0.0),
                1.0,
            ),
            &[
                GradientStop::new(0.0, Color(0x00E25303)),
                GradientStop::new(0.18, Color(0x66E25303)),
                GradientStop::new(0.72, Color(0x1CE25303)),
                GradientStop::new(1.0, Color(0x00E25303)),
            ],
            GradientAxis::Horizontal,
        );
        let body_style = TextStyle::body().with_color(theme.colors.muted);
        let message = context.layout_text(&self.message, (panel.width - 28.0).max(0.0), body_style);
        let body_top = panel.y + 34.0;
        let body_bottom = panel.y + panel.height - if panel.width < 204.0 { 68.0 } else { 44.0 };
        painter.push_clip(Rect::new(
            panel.x + 14.0,
            body_top,
            (panel.width - 28.0).max(0.0),
            (body_bottom - body_top).max(0.0),
        ));
        let visible_lines = ((body_bottom - body_top) / message.line_height.max(1.0))
            .floor()
            .max(0.0) as usize;
        for (line, value) in message.lines.iter().take(visible_lines).enumerate() {
            let y = body_top + line as f32 * message.line_height;
            if y + message.line_height > body_bottom {
                break;
            }
            let last_visible = line + 1 == visible_lines;
            let display = if last_visible && message.lines.len() > visible_lines {
                ellipsize_text(value, panel.width - 28.0, body_style, context)
            } else {
                value.clone()
            };
            painter.styled_text(&display, panel.x + 14.0, y, body_style);
        }
        painter.pop_clip();
        for (action, label, style) in [
            (DialogAction::Cancelled, self.cancel_label.as_str(), false),
            (DialogAction::Confirmed, self.confirm_label.as_str(), true),
        ] {
            let button = self.action_bounds(action, context);
            let focus_index = if action == DialogAction::Confirmed {
                1
            } else {
                0
            };
            let focus = self.action_focus[focus_index]
                .value(context.time_seconds())
                .clamp(0.0, 1.0);
            painter.rounded_rect(
                button,
                theme.corner_radius(0),
                if style {
                    theme.colors.primary
                } else {
                    theme.colors.raised
                },
                if self.pressed_action == Some(action) {
                    theme.colors.primary_pressed
                } else {
                    mix_color(theme.colors.border, theme.colors.border_focus, focus)
                },
            );
            painter.styled_text(
                label,
                button.x + button.width / 2.0,
                button.y + 6.0,
                TextStyle::small()
                    .with_color(theme.colors.text)
                    .with_align(TextAlign::Center)
                    .with_weight(FontWeight::Medium),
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

/// A compact informational overlay that can be positioned by the shared layout engine.
pub struct StatusLabel {
    id: ComponentId,
    bounds: Rect,
    text: String,
    color: Color,
    style: TextStyle,
}
impl StatusLabel {
    pub fn new(id: ComponentId, text: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            text: text.into(),
            color: Color::TRANSPARENT,
            style: TextStyle::body(),
        }
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
    /// Selects the host-independent type style used for the label.
    pub fn with_style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }
    /// Overrides the theme's muted ink for headings and emphasized metadata.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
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
        let color = if self.color == Color::TRANSPARENT {
            context.theme().colors.muted
        } else {
            self.color
        };
        painter.styled_text(
            &self.text,
            self.bounds.x,
            self.bounds.y,
            self.style.with_color(color).with_align(TextAlign::Left),
        );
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
    use maple_ui_core::{Point, UiTree};
    use maple_ui_render::CommandBuffer;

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
    fn text_field_shift_selection_replaces_text_and_respects_character_limit() {
        let mut tree = UiTree::new(220.0, 80.0, 1.0);
        let mut field = TextField::new(ComponentId(30), "Name").with_max_chars(5);
        field.set_bounds(Rect::new(10.0, 10.0, 180.0, 28.0));
        tree.add(None, Box::new(field)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 0,
        });
        tree.dispatch(UiEvent::TextInput {
            text: "abcdef".into(),
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Home,
            shift: false,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::ArrowRight,
            shift: true,
        });
        assert_eq!(
            tree.component::<TextField>(ComponentId(30))
                .unwrap()
                .selection(),
            Some(0..1)
        );
        tree.dispatch(UiEvent::TextInput { text: "Z".into() });
        assert_eq!(
            tree.component::<TextField>(ComponentId(30))
                .unwrap()
                .value(),
            "Zbcde"
        );
    }

    #[test]
    fn text_field_exposes_selection_for_clipboard_and_renders_ime_preedit() {
        let mut tree = UiTree::new(220.0, 80.0, 1.0);
        let mut field = TextField::new(ComponentId(36), "Name");
        field.set_value("Maple");
        field.set_bounds(Rect::new(10.0, 10.0, 180.0, 28.0));
        tree.add(None, Box::new(field)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(12.0, 20.0),
            button: 0,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Home,
            shift: false,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::ArrowRight,
            shift: true,
        });
        assert_eq!(tree.focused_selected_text().as_deref(), Some("M"));
        tree.dispatch(UiEvent::CompositionUpdate {
            text: "é".into(),
            cursor: 1,
        });
        let mut output = CommandBuffer::new();
        tree.paint(&mut output);
        assert!(output.commands().iter().any(|command| matches!(command,
            maple_ui_render::DrawCommand::StyledText { value, .. } if value == "é")));
        tree.dispatch(UiEvent::CompositionCommit { text: "é".into() });
        assert_eq!(
            tree.component::<TextField>(ComponentId(36))
                .unwrap()
                .value(),
            "éaple"
        );
    }

    #[test]
    fn text_field_pointer_places_cursor_using_host_text_measurement() {
        struct TenUnitsPerCharacter;
        impl maple_ui_core::TextMeasurer for TenUnitsPerCharacter {
            fn measure(&self, text: &str, style: TextStyle) -> maple_ui_core::FontMetrics {
                maple_ui_core::FontMetrics {
                    advance: text.chars().count() as f32 * 10.0,
                    line_height: style.line_height,
                }
            }
        }
        let mut tree = UiTree::new(220.0, 80.0, 1.0);
        tree.set_text_measurer(std::sync::Arc::new(TenUnitsPerCharacter));
        let mut field = TextField::new(ComponentId(35), "Search");
        field.set_value("abcd");
        field.set_bounds(Rect::new(10.0, 10.0, 180.0, 28.0));
        tree.add(None, Box::new(field)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(35.0, 20.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<TextField>(ComponentId(35))
                .unwrap()
                .cursor_byte_index(),
            2
        );
    }

    #[test]
    fn every_dropdown_option_can_be_reached_with_the_mouse() {
        let context = UiContext::new(320.0, 300.0, 1.0);
        let options = (0..9).map(|i| i.to_string());
        let mut dropdown = Dropdown::new(ComponentId(10), options);
        dropdown.set_bounds(Rect::new(20.0, 20.0, 120.0, 24.0));
        let press = |x, y| UiEvent::PointerDown {
            position: Point::new(x, y),
            button: 0,
        };
        dropdown.handle_event(press(30.0, 30.0), &context);
        let popup = dropdown.popup(&context);
        let bottom = Point::new(popup.x + 10.0, popup.y + popup.height - 4.0);
        for _ in 0..20 {
            assert!(dropdown.handle_event(
                UiEvent::Scroll {
                    position: bottom,
                    delta_x: 0.0,
                    delta_y: -1.0
                },
                &context
            ));
        }
        dropdown.handle_event(press(bottom.x, bottom.y), &context);
        assert_eq!(dropdown.selected(), Some("8"));
        dropdown.handle_event(press(30.0, 30.0), &context);
        dropdown.handle_event(press(bottom.x, bottom.y), &context);
        assert_eq!(dropdown.selected(), Some("8"), "opens at the selected one");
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
            position: Point::new(20.0, 18.0),
            button: 0,
        });
        assert!(!tree
            .component::<Dropdown>(ComponentId(10))
            .unwrap()
            .is_open());
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 18.0),
            button: 0,
        });
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 10.0 + 28.0 + 3.0 + 33.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<Dropdown>(ComponentId(10))
                .unwrap()
                .selected_index(),
            1
        );
    }

    #[test]
    fn context_menu_scrolls_selects_and_dismisses_with_escape() {
        use crate::Button;

        let mut tree = UiTree::new(240.0, 220.0, 1.0);
        let mut menu = ContextMenu::new(
            ComponentId(38),
            ["Open", "Copy", "Invite", "Pin", "Mute", "Block", "Remove"],
        );
        menu.set_bounds(Rect::new(10.0, 10.0, 138.0, 28.0));
        tree.add(None, Box::new(menu)).unwrap();
        let mut outside = Button::new(ComponentId(39), "Outside");
        outside.set_bounds(Rect::new(170.0, 180.0, 60.0, 28.0));
        tree.add(None, Box::new(outside)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 1,
        });
        assert!(tree
            .component::<ContextMenu>(ComponentId(38))
            .unwrap()
            .is_open());
        tree.dispatch(UiEvent::Scroll {
            position: Point::new(20.0, 60.0),
            delta_y: -1.0,
            delta_x: 0.0,
        });
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 48.0),
            button: 0,
        });
        let selected = tree.component::<ContextMenu>(ComponentId(38)).unwrap();
        assert_eq!(selected.selected_index(), 1);
        assert_eq!(selected.activation_count(), 1);
        assert!(!selected.is_open());

        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 1,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Escape,
            shift: false,
        });
        assert!(!tree
            .component::<ContextMenu>(ComponentId(38))
            .unwrap()
            .is_open());

        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 1,
        });
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(180.0, 190.0),
            button: 0,
        });
        assert!(!tree
            .component::<ContextMenu>(ComponentId(38))
            .unwrap()
            .is_open());
        tree.dispatch(UiEvent::PointerUp {
            position: Point::new(180.0, 190.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<Button>(ComponentId(39))
                .unwrap()
                .activation_count(),
            1
        );
    }

    #[test]
    fn context_menu_draws_only_while_its_overlay_is_open() {
        let mut tree = UiTree::new(240.0, 220.0, 1.0);
        let mut menu = ContextMenu::new(ComponentId(40), ["Open", "Copy"]);
        menu.set_bounds(Rect::new(10.0, 10.0, 138.0, 1.0));
        tree.add(None, Box::new(menu)).unwrap();

        let mut commands = CommandBuffer::new();
        tree.paint(&mut commands);
        assert!(commands.commands().is_empty());

        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(10.0, 10.0),
            button: 1,
        });
        tree.dispatch(UiEvent::Frame { delta_seconds: 0.2 });
        commands.clear();
        tree.paint(&mut commands);
        assert!(commands
            .commands()
            .iter()
            .any(|command| matches!(command, maple_ui_render::DrawCommand::StyledText { value, .. } if value == "Open")));
    }

    #[test]
    fn searchable_dropdown_filters_and_selects_by_keyboard() {
        let mut tree = UiTree::new(220.0, 180.0, 1.0);
        let mut dropdown = SearchableDropdown::new(
            ComponentId(31),
            ["Maple Graphite", "Forest", "Ocean", "Frost"],
        );
        dropdown.set_bounds(Rect::new(10.0, 10.0, 150.0, 28.0));
        tree.add(None, Box::new(dropdown)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 0,
        });
        tree.dispatch(UiEvent::TextInput { text: "f".into() });
        let filtered = tree
            .component::<SearchableDropdown>(ComponentId(31))
            .unwrap();
        assert_eq!(filtered.filtered_count(), 2);
        assert_eq!(filtered.query(), "f");
        tree.dispatch(UiEvent::KeyDown {
            key: Key::ArrowDown,
            shift: false,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Enter,
            shift: false,
        });
        let selected = tree
            .component::<SearchableDropdown>(ComponentId(31))
            .unwrap();
        assert_eq!(selected.selected(), Some("Frost"));
        assert!(!selected.is_open());
    }

    #[test]
    fn hud_widget_row_supports_pointer_and_keyboard_actions() {
        let mut tree = UiTree::new(360.0, 100.0, 1.0);
        let mut row = HudWidgetRow::new(ComponentId(32), "FPS", "Performance overlay");
        row.set_bounds(Rect::new(10.0, 10.0, 300.0, 60.0));
        tree.add(None, Box::new(row)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(240.0, 40.0),
            button: 0,
        });
        tree.dispatch(UiEvent::PointerUp {
            position: Point::new(240.0, 40.0),
            button: 0,
        });
        assert!(!tree
            .component::<HudWidgetRow>(ComponentId(32))
            .unwrap()
            .enabled());
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Space,
            shift: false,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::Enter,
            shift: false,
        });
        let row = tree.component::<HudWidgetRow>(ComponentId(32)).unwrap();
        assert!(row.enabled());
        assert_eq!(row.settings_activations(), 1);
    }

    #[test]
    fn stepped_slider_clamps_values_and_uses_home_end() {
        let mut tree = UiTree::new(240.0, 80.0, 1.0);
        let slider = Slider::new(ComponentId(33), "Scale", 0.0, 10.0, 3.4).with_step(2.0);
        let mut slider = slider;
        slider.set_bounds(Rect::new(10.0, 10.0, 180.0, 34.0));
        assert_eq!(slider.value(), 4.0);
        tree.add(None, Box::new(slider)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(40.0, 20.0),
            button: 0,
        });
        tree.dispatch(UiEvent::KeyDown {
            key: Key::End,
            shift: false,
        });
        assert_eq!(
            tree.component::<Slider>(ComponentId(33)).unwrap().value(),
            10.0
        );
    }

    #[test]
    fn pointer_cancel_stops_slider_dragging() {
        let mut slider = Slider::new(ComponentId(330), "Scale", 0.0, 100.0, 0.0);
        slider.set_bounds(Rect::new(10.0, 10.0, 180.0, 28.0));
        let context = UiContext::new(220.0, 80.0, 1.0);
        assert!(slider.handle_event(
            UiEvent::PointerDown {
                position: Point::new(40.0, 20.0),
                button: 0
            },
            &context
        ));
        let before_cancel = slider.value();
        assert!(slider.handle_event(UiEvent::PointerCancelled { button: 0 }, &context));
        assert!(!slider.handle_event(
            UiEvent::PointerMoved {
                position: Point::new(180.0, 20.0)
            },
            &context
        ));
        assert_eq!(slider.value(), before_cancel);
    }

    #[test]
    fn dialog_exposes_confirm_and_cancel_results() {
        let mut tree = UiTree::new(400.0, 240.0, 1.0);
        let mut dialog = Dialog::new(ComponentId(34), "Remove", "Remove this HUD widget?")
            .with_actions("Remove", "Keep");
        dialog.set_bounds(Rect::new(0.0, 0.0, 400.0, 240.0));
        dialog.open(tree.context());
        tree.add(None, Box::new(dialog)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(280.0, 148.0),
            button: 0,
        });
        tree.dispatch(UiEvent::PointerUp {
            position: Point::new(280.0, 148.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<Dialog>(ComponentId(34)).unwrap().result,
            Some(DialogAction::Confirmed)
        );
    }

    #[test]
    fn without_animations_controls_change_at_once() {
        for animations in [true, false] {
            let mut context = UiContext::new(400.0, 240.0, 1.0);
            context.set_theme(maple_ui_core::Theme {
                animations,
                ..maple_ui_core::Theme::default()
            });
            let mut dialog = Dialog::new(ComponentId(35), "Remove", "Remove this HUD widget?");
            dialog.open(&context);
            let mut switch = Switch::new(ComponentId(36), "Enabled");
            switch.set_bounds(Rect::new(0.0, 0.0, 200.0, 20.0));
            let position = Point::new(10.0, 10.0);
            switch.handle_event(
                UiEvent::PointerDown {
                    position,
                    button: 0,
                },
                &context,
            );
            switch.handle_event(
                UiEvent::PointerUp {
                    position,
                    button: 0,
                },
                &context,
            );
            assert!(switch.checked());
            let now = context.time_seconds();
            let shown = if animations { 0.0 } else { 1.0 };
            assert_eq!(dialog.progress.value(now), shown);
            assert_eq!(switch.inner.progress.value(now), shown);
        }
    }

    #[test]
    fn dialog_actions_can_be_updated_for_contextual_confirmations() {
        let mut dialog = Dialog::new(ComponentId(41), "Reset", "Reset settings?")
            .with_actions("Reset position", "Cancel");
        dialog.set_actions("Reset", "Cancel");
        assert_eq!(dialog.confirm_label, "Reset");
        assert_eq!(dialog.cancel_label, "Cancel");
    }

    #[test]
    fn dialog_tabs_between_actions_and_enter_activates_the_focused_action() {
        let context = UiContext::new(400.0, 240.0, 1.0);
        let mut dialog = Dialog::new(ComponentId(39), "Confirm", "Keep this change?");
        dialog.set_bounds(Rect::new(0.0, 0.0, 400.0, 240.0));
        dialog.open(&context);
        assert_eq!(dialog.focused_action(), DialogAction::Confirmed);

        assert!(dialog.handle_event(
            UiEvent::KeyDown {
                key: Key::Tab,
                shift: false,
            },
            &context,
        ));
        assert_eq!(dialog.focused_action(), DialogAction::Cancelled);
        dialog.handle_event(
            UiEvent::KeyDown {
                key: Key::Enter,
                shift: false,
            },
            &context,
        );
        assert_eq!(dialog.take_result(), Some(DialogAction::Cancelled));
    }

    #[test]
    fn narrow_dialog_stacks_actions_and_wraps_message_within_the_viewport() {
        let context = UiContext::new(180.0, 160.0, 1.0);
        let mut dialog = Dialog::new(
            ComponentId(40),
            "Remove widget",
            "This longer explanation wraps to several lines while keeping both actions visible.",
        );
        dialog.set_bounds(Rect::new(0.0, 0.0, 180.0, 160.0));
        dialog.open(&context);
        let panel = dialog.panel_bounds(&context);
        let cancel = dialog.action_bounds(DialogAction::Cancelled, &context);
        let confirm = dialog.action_bounds(DialogAction::Confirmed, &context);
        assert!(panel.width <= 148.0);
        assert!(panel.height <= 136.0);
        assert!(cancel.x >= panel.x && cancel.x + cancel.width <= panel.x + panel.width);
        assert!(confirm.x >= panel.x && confirm.x + confirm.width <= panel.x + panel.width);
        assert!(cancel.y < confirm.y);
        assert!(confirm.y + confirm.height <= panel.y + panel.height);
    }

    #[test]
    fn tabs_navigate_with_pointer_and_home_end_keys() {
        let mut tree = UiTree::new(220.0, 80.0, 1.0);
        let mut tabs = Tabs::new(ComponentId(36), ["Mods", "HUD", "Settings"]);
        tabs.set_bounds(Rect::new(10.0, 10.0, 180.0, 28.0));
        tree.add(None, Box::new(tabs)).unwrap();
        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(110.0, 20.0),
            button: 0,
        });
        assert_eq!(
            tree.component::<Tabs>(ComponentId(36))
                .unwrap()
                .selected_index(),
            1
        );
        tree.dispatch(UiEvent::KeyDown {
            key: Key::End,
            shift: false,
        });
        assert_eq!(
            tree.component::<Tabs>(ComponentId(36))
                .unwrap()
                .selected_index(),
            2
        );
    }

    #[test]
    fn long_tab_names_get_as_much_room_at_their_sides_as_short_ones() {
        let mut tree = UiTree::new(400.0, 80.0, 1.0);
        let mut tabs = Tabs::new(ComponentId(36), ["All", "HUD", "Movement", "Utility"]);
        tabs.set_bounds(Rect::new(10.0, 10.0, 300.0, 28.0));
        tree.add(None, Box::new(tabs)).unwrap();
        let context = tree.context();
        let tabs = tree.component::<Tabs>(ComponentId(36)).unwrap();
        let edges = tabs.edges(context);
        assert_eq!(edges.len(), 5);
        assert!((edges[4] - 310.0).abs() < 0.01, "the tabs fill the row");
        assert!(edges[3] - edges[2] > edges[1] - edges[0] + 10.0);
        for (index, pair) in edges.windows(2).enumerate() {
            assert_eq!(tabs.tab_at((pair[0] + pair[1]) * 0.5, context), index);
        }
        assert_eq!(tabs.tab_at(500.0, context), 3);
    }

    #[test]
    fn a_disabled_switch_is_paler_than_one_that_can_be_changed() {
        use maple_ui_render::{CommandBuffer, DrawCommand};
        let track = |disabled: bool| {
            let mut tree = UiTree::new(220.0, 80.0, 1.0);
            let mut switch = Switch::new(ComponentId(40), "Option");
            switch.set_bounds(Rect::new(10.0, 10.0, 180.0, 28.0));
            switch.set_checked(true);
            switch.set_disabled(disabled);
            tree.add(None, Box::new(switch)).unwrap();
            let mut commands = CommandBuffer::default();
            tree.paint(&mut commands);
            commands
                .commands()
                .iter()
                .find_map(|command| match command {
                    DrawCommand::RoundedRect { fill, .. } => Some(*fill),
                    _ => None,
                })
                .unwrap()
        };
        assert_ne!(track(true), track(false));
    }

    #[test]
    fn tooltip_uses_a_short_hover_delay_and_fades_in() {
        use maple_ui_render::CommandBuffer;
        let mut tree = UiTree::new(220.0, 80.0, 1.0);
        let mut tooltip = Tooltip::new(ComponentId(37), "Helpful detail");
        tooltip.set_bounds(Rect::new(10.0, 10.0, 40.0, 28.0));
        tree.add(None, Box::new(tooltip)).unwrap();
        tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(20.0, 20.0),
        });
        for _ in 0..3 {
            tree.dispatch(UiEvent::Frame { delta_seconds: 0.1 });
        }
        let mut commands = CommandBuffer::new();
        tree.paint(&mut commands);
        assert!(commands.commands().is_empty());
        for _ in 0..3 {
            tree.dispatch(UiEvent::Frame { delta_seconds: 0.1 });
        }
        tree.paint(&mut commands);
        assert!(commands.commands().len() >= 2);
    }

    #[test]
    fn tooltip_can_follow_keyboard_focus_and_exposes_its_label() {
        use maple_ui_render::{CommandBuffer, DrawCommand};
        let owner = ComponentId(380);
        let mut tree = UiTree::new(220.0, 80.0, 1.0);
        tree.add(None, Box::new(Switch::new(owner, "Enabled")))
            .unwrap();
        let mut tooltip =
            Tooltip::new(ComponentId(381), "Toggle the selected feature").for_focus(owner);
        tooltip.set_bounds(Rect::new(10.0, 10.0, 48.0, 28.0));
        assert_eq!(
            tooltip.accessibility().unwrap().role,
            AccessibilityRole::Tooltip
        );
        tree.add(None, Box::new(tooltip)).unwrap();
        assert!(tree.focus_component(owner));
        for _ in 0..7 {
            tree.dispatch(UiEvent::Frame { delta_seconds: 0.1 });
        }
        let mut commands = CommandBuffer::new();
        tree.paint(&mut commands);
        assert!(commands
            .commands()
            .iter()
            .any(|command| matches!(command, DrawCommand::BackdropBlur { .. })));
    }
}
