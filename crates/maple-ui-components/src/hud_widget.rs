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
    host_id: u32,
    bounds: Rect,
    minimum: Size,
    maximum: Size,
    selected: bool,
    focused: bool,
    hovered: bool,
    enabled: bool,
    removed: bool,
    locked: bool,
    gesture: EditGesture,
    pointer_start: Point,
    bounds_start: Rect,
    snap: Option<f32>,
    snap_targets: Vec<Rect>,
    snap_distance: f32,
    /// Dragging follows the pointer exactly, ignoring grid and alignment.
    free: bool,
    guide_x: Option<f32>,
    guide_y: Option<f32>,
}

impl HudWidget {
    pub fn new(id: ComponentId, label: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            label: label.into(),
            host_id: id.0.min(u32::MAX as u64) as u32,
            bounds,
            minimum: Size::new(24.0, 18.0),
            maximum: Size::new(4096.0, 4096.0),
            selected: false,
            focused: false,
            hovered: false,
            enabled: true,
            removed: false,
            locked: false,
            gesture: EditGesture::None,
            pointer_start: Point::default(),
            bounds_start: bounds,
            snap: None,
            snap_targets: Vec::new(),
            snap_distance: 5.0,
            free: false,
            guide_x: None,
            guide_y: None,
        }
    }

    /// Associates this editor item with an opaque host-renderer ID.
    pub fn with_host_id(mut self, host_id: u32) -> Self {
        self.host_id = host_id;
        self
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

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_removed(&mut self, removed: bool) {
        self.removed = removed;
        if removed {
            self.set_selected(false);
        }
    }

    pub fn removed(&self) -> bool {
        self.removed
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
        if locked {
            self.gesture = EditGesture::None;
        }
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Updates alignment targets in the same logical coordinate space as the HUD canvas.
    pub fn set_snap_targets(&mut self, targets: impl IntoIterator<Item = Rect>, threshold: f32) {
        self.snap_targets = targets
            .into_iter()
            .filter(|rect| !rect.is_empty())
            .collect();
        self.snap_distance = if threshold.is_finite() {
            threshold.max(0.0)
        } else {
            0.0
        };
    }

    /// Pauses all snapping while dragging, for example while a modifier key is held.
    pub fn set_free_placement(&mut self, free: bool) {
        self.free = free;
    }

    pub fn guides(&self) -> (Option<f32>, Option<f32>) {
        (self.guide_x, self.guide_y)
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
            .filter(|_| !self.free)
            .map_or(value, |grid| (value / grid).round() * grid)
    }

    fn snap_axis(
        &self,
        position: f32,
        extent: f32,
        viewport: f32,
        horizontal: bool,
    ) -> (f32, Option<f32>) {
        if self.free || self.snap_distance <= 0.0 {
            return (position, None);
        }
        let half = extent * 0.5;
        let moving = [position, position + half, position + extent];
        let mut targets = vec![0.0, viewport * 0.5, viewport];
        for rect in &self.snap_targets {
            let start = if horizontal { rect.x } else { rect.y };
            let size = if horizontal { rect.width } else { rect.height };
            targets.extend([start, start + size * 0.5, start + size]);
        }
        let mut best: Option<(f32, f32)> = None;
        for edge in moving {
            for target in &targets {
                let delta = *target - edge;
                if delta.abs() <= self.snap_distance
                    && best.is_none_or(|(best_delta, _)| delta.abs() < best_delta.abs())
                {
                    best = Some((delta, *target));
                }
            }
        }
        best.map_or((position, None), |(delta, guide)| {
            (position + delta, Some(guide))
        })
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
        !self.removed
    }
    fn accessibility(&self) -> Option<AccessibilityNode> {
        Some(AccessibilityNode {
            id: self.id,
            role: AccessibilityRole::Generic,
            label: self.label.clone(),
            value: Some(format!("{}, {}, {} by {}", self.bounds.x.round(), self.bounds.y.round(),
                self.bounds.width.round(), self.bounds.height.round())),
            hint: Some("Arrow keys move. Hold Shift for larger steps. Drag the lower-right handle to resize.".into()),
            enabled: !self.removed,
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
                        let (x, guide_x) = self.snap_axis(
                            self.bounds.x,
                            self.bounds.width,
                            context.viewport().width,
                            true,
                        );
                        let (y, guide_y) = self.snap_axis(
                            self.bounds.y,
                            self.bounds.height,
                            context.viewport().height,
                            false,
                        );
                        self.bounds.x = x;
                        self.bounds.y = y;
                        self.guide_x = guide_x;
                        self.guide_y = guide_y;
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
            } if !self.removed && self.bounds.contains(position) => {
                self.selected = true;
                self.pointer_start = position;
                self.bounds_start = self.bounds;
                self.gesture = if self.locked {
                    EditGesture::None
                } else if self.handle_bounds().contains(position) {
                    EditGesture::Resize
                } else {
                    EditGesture::Move
                };
                true
            }
            UiEvent::PointerUp { button: 0, .. } if self.gesture != EditGesture::None => {
                self.gesture = EditGesture::None;
                self.guide_x = None;
                self.guide_y = None;
                true
            }
            UiEvent::PointerCancelled { button: 0 } if self.gesture != EditGesture::None => {
                self.gesture = EditGesture::None;
                self.bounds = self.bounds_start;
                self.guide_x = None;
                self.guide_y = None;
                true
            }
            UiEvent::KeyDown { key, shift } if self.selected && self.focused && !self.locked => {
                let step = if shift { 10.0 } else { 1.0 };
                match key {
                    Key::ArrowLeft => self.bounds.x -= step,
                    Key::ArrowRight => self.bounds.x += step,
                    Key::ArrowUp => self.bounds.y -= step,
                    Key::ArrowDown => self.bounds.y += step,
                    _ => return false,
                }
                // Keyboard nudges are precise accessibility controls. Grid/edge snapping is
                // reserved for pointer drags so one-pixel nudges never collapse to zero.
                self.clamp_to_viewport(context);
                true
            }
            _ => false,
        }
    }

    fn paint(&self, painter: &mut dyn Painter, context: &UiContext) {
        let flags = u32::from(!self.removed)
            | (u32::from(self.enabled) << 1)
            | (u32::from(self.locked) << 2);
        if !self.removed {
            painter.host_widget(self.host_id, self.bounds, flags);
        }
        if !self.selected && !self.hovered {
            return;
        }
        let accent = context.theme().colors.primary;
        let outline = if self.focused {
            context.theme().colors.border_focus
        } else {
            accent
        };
        let accent_rgb = accent.0 & 0x00FF_FFFF;
        let fill = if self.selected {
            Color(0x1600_0000 | accent_rgb)
        } else {
            Color(0x0C00_0000 | accent_rgb)
        };
        painter.rounded_rect(self.bounds, context.theme().corner_radius(0), fill, outline);
        if self.selected {
            let handle = self.handle_bounds();
            painter.rounded_rect(handle, 2.0, accent, context.theme().colors.text);
            // At the top edge the name would be cut in half, and the toolbar needs the other sides.
            let label_y = self.bounds.y - 14.0;
            if label_y >= 0.0 {
                painter.styled_text(
                    &self.label,
                    self.bounds.x,
                    label_y,
                    TextStyle::small()
                        .with_color(context.theme().colors.text)
                        .with_align(TextAlign::Left),
                );
            }
        }
        if let Some(x) = self.guide_x {
            painter.rounded_rect(
                Rect::new(x, 0.0, 1.0, context.viewport().height),
                0.0,
                accent,
                Color::TRANSPARENT,
            );
        }
        if let Some(y) = self.guide_y {
            painter.rounded_rect(
                Rect::new(0.0, y, context.viewport().width, 1.0),
                0.0,
                accent,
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

    #[test]
    fn host_content_is_emitted_before_the_edit_frame() {
        use maple_ui_render::{CommandBuffer, DrawCommand};

        let widget = HudWidget::new(ComponentId(93), "FPS", Rect::new(12.0, 18.0, 60.0, 20.0))
            .with_host_id(7);
        let mut commands = CommandBuffer::new();
        widget.paint(&mut commands, &UiContext::new(200.0, 100.0, 1.0));
        assert!(matches!(
            commands.commands().first(),
            Some(DrawCommand::HostWidget { id: 7, rect, flags: 3 })
                if *rect == widget.bounds
        ));
    }

    #[test]
    fn hud_widget_snaps_to_nearby_edges_and_reports_guides() {
        let mut widget = HudWidget::new(ComponentId(94), "Ping", Rect::new(10.0, 10.0, 40.0, 20.0));
        widget.set_snap_targets([Rect::new(100.0, 70.0, 30.0, 20.0)], 7.0);
        let context = UiContext::new(200.0, 120.0, 1.0);
        widget.handle_event(
            UiEvent::PointerDown {
                position: Point::new(20.0, 15.0),
                button: 0,
            },
            &context,
        );
        widget.handle_event(
            UiEvent::PointerMoved {
                position: Point::new(63.0, 15.0),
            },
            &context,
        );
        assert_eq!(widget.bounds.x, 60.0);
        assert_eq!(widget.guides().0, Some(100.0));
    }

    #[test]
    fn locked_hud_widget_selects_without_moving_or_resizing() {
        let mut widget =
            HudWidget::new(ComponentId(95), "Armor", Rect::new(10.0, 10.0, 40.0, 20.0));
        widget.set_locked(true);
        let context = UiContext::new(200.0, 100.0, 1.0);
        assert!(widget.handle_event(
            UiEvent::PointerDown {
                position: Point::new(20.0, 15.0),
                button: 0,
            },
            &context,
        ));
        assert!(widget.selected());
        assert!(!widget.dragging());
        widget.handle_event(
            UiEvent::PointerMoved {
                position: Point::new(70.0, 55.0),
            },
            &context,
        );
        assert_eq!(widget.bounds, Rect::new(10.0, 10.0, 40.0, 20.0));
    }
}
