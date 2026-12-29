//! Building blocks for catalogue and options screens: a virtualized card grid, option rows, wrapped copy and host previews.
use std::{any::Any, cell::RefCell};

use maple_ui_core::{
    AccessibilityNode, AccessibilityRole, Color, Component, ComponentId, FontWeight, Key, Painter,
    Point, Rect, Size, TextAlign, TextStyle, UiContext, UiEvent,
};

use crate::controls::{draw_label, ellipsize_text, fade_color};

const ICON_SETTINGS: u32 = 8;
const ICON_STAR: u32 = 18;
/// The host keeps a large picture of every feature's icon in two inks, numbered from these: lines and details.
const LARGE_ICON_LINES: u32 = 1000;
const LARGE_ICON_DETAILS: u32 = 2000;

fn paint_large_icon(
    painter: &mut dyn Painter,
    icon: u32,
    rect: Rect,
    lines: Color,
    details: Color,
) {
    painter.icon(LARGE_ICON_LINES + icon, rect, lines);
    painter.icon(LARGE_ICON_DETAILS + icon, rect, details);
}

/// The large icon of a feature, for example beside its name.
pub struct FeatureIcon {
    id: ComponentId,
    bounds: Rect,
    icon: u32,
}
impl FeatureIcon {
    pub fn new(id: ComponentId, icon: u32) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            icon,
        }
    }
}
impl Component for FeatureIcon {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let colors = context.theme().colors;
        paint_large_icon(painter, self.icon, self.bounds, colors.text, colors.primary);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// One entry of a [`CardGrid`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridCard {
    pub title: String,
    pub icon: u32,
    pub on: bool,
    pub favorite: bool,
    /// Whether the entry can be switched on and off. Other entries open when they are clicked.
    pub switchable: bool,
    /// Shown instead of the settings button, for example why the entry is unavailable.
    pub note: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CardAction {
    Toggle,
    Favorite,
    Open,
}

/// Scrolling grid of cards. Only visible rows are painted, and the column count follows the width.
pub struct CardGrid {
    id: ComponentId,
    bounds: Rect,
    cards: Vec<GridCard>,
    focused_card: usize,
    focused: bool,
    hovered: Option<usize>,
    pressed: Option<(usize, CardAction)>,
    scroll: f32,
    scroll_target: f32,
    /// Distance from the top of the scrollbar's thumb to the pointer while it is dragged.
    thumb_grab: Option<f32>,
    action: Option<(usize, CardAction)>,
    titles: RefCell<(f32, Vec<String>)>,
}

impl CardGrid {
    const GAP: f32 = 8.0;
    const GUTTER: f32 = 8.0;
    const MIN_WIDTH: f32 = 112.0;
    const HEIGHT: f32 = 74.0;
    const BAR: f32 = 22.0;
    const GEAR: f32 = 22.0;
    const STAR: f32 = 18.0;
    const ICON: f32 = 36.0;

    pub fn new(id: ComponentId) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            cards: Vec::new(),
            focused_card: 0,
            focused: false,
            hovered: None,
            pressed: None,
            scroll: 0.0,
            scroll_target: 0.0,
            thumb_grab: None,
            action: None,
            titles: RefCell::default(),
        }
    }
    pub fn cards(&self) -> &[GridCard] {
        &self.cards
    }
    /// Replaces the cards, keeping the scroll position as far as the new content allows.
    pub fn set_cards(&mut self, cards: Vec<GridCard>) {
        self.cards = cards;
        self.focused_card = self.focused_card.min(self.cards.len().saturating_sub(1));
        self.titles.get_mut().1.clear();
        self.clamp_scroll();
    }
    pub fn scroll_offset(&self) -> f32 {
        self.scroll_target
    }
    /// Shows `offset` at once, for example after returning to the screen.
    pub fn set_scroll_offset(&mut self, offset: f32) {
        self.scroll_target = offset;
        self.scroll = offset;
    }
    /// What the player did last. Each action is reported once.
    pub fn take_action(&mut self) -> Option<(usize, CardAction)> {
        self.action.take()
    }
    pub fn focused_card(&self) -> usize {
        self.focused_card
    }
    pub fn set_focused_card(&mut self, index: usize) {
        self.focused_card = index.min(self.cards.len().saturating_sub(1));
    }
    fn columns(&self) -> usize {
        (((self.bounds.width - Self::GUTTER + Self::GAP) / (Self::MIN_WIDTH + Self::GAP)).floor()
            as usize)
            .clamp(1, 5)
    }
    fn card_width(&self) -> f32 {
        let columns = self.columns() as f32;
        ((self.bounds.width - Self::GUTTER - Self::GAP * (columns - 1.0)) / columns).max(1.0)
    }
    fn content_height(&self) -> f32 {
        let rows = self.cards.len().div_ceil(self.columns()) as f32;
        (rows * (Self::HEIGHT + Self::GAP) - Self::GAP).max(0.0)
    }
    fn max_scroll(&self) -> f32 {
        (self.content_height() - self.bounds.height).max(0.0)
    }
    fn clamp_scroll(&mut self) {
        // Before the first layout there is no height to measure against.
        if self.bounds.is_empty() {
            return;
        }
        let max = self.max_scroll();
        self.scroll_target = self.scroll_target.clamp(0.0, max);
        self.scroll = self.scroll.clamp(0.0, max);
    }
    /// Where a card is on screen right now.
    pub fn card_bounds(&self, index: usize) -> Rect {
        let columns = self.columns();
        let width = self.card_width();
        Rect::new(
            self.bounds.x + (index % columns) as f32 * (width + Self::GAP),
            // Whole units keep text and hairlines sharp while scrolling.
            (self.bounds.y + (index / columns) as f32 * (Self::HEIGHT + Self::GAP) - self.scroll)
                .round(),
            width,
            Self::HEIGHT,
        )
    }
    fn gear(card: Rect) -> Rect {
        Rect::new(
            card.x + card.width - Self::GEAR,
            card.y + card.height - Self::BAR,
            Self::GEAR,
            Self::BAR,
        )
    }
    fn star(card: Rect) -> Rect {
        Rect::new(
            card.x + card.width - Self::STAR - 2.0,
            card.y + 2.0,
            Self::STAR,
            Self::STAR,
        )
    }
    fn card_at(&self, point: Point) -> Option<usize> {
        if !self.bounds.contains(point) {
            return None;
        }
        self.visible()
            .find(|index| self.card_bounds(*index).contains(point))
    }
    fn action_at(&self, index: usize, point: Point) -> CardAction {
        let card = self.card_bounds(index);
        if Self::star(card).contains(point) {
            CardAction::Favorite
        } else if !self.cards[index].switchable || Self::gear(card).contains(point) {
            CardAction::Open
        } else {
            CardAction::Toggle
        }
    }
    fn visible(&self) -> std::ops::Range<usize> {
        let columns = self.columns();
        let row = Self::HEIGHT + Self::GAP;
        let first = (self.scroll / row).floor().max(0.0) as usize * columns;
        let last = ((self.scroll + self.bounds.height) / row).ceil() as usize * columns;
        first.min(self.cards.len())..last.min(self.cards.len())
    }
    fn focus_card(&mut self, index: usize) {
        if self.cards.is_empty() {
            return;
        }
        self.focused_card = index.min(self.cards.len() - 1);
        let top = (self.focused_card / self.columns()) as f32 * (Self::HEIGHT + Self::GAP);
        if top < self.scroll_target {
            self.scroll_target = top;
        } else if top + Self::HEIGHT > self.scroll_target + self.bounds.height {
            self.scroll_target = top + Self::HEIGHT - self.bounds.height;
        }
        self.clamp_scroll();
    }
    fn thumb(&self) -> Option<Rect> {
        let max = self.max_scroll();
        if max <= 0.0 || self.bounds.height < 24.0 {
            return None;
        }
        let height =
            (self.bounds.height * self.bounds.height / self.content_height()).clamp(16.0, 400.0);
        Some(Rect::new(
            self.bounds.x + self.bounds.width - 3.0,
            self.bounds.y + (self.bounds.height - height) * self.scroll / max,
            3.0,
            height,
        ))
    }
    fn drag_thumb(&mut self, y: f32) {
        let (Some(grab), Some(thumb)) = (self.thumb_grab, self.thumb()) else {
            return;
        };
        let travel = (self.bounds.height - thumb.height).max(1.0);
        self.scroll_target =
            ((y - grab - self.bounds.y) / travel).clamp(0.0, 1.0) * self.max_scroll();
        self.scroll = self.scroll_target;
    }
}

impl Component for CardGrid {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.clamp_scroll();
    }
    fn focusable(&self) -> bool {
        !self.cards.is_empty()
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        let card = self.cards.get(self.focused_card);
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::List,
            label: format!("{} items", self.cards.len()),
            value: card.map(|card| {
                let state = if !card.note.is_empty() {
                    card.note.as_str()
                } else if card.on {
                    "On"
                } else {
                    "Off"
                };
                format!("{}, {state}", card.title)
            }),
            hint: Some("Arrow keys move, Space switches, Enter opens the settings".into()),
            enabled: true,
            selected: card.is_some_and(|card| card.on),
            expanded: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool {
        match event {
            UiEvent::FocusChanged { focused } => {
                self.focused = focused;
                true
            }
            UiEvent::Frame { delta_seconds } => {
                let left = self.scroll_target - self.scroll;
                self.scroll = if left.abs() < 0.5 || !context.theme().animations {
                    self.scroll_target
                } else {
                    self.scroll + left * (1.0 - (-delta_seconds * 20.0).exp())
                };
                false
            }
            UiEvent::PointerMoved { position } => {
                if self.thumb_grab.is_some() {
                    self.drag_thumb(position.y);
                    return true;
                }
                self.hovered = self.card_at(position);
                self.hovered.is_some()
            }
            UiEvent::PointerDown { position, button } if self.bounds.contains(position) => {
                if button == 0 && position.x >= self.bounds.x + self.bounds.width - Self::GUTTER {
                    if let Some(thumb) = self.thumb() {
                        let on_thumb = position.y >= thumb.y && position.y < thumb.y + thumb.height;
                        self.thumb_grab = Some(if on_thumb {
                            position.y - thumb.y
                        } else {
                            thumb.height * 0.5
                        });
                        self.drag_thumb(position.y);
                        return true;
                    }
                }
                if let Some(index) = self.card_at(position) {
                    self.focused_card = index;
                    self.pressed = match button {
                        0 => Some((index, self.action_at(index, position))),
                        1 => Some((index, CardAction::Open)),
                        _ => None,
                    };
                }
                true
            }
            UiEvent::PointerUp { position, button } => {
                if self.thumb_grab.take().is_some() {
                    return true;
                }
                let Some((index, action)) = self.pressed.take() else {
                    return false;
                };
                let released = self.card_at(position) == Some(index)
                    && (button == 1 || self.action_at(index, position) == action);
                if released {
                    self.action = Some((index, action));
                }
                true
            }
            UiEvent::PointerCancelled { .. } => {
                self.pressed = None;
                self.thumb_grab = None;
                true
            }
            UiEvent::Scroll {
                position, delta_y, ..
            } if self.bounds.contains(position) => {
                self.scroll_target -= delta_y * 36.0;
                self.clamp_scroll();
                true
            }
            UiEvent::KeyDown { key, .. }
                if context.focused() == Some(self.id) && !self.cards.is_empty() =>
            {
                let at = self.focused_card;
                match key {
                    Key::ArrowLeft => self.focus_card(at.saturating_sub(1)),
                    Key::ArrowRight => self.focus_card(at + 1),
                    Key::ArrowUp => self.focus_card(at.checked_sub(self.columns()).unwrap_or(at)),
                    Key::ArrowDown => self.focus_card(at + self.columns()),
                    Key::Home => self.focus_card(0),
                    Key::End => self.focus_card(self.cards.len() - 1),
                    Key::Space if self.cards[at].switchable => {
                        self.action = Some((at, CardAction::Toggle));
                    }
                    Key::Enter | Key::Space => self.action = Some((at, CardAction::Open)),
                    _ => return false,
                }
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let colors = theme.colors;
        let radius = theme.corner_radius(0);
        let title = TextStyle::body()
            .with_align(TextAlign::Center)
            .with_weight(FontWeight::Medium);
        let title_width = self.card_width() - Self::GEAR - 8.0;
        let mut titles = self.titles.borrow_mut();
        if titles.0 != title_width || titles.1.len() != self.cards.len() {
            *titles = (
                title_width,
                self.cards
                    .iter()
                    .map(|card| ellipsize_text(&card.title, title_width, title, context))
                    .collect(),
            );
        }
        painter.push_clip(self.bounds);
        for index in self.visible() {
            let card = &self.cards[index];
            let bounds = self.card_bounds(index);
            let hovered = self.hovered == Some(index);
            let bar = Rect::new(
                bounds.x,
                bounds.y + bounds.height - Self::BAR,
                bounds.width,
                Self::BAR,
            );
            painter.rounded_rect(
                bounds,
                radius,
                if hovered {
                    colors.raised
                } else {
                    colors.surface
                },
                if self.focused && index == self.focused_card {
                    colors.border_focus
                } else if card.on {
                    fade_color(colors.primary, 0.55)
                } else {
                    colors.border
                },
            );
            if card.on {
                // The lower part of the card's own shape, so its corners match.
                painter.push_clip(bar);
                painter.rounded_rect(bounds, radius, colors.primary, Color::TRANSPARENT);
                painter.pop_clip();
            } else {
                painter.rounded_rect(
                    Rect::new(bar.x + 1.0, bar.y, bar.width - 2.0, 0.5),
                    0.0,
                    colors.border,
                    Color::TRANSPARENT,
                );
            }
            paint_large_icon(
                painter,
                card.icon,
                Rect::new(
                    bounds.x + (bounds.width - Self::ICON) * 0.5,
                    bounds.y + (bounds.height - Self::BAR - Self::ICON) * 0.5,
                    Self::ICON,
                    Self::ICON,
                ),
                if card.on || hovered {
                    colors.text
                } else {
                    colors.muted
                },
                if card.on || hovered {
                    colors.primary
                } else {
                    fade_color(colors.primary, 0.75)
                },
            );
            let ink = if card.on {
                colors.on_primary
            } else if hovered {
                colors.text
            } else {
                colors.muted
            };
            let label_width = if card.note.is_empty() {
                bounds.width - Self::GEAR
            } else {
                bounds.width
            };
            painter.styled_text(
                &titles.1[index],
                bounds.x + label_width * 0.5,
                bar.y + (bar.height - title.line_height) * 0.5,
                title.with_color(ink),
            );
            if card.note.is_empty() {
                let gear = Self::gear(bounds);
                painter.rounded_rect(
                    Rect::new(gear.x, gear.y + 5.0, 0.5, gear.height - 10.0),
                    0.0,
                    if card.on {
                        fade_color(ink, 0.35)
                    } else {
                        colors.border
                    },
                    Color::TRANSPARENT,
                );
                let hot = gear.contains(context.pointer()) && hovered;
                painter.icon(
                    ICON_SETTINGS,
                    Rect::new(gear.x + 6.0, gear.y + 6.0, 10.0, 10.0),
                    if card.on || !hot { ink } else { colors.primary },
                );
            } else {
                painter.styled_text(
                    &card.note,
                    bounds.x + 7.0,
                    bounds.y + 6.0,
                    TextStyle::small().with_color(colors.muted),
                );
            }
            if card.favorite || hovered {
                let star = Self::star(bounds);
                painter.icon(
                    ICON_STAR,
                    Rect::new(star.x + 4.0, star.y + 4.0, 10.0, 10.0),
                    if card.favorite {
                        colors.primary
                    } else {
                        fade_color(colors.muted, 0.7)
                    },
                );
            }
        }
        painter.pop_clip();
        if let Some(thumb) = self.thumb() {
            let hot = self.thumb_grab.is_some() || thumb.contains(context.pointer());
            painter.rounded_rect(
                thumb,
                1.5,
                if hot {
                    colors.primary
                } else {
                    fade_color(colors.muted, 0.6)
                },
                Color::TRANSPARENT,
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

/// Copy that wraps to its width, up to a number of lines.
pub struct Paragraph {
    id: ComponentId,
    bounds: Rect,
    text: String,
    style: TextStyle,
    /// The theme's muted ink unless a caller asks for its text ink.
    strong: bool,
    max_lines: usize,
    lines: RefCell<(f32, Vec<String>)>,
}
impl Paragraph {
    pub fn new(id: ComponentId, text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            text: text.into(),
            style,
            strong: false,
            max_lines: usize::MAX,
            lines: RefCell::new((-1.0, Vec::new())),
        }
    }
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }
    pub fn with_max_lines(mut self, lines: usize) -> Self {
        self.max_lines = lines.max(1);
        self
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.lines.get_mut().0 = -1.0;
    }
    fn wrap(&self, width: f32, context: &UiContext) {
        if self.lines.borrow().0 != width {
            *self.lines.borrow_mut() = (
                width,
                wrap_lines(&self.text, width, self.style, self.max_lines, context),
            );
        }
    }
}

/// Wraps text and ends the last allowed line with an ellipsis when there is more.
pub(crate) fn wrap_lines(
    text: &str,
    width: f32,
    style: TextStyle,
    max_lines: usize,
    context: &UiContext,
) -> Vec<String> {
    if text.is_empty() || width <= 0.0 {
        return Vec::new();
    }
    let mut lines = context.layout_text(text, width, style).lines;
    if lines.len() > max_lines {
        let rest = lines[max_lines - 1..].join(" ");
        lines.truncate(max_lines - 1);
        lines.push(ellipsize_text(&rest, width, style, context));
    }
    lines
}

impl Component for Paragraph {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn measure(&self, available: Size, context: &UiContext) -> Size {
        self.wrap(available.width, context);
        let lines = self.lines.borrow().1.len() as f32;
        Size::new(available.width, lines * self.style.line_height)
    }
    fn hit_test_visible(&self) -> bool {
        false
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        self.wrap(self.bounds.width, context);
        let colors = context.theme().colors;
        let style = self.style.with_color(if self.strong {
            colors.text
        } else {
            colors.muted
        });
        for (index, line) in self.lines.borrow().1.iter().enumerate() {
            painter.styled_text(
                line,
                self.bounds.x,
                self.bounds.y + index as f32 * style.line_height,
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

/// The surface, name and explanation of one option. Its control is a child placed on the right by the layout engine.
pub struct SettingRow {
    id: ComponentId,
    bounds: Rect,
    label: String,
    hint: String,
    active: bool,
    control_width: f32,
    /// The label and hint as they fit the width they were measured for.
    fitted: RefCell<(f32, String, Vec<String>)>,
}
impl SettingRow {
    const PAD: f32 = 8.0;

    pub fn new(
        id: ComponentId,
        label: impl Into<String>,
        hint: impl Into<String>,
        control_width: f32,
    ) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            hint: hint.into(),
            active: true,
            control_width,
            fitted: RefCell::new((-1.0, String::new(), Vec::new())),
        }
    }
    /// An inactive option has no effect right now and is drawn muted.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn wrap(&self, width: f32, context: &UiContext) {
        let width = (width - Self::PAD * 3.0 - self.control_width).max(20.0);
        if self.fitted.borrow().0 != width {
            *self.fitted.borrow_mut() = (
                width,
                ellipsize_text(&self.label, width, TextStyle::body(), context),
                wrap_lines(&self.hint, width, TextStyle::small(), 6, context),
            );
        }
    }
}
impl Component for SettingRow {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn measure(&self, available: Size, context: &UiContext) -> Size {
        self.wrap(available.width, context);
        let lines = self.fitted.borrow().2.len() as f32;
        Size::new(
            available.width,
            (13.0 + 11.0 + lines * TextStyle::small().line_height).max(30.0),
        )
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        self.wrap(self.bounds.width, context);
        let theme = context.theme();
        let colors = theme.colors;
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(0),
            colors.surface,
            colors.border,
        );
        let fitted = self.fitted.borrow();
        let small = TextStyle::small().with_color(fade_color(
            colors.muted,
            if self.active { 1.0 } else { 0.6 },
        ));
        let height = 12.0 + fitted.2.len() as f32 * small.line_height;
        let y = self.bounds.y + (self.bounds.height - height) * 0.5;
        let x = self.bounds.x + Self::PAD;
        draw_label(
            painter,
            &fitted.1,
            x,
            y,
            if self.active {
                colors.text
            } else {
                colors.muted
            },
            TextAlign::Left,
        );
        for (index, line) in fitted.2.iter().enumerate() {
            painter.styled_text(line, x, y + 12.0 + index as f32 * small.line_height, small);
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Shows a color and opens its editor when activated.
pub struct ColorSwatch {
    id: ComponentId,
    bounds: Rect,
    label: String,
    color: Color,
    open: bool,
    cycles: bool,
    focused: bool,
    pressed: bool,
    disabled: bool,
    activations: u32,
}
impl ColorSwatch {
    pub fn new(id: ComponentId, label: impl Into<String>, color: Color) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            label: label.into(),
            color,
            open: false,
            cycles: false,
            focused: false,
            pressed: false,
            disabled: false,
            activations: 0,
        }
    }
    /// Only the color, for a small button that goes on to the next one with every press.
    pub fn cycling(mut self) -> Self {
        self.cycles = true;
        self
    }
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
    pub fn activation_count(&self) -> u32 {
        self.activations
    }
    fn code(&self) -> String {
        format!("#{:06X}", self.color.0 & 0x00FF_FFFF)
    }
}
impl Component for ColorSwatch {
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
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Button,
            label: self.label.clone(),
            value: Some(self.code()),
            hint: Some(
                if self.cycles {
                    "Changes to the next color"
                } else {
                    "Opens the color picker"
                }
                .into(),
            ),
            enabled: !self.disabled,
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
                if self.bounds.contains(position) {
                    self.activations = self.activations.saturating_add(1);
                }
                true
            }
            UiEvent::PointerCancelled { .. } => {
                self.pressed = false;
                true
            }
            UiEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if context.focused() == Some(self.id) && !self.disabled => {
                self.activations = self.activations.saturating_add(1);
                true
            }
            _ => false,
        }
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        let colors = theme.colors;
        let hovered = self.bounds.contains(context.pointer()) && !self.disabled;
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(0),
            colors.raised,
            if self.focused || self.open {
                colors.border_focus
            } else if hovered {
                colors.primary
            } else {
                colors.border
            },
        );
        painter.rounded_rect(
            Rect::new(
                if self.cycles {
                    self.bounds.x + (self.bounds.width - 14.0) * 0.5
                } else {
                    self.bounds.x + 6.0
                },
                self.bounds.y + (self.bounds.height - 10.0) * 0.5,
                14.0,
                10.0,
            ),
            3.0,
            self.color,
            colors.muted,
        );
        if self.cycles {
            return;
        }
        draw_label(
            painter,
            &self.code(),
            self.bounds.x + 26.0,
            self.bounds.y + (self.bounds.height - 11.0) * 0.5,
            if self.disabled {
                colors.muted
            } else {
                colors.text
            },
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

/// A framed area the host fills with a live widget, scaled to fit.
pub struct HostPreview {
    id: ComponentId,
    bounds: Rect,
    host_id: u32,
}
impl HostPreview {
    pub fn new(id: ComponentId, host_id: u32) -> Self {
        Self {
            id,
            bounds: Rect::default(),
            host_id,
        }
    }
}
impl Component for HostPreview {
    fn id(&self) -> ComponentId {
        self.id
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn hit_test_visible(&self) -> bool {
        false
    }
    fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
        false
    }
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let theme = context.theme();
        // HUD text is made for the game world, so the backdrop is a neutral mid tone in every theme.
        painter.rounded_rect(
            self.bounds,
            theme.corner_radius(0),
            Color(0xFF4A5560),
            theme.colors.border,
        );
        painter.host_widget(
            self.host_id,
            Rect::new(
                self.bounds.x + 6.0,
                self.bounds.y + 6.0,
                (self.bounds.width - 12.0).max(1.0),
                (self.bounds.height - 12.0).max(1.0),
            ),
            0,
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
    use maple_ui_render::{CommandBuffer, DrawCommand};

    fn grid(count: usize) -> CardGrid {
        let mut grid = CardGrid::new(ComponentId(1));
        grid.set_bounds(Rect::new(0.0, 0.0, 360.0, 160.0));
        grid.set_cards(
            (0..count)
                .map(|index| GridCard {
                    title: format!("Card {index}"),
                    switchable: true,
                    ..GridCard::default()
                })
                .collect(),
        );
        grid
    }
    fn click(grid: &mut CardGrid, x: f32, y: f32, button: u8) -> Option<(usize, CardAction)> {
        let context = UiContext::new(400.0, 300.0, 1.0);
        let position = Point::new(x, y);
        grid.handle_event(UiEvent::PointerDown { position, button }, &context);
        grid.handle_event(UiEvent::PointerUp { position, button }, &context);
        grid.take_action()
    }

    #[test]
    fn each_part_of_a_card_has_its_own_action() {
        let mut grid = grid(4);
        let card = grid.card_bounds(1);
        assert_eq!(
            click(&mut grid, card.x + 30.0, card.y + 30.0, 0),
            Some((1, CardAction::Toggle))
        );
        assert_eq!(
            click(
                &mut grid,
                card.x + card.width - 8.0,
                card.y + card.height - 8.0,
                0
            ),
            Some((1, CardAction::Open))
        );
        assert_eq!(
            click(&mut grid, card.x + card.width - 8.0, card.y + 8.0, 0),
            Some((1, CardAction::Favorite))
        );
        assert_eq!(
            click(&mut grid, card.x + 30.0, card.y + 30.0, 1),
            Some((1, CardAction::Open))
        );
    }

    #[test]
    fn releasing_on_another_card_does_nothing() {
        let mut grid = grid(4);
        let context = UiContext::new(400.0, 300.0, 1.0);
        let (from, to) = (grid.card_bounds(0), grid.card_bounds(1));
        grid.handle_event(
            UiEvent::PointerDown {
                position: Point::new(from.x + 20.0, from.y + 20.0),
                button: 0,
            },
            &context,
        );
        grid.handle_event(
            UiEvent::PointerUp {
                position: Point::new(to.x + 20.0, to.y + 20.0),
                button: 0,
            },
            &context,
        );
        assert_eq!(grid.take_action(), None);
    }

    #[test]
    fn only_visible_cards_are_painted_and_scrolling_stops_at_the_end() {
        let mut grid = grid(90);
        let context = UiContext::new(400.0, 300.0, 1.0);
        grid.handle_event(
            UiEvent::Scroll {
                position: Point::new(20.0, 20.0),
                delta_x: 0.0,
                delta_y: -1000.0,
            },
            &context,
        );
        for _ in 0..60 {
            grid.handle_event(
                UiEvent::Frame {
                    delta_seconds: 0.05,
                },
                &context,
            );
        }
        let last = grid.card_bounds(89);
        assert!((last.y + last.height - 160.0).abs() <= 1.0, "{last:?}");
        let mut commands = CommandBuffer::new();
        grid.paint(&mut commands, &context);
        let icons = commands
            .commands()
            .iter()
            .filter(|command| matches!(command, DrawCommand::Icon { .. }))
            .count();
        assert!(icons <= 30, "{icons} icons for at most nine visible cards");
    }

    #[test]
    fn a_long_hint_makes_its_row_taller() {
        let context = UiContext::new(400.0, 300.0, 1.0);
        let short = SettingRow::new(ComponentId(1), "Label", "Short.", 60.0);
        let long = SettingRow::new(
            ComponentId(2),
            "Label",
            "A much longer explanation that cannot fit on one line.",
            60.0,
        );
        let available = Size::new(200.0, 100.0);
        assert!(
            long.measure(available, &context).height > short.measure(available, &context).height
        );
    }

    #[test]
    fn a_paragraph_ends_with_an_ellipsis_when_it_is_cut() {
        let context = UiContext::new(400.0, 300.0, 1.0);
        let lines = wrap_lines(
            "one two three four five six seven eight nine ten",
            60.0,
            TextStyle::body(),
            2,
            &context,
        );
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'), "{lines:?}");
    }
}
