use std::any::Any;

use crate::{Painter, Point, Rect, Size, UiContext, UiEvent};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ComponentId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentLifecycle {
    Mounted,
    Unmounted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessibilityRole {
    Generic,
    Button,
    TextField,
    Checkbox,
    Switch,
    Slider,
    Tab,
    List,
    Menu,
    Dialog,
    Tooltip,
    RadioGroup,
    ColorPicker,
    Progress,
    Navigation,
    Breadcrumb,
    Image,
    Alert,
    Separator,
    Group,
}

/// Host-neutral semantics for screen readers and keyboard guidance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessibilityNode {
    pub id: ComponentId,
    pub role: AccessibilityRole,
    pub label: String,
    pub value: Option<String>,
    pub hint: Option<String>,
    pub enabled: bool,
    pub selected: bool,
    pub expanded: bool,
}

/// A reusable element in the logical UI tree. Implementations own state and interaction,
/// while painting goes through the backend-neutral `Painter` contract.
pub trait Component: Any + Send {
    fn id(&self) -> ComponentId;
    fn bounds(&self) -> Rect;
    fn set_bounds(&mut self, bounds: Rect);
    /// Intrinsic measurement under a finite available size. Layout constraints are applied by the parent.
    fn measure(&self, available: Size, _context: &UiContext) -> Size {
        let bounds = self.bounds();
        Size::new(
            bounds.width.min(available.width),
            bounds.height.min(available.height),
        )
    }
    fn focusable(&self) -> bool {
        false
    }
    fn hit_test_visible(&self) -> bool {
        true
    }
    /// Returns whether a point belongs to this component's painted overlay surface.
    /// Overlay hit targets are checked above regular siblings to match paint order.
    fn hit_test_overlay(&self, _point: Point, _context: &UiContext) -> bool {
        false
    }
    /// Closes an open popover when a pointer press lands outside it. Return `true` when
    /// the component dismissed an overlay; the same press is still routed to its target.
    fn dismiss_overlay(&mut self, _point: Point, _context: &UiContext) -> bool {
        false
    }
    /// Signals that handling the most recent input changed intrinsic geometry.
    /// The tree consumes this flag from the event handler and performs one layout pass.
    fn take_layout_invalidation(&mut self) -> bool {
        false
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool;
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext);
    /// Paints popovers and other surfaces after regular component content.
    fn paint_overlay(&self, _painter: &mut dyn Painter, _context: &UiContext) {}
    /// Returns selected text when this component is an editable text control.
    fn selected_text(&self) -> Option<String> {
        None
    }
    /// Returns semantic information when this component is user-facing.
    fn accessibility(&self) -> Option<AccessibilityNode> {
        None
    }
    fn lifecycle(&mut self, _event: ComponentLifecycle) {}
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}
