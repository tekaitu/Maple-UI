//! A single choice between color themes, each shown as a small picture of a menu.
use std::any::Any;

use maple_ui_core::{
    AccessibilityNode, AccessibilityRole, Color, Component, ComponentId, Key, Painter, Point, Rect,
    Size, TextAlign, TextStyle, UiContext, UiEvent,
};

use crate::controls::ellipsize_text;

/// The name of a theme and the colors its picture needs, all opaque.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemePreview {
    pub name: String,
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub accent: Color,
}

/// Radio group of theme pictures. The number of columns follows the width.
pub struct ThemeGallery {
    id: ComponentId,
    bounds: Rect,
    label: String,
    themes: Vec<ThemePreview>,
    selected: usize,
    focused: bool,
    disabled: bool,
    hovered: Option<usize>,
    pressed: Option<usize>,
}

impl ThemeGallery {
    const GAP: f32 = 5.0;
    const MIN_WIDTH: f32 = 58.0;
    const PICTURE: f32 = 36.0;
    const HEIGHT: f32 = Self::PICTURE + 14.0;

    pub fn new(id: ComponentId, label: impl Into<String>, themes: Vec<ThemePreview>) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            themes,
            selected: 0,
            focused: false,
            disabled: false,
            hovered: None,
            pressed: None,
        }
    }
    pub fn selected(&self) -> Option<&str> {
        self.themes
            .get(self.selected)
            .map(|theme| theme.name.as_str())
    }
    /// Selects by name. An unknown name changes nothing.
    pub fn select(&mut self, name: &str) {
        if let Some(index) = self.themes.iter().position(|theme| theme.name == name) {
            self.selected = index;
        }
    }
    /// Shows other colors, for example after the accent color changed.
    pub fn set_themes(&mut self, themes: Vec<ThemePreview>) {
        self.selected = self.selected.min(themes.len().saturating_sub(1));
        self.themes = themes;
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
    fn columns(&self, width: f32) -> usize {
        let fitting = ((width + Self::GAP) / (Self::MIN_WIDTH + Self::GAP)).floor() as usize;
        fitting.clamp(1, self.themes.len().max(1))
    }
    fn rows(&self, width: f32) -> usize {
        self.themes.len().div_ceil(self.columns(width))
    }
    pub fn theme_bounds(&self, index: usize) -> Rect {
        let columns = self.columns(self.bounds.width);
        let width =
            (self.bounds.width - Self::GAP * (columns as f32 - 1.0)).max(0.0) / columns as f32;
        Rect::new(
            self.bounds.x + (index % columns) as f32 * (width + Self::GAP),
            self.bounds.y + (index / columns) as f32 * (Self::HEIGHT + Self::GAP),
            width,
            Self::HEIGHT,
        )
    }
    fn theme_at(&self, point: Point) -> Option<usize> {
        (0..self.themes.len()).find(|index| self.theme_bounds(*index).contains(point))
    }
    fn paint_picture(theme: &ThemePreview, at: Rect, radius: f32, painter: &mut dyn Painter) {
        let clear = Color::TRANSPARENT;
        painter.rounded_rect(at, radius, theme.background, clear);
        let inner = Rect::new(at.x + 4.0, at.y + 4.0, at.width - 8.0, at.height - 8.0);
        let side = (inner.width * 0.26).round();
        painter.rounded_rect(
            Rect::new(inner.x, inner.y, side, inner.height),
            2.0,
            theme.surface,
            clear,
        );
        for line in 0..3 {
            painter.rounded_rect(
                Rect::new(
                    inner.x + 2.0,
                    inner.y + 4.0 + line as f32 * 7.0,
                    side - 4.0,
                    2.0,
                ),
                1.0,
                if line == 0 { theme.accent } else { theme.text },
                clear,
            );
        }
        let left = inner.x + side + 3.0;
        let width = inner.x + inner.width - left;
        painter.rounded_rect(
            Rect::new(left, inner.y + 1.0, width * 0.6, 2.0),
            1.0,
            theme.text,
            clear,
        );
        let card = Size::new((width - 3.0) * 0.5, inner.height - 7.0);
        for column in 0..2 {
            let x = left + column as f32 * (card.width + 3.0);
            let y = inner.y + 7.0;
            painter.rounded_rect(
                Rect::new(x, y, card.width, card.height),
                2.0,
                theme.surface,
                clear,
            );
            if column == 0 {
                painter.rounded_rect(
                    Rect::new(x, y + card.height - 6.0, card.width, 6.0),
                    2.0,
                    theme.accent,
                    clear,
                );
            }
        }
    }
}

impl Component for ThemeGallery {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn measure(&self, available: Size, _: &UiContext) -> Size {
        let rows = self.rows(available.width) as f32;
        Size::new(
            available.width,
            (rows * (Self::HEIGHT + Self::GAP) - Self::GAP).max(0.0),
        )
    }
    fn focusable(&self) -> bool {
        !self.disabled && !self.themes.is_empty()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::RadioGroup,
            label: self.label.clone(),
            value: self.selected().map(str::to_owned),
            hint: Some("Use arrow keys to change the selection".into()),
            enabled: !self.disabled,
            selected: !self.themes.is_empty(),
            expanded: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::PointerMoved { position } => {
                self.hovered = self.theme_at(position);
                self.hovered.is_some()
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.focusable() => {
                self.pressed = self.theme_at(position);
                self.pressed.is_some()
            }
            UiEvent::PointerUp {
                position,
                button: 0,
            } => {
                let Some(pressed) = self.pressed.take() else {
                    return false;
                };
                if self.theme_at(position) == Some(pressed) {
                    self.selected = pressed;
                }
                true
            }
            UiEvent::PointerCancelled { .. } => self.pressed.take().is_some(),
            UiEvent::KeyDown { key, .. }
                if context.focused() == Some(self.id) && self.focusable() =>
            {
                let last = self.themes.len() - 1;
                let columns = self.columns(self.bounds.width);
                let at = self.selected;
                self.selected = match key {
                    Key::ArrowLeft => at.saturating_sub(1),
                    Key::ArrowRight => (at + 1).min(last),
                    Key::ArrowUp => at.checked_sub(columns).unwrap_or(at),
                    Key::ArrowDown if at + columns <= last => at + columns,
                    Key::ArrowDown => at,
                    Key::Home => 0,
                    Key::End => last,
                    _ => return false,
                };
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let colors = theme.colors;
        let radius = theme.corner_radius(0);
        for (index, preview) in self.themes.iter().enumerate() {
            let bounds = self.theme_bounds(index);
            let chosen = index == self.selected;
            let picture = Rect::new(bounds.x, bounds.y, bounds.width, Self::PICTURE);
            if chosen && self.focused {
                let outer = Rect::new(
                    picture.x - 1.5,
                    picture.y - 1.5,
                    picture.width + 3.0,
                    picture.height + 3.0,
                );
                painter.rounded_rect(outer, radius + 1.5, Color::TRANSPARENT, colors.border_focus);
            }
            let ring = if chosen {
                colors.primary
            } else if self.hovered == Some(index) && !self.disabled {
                colors.muted
            } else {
                colors.border
            };
            // The gap between ring and picture keeps the ring visible on every theme.
            painter.rounded_rect(picture, radius, colors.surface, ring);
            let inset = 2.0;
            Self::paint_picture(
                preview,
                Rect::new(
                    picture.x + inset,
                    picture.y + inset,
                    picture.width - inset * 2.0,
                    picture.height - inset * 2.0,
                ),
                (radius - inset).max(0.0),
                painter,
            );
            let style = TextStyle::small()
                .with_align(TextAlign::Center)
                .with_color(if chosen { colors.text } else { colors.muted });
            painter.styled_text(
                &ellipsize_text(&preview.name, bounds.width, style, context),
                bounds.x + bounds.width * 0.5,
                bounds.y + Self::PICTURE + 3.0,
                style,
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
    use maple_ui_core::{LayoutItem, UiTree};

    fn gallery(width: f32) -> (ThemeGallery, UiContext) {
        let context = UiContext::new(640.0, 360.0, 1.0);
        let themes = ["Default", "Dark", "Colorful", "Light", "Graphite"]
            .map(|name| ThemePreview {
                name: name.into(),
                background: Color(0xFF101010),
                surface: Color(0xFF202020),
                text: Color(0xFFFFFFFF),
                accent: Color(0xFFE25303),
            })
            .to_vec();
        let mut gallery = ThemeGallery::new(ComponentId(1), "Theme", themes);
        let size = gallery.measure(Size::new(width, 1000.0), &context);
        gallery.set_bounds(Rect::new(10.0, 10.0, size.width, size.height));
        (gallery, context)
    }

    fn click(gallery: &mut ThemeGallery, context: &UiContext, down: Rect, up: Rect) {
        let centre = |r: Rect| Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
        gallery.handle_event(
            UiEvent::PointerDown {
                position: centre(down),
                button: 0,
            },
            context,
        );
        gallery.handle_event(
            UiEvent::PointerUp {
                position: centre(up),
                button: 0,
            },
            context,
        );
    }

    #[test]
    fn a_click_selects_a_theme_and_a_slip_does_not() {
        let (mut gallery, context) = gallery(460.0);
        let (dark, light) = (gallery.theme_bounds(1), gallery.theme_bounds(3));
        click(&mut gallery, &context, light, light);
        assert_eq!(gallery.selected(), Some("Light"));
        click(&mut gallery, &context, dark, light);
        assert_eq!(gallery.selected(), Some("Light"));
        gallery.set_disabled(true);
        click(&mut gallery, &context, dark, dark);
        assert_eq!(gallery.selected(), Some("Light"));
    }

    #[test]
    fn narrow_galleries_use_more_rows_and_arrows_follow_them() {
        let (wide, _) = gallery(460.0);
        let (narrow, _) = gallery(130.0);
        assert_eq!(wide.bounds().height, 50.0);
        assert_eq!(narrow.bounds().height, 160.0);
        assert!(narrow.theme_bounds(4).y > narrow.theme_bounds(3).y);
        let mut tree = UiTree::new(640.0, 360.0, 1.0);
        tree.add(None, Box::new(narrow)).unwrap();
        tree.set_layout_item(ComponentId(1), LayoutItem::fixed(130.0, 160.0));
        tree.layout();
        tree.focus_component(ComponentId(1));
        let mut press = |key| {
            tree.dispatch(UiEvent::KeyDown { key, shift: false });
            let gallery = tree.component::<ThemeGallery>(ComponentId(1)).unwrap();
            gallery.selected().unwrap().to_owned()
        };
        assert_eq!(press(Key::ArrowDown), "Colorful");
        assert_eq!(press(Key::ArrowRight), "Light");
        assert_eq!(press(Key::ArrowDown), "Light", "nothing is below it");
        assert_eq!(press(Key::ArrowUp), "Dark");
        assert_eq!(press(Key::End), "Graphite");
        assert_eq!(press(Key::ArrowRight), "Graphite");
        assert_eq!(press(Key::Home), "Default");
    }

    #[test]
    fn new_colors_keep_the_selection() {
        let (mut gallery, _) = gallery(460.0);
        gallery.select("Light");
        gallery.select("Unknown");
        let mut themes = gallery.themes.clone();
        themes[3].accent = Color(0xFF00FF00);
        gallery.set_themes(themes);
        assert_eq!(gallery.selected(), Some("Light"));
    }
}
