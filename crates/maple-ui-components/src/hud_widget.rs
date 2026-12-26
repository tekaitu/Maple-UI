use std::any::Any;

use maple_ui_core::{
    AccessibilityNode, AccessibilityRole, Color, Component, ComponentId, Key, Painter, Point, Rect,
    Size, TextAlign, TextStyle, UiContext, UiEvent,
};

const HANDLE: f32 = 9.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EditGesture {
    None,
    Move,
    Resize,
}

/// Host-independent selection, move, nudge and resize behavior for a HUD element.
/// A host can paint the actual widget as a child and use this component for its edit frame.
pub struct HudWidget {
    id: ComponentId,
    label: String,
    bounds: Rect,
    minimum: Size,
    maximum: Size,
    selected: bool,
    focused: bool,
    hovered: bool,
    gesture: EditGesture,
    pointer_start: Point,
    bounds_start: Rect,
    snap: Option<f32>,
}

impl HudWidget {
    pub fn new(id: ComponentId, label: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            label: label.into(),
            bounds,
            minimum: Size::new(24.0, 18.0),
            maximum: Size::new(4096.0, 4096.0),
            selected: false,
            focused: false,
            hovered: false,
            gesture: EditGesture::None,
            pointer_start: Point::default(),
            bounds_start: bounds,
            snap: None,
        }
    }

    pub fn with_constraints(mut self, minimum: Size, maximum: Size) -> Self {
        self.minimum = Size::new(minimum.width.max(1.0), minimum.height.max(1.0));
        self.maximum = Size::new(
            maximum.width.max(self.minimum.width),
            maximum.height.max(self.minimum.height),
        );
        self
    }

    /// Enables optional logical-coordinate snapping while dragging and nudging.
    pub fn with_snap(mut self, grid: f32) -> Self {
        self.snap = (grid.is_finite() && grid > 0.0).then_some(grid);
        self
    }

    pub fn selected(&self) -> bool {
        self.selected
    }
    pub fn dragging(&self) -> bool {
        self.gesture == EditGesture::Move
    }
    pub fn resizing(&self) -> bool {
        self.gesture == EditGesture::Resize
    }
    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
        if !selected {
            self.gesture = EditGesture::None;
        }
    }

    fn handle_bounds(&self) -> Rect {
        Rect::new(
            self.bounds.x + self.bounds.width - HANDLE / 2.0,
            self.bounds.y + self.bounds.height - HANDLE / 2.0,
            HANDLE,
            HANDLE,
        )
    }

    fn snap(&self, value: f32) -> f32 {
        self.snap
            .map_or(value, |grid| (value / grid).round() * grid)
    }

    fn clamp_to_viewport(&mut self, context: &UiContext) {
        let viewport = context.viewport();
        let max_width = self.maximum.width.min(viewport.width).max(1.0);
        let max_height = self.maximum.height.min(viewport.height).max(1.0);
        self.bounds.width = self
            .bounds
            .width
            .clamp(self.minimum.width.min(max_width), max_width);
        self.bounds.height = self
            .bounds
            .height
            .clamp(self.minimum.height.min(max_height), max_height);
        self.bounds.x = self
            .bounds
            .x
            .clamp(0.0, (viewport.width - self.bounds.width).max(0.0));
        self.bounds.y = self
            .bounds
            .y
            .clamp(0.0, (viewport.height - self.bounds.height).max(0.0));
    }
}

impl Component for HudWidget {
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
        Size::new(self.bounds.width, self.bounds.height)
    }
    fn focusable(&self) -> bool {
        true
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Generic,
            label: self.label.clone(),
            value: Some(format!("{}, {}, {} by {}", self.bounds.x.round(), self.bounds.y.round(),
                self.bounds.width.round(), self.bounds.height.round())),
            hint: Some("Arrow keys move. Hold Shift for larger steps. Drag the lower-right handle to resize.".into()),
            enabled: true,
            selected: self.selected,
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
                self.hovered = self.bounds.contains(position);
                if self.gesture == EditGesture::None {
                    return self.hovered;
                }
                let dx = position.x - self.pointer_start.x;
                let dy = position.y - self.pointer_start.y;
                match self.gesture {
                    EditGesture::Move => {
                        self.bounds.x = self.snap(self.bounds_start.x + dx);
                        self.bounds.y = self.snap(self.bounds_start.y + dy);
                    }
                    EditGesture::Resize => {
                        self.bounds.width = (self.bounds_start.width + dx)
                            .clamp(self.minimum.width, self.maximum.width);
                        self.bounds.height = (self.bounds_start.height + dy)
                            .clamp(self.minimum.height, self.maximum.height);
                    }
                    EditGesture::None => {}
                }
                self.clamp_to_viewport(context);
                true
            }
            UiEvent::PointerDown {
                position,
                button: 0,
            } if self.bounds.contains(position) => {
                self.selected = true;
                self.pointer_start = position;
                self.bounds_start = self.bounds;
                self.gesture = if self.handle_bounds().contains(position) {
                    EditGesture::Resize
                } else {
                    EditGesture::Move
                };
                true
            }
            UiEvent::PointerUp { button: 0, .. } if self.gesture != EditGesture::None => {
                self.gesture = EditGesture::None;
                true
            }
            UiEvent::PointerCancelled { button: 0 } if self.gesture != EditGesture::None => {
                self.gesture = EditGesture::None;
                true
            }
            UiEvent::KeyDown { key, shift } if self.selected && self.focused => {
                let step = if shift { 10.0 } else { 1.0 };
                match key {
                    Key::ArrowLeft => self.bounds.x -= step,
                    Key::ArrowRight => self.bounds.x += step,
                    Key::ArrowUp => self.bounds.y -= step,
                    Key::ArrowDown => self.bounds.y += step,
                    _ => return false,
                }
                self.bounds.x = self.snap(self.bounds.x);
                self.bounds.y = self.snap(self.bounds.y);
                self.clamp_to_viewport(context);
                true
            }
            _ => false,
        }
    }

    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        if !self.selected && !self.hovered {
            return;
        }
        let accent = context.theme().colors.primary;
        let outline = if self.focused {
            context.theme().colors.border_focus
        } else {
            accent
        };
        let fill = if self.selected {
            Color(0x16E25303)
        } else {
            Color(0x0CE25303)
        };
        painter.rounded_rect(self.bounds, context.theme().corner_radius(0), fill, outline);
        if self.selected {
            let handle = self.handle_bounds();
            painter.rounded_rect(handle, 2.0, accent, context.theme().colors.text);
            painter.styled_text(
                &self.label,
                self.bounds.x,
                self.bounds.y - 14.0,
                TextStyle::small()
                    .with_color(context.theme().colors.text)
                    .with_align(TextAlign::Left),
            );
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_widget_selects_moves_resizes_and_stays_in_the_viewport() {
        let mut widget = HudWidget::new(
            ComponentId(90),
            "Coordinates",
            Rect::new(10.0, 10.0, 80.0, 24.0),
        )
        .with_constraints(Size::new(40.0, 20.0), Size::new(150.0, 80.0));
        let context = UiContext::new(200.0, 100.0, 3.0);
        widget.handle_event(UiEvent::FocusChanged { focused: true }, &context);
        widget.handle_event(
            UiEvent::PointerDown {
                position: Point::new(20.0, 18.0),
                button: 0,
            },
            &context,
        );
        assert!(widget.dragging());
        widget.handle_event(
            UiEvent::PointerMoved {
                position: Point::new(50.0, 40.0),
            },
            &context,
        );
        assert_eq!(widget.bounds.x, 40.0);
        assert_eq!(widget.bounds.y, 32.0);
        widget.handle_event(
            UiEvent::PointerUp {
                position: Point::new(50.0, 40.0),
                button: 0,
            },
            &context,
        );
        let handle = widget.handle_bounds();
        widget.handle_event(
            UiEvent::PointerDown {
                position: Point::new(handle.x + 3.0, handle.y + 3.0),
                button: 0,
            },
            &context,
        );
        assert!(widget.resizing());
        widget.handle_event(
            UiEvent::PointerMoved {
                position: Point::new(190.0, 95.0),
            },
            &context,
        );
        assert!(widget.bounds.x + widget.bounds.width <= 200.0);
        assert!(widget.bounds.y + widget.bounds.height <= 100.0);
        assert!(widget.bounds.width <= 150.0);
    }

    #[test]
    fn selected_hud_widget_can_be_nudged_with_keyboard() {
        let mut widget = HudWidget::new(ComponentId(91), "FPS", Rect::new(20.0, 20.0, 50.0, 20.0));
        let context = UiContext::new(200.0, 100.0, 1.0);
        widget.set_selected(true);
        widget.handle_event(UiEvent::FocusChanged { focused: true }, &context);
        assert!(widget.handle_event(
            UiEvent::KeyDown {
                key: Key::ArrowRight,
                shift: true
            },
            &context
        ));
        assert_eq!(widget.bounds.x, 30.0);
    }

    #[test]
    fn pointer_cancel_stops_hud_edit_gesture() {
        let mut widget = HudWidget::new(ComponentId(92), "HUD", Rect::new(10.0, 10.0, 80.0, 24.0));
        let context = UiContext::new(200.0, 100.0, 1.0);
        assert!(widget.handle_event(
            UiEvent::PointerDown {
                position: Point::new(20.0, 18.0),
                button: 0
            },
            &context
        ));
        assert!(widget.dragging());
        assert!(widget.handle_event(UiEvent::PointerCancelled { button: 0 }, &context));
        assert!(!widget.handle_event(
            UiEvent::PointerMoved {
                position: Point::new(70.0, 60.0)
            },
            &context
        ));
        assert_eq!(widget.bounds, Rect::new(10.0, 10.0, 80.0, 24.0));
    }
}
