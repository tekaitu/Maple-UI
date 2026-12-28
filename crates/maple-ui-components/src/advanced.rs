//! Higher-level controls and content primitives built from the shared Maple-UI contracts.

use std::any::Any;

use maple_ui_core::{
    AccessibilityNode, AccessibilityRole, Axis, Color, Component, ComponentId, Easing, FontWeight,
    GradientAxis, GradientStop, Key, Modifiers, Painter, Point, Rect, Size, TextAlign, TextStyle,
    TextureHandle, Transition, UiContext, UiEvent,
};

use crate::cards::wrap_lines;
use crate::controls::{draw_label, draw_surface, fade_color, mix_color, place_popup};

fn text(painter: &mut dyn Painter, value: &str, x: f32, y: f32, color: Color, size: f32) {
    let mut style = TextStyle::body()
        .with_color(color)
        .with_weight(FontWeight::Medium);
    style.font_size = size;
    style.line_height = size + 2.0;
    painter.styled_text(value, x, y, style);
}

/// A physical key and modifier combination, independent of the host's key naming convention.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyChord {
    pub key: u32,
    pub modifiers: Modifiers,
}

impl KeyChord {
    pub const fn new(key: u32, modifiers: Modifiers) -> Self {
        Self { key, modifiers }
    }

    pub fn label(self) -> String {
        let mut parts = Vec::with_capacity(5);
        if self.modifiers.control {
            parts.push("Ctrl".to_owned());
        }
        if self.modifiers.alt {
            parts.push("Alt".to_owned());
        }
        if self.modifiers.shift {
            parts.push("Shift".to_owned());
        }
        if self.modifiers.meta {
            parts.push("Meta".to_owned());
        }
        parts.push(key_label(self.key));
        parts.join("+")
    }
}

fn key_label(key: u32) -> String {
    match key {
        32 => "Space".into(),
        256 => "Escape".into(),
        257 => "Enter".into(),
        258 => "Tab".into(),
        259 => "Backspace".into(),
        260 => "Insert".into(),
        261 => "Delete".into(),
        262 => "Right".into(),
        263 => "Left".into(),
        264 => "Down".into(),
        265 => "Up".into(),
        266 => "Page Up".into(),
        267 => "Page Down".into(),
        268 => "Home".into(),
        269 => "End".into(),
        290..=313 => format!("F{}", key - 289),
        48..=57 | 65..=90 => char::from_u32(key).unwrap_or('?').to_string(),
        _ => format!("Key {key}"),
    }
}

/// Keyboard-binding editor with explicit capture, cancellation, clear and conflict reporting.
pub struct KeybindCapture {
    id: ComponentId,
    bounds: Rect,
    label: String,
    chord: Option<KeyChord>,
    conflicts: Vec<(String, KeyChord)>,
    conflict: Option<String>,
    capturing: bool,
    focused: bool,
    hovered: bool,
    disabled: bool,
}

impl KeybindCapture {
    pub fn new(id: ComponentId, label: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            chord: None,
            conflicts: Vec::new(),
            conflict: None,
            capturing: false,
            focused: false,
            hovered: false,
            disabled: false,
        }
    }
    pub fn with_chord(mut self, chord: KeyChord) -> Self {
        self.chord = Some(chord);
        self
    }
    pub fn set_conflicts(&mut self, bindings: impl IntoIterator<Item = (String, KeyChord)>) {
        self.conflicts = bindings.into_iter().collect();
    }
    pub fn chord(&self) -> Option<KeyChord> {
        self.chord
    }
    pub fn conflict(&self) -> Option<&str> {
        self.conflict.as_deref()
    }
    pub fn is_capturing(&self) -> bool {
        self.capturing
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        if disabled {
            self.capturing = false;
        }
    }
    fn accept(&mut self, chord: KeyChord) {
        if let Some((name, _)) = self.conflicts.iter().find(|(_, current)| *current == chord) {
            self.conflict = Some(name.clone());
            return;
        }
        self.chord = Some(chord);
        self.conflict = None;
        self.capturing = false;
    }
}

impl Component for KeybindCapture {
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
        Size::new(230.0, 34.0)
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Button,
            label: self.label.clone(),
            value: Some(if self.capturing {
                "Press a key".into()
            } else {
                self.chord.map_or_else(|| "Unbound".into(), KeyChord::label)
            }),
            hint: self
                .conflict
                .as_ref()
                .map(|name| format!("Conflicts with {name}")),
            enabled: !self.disabled,
            selected: self.capturing,
            expanded: self.capturing,
        })
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::PointerMoved { .. } => {
                self.hovered = self.bounds.contains(context.pointer()) && !self.disabled;
                self.hovered
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                self.capturing = !self.capturing;
                self.conflict = None;
                true
            }
            UiEvent::PointerCancelled { .. } => {
                self.capturing = false;
                true
            }
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                if !focused {
                    self.capturing = false;
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if self.capturing => {
                self.capturing = false;
                self.conflict = None;
                true
            }
            UiEvent::KeyDown {
                key: Key::Backspace | Key::Delete,
                ..
            } if self.capturing => {
                self.chord = None;
                self.conflict = None;
                self.capturing = false;
                true
            }
            UiEvent::KeyDownWithModifiers {
                key: Key::Escape, ..
            } if self.capturing => {
                self.capturing = false;
                self.conflict = None;
                true
            }
            UiEvent::KeyDownWithModifiers {
                key: Key::Backspace | Key::Delete,
                ..
            } if self.capturing => {
                self.chord = None;
                self.conflict = None;
                self.capturing = false;
                true
            }
            UiEvent::KeyDownWithModifiers {
                key: Key::Other(key),
                modifiers,
            } if self.capturing => {
                if !(340..=347).contains(&key) {
                    self.accept(KeyChord::new(key, modifiers));
                }
                true
            }
            UiEvent::KeyDownWithModifiers {
                key: Key::Enter, ..
            } if self.capturing => {
                self.capturing = false;
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let value = if self.capturing {
            "Press a key…".to_owned()
        } else {
            self.chord.map_or_else(|| "Unbound".into(), KeyChord::label)
        };
        let border = if self.conflict.is_some() {
            theme.colors.danger
        } else if self.focused || self.capturing {
            theme.colors.border_focus
        } else {
            theme.colors.border
        };
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(0),
            if self.disabled {
                theme.colors.disabled
            } else if self.hovered {
                theme.colors.raised
            } else {
                theme.colors.surface
            },
            border,
        );
        text(
            painter,
            &self.label,
            self.bounds.x + 9.0,
            self.bounds.y + 5.0,
            if self.disabled {
                theme.colors.muted
            } else {
                theme.colors.text
            },
            9.0,
        );
        let value_color = if self.conflict.is_some() {
            theme.colors.danger
        } else {
            theme.colors.primary
        };
        let value = self
            .conflict
            .as_ref()
            .map_or(value, |name| format!("Conflict: {name}"));
        painter.styled_text(
            &value,
            self.bounds.x + self.bounds.width - 9.0,
            self.bounds.y + 7.0,
            TextStyle::small()
                .with_color(value_color)
                .with_align(TextAlign::Right),
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PickerDrag {
    SaturationValue,
    Hue,
    Alpha,
}

/// HSV color editor with alpha control and an editable `#RRGGBBAA` value field.
pub struct ColorPicker {
    id: ComponentId,
    bounds: Rect,
    hue: f32,
    saturation: f32,
    value: f32,
    alpha: f32,
    focused: bool,
    disabled: bool,
    dragging: Option<PickerDrag>,
    editing_hex: bool,
    hex_draft: String,
    invalid_hex: bool,
    opaque: bool,
}

impl ColorPicker {
    pub fn new(id: ComponentId, color: Color) -> Self {
        let (hue, saturation, value, alpha) = rgba_to_hsva(color);
        Self {
            id,
            bounds: Rect::default(),
            hue,
            saturation,
            value,
            alpha,
            focused: false,
            disabled: false,
            dragging: None,
            editing_hex: false,
            hex_draft: color_hex(color),
            invalid_hex: false,
            opaque: false,
        }
    }
    /// Picks colors without transparency, written as `#RRGGBB`.
    pub fn opaque(mut self) -> Self {
        self.opaque = true;
        self.set_color(Color(self.color().0 | 0xFF00_0000));
        self
    }
    fn code(&self, color: Color) -> String {
        let mut code = color_hex(color);
        if self.opaque {
            code.truncate(7);
        }
        code
    }
    pub fn color(&self) -> Color {
        hsva_to_rgba(self.hue, self.saturation, self.value, self.alpha)
    }
    pub fn set_color(&mut self, color: Color) {
        (self.hue, self.saturation, self.value, self.alpha) = rgba_to_hsva(color);
        self.hex_draft = self.code(color);
        self.invalid_hex = false;
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        if disabled {
            self.dragging = None;
            self.editing_hex = false;
        }
    }
    pub fn hex_value(&self) -> String {
        self.code(self.color())
    }
    fn regions(&self) -> (Rect, Rect, Rect, Rect) {
        let pad = 8.0;
        let field_h = 22.0;
        let gap = 7.0;
        // Without an alpha strip the space goes to the color field.
        let strip = if self.opaque { 0.0 } else { gap };
        let top_h = (self.bounds.height - pad * 2.0 - field_h - gap - strip).max(24.0);
        let hue_w = 12.0;
        let sv_w = (self.bounds.width - pad * 2.0 - hue_w - gap).max(32.0);
        let sv = Rect::new(self.bounds.x + pad, self.bounds.y + pad, sv_w, top_h);
        let hue = Rect::new(sv.x + sv.width + gap, sv.y, hue_w, top_h);
        let alpha = Rect::new(
            self.bounds.x + pad,
            sv.y + top_h + gap,
            self.bounds.width - pad * 2.0,
            strip,
        );
        let hex = Rect::new(
            self.bounds.x + pad,
            alpha.y + if self.opaque { 0.0 } else { 11.0 },
            self.bounds.width - pad * 2.0,
            field_h,
        );
        (sv, hue, alpha, hex)
    }
    fn update_drag(&mut self, position: Point) {
        let (sv, hue, alpha, _) = self.regions();
        match self.dragging {
            Some(PickerDrag::SaturationValue) => {
                self.saturation = ((position.x - sv.x) / sv.width).clamp(0.0, 1.0);
                self.value = (1.0 - (position.y - sv.y) / sv.height).clamp(0.0, 1.0);
            }
            Some(PickerDrag::Hue) => self.hue = ((position.y - hue.y) / hue.height).clamp(0.0, 1.0),
            Some(PickerDrag::Alpha) => {
                self.alpha = ((position.x - alpha.x) / alpha.width).clamp(0.0, 1.0)
            }
            None => {}
        }
        self.hex_draft = self.code(self.color());
    }
    fn commit_hex(&mut self) -> bool {
        let parsed = parse_hex_color(&self.hex_draft, self.alpha);
        if let Some(color) = parsed {
            self.set_color(color);
            self.editing_hex = false;
            true
        } else {
            self.invalid_hex = true;
            false
        }
    }
}

impl Component for ColorPicker {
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
        Size::new(190.0, 132.0)
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::ColorPicker,
            label: "Color".into(),
            value: Some(self.hex_value()),
            hint: Some("Edit hexadecimal color or use the color and alpha controls".into()),
            enabled: !self.disabled,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent, _context: &UiContext) -> bool {
        let (sv, hue, alpha, hex) = self.regions();
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                if !focused {
                    self.editing_hex = false;
                }
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                if hex.contains(position) {
                    self.editing_hex = true;
                    self.hex_draft = self.hex_value();
                    self.invalid_hex = false;
                } else if sv.contains(position) {
                    self.dragging = Some(PickerDrag::SaturationValue);
                    self.update_drag(position);
                } else if hue.contains(position) {
                    self.dragging = Some(PickerDrag::Hue);
                    self.update_drag(position);
                } else if alpha.contains(position) {
                    self.dragging = Some(PickerDrag::Alpha);
                    self.update_drag(position);
                }
                true
            }
            UiEvent::PointerMoved { position } if self.dragging.is_some() && !self.disabled => {
                self.update_drag(position);
                true
            }
            UiEvent::PointerUp { button: 0, .. } | UiEvent::PointerCancelled { button: 0 } => {
                self.dragging = None;
                true
            }
            UiEvent::TextInput { text } if self.editing_hex && !self.disabled => {
                for ch in text
                    .chars()
                    .filter(|ch| ch.is_ascii_hexdigit() || *ch == '#')
                {
                    if self.hex_draft.len() < if self.opaque { 7 } else { 9 } {
                        self.hex_draft.push(ch.to_ascii_uppercase());
                    }
                }
                self.invalid_hex = false;
                true
            }
            UiEvent::KeyDown {
                key: Key::Backspace,
                ..
            } if self.editing_hex && !self.hex_draft.is_empty() => {
                self.hex_draft.pop();
                self.invalid_hex = false;
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter, ..
            } if self.editing_hex => self.commit_hex(),
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if self.editing_hex => {
                self.editing_hex = false;
                self.hex_draft = self.hex_value();
                self.invalid_hex = false;
                true
            }
            UiEvent::KeyDownWithModifiers {
                key: Key::Other(65),
                modifiers: Modifiers { control: true, .. } | Modifiers { meta: true, .. },
            } if self.editing_hex => {
                self.hex_draft = "#".into();
                self.invalid_hex = false;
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
            theme.colors.surface,
            if self.invalid_hex {
                theme.colors.danger
            } else if self.focused {
                theme.colors.border_focus
            } else {
                theme.colors.border
            },
        );
        let (sv, hue, alpha, hex) = self.regions();
        let pure_hue = hsva_to_rgba(self.hue, 1.0, 1.0, 1.0);
        painter.linear_gradient(
            sv,
            &[
                GradientStop::new(0.0, Color(0xFFFF_FFFF)),
                GradientStop::new(1.0, pure_hue),
            ],
            GradientAxis::Horizontal,
        );
        painter.linear_gradient(
            sv,
            &[
                GradientStop::new(0.0, Color(0x0000_0000)),
                GradientStop::new(1.0, Color(0xFF00_0000)),
            ],
            GradientAxis::Vertical,
        );
        painter.linear_gradient(
            hue,
            &[
                GradientStop::new(0.0, Color(0xFFFF_0000)),
                GradientStop::new(0.17, Color(0xFFFF_FF00)),
                GradientStop::new(0.34, Color(0xFF00_FF00)),
                GradientStop::new(0.51, Color(0xFF00_FFFF)),
                GradientStop::new(0.68, Color(0xFF00_00FF)),
                GradientStop::new(0.85, Color(0xFFFF_00FF)),
                GradientStop::new(1.0, Color(0xFFFF_0000)),
            ],
            GradientAxis::Vertical,
        );
        painter.rounded_rect(
            Rect::new(
                hue.x - 1.0,
                hue.y + self.hue * hue.height - 1.5,
                hue.width + 2.0,
                3.0,
            ),
            1.0,
            theme.colors.text,
            Color(0x9900_0000),
        );
        painter.rounded_rect(
            Rect::new(
                sv.x + self.saturation * sv.width - 3.0,
                sv.y + (1.0 - self.value) * sv.height - 3.0,
                6.0,
                6.0,
            ),
            3.0,
            Color::TRANSPARENT,
            theme.colors.text,
        );
        if !self.opaque {
            painter.rounded_rect(alpha, 3.0, Color(0xFF35_3940), Color::TRANSPARENT);
            painter.linear_gradient(
                alpha,
                &[
                    GradientStop::new(0.0, Color(self.color().0 & 0x00FF_FFFF)),
                    GradientStop::new(1.0, self.color()),
                ],
                GradientAxis::Horizontal,
            );
            painter.rounded_rect(
                Rect::new(
                    alpha.x + self.alpha * alpha.width - 2.0,
                    alpha.y - 2.0,
                    4.0,
                    alpha.height + 4.0,
                ),
                2.0,
                theme.colors.text,
                Color::TRANSPARENT,
            );
        }
        painter.rounded_rect(
            hex,
            4.0,
            if self.invalid_hex {
                Color(0x332E_9090)
            } else {
                theme.colors.raised
            },
            if self.invalid_hex {
                theme.colors.danger
            } else {
                theme.colors.border
            },
        );
        let value = if self.editing_hex {
            &self.hex_draft
        } else {
            &self.hex_value()
        };
        draw_label(
            painter,
            value,
            hex.x + 7.0,
            hex.y + 5.0,
            theme.colors.text,
            TextAlign::Left,
        );
        draw_label(
            painter,
            if self.invalid_hex {
                "Invalid"
            } else {
                if self.opaque {
                    "HEX"
                } else {
                    "HEX · RGBA"
                }
            },
            hex.x + hex.width - 7.0,
            hex.y + 5.0,
            if self.invalid_hex {
                theme.colors.danger
            } else {
                theme.colors.muted
            },
            TextAlign::Right,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn color_hex(color: Color) -> String {
    format!(
        "#{:06X}{:02X}",
        color.0 & 0x00FF_FFFF,
        (color.0 >> 24) & 0xFF
    )
}
fn parse_hex_color(value: &str, current_alpha: f32) -> Option<Color> {
    let digits = value.trim().strip_prefix('#').unwrap_or(value.trim());
    if digits.len() == 6 {
        u32::from_str_radix(digits, 16)
            .ok()
            .map(|rgb| Color(((current_alpha * 255.0).round() as u32) << 24 | rgb))
    } else if digits.len() == 8 {
        u32::from_str_radix(digits, 16)
            .ok()
            .map(|rgba| Color((rgba & 0xFF) << 24 | rgba >> 8))
    } else {
        None
    }
}
fn rgba_to_hsva(color: Color) -> (f32, f32, f32, f32) {
    let r = ((color.0 >> 16) & 255) as f32 / 255.0;
    let g = ((color.0 >> 8) & 255) as f32 / 255.0;
    let b = (color.0 & 255) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta <= f32::EPSILON {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };
    (
        hue,
        if max <= f32::EPSILON {
            0.0
        } else {
            delta / max
        },
        max,
        ((color.0 >> 24) & 255) as f32 / 255.0,
    )
}
fn hsva_to_rgba(h: f32, s: f32, v: f32, a: f32) -> Color {
    let sector = (h.rem_euclid(1.0) * 6.0).floor();
    let fraction = h.rem_euclid(1.0) * 6.0 - sector;
    let p = v * (1.0 - s);
    let q = v * (1.0 - fraction * s);
    let t = v * (1.0 - (1.0 - fraction) * s);
    let (r, g, b) = match sector as u32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color(
        ((a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24
            | ((r * 255.0).round() as u32) << 16
            | ((g * 255.0).round() as u32) << 8
            | (b * 255.0).round() as u32,
    )
}

/// Determinate horizontal progress indicator with accessible range semantics.
pub struct ProgressBar {
    id: ComponentId,
    bounds: Rect,
    value: f32,
    label: String,
    disabled: bool,
}
impl ProgressBar {
    pub fn new(id: ComponentId, label: impl Into<String>, value: f32) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            value: finite_progress(value),
            label: label.into(),
            disabled: false,
        }
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    pub fn set_value(&mut self, value: f32) {
        self.value = finite_progress(value);
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
}
impl Component for ProgressBar {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(180.0, 28.0)
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Progress,
            label: self.label.clone(),
            value: Some(format!("{}%", (self.value * 100.0).round() as u32)),
            hint: None,
            enabled: !self.disabled,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent, _: &UiContext) -> bool {
        matches!(event, UiEvent::Frame { .. })
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        let track = Rect::new(
            self.bounds.x,
            self.bounds.y + 10.0,
            self.bounds.width,
            self.bounds.height.min(8.0),
        );
        p.rounded_rect(track, 4.0, t.colors.raised, t.colors.border);
        let fill = Rect::new(track.x, track.y, track.width * self.value, track.height);
        p.rounded_rect(
            fill,
            4.0,
            if self.disabled {
                t.colors.disabled
            } else {
                t.colors.primary
            },
            Color::TRANSPARENT,
        );
        draw_label(
            p,
            &self.label,
            self.bounds.x,
            self.bounds.y,
            if self.disabled {
                t.colors.muted
            } else {
                t.colors.text
            },
            TextAlign::Left,
        );
        draw_label(
            p,
            &format!("{}%", (self.value * 100.0).round() as u32),
            self.bounds.x + self.bounds.width,
            self.bounds.y,
            t.colors.muted,
            TextAlign::Right,
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
fn finite_progress(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Lightweight animated loading stripe. It uses only frame time supplied by the host.
pub struct LoadingIndicator {
    id: ComponentId,
    bounds: Rect,
    label: String,
    phase: f32,
    disabled: bool,
}
impl LoadingIndicator {
    pub fn new(id: ComponentId, label: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            phase: 0.0,
            disabled: false,
        }
    }
    pub fn set_disabled(&mut self, v: bool) {
        self.disabled = v
    }
}
impl Component for LoadingIndicator {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(180.0, 28.0)
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Progress,
            label: self.label.clone(),
            value: Some("Loading".into()),
            hint: Some("Indeterminate progress".into()),
            enabled: !self.disabled,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent, _: &UiContext) -> bool {
        if let UiEvent::Frame { delta_seconds } = event {
            self.phase = (self.phase + delta_seconds.max(0.0) * 0.9).rem_euclid(1.0);
            true
        } else {
            false
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        draw_label(
            p,
            &self.label,
            self.bounds.x,
            self.bounds.y,
            if self.disabled {
                t.colors.muted
            } else {
                t.colors.text
            },
            TextAlign::Left,
        );
        let track = Rect::new(self.bounds.x, self.bounds.y + 14.0, self.bounds.width, 5.0);
        p.rounded_rect(track, 3.0, t.colors.raised, Color::TRANSPARENT);
        let width = (track.width * 0.32).max(8.0);
        let x = track.x + (track.width + width) * self.phase - width;
        p.push_clip(track);
        p.rounded_rect(
            Rect::new(x, track.y, width, track.height),
            3.0,
            if self.disabled {
                t.colors.disabled
            } else {
                t.colors.primary
            },
            Color::TRANSPARENT,
        );
        p.pop_clip();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Searchable multi-select popup. Selected values are stable option indices and survive filtering.
pub struct SearchableMultiSelect {
    id: ComponentId,
    bounds: Rect,
    options: Vec<String>,
    normalized: Vec<String>,
    selected: Vec<usize>,
    query: String,
    normalized_query: String,
    active: usize,
    scroll: usize,
    open: bool,
    focused: bool,
    disabled: bool,
    progress: Transition,
}
impl SearchableMultiSelect {
    pub fn new(id: ComponentId, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let options: Vec<String> = options.into_iter().map(Into::into).collect();
        let normalized = options.iter().map(|v| v.to_lowercase()).collect();
        Self {
            id,
            bounds: Rect::default(),
            options,
            normalized,
            selected: Vec::new(),
            query: String::new(),
            normalized_query: String::new(),
            active: 0,
            scroll: 0,
            open: false,
            focused: false,
            disabled: false,
            progress: Transition::new(0.0),
        }
    }
    pub fn selected_indices(&self) -> &[usize] {
        &self.selected
    }
    pub fn selected_values(&self) -> impl Iterator<Item = &str> {
        self.selected
            .iter()
            .filter_map(|i| self.options.get(*i).map(String::as_str))
    }
    pub fn set_selected_indices(&mut self, values: impl IntoIterator<Item = usize>) {
        self.selected = values
            .into_iter()
            .filter(|i| *i < self.options.len())
            .collect();
        self.selected.sort_unstable();
        self.selected.dedup();
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn query(&self) -> &str {
        &self.query
    }
    fn filtered_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.normalized
            .iter()
            .enumerate()
            .filter(move |(_, s)| s.contains(&self.normalized_query))
            .map(|(i, _)| i)
    }
    fn filtered_count(&self) -> usize {
        self.filtered_indices().count()
    }
    fn option_at(&self, row: usize) -> Option<usize> {
        self.filtered_indices().nth(row)
    }
    fn set_open(&mut self, v: bool, c: &UiContext) {
        self.open = v;
        self.progress.set_target(
            if v { 1.0 } else { 0.0 },
            c.time_seconds(),
            c.transition(0.16),
            Easing::EaseOutCubic,
        );
    }
    fn popup(&self, c: &UiContext) -> Rect {
        let count = self.filtered_count().clamp(1, 5);
        place_popup(self.bounds, 22.0 * (count as f32 + 1.0), c.viewport())
    }
    fn toggle(&mut self, index: usize) {
        if let Some(pos) = self.selected.iter().position(|v| *v == index) {
            self.selected.remove(pos);
        } else {
            self.selected.push(index);
            self.selected.sort_unstable();
        }
    }
}
impl Component for SearchableMultiSelect {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, c: &UiContext) -> Size {
        Size::new(
            180.0,
            c.theme()
                .control_height_for(maple_ui_core::ComponentSize::Standard),
        )
    }
    fn focusable(&self) -> bool {
        !self.disabled
    }
    fn hit_test_overlay(&self, p: Point, context: &UiContext) -> bool {
        self.open && self.popup(context).contains(p)
    }
    fn dismiss_overlay(&mut self, p: Point, context: &UiContext) -> bool {
        if self.open && !self.popup(context).contains(p) && !self.bounds.contains(p) {
            self.set_open(false, context);
            true
        } else {
            false
        }
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::List,
            label: "Multiple selection".into(),
            value: Some(self.selected_values().collect::<Vec<_>>().join(", ")),
            hint: Some("Search, then press Space to toggle an option".into()),
            enabled: !self.disabled,
            selected: !self.selected.is_empty(),
            expanded: self.open,
        })
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                if !focused && self.open {
                    self.set_open(false, c)
                }
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                self.set_open(!self.open, c);
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.open && self.popup(c).contains(position) => {
                let popup = self.popup(c);
                if position.y >= popup.y + 22.0 {
                    let row = ((position.y - popup.y - 22.0) / 22.0).floor() as usize + self.scroll;
                    if let Some(index) = self.option_at(row) {
                        self.toggle(index)
                    }
                }
                true
            }
            UiEvent::Scroll {
                position, delta_y, ..
            } if self.open && self.popup(c).contains(position) => {
                let max = self.filtered_count().saturating_sub(5);
                self.scroll = if delta_y < 0.0 {
                    (self.scroll + 1).min(max)
                } else {
                    self.scroll.saturating_sub(1)
                };
                true
            }
            UiEvent::TextInput { text } if self.open && self.focused && !self.disabled => {
                if !text.chars().any(char::is_control) {
                    self.query.push_str(&text);
                    self.normalized_query = self.query.to_lowercase();
                    self.active = 0;
                    self.scroll = 0;
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Backspace,
                ..
            } if self.open && !self.query.is_empty() => {
                let at = self.query.char_indices().last().map_or(0, |(i, _)| i);
                self.query.truncate(at);
                self.normalized_query = self.query.to_lowercase();
                self.active = 0;
                self.scroll = 0;
                true
            }
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if self.open => {
                self.set_open(false, c);
                true
            }
            UiEvent::KeyDownWithModifiers {
                key: Key::Other(65),
                modifiers: Modifiers { control: true, .. } | Modifiers { meta: true, .. },
            } if self.open => {
                self.selected = self.filtered_indices().collect();
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowDown,
                ..
            } if self.open => {
                self.active = (self.active + 1).min(self.filtered_count().saturating_sub(1));
                if self.active >= self.scroll + 5 {
                    self.scroll = self.active + 1 - 5
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp, ..
            } if self.open => {
                self.active = self.active.saturating_sub(1);
                self.scroll = self.scroll.min(self.active);
                true
            }
            UiEvent::KeyDown {
                key: Key::Space | Key::Enter,
                ..
            } if self.open => {
                if let Some(index) = self.option_at(self.active) {
                    self.toggle(index)
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter, ..
            } if self.focused && !self.open && !self.disabled => {
                self.set_open(true, c);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        draw_surface(
            p,
            c,
            self.bounds,
            self.focused,
            self.bounds.contains(c.pointer()),
            self.disabled,
        );
        let chosen = self.selected_values().collect::<Vec<_>>().join(", ");
        let summary = if chosen.is_empty() {
            "Select options…".into()
        } else {
            chosen
        };
        draw_label(
            p,
            &summary,
            self.bounds.x + 8.0,
            self.bounds.y + (self.bounds.height - 11.0) / 2.0,
            t.colors.text,
            TextAlign::Left,
        );
        draw_label(
            p,
            if self.open { "▴" } else { "▾" },
            self.bounds.x + self.bounds.width - 12.0,
            self.bounds.y + (self.bounds.height - 11.0) / 2.0,
            t.colors.muted,
            TextAlign::Center,
        )
    }
    fn paint_overlay(&self, p: &mut dyn Painter, c: &UiContext) {
        if !self.open {
            return;
        }
        let t = c.theme();
        let popup = self.popup(c);
        let progress = self.progress.value(c.time_seconds());
        let h = popup.height * progress;
        p.backdrop_blur(Rect::new(popup.x, popup.y, popup.width, h), 5.0);
        p.shadow(
            Rect::new(popup.x, popup.y, popup.width, h),
            t.corner_radius(0),
            5.0,
            fade_color(t.colors.shadow, progress),
        );
        p.rounded_rect(
            Rect::new(popup.x, popup.y, popup.width, h),
            t.corner_radius(0),
            t.colors.surface,
            t.colors.border,
        );
        p.push_clip(Rect::new(popup.x, popup.y, popup.width, h));
        draw_label(
            p,
            &format!("Search · {} selected", self.selected.len()),
            popup.x + 8.0,
            popup.y + 6.0,
            t.colors.muted,
            TextAlign::Left,
        );
        for row in 0..5 {
            let Some(index) = self.option_at(self.scroll + row) else {
                break;
            };
            let y = popup.y + 22.0 + row as f32 * 22.0;
            if y >= popup.y + h {
                break;
            }
            let r = Rect::new(popup.x + 1.0, y, popup.width - 2.0, 22.0);
            if self.option_at(self.active) == Some(index) {
                p.rounded_rect(r, 3.0, t.colors.selected, Color::TRANSPARENT)
            }
            draw_label(
                p,
                if self.selected.contains(&index) {
                    "✓"
                } else {
                    ""
                },
                r.x + 8.0,
                r.y + 5.0,
                t.colors.primary,
                TextAlign::Left,
            );
            draw_label(
                p,
                &self.options[index],
                r.x + 24.0,
                r.y + 5.0,
                t.colors.text,
                TextAlign::Left,
            )
        }
        p.pop_clip()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
/// Exclusive radio choices with arrow-key and Home/End navigation.
pub struct RadioGroup {
    id: ComponentId,
    bounds: Rect,
    options: Vec<String>,
    selected: usize,
    axis: Axis,
    focused: bool,
    disabled: bool,
}
impl RadioGroup {
    pub fn new(id: ComponentId, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            options: options.into_iter().map(Into::into).collect(),
            selected: 0,
            axis: Axis::Vertical,
            focused: false,
            disabled: false,
        }
    }
    pub fn with_axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
    pub fn selected_index(&self) -> usize {
        self.selected
    }
    pub fn set_selected(&mut self, i: usize) {
        if !self.options.is_empty() {
            self.selected = i.min(self.options.len() - 1)
        }
    }
    pub fn set_disabled(&mut self, v: bool) {
        self.disabled = v
    }
}

/// Compact, single-choice control for a small set of peer options.
/// Unlike tabs, segmented controls keep the current value visible as one joined control.
pub struct SegmentedControl {
    id: ComponentId,
    bounds: Rect,
    options: Vec<String>,
    selected: usize,
    focused: bool,
    disabled: bool,
    transitions: Vec<Transition>,
}
impl SegmentedControl {
    pub fn new(id: ComponentId, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let options: Vec<String> = options.into_iter().map(Into::into).collect();
        let transitions = (0..options.len()).map(|_| Transition::new(0.0)).collect();
        Self {
            id,
            bounds: Rect::default(),
            options,
            selected: 0,
            focused: false,
            disabled: false,
            transitions,
        }
    }
    pub fn selected_index(&self) -> Option<usize> {
        (!self.options.is_empty()).then_some(self.selected)
    }
    pub fn set_selected(&mut self, index: usize) {
        if !self.options.is_empty() {
            self.selected = index.min(self.options.len() - 1);
        }
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
}
impl Component for SegmentedControl {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn measure(&self, _: Size, c: &UiContext) -> Size {
        Size::new(
            (self.options.len().max(1) as f32) * 62.0,
            c.theme()
                .control_height_for(maple_ui_core::ComponentSize::Standard),
        )
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.options.is_empty()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::RadioGroup,
            label: "Segmented selection".into(),
            value: self.options.get(self.selected).cloned(),
            hint: Some("Use arrow keys to change the selection".into()),
            enabled: !self.disabled,
            selected: !self.options.is_empty(),
            expanded: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent, c: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerMoved { position } if self.bounds.contains(position) => {
                let segment = ((position.x - self.bounds.x) / self.bounds.width.max(1.0)
                    * self.options.len().max(1) as f32)
                    .floor() as usize;
                for (index, transition) in self.transitions.iter_mut().enumerate() {
                    transition.set_target(
                        if index == segment { 1.0 } else { 0.0 },
                        c.time_seconds(),
                        c.transition(0.12),
                        Easing::EaseOutCubic,
                    );
                }
                false
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && self.focusable() => {
                if !self.options.is_empty() {
                    self.selected = (((position.x - self.bounds.x) / self.bounds.width.max(1.0)
                        * self.options.len() as f32)
                        .floor() as usize)
                        .min(self.options.len() - 1);
                }
                true
            }
            UiEvent::KeyDown { key, .. }
                if c.focused() == Some(self.id) && self.focusable() && !self.options.is_empty() =>
            {
                match key {
                    Key::ArrowLeft | Key::ArrowUp => {
                        self.selected = self.selected.saturating_sub(1)
                    }
                    Key::ArrowRight | Key::ArrowDown => {
                        self.selected = (self.selected + 1).min(self.options.len() - 1)
                    }
                    Key::Home => self.selected = 0,
                    Key::End => self.selected = self.options.len() - 1,
                    _ => return false,
                }
                true
            }
            UiEvent::Frame { .. } => true,
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        p.rounded_rect(
            self.bounds,
            t.corner_radius(0),
            t.colors.raised,
            t.colors.border,
        );
        if self.options.is_empty() {
            return;
        }
        let segment_width = self.bounds.width / self.options.len() as f32;
        for (index, label) in self.options.iter().enumerate() {
            let x = self.bounds.x + index as f32 * segment_width;
            let rect = Rect::new(
                x + 1.0,
                self.bounds.y + 1.0,
                (segment_width - 2.0).max(0.0),
                (self.bounds.height - 2.0).max(0.0),
            );
            if index == self.selected {
                p.rounded_rect(
                    rect,
                    t.corner_radius(0).min(5.0),
                    t.colors.primary,
                    Color::TRANSPARENT,
                );
            } else {
                let hover = self
                    .transitions
                    .get(index)
                    .map_or(0.0, |animation| animation.value(c.time_seconds()));
                if hover > 0.0 {
                    p.rounded_rect(
                        rect,
                        t.corner_radius(0).min(5.0),
                        mix_color(t.colors.raised, t.colors.primary_hover, hover * 0.45),
                        Color::TRANSPARENT,
                    );
                }
            }
            let ink = if self.disabled {
                t.colors.disabled
            } else {
                t.colors.text
            };
            p.styled_text(
                label,
                x + segment_width * 0.5,
                self.bounds.y + (self.bounds.height - 12.0) * 0.5,
                TextStyle::small()
                    .with_color(ink)
                    .with_align(TextAlign::Center),
            );
        }
        if self.focused {
            p.rounded_rect(
                self.bounds,
                t.corner_radius(0),
                Color::TRANSPARENT,
                t.colors.border_focus,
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
impl Component for RadioGroup {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        if self.axis == Axis::Vertical {
            Size::new(150.0, self.options.len().max(1) as f32 * 25.0)
        } else {
            Size::new(self.options.len().max(1) as f32 * 92.0, 26.0)
        }
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.options.is_empty()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::RadioGroup,
            label: "Options".into(),
            value: self.options.get(self.selected).cloned(),
            hint: Some("Use arrow keys to choose an option".into()),
            enabled: !self.disabled,
            selected: true,
            expanded: false,
        })
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                let index = if self.axis == Axis::Vertical {
                    ((position.y - self.bounds.y) / 25.0).floor() as usize
                } else {
                    ((position.x - self.bounds.x)
                        / (self.bounds.width / self.options.len().max(1) as f32))
                        .floor() as usize
                };
                if index < self.options.len() {
                    self.selected = index
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowDown | Key::ArrowRight,
                ..
            } if c.focused() == Some(self.id) && !self.options.is_empty() => {
                self.selected = (self.selected + 1) % self.options.len();
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp | Key::ArrowLeft,
                ..
            } if c.focused() == Some(self.id) && !self.options.is_empty() => {
                self.selected = self
                    .selected
                    .checked_sub(1)
                    .unwrap_or(self.options.len() - 1);
                true
            }
            UiEvent::KeyDown { key: Key::Home, .. } if !self.options.is_empty() => {
                self.selected = 0;
                true
            }
            UiEvent::KeyDown { key: Key::End, .. } if !self.options.is_empty() => {
                self.selected = self.options.len() - 1;
                true
            }
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        let count = self.options.len().max(1);
        for (index, label) in self.options.iter().enumerate() {
            let r = if self.axis == Axis::Vertical {
                Rect::new(
                    self.bounds.x,
                    self.bounds.y + index as f32 * 25.0,
                    self.bounds.width,
                    24.0,
                )
            } else {
                Rect::new(
                    self.bounds.x + index as f32 * self.bounds.width / count as f32,
                    self.bounds.y,
                    self.bounds.width / count as f32,
                    26.0,
                )
            };
            p.rounded_rect(
                Rect::new(r.x + 2.0, r.y + 5.0, 14.0, 14.0),
                7.0,
                if index == self.selected {
                    t.colors.primary
                } else {
                    t.colors.raised
                },
                if index == self.selected {
                    t.colors.primary
                } else {
                    t.colors.border
                },
            );
            if index == self.selected {
                p.rounded_rect(
                    Rect::new(r.x + 6.0, r.y + 9.0, 6.0, 6.0),
                    3.0,
                    t.colors.text,
                    Color::TRANSPARENT,
                )
            }
            draw_label(
                p,
                label,
                r.x + 23.0,
                r.y + 6.0,
                if self.disabled {
                    t.colors.muted
                } else {
                    t.colors.text
                },
                TextAlign::Left,
            )
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// A collapsible settings section with a concise body. Use separate tree children for interactive settings.
pub struct ExpandableSection {
    id: ComponentId,
    bounds: Rect,
    title: String,
    body: String,
    expanded: bool,
    focused: bool,
    hovered: bool,
    layout_dirty: bool,
    progress: Transition,
}
impl ExpandableSection {
    pub fn new(id: ComponentId, title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
            body: body.into(),
            expanded: false,
            focused: false,
            hovered: false,
            layout_dirty: false,
            progress: Transition::new(0.0),
        }
    }
    pub fn expanded(&self) -> bool {
        self.expanded
    }
    pub fn set_expanded(&mut self, v: bool, c: &UiContext) {
        if self.expanded == v {
            return;
        }
        self.expanded = v;
        self.layout_dirty = true;
        self.progress.set_target(
            if v { 1.0 } else { 0.0 },
            c.time_seconds(),
            c.transition(0.16),
            Easing::EaseOutCubic,
        )
    }
}
impl Component for ExpandableSection {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        Rect::new(
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            if self.expanded {
                self.bounds.height.max(58.0)
            } else {
                self.bounds.height
            },
        )
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, c: &UiContext) -> Size {
        let h = if self.expanded {
            42.0 + c
                .layout_text(&self.body, 200.0, TextStyle::small())
                .lines
                .len() as f32
                * 10.0
        } else {
            30.0
        };
        Size::new(200.0, h)
    }
    fn take_layout_invalidation(&mut self) -> bool {
        std::mem::take(&mut self.layout_dirty)
    }
    fn focusable(&self) -> bool {
        true
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Group,
            label: self.title.clone(),
            value: None,
            hint: Some(if self.expanded {
                "Collapse section".into()
            } else {
                "Expand section".into()
            }),
            enabled: true,
            selected: false,
            expanded: self.expanded,
        })
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::PointerMoved { .. } => {
                self.hovered = self.bounds.contains(c.pointer());
                self.hovered
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) => {
                self.set_expanded(!self.expanded, c);
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if c.focused() == Some(self.id) => {
                self.set_expanded(!self.expanded, c);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        p.rounded_rect(
            self.bounds,
            t.corner_radius(0),
            if self.hovered {
                t.colors.raised
            } else {
                t.colors.surface
            },
            if self.focused {
                t.colors.border_focus
            } else {
                t.colors.border
            },
        );
        draw_label(
            p,
            &self.title,
            self.bounds.x + 10.0,
            self.bounds.y + 9.0,
            t.colors.text,
            TextAlign::Left,
        );
        draw_label(
            p,
            if self.expanded { "−" } else { "+" },
            self.bounds.x + self.bounds.width - 12.0,
            self.bounds.y + 9.0,
            t.colors.primary,
            TextAlign::Center,
        );
        let progress = self.progress.value(c.time_seconds());
        if progress > 0.0 {
            let body = Rect::new(
                self.bounds.x + 10.0,
                self.bounds.y + 31.0,
                self.bounds.width - 20.0,
                (self.bounds.height - 35.0).max(0.0) * progress,
            );
            p.push_clip(body);
            p.styled_text(
                &self.body,
                body.x,
                body.y,
                TextStyle::small().with_color(t.colors.muted),
            );
            p.pop_clip()
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// What a list row shows on its right side.
#[derive(Clone, Debug, PartialEq)]
pub enum RowContent {
    Text(String),
    Swatch(Color),
}

/// The current value of a list row; an inactive row has no effect right now and is drawn muted.
#[derive(Clone, Debug, PartialEq)]
pub struct RowValue {
    pub content: RowContent,
    pub active: bool,
}

/// Large, lazy-painted list. Only rows inside its viewport produce paint commands.
pub struct VirtualList {
    id: ComponentId,
    bounds: Rect,
    items: Vec<String>,
    actions: Vec<Option<String>>,
    values: Vec<RowValue>,
    action_pressed: Option<usize>,
    action_activations: u32,
    selected: usize,
    scroll: usize,
    row_height: f32,
    focused: bool,
    disabled: bool,
}
impl VirtualList {
    pub fn new(id: ComponentId, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            items: items.into_iter().map(Into::into).collect(),
            actions: Vec::new(),
            values: Vec::new(),
            action_pressed: None,
            action_activations: 0,
            selected: 0,
            scroll: 0,
            row_height: 24.0,
            focused: false,
            disabled: false,
        }
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn selected_index(&self) -> Option<usize> {
        (!self.items.is_empty()).then_some(self.selected)
    }
    pub fn set_selected(&mut self, index: usize) {
        if self.items.is_empty() {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        self.selected = index.min(self.items.len() - 1);
        self.keep_visible();
    }
    /// Replaces the list contents while keeping the selection valid and preserving the
    /// current visible row where possible. This is useful for host-fed searchable lists.
    pub fn set_items(&mut self, items: impl IntoIterator<Item = impl Into<String>>) {
        self.items = items.into_iter().map(Into::into).collect();
        self.actions.clear();
        self.values.clear();
        self.action_pressed = None;
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.scroll = self
            .scroll
            .min(self.items.len().saturating_sub(self.visible()));
    }
    /// Replaces rows with optional trailing actions, drawn and hit-tested as compact pills.
    pub fn set_action_items(
        &mut self,
        items: impl IntoIterator<Item = impl Into<String>>,
        actions: impl IntoIterator<Item = Option<String>>,
    ) {
        self.items = items.into_iter().map(Into::into).collect();
        self.actions = actions.into_iter().collect();
        self.actions.resize(self.items.len(), None);
        self.actions.truncate(self.items.len());
        self.values.clear();
        self.action_pressed = None;
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.scroll = self
            .scroll
            .min(self.items.len().saturating_sub(self.visible()));
    }
    /// Replaces rows that each show a value on the right, such as the options of a widget.
    pub fn set_value_items(&mut self, rows: impl IntoIterator<Item = (String, RowValue)>) {
        let (items, values): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
        self.set_items(items);
        self.values = values;
    }
    pub fn action_activations(&self) -> u32 {
        self.action_activations
    }
    pub fn visible_start(&self) -> usize {
        self.scroll
    }
    pub fn row_height(&self) -> f32 {
        self.row_height
    }
    pub fn set_disabled(&mut self, v: bool) {
        self.disabled = v
    }
    fn visible(&self) -> usize {
        (self.bounds.height / self.row_height).ceil().max(1.0) as usize
    }
    fn keep_visible(&mut self) {
        let visible = self.visible();
        if self.selected < self.scroll {
            self.scroll = self.selected
        } else if self.selected >= self.scroll + visible {
            self.scroll = self.selected + 1 - visible
        }
        // A list that grew has no reason to stay scrolled past its end.
        self.scroll = self.scroll.min(self.items.len().saturating_sub(visible));
    }
}
impl Component for VirtualList {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, c: &UiContext) -> Size {
        Size::new(
            190.0,
            c.theme()
                .row_height_for(maple_ui_core::ComponentSize::Standard)
                * 5.0,
        )
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.items.is_empty()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::List,
            label: format!("{} items", self.items.len()),
            value: self.items.get(self.selected).cloned(),
            hint: Some("Use arrow keys or the mouse wheel to navigate".into()),
            enabled: !self.disabled,
            selected: !self.items.is_empty(),
            expanded: false,
        })
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::Scroll {
                position, delta_y, ..
            } if self.bounds.contains(position) => {
                let max = self.items.len().saturating_sub(self.visible());
                self.scroll = if delta_y < 0.0 {
                    (self.scroll + 1).min(max)
                } else {
                    self.scroll.saturating_sub(1)
                };
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) && !self.disabled => {
                let index =
                    self.scroll + ((position.y - self.bounds.y) / self.row_height).floor() as usize;
                if index < self.items.len() {
                    self.selected = index;
                    if position.x >= self.bounds.x + self.bounds.width - 62.0
                        && self.actions.get(index).is_some_and(Option::is_some)
                    {
                        self.action_pressed = Some(index);
                    }
                }
                true
            }
            UiEvent::PointerUp {
                position,
                button: 0,
            } if self.action_pressed.is_some() => {
                let index = self.action_pressed.take().unwrap_or(usize::MAX);
                if self.bounds.contains(position)
                    && index
                        == self.scroll
                            + ((position.y - self.bounds.y) / self.row_height).floor() as usize
                    && position.x >= self.bounds.x + self.bounds.width - 62.0
                    && self.actions.get(index).is_some_and(Option::is_some)
                {
                    self.action_activations = self.action_activations.saturating_add(1);
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowDown,
                ..
            } if c.focused() == Some(self.id) && !self.items.is_empty() => {
                self.selected = (self.selected + 1).min(self.items.len() - 1);
                self.keep_visible();
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp, ..
            } if c.focused() == Some(self.id) && !self.items.is_empty() => {
                self.selected = self.selected.saturating_sub(1);
                self.keep_visible();
                true
            }
            UiEvent::KeyDown { key: Key::Home, .. } if !self.items.is_empty() => {
                self.selected = 0;
                self.keep_visible();
                true
            }
            UiEvent::KeyDown { key: Key::End, .. } if !self.items.is_empty() => {
                self.selected = self.items.len() - 1;
                self.keep_visible();
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if c.focused() == Some(self.id)
                && self.actions.get(self.selected).is_some_and(Option::is_some) =>
            {
                self.action_activations = self.action_activations.saturating_add(1);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        p.rounded_rect(
            self.bounds,
            t.corner_radius(0),
            t.colors.surface,
            if self.focused {
                t.colors.border_focus
            } else {
                t.colors.border
            },
        );
        p.push_clip(self.bounds);
        let end = (self.scroll + self.visible()).min(self.items.len());
        for i in self.scroll..end {
            let row = Rect::new(
                self.bounds.x + 2.0,
                self.bounds.y + (i - self.scroll) as f32 * self.row_height,
                self.bounds.width - 4.0,
                self.row_height,
            );
            if i == self.selected {
                p.rounded_rect(row, 3.0, t.colors.selected, Color::TRANSPARENT)
            }
            let action = self.actions.get(i).and_then(Option::as_deref);
            let value = self.values.get(i);
            let muted = self.disabled || value.is_some_and(|value| !value.active);
            let text_right = row.x + row.width
                - match value.map(|value| &value.content) {
                    _ if action.is_some() => 66.0,
                    Some(RowContent::Text(_)) => row.width * 0.42,
                    Some(RowContent::Swatch(_)) => 30.0,
                    None => 6.0,
                };
            p.push_clip(Rect::new(
                row.x + 6.0,
                row.y,
                (text_right - row.x - 6.0).max(0.0),
                row.height,
            ));
            draw_label(
                p,
                &self.items[i],
                row.x + 8.0,
                row.y + (row.height - 11.0) / 2.0,
                if muted { t.colors.muted } else { t.colors.text },
                TextAlign::Left,
            );
            p.pop_clip();
            match value.map(|value| &value.content) {
                Some(RowContent::Text(text)) => {
                    let area = Rect::new(
                        text_right + 4.0,
                        row.y,
                        row.x + row.width - text_right - 4.0,
                        row.height,
                    );
                    p.push_clip(area);
                    draw_label(
                        p,
                        text,
                        row.x + row.width - 8.0,
                        row.y + (row.height - 11.0) / 2.0,
                        t.colors.muted,
                        TextAlign::Right,
                    );
                    p.pop_clip();
                }
                Some(RowContent::Swatch(color)) => p.rounded_rect(
                    Rect::new(
                        row.x + row.width - 24.0,
                        row.y + (row.height - 12.0) / 2.0,
                        16.0,
                        12.0,
                    ),
                    3.0,
                    *color,
                    t.colors.muted,
                ),
                None => {}
            }
            if let Some(action) = action {
                let action_rect = Rect::new(
                    row.x + row.width - 62.0,
                    row.y + 3.0,
                    56.0,
                    row.height - 6.0,
                );
                p.rounded_rect(
                    action_rect,
                    t.corner_radius(0),
                    t.colors.raised,
                    t.colors.border,
                );
                draw_label(
                    p,
                    action,
                    action_rect.x + action_rect.width * 0.5,
                    action_rect.y + (action_rect.height - 11.0) * 0.5,
                    t.colors.text,
                    TextAlign::Center,
                );
            }
        }
        p.pop_clip()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavigationItem {
    pub label: String,
    pub icon: Option<u32>,
    pub enabled: bool,
}
impl NavigationItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            enabled: true,
        }
    }
    pub fn with_icon(mut self, id: u32) -> Self {
        self.icon = Some(id);
        self
    }
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
}
/// Reusable keyboard-accessible single-selection navigation list.
pub struct NavigationList {
    id: ComponentId,
    bounds: Rect,
    items: Vec<NavigationItem>,
    selected: usize,
    focused: bool,
    icons_only: bool,
}
impl NavigationList {
    pub fn new(id: ComponentId, items: impl IntoIterator<Item = NavigationItem>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            items: items.into_iter().collect(),
            selected: 0,
            focused: false,
            icons_only: false,
        }
    }
    pub fn selected_index(&self) -> Option<usize> {
        self.items.get(self.selected).map(|_| self.selected)
    }
    pub fn set_selected(&mut self, i: usize) {
        if i < self.items.len() && self.items[i].enabled {
            self.selected = i
        }
    }
    /// Leaves out the names where there is only room for the icons.
    pub fn set_icons_only(&mut self, icons_only: bool) {
        self.icons_only = icons_only;
    }
    fn next_enabled(&self, from: usize, delta: isize) -> usize {
        if self.items.is_empty() {
            return 0;
        }
        let mut i = from;
        for _ in 0..self.items.len() {
            i = if delta < 0 {
                i.checked_sub(1).unwrap_or(self.items.len() - 1)
            } else {
                (i + 1) % self.items.len()
            };
            if self.items[i].enabled {
                return i;
            }
        }
        from
    }
}
impl Component for NavigationList {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(160.0, self.items.len().max(1) as f32 * 30.0)
    }
    fn focusable(&self) -> bool {
        self.items.iter().any(|i| i.enabled)
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Navigation,
            label: "Navigation".into(),
            value: self.items.get(self.selected).map(|i| i.label.clone()),
            hint: Some("Use arrow keys to move".into()),
            enabled: true,
            selected: true,
            expanded: false,
        })
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) => {
                let row = ((position.y - self.bounds.y) / 30.0).floor() as usize;
                if self.items.get(row).is_some_and(|i| i.enabled) {
                    self.selected = row
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowDown | Key::ArrowRight,
                ..
            } if c.focused() == Some(self.id) => {
                self.selected = self.next_enabled(self.selected, 1);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowUp | Key::ArrowLeft,
                ..
            } if c.focused() == Some(self.id) => {
                self.selected = self.next_enabled(self.selected, -1);
                true
            }
            UiEvent::KeyDown { key: Key::Home, .. } if c.focused() == Some(self.id) => {
                if let Some(i) = self.items.iter().position(|x| x.enabled) {
                    self.selected = i
                }
                true
            }
            UiEvent::KeyDown { key: Key::End, .. } if c.focused() == Some(self.id) => {
                if let Some(i) = self.items.iter().rposition(|x| x.enabled) {
                    self.selected = i
                }
                true
            }
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        for (i, item) in self.items.iter().enumerate() {
            let row = Rect::new(
                self.bounds.x,
                self.bounds.y + i as f32 * 30.0,
                self.bounds.width,
                29.0,
            );
            if i == self.selected {
                p.rounded_rect(
                    row,
                    t.corner_radius(1),
                    t.colors.selected,
                    Color::TRANSPARENT,
                )
            }
            if let Some(icon) = item.icon {
                p.icon(
                    icon,
                    Rect::new(row.x + 8.0, row.y + 7.0, 14.0, 14.0),
                    if item.enabled {
                        t.colors.text
                    } else {
                        t.colors.muted
                    },
                );
                if self.icons_only {
                    continue;
                }
            }
            draw_label(
                p,
                &item.label,
                row.x + if item.icon.is_some() { 29.0 } else { 9.0 },
                row.y + 8.0,
                if !item.enabled {
                    t.colors.muted
                } else if i == self.selected {
                    t.colors.text
                } else {
                    t.colors.muted
                },
                TextAlign::Left,
            )
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Clickable breadcrumb trail; the active index identifies the screen to restore.
pub struct Breadcrumbs {
    id: ComponentId,
    bounds: Rect,
    items: Vec<String>,
    active: usize,
    focused: bool,
}
impl Breadcrumbs {
    pub fn new(id: ComponentId, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let items: Vec<String> = items.into_iter().map(Into::into).collect();
        let active = items.len().saturating_sub(1);
        Self {
            id,
            bounds: Rect::default(),
            items,
            active,
            focused: false,
        }
    }
    pub fn active_index(&self) -> usize {
        self.active
    }
    pub fn set_active(&mut self, i: usize) {
        if !self.items.is_empty() {
            self.active = i.min(self.items.len() - 1)
        }
    }
}
impl Component for Breadcrumbs {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, c: &UiContext) -> Size {
        let width = self
            .items
            .iter()
            .map(|i| c.measure_text(i, TextStyle::small()).advance + 17.0)
            .sum::<f32>();
        Size::new(width, self.bounds.height.max(22.0))
    }
    fn focusable(&self) -> bool {
        !self.items.is_empty()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Breadcrumb,
            label: "Breadcrumbs".into(),
            value: self.items.get(self.active).cloned(),
            hint: Some("Choose a parent location".into()),
            enabled: true,
            selected: true,
            expanded: false,
        })
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) => {
                let mut x = self.bounds.x;
                for (i, label) in self.items.iter().enumerate() {
                    let w = c.measure_text(label, TextStyle::small()).advance + 17.0;
                    if position.x < x + w {
                        self.active = i;
                        break;
                    }
                    x += w
                }
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowLeft,
                ..
            } if c.focused() == Some(self.id) => {
                self.active = self.active.saturating_sub(1);
                true
            }
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                ..
            } if c.focused() == Some(self.id) => {
                self.active = (self.active + 1).min(self.items.len().saturating_sub(1));
                true
            }
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        let mut x = self.bounds.x;
        for (i, label) in self.items.iter().enumerate() {
            let width = c.measure_text(label, TextStyle::small()).advance;
            if i == self.active {
                p.rounded_rect(
                    Rect::new(
                        x - 4.0,
                        self.bounds.y + 1.0,
                        width + 8.0,
                        self.bounds.height - 2.0,
                    ),
                    4.0,
                    t.colors.selected,
                    Color::TRANSPARENT,
                )
            }
            draw_label(
                p,
                label,
                x,
                self.bounds.y + (self.bounds.height - 10.0) / 2.0,
                if i == self.active {
                    t.colors.text
                } else {
                    t.colors.muted
                },
                TextAlign::Left,
            );
            x += width + 8.0;
            if i + 1 < self.items.len() {
                draw_label(
                    p,
                    "›",
                    x,
                    self.bounds.y + (self.bounds.height - 10.0) / 2.0,
                    t.colors.muted,
                    TextAlign::Center,
                );
                x += 9.0
            }
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Empty collection state with an optional keyboard- and pointer-activatable action.
pub struct EmptyState {
    id: ComponentId,
    bounds: Rect,
    title: String,
    body: String,
    icon: Option<u32>,
    action: Option<String>,
    activations: u32,
    focused: bool,
}
impl EmptyState {
    pub fn new(id: ComponentId, title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
            body: body.into(),
            icon: None,
            action: None,
            activations: 0,
            focused: false,
        }
    }
    pub fn with_icon(mut self, glyph: u32) -> Self {
        self.icon = Some(glyph);
        self
    }
    pub fn set_text(&mut self, title: impl Into<String>, body: impl Into<String>) {
        self.title = title.into();
        self.body = body.into();
    }
    pub fn with_action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }
    pub fn activation_count(&self) -> u32 {
        self.activations
    }
}
impl Component for EmptyState {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(220.0, 94.0)
    }
    fn focusable(&self) -> bool {
        self.action.is_some()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: if self.action.is_some() {
                AccessibilityRole::Button
            } else {
                AccessibilityRole::Generic
            },
            label: self.title.clone(),
            value: Some(self.body.clone()),
            hint: self.action.clone(),
            enabled: true,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.action.is_some() && self.bounds.contains(position) => {
                self.activations = self.activations.saturating_add(1);
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if self.action.is_some() && c.focused() == Some(self.id) => {
                self.activations = self.activations.saturating_add(1);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        if self.bounds.is_empty() {
            return;
        }
        let t = c.theme();
        p.rounded_rect(
            self.bounds,
            t.corner_radius(1),
            t.colors.surface,
            if self.focused {
                t.colors.border_focus
            } else {
                t.colors.border
            },
        );
        let center = self.bounds.x + self.bounds.width / 2.0;
        if let Some(icon) = self.icon {
            p.icon(
                icon,
                Rect::new(center - 9.0, self.bounds.y + 12.0, 18.0, 18.0),
                t.colors.primary,
            )
        }
        p.styled_text(
            &self.title,
            center,
            self.bounds.y + 37.0,
            TextStyle::body()
                .with_color(t.colors.text)
                .with_align(TextAlign::Center)
                .with_weight(FontWeight::Bold),
        );
        let body = TextStyle::small()
            .with_color(t.colors.muted)
            .with_align(TextAlign::Center);
        // The action, when there is one, takes the place of a second line.
        let lines = if self.action.is_some() { 1 } else { 2 };
        let room = self.bounds.width - 16.0;
        for (index, line) in wrap_lines(&self.body, room, body, lines, c)
            .iter()
            .enumerate()
        {
            let y = self.bounds.y + 55.0 + index as f32 * body.line_height;
            p.styled_text(line, center, y, body);
        }
        if let Some(action) = &self.action {
            p.styled_text(
                action,
                center,
                self.bounds.y + 73.0,
                TextStyle::small()
                    .with_color(t.colors.primary)
                    .with_align(TextAlign::Center)
                    .with_weight(FontWeight::Medium),
            )
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Noninteractive title and supporting copy for a content section.
pub struct SectionHeader {
    id: ComponentId,
    bounds: Rect,
    title: String,
    subtitle: Option<String>,
}
impl SectionHeader {
    pub fn new(id: ComponentId, title: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            title: title.into(),
            subtitle: None,
        }
    }
    pub fn with_subtitle(mut self, value: impl Into<String>) -> Self {
        self.subtitle = Some(value.into());
        self
    }
}
impl Component for SectionHeader {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(160.0, if self.subtitle.is_some() { 34.0 } else { 20.0 })
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Group,
            label: self.title.clone(),
            value: self.subtitle.clone(),
            hint: None,
            enabled: true,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        draw_label(
            p,
            &self.title,
            self.bounds.x,
            self.bounds.y,
            t.colors.text,
            TextAlign::Left,
        );
        if let Some(subtitle) = &self.subtitle {
            p.styled_text(
                subtitle,
                self.bounds.x,
                self.bounds.y + 16.0,
                TextStyle::small().with_color(t.colors.muted),
            )
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Horizontal or vertical one-pixel separator.
pub struct Divider {
    id: ComponentId,
    bounds: Rect,
    axis: Axis,
    color: Option<Color>,
}
impl Divider {
    pub fn horizontal(id: ComponentId) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            axis: Axis::Horizontal,
            color: None,
        }
    }
    pub fn vertical(id: ComponentId) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            axis: Axis::Vertical,
            color: None,
        }
    }
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}
impl Component for Divider {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        if self.axis == Axis::Horizontal {
            Size::new(100.0, 1.0)
        } else {
            Size::new(1.0, 24.0)
        }
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Separator,
            label: "Separator".into(),
            value: None,
            hint: None,
            enabled: true,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        let color = self.color.unwrap_or(c.theme().colors.border);
        p.rounded_rect(self.bounds, 0.5, color, Color::TRANSPARENT)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Host glyph rendered through the backend's existing icon atlas.
pub struct Icon {
    id: ComponentId,
    bounds: Rect,
    glyph: u32,
    label: String,
    color: Option<Color>,
}
impl Icon {
    pub fn new(id: ComponentId, glyph: u32, label: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            glyph,
            label: label.into(),
            color: None,
        }
    }
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}
impl Component for Icon {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(18.0, 18.0)
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        (!self.label.is_empty()).then(|| AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Image,
            label: self.label.clone(),
            value: None,
            hint: None,
            enabled: true,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, p: &mut dyn Painter, c: &UiContext) {
        p.icon(
            self.glyph,
            self.bounds,
            self.color.unwrap_or(c.theme().colors.text),
        )
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Host-registered image reference. Resource lookup and lifetime remain host responsibilities.
pub struct Image {
    id: ComponentId,
    bounds: Rect,
    texture: TextureHandle,
    alt: String,
    tint: Color,
}
impl Image {
    pub fn new(id: ComponentId, texture: TextureHandle, alt: impl Into<String>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            texture,
            alt: alt.into(),
            tint: Color(0xFFFF_FFFF),
        }
    }
    pub fn with_tint(mut self, color: Color) -> Self {
        self.tint = color;
        self
    }
}
impl Component for Image {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::new(64.0, 64.0)
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Image,
            label: self.alt.clone(),
            value: None,
            hint: None,
            enabled: true,
            selected: false,
            expanded: false,
        })
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, p: &mut dyn Painter, _: &UiContext) {
        p.texture(self.texture, self.bounds, self.tint)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Bounded notification stack with timed dismissal and severity-specific styling.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToastTone {
    Success,
    Info,
    Warning,
    Error,
}
struct ToastItem {
    id: u64,
    tone: ToastTone,
    title: String,
    body: String,
    remaining: f32,
    transition: Transition,
}
pub struct ToastCenter {
    id: ComponentId,
    bounds: Rect,
    items: Vec<ToastItem>,
    next_id: u64,
    focused: bool,
}
impl ToastCenter {
    pub fn new(id: ComponentId) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            items: Vec::new(),
            next_id: 1,
            focused: false,
        }
    }
    pub fn push(
        &mut self,
        tone: ToastTone,
        title: impl Into<String>,
        body: impl Into<String>,
        duration: f32,
    ) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        if self.items.len() == 4 {
            self.items.remove(0);
        }
        self.items.push(ToastItem {
            id,
            tone,
            title: title.into(),
            body: body.into(),
            remaining: duration.clamp(0.5, 30.0),
            transition: Transition::new(0.0),
        });
        id
    }
    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|item| item.id != id)
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    fn visible_count(&self) -> usize {
        if self.bounds.height <= 0.0 || self.items.is_empty() {
            return 0;
        }
        ((((self.bounds.height + 5.0) / 57.0).floor() as usize).max(1)).min(self.items.len())
    }
    fn first_visible(&self) -> usize {
        self.items.len().saturating_sub(self.visible_count())
    }
    fn card(&self, slot: usize) -> Rect {
        let width = if self.bounds.width.is_finite() {
            (self.bounds.width - 16.0).clamp(0.0, 224.0)
        } else {
            0.0
        };
        let height = if self.bounds.height.is_finite() {
            self.bounds.height.clamp(0.0, 52.0)
        } else {
            0.0
        };
        Rect::new(
            self.bounds.x + self.bounds.width - width - 8.0,
            self.bounds.y + slot as f32 * 57.0,
            width,
            height,
        )
    }
}
impl Component for ToastCenter {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, b: Rect) {
        self.bounds = b
    }
    fn measure(&self, _: Size, _: &UiContext) -> Size {
        Size::ZERO
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        (!self.items.is_empty()).then(|| AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Alert,
            label: self
                .items
                .last()
                .map_or_else(String::new, |t| t.title.clone()),
            value: self.items.last().map(|t| t.body.clone()),
            hint: None,
            enabled: true,
            selected: false,
            expanded: false,
        })
    }
    fn hit_test_overlay(&self, p: Point, _context: &UiContext) -> bool {
        (0..self.visible_count()).any(|slot| self.card(slot).contains(p))
    }
    fn handle_event(&mut self, e: UiEvent, c: &UiContext) -> bool {
        match e {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::Frame { delta_seconds } => {
                for item in &mut self.items {
                    if item.transition.target() == 0.0 {
                        item.transition.set_target(
                            1.0,
                            c.time_seconds(),
                            c.transition(0.18),
                            Easing::EaseOutCubic,
                        )
                    }
                    item.remaining -= delta_seconds.max(0.0)
                }
                self.items.retain(|item| item.remaining > 0.0);
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } => {
                let first_visible = self.first_visible();
                if let Some(slot) =
                    (0..self.visible_count()).find(|slot| self.card(*slot).contains(position))
                {
                    let index = first_visible + slot;
                    self.items.remove(index);
                    true
                } else {
                    false
                }
            }
            UiEvent::KeyDown {
                key: Key::Escape, ..
            } if !self.items.is_empty() => {
                self.items.pop();
                true
            }
            _ => false,
        }
    }
    fn paint(&self, _: &mut dyn Painter, _: &UiContext) {}
    fn paint_overlay(&self, p: &mut dyn Painter, c: &UiContext) {
        let t = c.theme();
        let first_visible = self.first_visible();
        for (slot, item) in self.items.iter().skip(first_visible).enumerate() {
            let r = self.card(slot);
            let anim = item.transition.value(c.time_seconds());
            let tone = match item.tone {
                ToastTone::Success => Color(0xFF54C58B),
                ToastTone::Info => t.colors.primary,
                ToastTone::Warning => Color(0xFFE2B449),
                ToastTone::Error => t.colors.danger,
            };
            p.shadow(
                r,
                t.corner_radius(0),
                5.0,
                fade_color(t.colors.shadow, anim),
            );
            p.rounded_rect(
                r,
                t.corner_radius(0),
                mix_color(t.colors.surface, t.colors.raised, anim * 0.35),
                t.colors.border,
            );
            p.rounded_rect(
                Rect::new(r.x, r.y, 3.0, r.height),
                1.5,
                tone,
                Color::TRANSPARENT,
            );
            draw_label(
                p,
                &item.title,
                r.x + 11.0,
                r.y + 8.0,
                t.colors.text,
                TextAlign::Left,
            );
            p.styled_text(
                &item.body,
                r.x + 11.0,
                r.y + 26.0,
                TextStyle::small().with_color(t.colors.muted),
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

    #[test]
    fn keybind_capture_cancels_clears_and_reports_conflicts() {
        let id = ComponentId(1);
        let mut control =
            KeybindCapture::new(id, "Open map").with_chord(KeyChord::new(77, Modifiers::default()));
        control.set_conflicts([(
            String::from("Chat"),
            KeyChord::new(
                75,
                Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            ),
        )]);
        let context = UiContext::new(200.0, 80.0, 1.0);
        control.set_bounds(Rect::new(0.0, 0.0, 180.0, 34.0));
        control.handle_event(
            UiEvent::PointerDown {
                position: Point::new(4.0, 4.0),
                button: 0,
            },
            &context,
        );
        control.handle_event(
            UiEvent::KeyDownWithModifiers {
                key: Key::Other(75),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            },
            &context,
        );
        assert_eq!(control.conflict(), Some("Chat"));
        assert!(control.is_capturing());
        control.handle_event(
            UiEvent::KeyDown {
                key: Key::Escape,
                shift: false,
            },
            &context,
        );
        assert_eq!(
            control.chord(),
            Some(KeyChord::new(77, Modifiers::default()))
        );
        control.handle_event(
            UiEvent::PointerDown {
                position: Point::new(4.0, 4.0),
                button: 0,
            },
            &context,
        );
        control.handle_event(
            UiEvent::KeyDown {
                key: Key::Backspace,
                shift: false,
            },
            &context,
        );
        assert_eq!(control.chord(), None);
    }

    #[test]
    fn color_picker_round_trips_rgba_hex_and_rejects_invalid_text() {
        let mut picker = ColorPicker::new(ComponentId(2), Color(0x804080C0));
        assert_eq!(picker.hex_value(), "#4080C080");
        picker.hex_draft = "#FF010203".into();
        assert!(picker.commit_hex());
        assert_eq!(picker.color(), Color(0x03FF0102));
        picker.hex_draft = "#nope".into();
        assert!(!picker.commit_hex());
        assert!(picker.invalid_hex);
    }

    #[test]
    fn multi_select_keeps_selection_while_filtering_and_caps_to_valid_indices() {
        let mut select = SearchableMultiSelect::new(ComponentId(3), ["Forest", "Ocean", "Dusk"]);
        select.set_selected_indices([0, 9, 0]);
        assert_eq!(select.selected_indices(), &[0]);
        let context = UiContext::new(320.0, 180.0, 2.0);
        select.set_bounds(Rect::new(20.0, 20.0, 180.0, 28.0));
        select.handle_event(
            UiEvent::PointerDown {
                position: Point::new(25.0, 25.0),
                button: 0,
            },
            &context,
        );
        select.handle_event(UiEvent::FocusChanged { focused: true }, &context);
        select.handle_event(UiEvent::TextInput { text: "oce".into() }, &context);
        assert_eq!(select.filtered_count(), 1);
        assert_eq!(select.selected_indices(), &[0]);
    }

    #[test]
    fn virtual_list_paints_only_visible_rows_and_navigates_large_data() {
        let mut list = VirtualList::new(ComponentId(4), (0..50_000).map(|i| format!("Row {i}")));
        list.set_bounds(Rect::new(0.0, 0.0, 150.0, 72.0));
        let mut painter = maple_ui_render::CommandBuffer::new();
        list.paint(&mut painter, &UiContext::new(200.0, 100.0, 1.0));
        assert!(list.len() == 50_000);
        assert!(painter.commands().len() < 16);
        list.selected = 49_999;
        list.keep_visible();
        assert!(list.scroll > 49_990);
    }

    #[test]
    fn toast_stack_is_bounded_and_expired_items_are_removed() {
        let mut toasts = ToastCenter::new(ComponentId(5));
        for i in 0..6 {
            toasts.push(ToastTone::Info, format!("Notice {i}"), "Body", 1.0);
        }
        assert_eq!(toasts.len(), 4);
        toasts.handle_event(
            UiEvent::Frame { delta_seconds: 1.1 },
            &UiContext::new(400.0, 300.0, 1.0),
        );
        assert!(toasts.is_empty());
    }

    #[test]
    fn toast_stack_clamps_to_available_viewport_and_only_hits_visible_cards() {
        let mut toasts = ToastCenter::new(ComponentId(7));
        for tone in [
            ToastTone::Success,
            ToastTone::Info,
            ToastTone::Warning,
            ToastTone::Error,
        ] {
            toasts.push(tone, "Notice", "Body", 30.0);
        }
        // A short logical viewport (for example 1280×720 at GUI scale 4) has room for two cards.
        toasts.set_bounds(Rect::new(0.0, 38.0, 320.0, 142.0));
        let context = UiContext::new(320.0, 180.0, 4.0);
        assert!(!toasts.hit_test_overlay(Point::new(100.0, 150.0), &context));
        assert!(toasts.hit_test_overlay(Point::new(100.0, 40.0), &context));
        assert!(toasts.handle_event(
            UiEvent::PointerDown {
                position: Point::new(100.0, 40.0),
                button: 0,
            },
            &context,
        ));
        assert_eq!(toasts.len(), 3);
        toasts.set_bounds(Rect::new(0.0, 38.0, 640.0, 322.0));
        assert!(toasts.hit_test_overlay(Point::new(500.0, 38.0 + 57.0 * 2.0), &context));
    }

    #[test]
    fn segmented_control_supports_pointer_and_keyboard_selection() {
        use maple_ui_core::UiTree;
        let mut segment = SegmentedControl::new(ComponentId(6), ["First", "Second", "Third"]);
        segment.set_bounds(Rect::new(10.0, 10.0, 180.0, 28.0));
        let mut tree = UiTree::new(220.0, 80.0, 1.0);
        tree.add(None, Box::new(segment)).unwrap();
        assert!(tree.focus_component(ComponentId(6)));
        assert!(tree.dispatch(UiEvent::KeyDown {
            key: Key::ArrowRight,
            shift: false
        }));
        assert_eq!(
            tree.component::<SegmentedControl>(ComponentId(6))
                .unwrap()
                .selected_index(),
            Some(1)
        );
        let bounds = tree
            .component::<SegmentedControl>(ComponentId(6))
            .unwrap()
            .bounds();
        assert!(tree.dispatch(UiEvent::PointerDown {
            position: Point::new(bounds.x + bounds.width * 0.9, bounds.y + 5.0),
            button: 0
        }));
        assert_eq!(
            tree.component::<SegmentedControl>(ComponentId(6))
                .unwrap()
                .selected_index(),
            Some(2)
        );
    }

    #[test]
    fn expandable_section_requests_layout_only_when_its_size_changes() {
        use crate::Container;
        use maple_ui_core::{ContainerLayout, Dimension, LayoutItem, UiTree};
        let root = ComponentId(20);
        let section = ComponentId(21);
        let sibling = ComponentId(22);
        let mut tree = UiTree::new(320.0, 200.0, 1.0);
        tree.add(None, Box::new(Container::new(root))).unwrap();
        tree.set_container_layout(root, ContainerLayout::column(4.0));
        tree.add(
            Some(root),
            Box::new(ExpandableSection::new(
                section,
                "More",
                "A longer body that adds a measured line below the heading.",
            )),
        )
        .unwrap();
        tree.add(Some(root), Box::new(crate::Button::new(sibling, "Next")))
            .unwrap();
        tree.set_layout_item(
            section,
            LayoutItem {
                width: Dimension::Fill(1.0),
                ..LayoutItem::default()
            },
        );
        tree.set_layout_item(
            sibling,
            LayoutItem {
                width: Dimension::Fixed(80.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );
        tree.layout();
        let before = tree.component::<crate::Button>(sibling).unwrap().bounds().y;
        let section_bounds = tree
            .component::<ExpandableSection>(section)
            .unwrap()
            .bounds();
        assert!(tree.dispatch(UiEvent::PointerDown {
            position: Point::new(section_bounds.x + 4.0, section_bounds.y + 4.0),
            button: 0
        }));
        let after = tree.component::<crate::Button>(sibling).unwrap().bounds().y;
        assert!(tree
            .component::<ExpandableSection>(section)
            .unwrap()
            .expanded());
        assert!(after > before, "expanded content must reflow its sibling");
    }

    #[test]
    fn popup_rect_flips_and_clamps_to_viewport() {
        let popup = place_popup(
            Rect::new(280.0, 168.0, 80.0, 24.0),
            130.0,
            Size::new(320.0, 200.0),
        );
        assert!(popup.x >= 5.0 && popup.x + popup.width <= 315.0);
        assert!(popup.y + popup.height <= 165.0);
        assert!(popup.y < 168.0);
    }
}
