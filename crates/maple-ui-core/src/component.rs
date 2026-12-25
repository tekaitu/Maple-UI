use std::any::Any;

use crate::{Painter, Rect, UiContext, UiEvent};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ComponentId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentLifecycle {
    Mounted,
    Unmounted,
}

/// A reusable element in the logical UI tree. Implementations own state and interaction,
/// while painting goes through the backend-neutral `Painter` contract.
pub trait Component: Any + Send {
    fn id(&self) -> ComponentId;
    fn bounds(&self) -> Rect;
    fn set_bounds(&mut self, bounds: Rect);
    fn focusable(&self) -> bool {
        false
    }
    fn handle_event(&mut self, event: UiEvent, context: &UiContext) -> bool;
    fn paint(&self, painter: &mut dyn Painter, context: &UiContext);
    fn lifecycle(&mut self, _event: ComponentLifecycle) {}
    fn as_any(&self) -> &dyn Any;
}
