use std::{any::Any, collections::HashMap};

use crate::{
    AccessibilityNode, Align, Color, Component, ComponentId, ComponentLifecycle, ContainerLayout,
    Dimension, Justify, Key, LayoutItem, Painter, Point, Rect, Size, TextMeasurer, UiContext,
    UiEvent,
};
use std::sync::Arc;

const SCROLLBAR_GUTTER: f32 = 10.0;

struct Node {
    component: Box<dyn Component>,
    parent: Option<ComponentId>,
    children: Vec<ComponentId>,
    container: Option<ContainerLayout>,
    clip_bounds: Rect,
    item: LayoutItem,
    scroll_offset: f32,
    content_extent: f32,
    scroll_max: f32,
}

#[derive(Clone, Copy, Debug)]
struct ScrollbarGeometry {
    track: Rect,
    thumb: Rect,
    axis: crate::Axis,
}

#[derive(Clone, Copy, Debug)]
struct ScrollbarDrag {
    component: ComponentId,
    grab_offset: f32,
}

#[derive(Clone, Copy, Debug)]
struct FocusScope {
    root: ComponentId,
    previous: Option<ComponentId>,
}

/// Owned component tree with layout, lifecycle, clipping, event bubbling and keyboard focus.
pub struct UiTree {
    nodes: Vec<Node>,
    indices: HashMap<ComponentId, usize>,
    roots: Vec<ComponentId>,
    pointer_capture: HashMap<u8, ComponentId>,
    scrollbar_drag: Option<ScrollbarDrag>,
    focus_scopes: Vec<FocusScope>,
    context: UiContext,
    layout_dirty: bool,
}

impl UiTree {
    pub fn new(width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            nodes: Vec::new(),
            indices: HashMap::new(),
            roots: Vec::new(),
            pointer_capture: HashMap::new(),
            scrollbar_drag: None,
            focus_scopes: Vec::new(),
            context: UiContext::new(width, height, scale_factor),
            layout_dirty: true,
        }
    }

    pub fn context(&self) -> &UiContext {
        &self.context
    }
    pub fn set_theme(&mut self, theme: crate::Theme) {
        if *self.context.theme() != theme {
            self.context.set_theme(theme);
            self.layout_dirty = true;
        }
    }
    /// Installs the host text provider used during intrinsic component measurement.
    pub fn set_text_measurer(&mut self, text_measurer: Arc<dyn TextMeasurer>) {
        self.context.set_text_measurer(text_measurer);
        self.layout_dirty = true;
    }

    pub fn set_bounds(&mut self, id: ComponentId, bounds: Rect) -> bool {
        let Some(index) = self.node_index(id) else {
            return false;
        };
        self.nodes[index].component.set_bounds(bounds);
        self.layout_dirty = true;
        true
    }

    /// Assigns a stack layout to a component's children. Call `layout` after changing specs.
    pub fn set_container_layout(&mut self, id: ComponentId, layout: ContainerLayout) -> bool {
        let Some(index) = self.node_index(id) else {
            return false;
        };
        self.nodes[index].container = Some(layout);
        self.layout_dirty = true;
        true
    }

    /// Assigns sizing constraints to one child in its parent's stack.
    pub fn set_layout_item(&mut self, id: ComponentId, item: LayoutItem) -> bool {
        let Some(index) = self.node_index(id) else {
            return false;
        };
        self.nodes[index].item = item;
        self.layout_dirty = true;
        true
    }

    /// Marks intrinsic measurements or externally changed component state as stale.
    /// The next call to [`UiTree::layout`] will measure and position the tree again.
    pub fn invalidate_layout(&mut self) {
        self.layout_dirty = true;
    }

    pub fn scroll_offset(&self, id: ComponentId) -> Option<f32> {
        self.node(id).map(|node| node.scroll_offset)
    }

    /// Whether a component or scrollbar is being dragged.
    pub fn is_dragging(&self) -> bool {
        !self.pointer_capture.is_empty() || self.scrollbar_drag.is_some()
    }

    /// Scrolls a container to a remembered offset, limited to its content.
    pub fn set_scroll_offset(&mut self, id: ComponentId, offset: f32) {
        self.layout();
        if let Some(index) = self.node_index(id) {
            let bounds = self.nodes[index].component.bounds();
            self.nodes[index].scroll_offset = offset;
            self.layout_node(id, bounds);
        }
    }

    /// Scrolls the containers around a component until it can be seen.
    pub fn scroll_into_view(&mut self, id: ComponentId) {
        self.layout();
        self.ensure_visible(id);
    }

    /// Where a component is, whatever its type.
    pub fn bounds(&self, id: ComponentId) -> Option<Rect> {
        self.node(id).map(|node| node.component.bounds())
    }

    /// Restricts keyboard traversal and pointer focus to a component subtree until popped.
    /// Nested scopes preserve and restore the previous focused component.
    pub fn push_focus_scope(&mut self, root: ComponentId) -> bool {
        if self.node(root).is_none() {
            return false;
        }
        let previous = self.context.focused();
        self.focus_scopes.push(FocusScope { root, previous });
        let mut focusable = Vec::new();
        self.collect_focusable(root, &mut focusable);
        self.change_focus(focusable.first().copied());
        true
    }

    /// Restores the focus that was active before the most recently pushed scope.
    pub fn pop_focus_scope(&mut self) -> bool {
        let Some(scope) = self.focus_scopes.pop() else {
            return false;
        };
        let restore = scope.previous.filter(|id| {
            self.node(*id)
                .is_some_and(|node| node.component.focusable())
                && self
                    .focus_scopes
                    .last()
                    .is_none_or(|active| self.is_descendant(*id, active.root))
        });
        self.change_focus(restore);
        true
    }

    /// Gives keyboard focus to a mounted, enabled component that belongs to the active scope.
    pub fn focus_component(&mut self, id: ComponentId) -> bool {
        let Some(node) = self.node(id) else {
            return false;
        };
        if !node.component.focusable()
            || self
                .focus_scopes
                .last()
                .is_some_and(|scope| !self.is_descendant(id, scope.root))
        {
            return false;
        }
        self.change_focus(Some(id));
        self.ensure_visible(id);
        true
    }

    /// Selected text from the focused editable component, if one exists.
    pub fn focused_selected_text(&self) -> Option<String> {
        self.context
            .focused()
            .and_then(|id| self.node(id))
            .and_then(|node| node.component.selected_text())
    }

    /// Semantic description of the focused component for host narration and accessibility.
    pub fn focused_accessibility(&self) -> Option<AccessibilityNode> {
        self.context
            .focused()
            .and_then(|id| self.node(id))
            .and_then(|node| node.component.accessibility())
    }

    /// Accessibility snapshot in tree order. Hosts can announce visible nodes as focus moves.
    pub fn accessibility_snapshot(&self) -> Vec<AccessibilityNode> {
        self.nodes
            .iter()
            .filter(|node| self.focusable_in_clips(node.component.id()))
            .filter_map(|node| node.component.accessibility())
            .collect()
    }

    /// Measures and positions nested containers in logical viewport coordinates.
    pub fn layout(&mut self) {
        if !self.layout_dirty {
            return;
        }
        self.layout_dirty = false;
        let viewport = self.context.viewport();
        for root_index in 0..self.roots.len() {
            let root = self.roots[root_index];
            if self.node(root).is_some_and(|node| node.container.is_some()) {
                self.layout_node(root, Rect::new(0.0, 0.0, viewport.width, viewport.height));
            }
        }
    }

    pub fn add(
        &mut self,
        parent: Option<ComponentId>,
        mut component: Box<dyn Component>,
    ) -> Result<(), &'static str> {
        let id = component.id();
        if self.node_index(id).is_some() {
            return Err("component id already exists");
        }
        if let Some(parent_id) = parent {
            let Some(index) = self.node_index(parent_id) else {
                return Err("parent component does not exist");
            };
            self.nodes[index].children.push(id);
        } else {
            self.roots.push(id);
        }
        component.lifecycle(ComponentLifecycle::Mounted);
        self.indices.insert(id, self.nodes.len());
        self.nodes.push(Node {
            component,
            parent,
            children: Vec::new(),
            container: None,
            clip_bounds: Rect::default(),
            item: LayoutItem::default(),
            scroll_offset: 0.0,
            content_extent: 0.0,
            scroll_max: 0.0,
        });
        self.layout_dirty = true;
        Ok(())
    }

    pub fn remove(&mut self, id: ComponentId) -> bool {
        let Some(index) = self.node_index(id) else {
            return false;
        };
        let children = self.nodes[index].children.clone();
        for child in children {
            self.remove(child);
        }
        let node = self.nodes.remove(index);
        self.focus_scopes.retain(|scope| scope.root != id);
        self.pointer_capture.retain(|_, captured| *captured != id);
        self.indices.remove(&id);
        for next in index..self.nodes.len() {
            self.indices.insert(self.nodes[next].component.id(), next);
        }
        if let Some(parent) = node.parent {
            if let Some(parent_index) = self.node_index(parent) {
                self.nodes[parent_index]
                    .children
                    .retain(|child| *child != id);
            }
        } else {
            self.roots.retain(|root| *root != id);
        }
        if self.context.focused() == Some(id) {
            self.change_focus(None);
        }
        let mut component = node.component;
        component.lifecycle(ComponentLifecycle::Unmounted);
        self.layout_dirty = true;
        true
    }

    pub fn component<T: Any>(&self, id: ComponentId) -> Option<&T> {
        self.node(id)?.component.as_any().downcast_ref()
    }

    /// Mutable access to a mounted component for host synchronization and composed widgets.
    pub fn component_mut<T: Any>(&mut self, id: ComponentId) -> Option<&mut T> {
        let index = self.node_index(id)?;
        self.nodes[index].component.as_any_mut().downcast_mut()
    }

    fn dismiss_overlays_at(&mut self, position: Point) -> bool {
        let context = &self.context;
        let mut dismissed = false;
        for node in &mut self.nodes {
            dismissed |= node.component.dismiss_overlay(position, context);
        }
        dismissed
    }

    pub fn dispatch(&mut self, event: UiEvent) -> bool {
        let handled = match event {
            UiEvent::Resize {
                width,
                height,
                scale_factor,
            } => {
                self.cancel_pointer_captures();
                self.context.resize(width, height, scale_factor);
                self.scrollbar_drag = None;
                self.layout_dirty = true;
                self.layout();
                self.broadcast(UiEvent::Resize {
                    width,
                    height,
                    scale_factor,
                })
            }
            UiEvent::Frame { delta_seconds } => {
                self.context.advance(delta_seconds);
                self.broadcast(UiEvent::Frame { delta_seconds })
            }
            UiEvent::PointerMoved { position } => {
                self.context.move_pointer(position);
                let dragging = self.update_scrollbar_drag(position);
                if let Some(captured) = self.pointer_capture.values().next().copied() {
                    self.dispatch_bubble(captured, UiEvent::PointerMoved { position }) || dragging
                } else {
                    self.broadcast(UiEvent::PointerMoved { position }) || dragging
                }
            }
            UiEvent::PointerDown { position, button } => {
                self.context.move_pointer(position);
                let dismissed_overlay = self.dismiss_overlays_at(position);
                if button == 0 && self.begin_scrollbar_drag(position) {
                    return true;
                }
                let target = self.hit_target(position);
                if self.focus_scopes.last().is_some_and(|scope| {
                    target.is_none_or(|target| !self.is_descendant(target, scope.root))
                }) {
                    return true;
                }
                if button == 0 {
                    let focus = target.filter(|id| {
                        self.node(*id)
                            .is_some_and(|node| node.component.focusable())
                    });
                    self.change_focus(focus);
                }
                let handled = target.and_then(|id| {
                    self.dispatch_bubble_to(id, UiEvent::PointerDown { position, button })
                });
                if let Some(handler) = handled {
                    self.pointer_capture.insert(button, handler);
                    self.relayout_if_requested(handler);
                    true
                } else {
                    dismissed_overlay
                }
            }
            UiEvent::PointerUp { position, button } => {
                self.context.move_pointer(position);
                // Hover state follows the release position even when the pointer is captured.
                self.broadcast(UiEvent::PointerMoved { position });
                if button == 0 && self.scrollbar_drag.take().is_some() {
                    return true;
                }
                let captured = self.pointer_capture.remove(&button);
                let target = captured.or_else(|| self.hit_target(position));
                target.is_some_and(|id| {
                    self.dispatch_bubble(id, UiEvent::PointerUp { position, button })
                })
            }
            UiEvent::PointerCancelled { button } => {
                let captured = self.pointer_capture.remove(&button);
                captured.is_some_and(|id| {
                    self.dispatch_bubble(id, UiEvent::PointerCancelled { button })
                })
            }
            UiEvent::Scroll {
                position,
                delta_x,
                delta_y,
            } => {
                self.context.move_pointer(position);
                let target = self.hit_target(position);
                let handled = target.is_some_and(|id| {
                    self.dispatch_bubble(
                        id,
                        UiEvent::Scroll {
                            position,
                            delta_x,
                            delta_y,
                        },
                    )
                });
                if handled {
                    true
                } else {
                    target.is_some_and(|id| self.scroll_ancestor(id, delta_y))
                }
            }
            UiEvent::KeyDown {
                key: Key::Tab,
                shift,
            } => self.move_focus(shift),
            UiEvent::KeyDownWithModifiers {
                key: Key::Tab,
                modifiers,
            } => self.move_focus(modifiers.shift),
            UiEvent::KeyDownWithModifiers { key, modifiers } => {
                let Some(id) = self.context.focused() else {
                    return false;
                };
                // Components that need modifier details handle the richer event. Components
                // whose behavior only depends on the key retain the original KeyDown contract.
                let handler = self
                    .dispatch_bubble_to(id, UiEvent::KeyDownWithModifiers { key, modifiers })
                    .or_else(|| {
                        self.dispatch_bubble_to(
                            id,
                            UiEvent::KeyDown {
                                key,
                                shift: modifiers.shift,
                            },
                        )
                    });
                let Some(handler) = handler else {
                    return false;
                };
                self.relayout_if_requested(handler);
                true
            }
            UiEvent::KeyDown { key, shift } => {
                let Some(id) = self.context.focused() else {
                    return false;
                };
                let Some(handler) = self.dispatch_bubble_to(id, UiEvent::KeyDown { key, shift })
                else {
                    return false;
                };
                self.relayout_if_requested(handler);
                true
            }
            UiEvent::KeyUp { key } => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, UiEvent::KeyUp { key })),
            UiEvent::TextInput { text } => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, UiEvent::TextInput { text })),
            UiEvent::CompositionUpdate { text, cursor } => {
                self.context.focused().is_some_and(|id| {
                    self.dispatch_bubble(id, UiEvent::CompositionUpdate { text, cursor })
                })
            }
            UiEvent::CompositionCommit { text } => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, UiEvent::CompositionCommit { text })),
            UiEvent::CompositionCancel => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, UiEvent::CompositionCancel)),
            UiEvent::FocusChanged { focused } => {
                if !focused {
                    self.cancel_pointer_captures();
                    self.change_focus(None);
                }
                self.broadcast(UiEvent::FocusChanged { focused })
            }
        };
        handled
    }

    fn relayout_if_requested(&mut self, id: ComponentId) {
        let Some(index) = self.node_index(id) else {
            return;
        };
        if self.nodes[index].component.take_layout_invalidation() {
            self.layout_dirty = true;
            self.layout();
        }
    }

    /// Sends cancellation to active pointer owners and releases their captures.
    /// Hosts should call this when a pointer device or window loses focus.
    pub fn cancel_pointer_captures(&mut self) -> bool {
        let captures = std::mem::take(&mut self.pointer_capture);
        let mut notified = Vec::with_capacity(captures.len());
        for (button, id) in captures {
            if notified.contains(&id) {
                continue;
            }
            notified.push(id);
            self.dispatch_bubble(id, UiEvent::PointerCancelled { button });
        }
        let had_capture = !notified.is_empty();
        self.scrollbar_drag = None;
        had_capture
    }

    pub fn paint(&self, painter: &mut dyn Painter) {
        for root in &self.roots {
            self.paint_node(*root, painter);
        }
        for root in &self.roots {
            self.paint_overlays(*root, painter);
        }
    }

    fn layout_node(&mut self, id: ComponentId, bounds: Rect) {
        let Some(index) = self.node_index(id) else {
            return;
        };
        self.nodes[index].component.set_bounds(bounds);
        let Some(layout) = self.nodes[index].container else {
            return;
        };
        let children = self.nodes[index].children.clone();
        let pad = layout.padding;
        let inner = Rect::new(
            bounds.x + pad.left,
            bounds.y + pad.top,
            (bounds.width - pad.horizontal()).max(0.0),
            (bounds.height - pad.vertical()).max(0.0),
        );
        self.nodes[index].clip_bounds = inner;
        let main_available = axis_main(layout.axis, inner.width, inner.height);
        let mut cross_available = axis_cross(layout.axis, inner.width, inner.height);
        let gap = layout.gap.max(0.0);
        let mut sizes = self.child_sizes(&children, layout, Size::new(inner.width, inner.height));
        let gaps_total = gap * children.len().saturating_sub(1) as f32;
        let extent =
            |sizes: &[ChildSize]| sizes.iter().map(|(size, _, _)| *size).sum::<f32>() + gaps_total;
        // Reserve a narrow content gutter only when an overlay scrollbar is present.
        // This keeps right-aligned values clear without wasting space in short lists.
        if layout.scrollable && extent(&sizes) > main_available {
            cross_available = (cross_available - SCROLLBAR_GUTTER).max(0.0);
            // Text may need another line in the narrower column.
            if layout.axis == crate::Axis::Vertical {
                let narrower = Size::new(cross_available, inner.height);
                sizes = self.child_sizes(&children, layout, narrower);
            }
        }
        let content_main = extent(&sizes);
        let max_scroll = (content_main - main_available).max(0.0);
        let scroll = if layout.scrollable {
            self.nodes[index].scroll_offset.clamp(0.0, max_scroll)
        } else {
            0.0
        };
        self.nodes[index].scroll_offset = scroll;
        self.nodes[index].content_extent = content_main;
        self.nodes[index].scroll_max = max_scroll;
        let free = (main_available - content_main).max(0.0);
        let (mut cursor, extra_gap) = if layout.scrollable {
            (0.0, 0.0)
        } else {
            match layout.justify {
                Justify::Start => (0.0, 0.0),
                Justify::Center => (free / 2.0, 0.0),
                Justify::End => (free, 0.0),
                Justify::SpaceBetween if children.len() > 1 => {
                    (0.0, free / (children.len() - 1) as f32)
                }
                Justify::SpaceEvenly => (
                    free / (children.len() + 1) as f32,
                    free / (children.len() + 1) as f32,
                ),
                _ => (0.0, 0.0),
            }
        };
        cursor -= scroll;
        for (child, (main, measured, item)) in children.iter().zip(sizes) {
            let align = item.align.unwrap_or(layout.align);
            let measured_cross = axis_cross(layout.axis, measured.width, measured.height);
            let cross_min = axis_cross(layout.axis, item.min.width, item.min.height);
            let cross_max = axis_cross(layout.axis, item.max.width, item.max.height);
            let cross_dim = if layout.axis == crate::Axis::Horizontal {
                item.height
            } else {
                item.width
            };
            let cross = if align == Align::Stretch {
                cross_available
            } else {
                match cross_dim {
                    Dimension::Fill(_) => measured_cross.min(cross_available),
                    other => resolve_dimension(other, measured_cross, cross_available),
                }
            };
            let cross = constrain(cross, cross_min, cross_max);
            let cross_pos = match align {
                Align::Start | Align::Stretch => 0.0,
                Align::Center => (cross_available - cross) / 2.0,
                Align::End => cross_available - cross,
            };
            let child_bounds = if layout.axis == crate::Axis::Horizontal {
                Rect::new(inner.x + cursor, inner.y + cross_pos, main, cross)
            } else {
                Rect::new(inner.x + cross_pos, inner.y + cursor, cross, main)
            };
            self.layout_node(*child, child_bounds);
            cursor += main + gap + extra_gap;
        }
    }

    /// Size along the container's axis, measured size and layout item of each child, with free space shared out.
    fn child_sizes(
        &self,
        children: &[ComponentId],
        layout: ContainerLayout,
        available: Size,
    ) -> Vec<ChildSize> {
        let main_available = axis_main(layout.axis, available.width, available.height);
        let mut sizes = Vec::with_capacity(children.len());
        let mut taken = layout.gap.max(0.0) * children.len().saturating_sub(1) as f32;
        for child in children {
            let node = &self.nodes[self.node_index(*child).unwrap()];
            let measured = node.component.measure(available, &self.context);
            let item = node.item;
            let dim = if layout.axis == crate::Axis::Horizontal {
                item.width
            } else {
                item.height
            };
            let base = match dim {
                Dimension::Fill(_) => axis_main(layout.axis, item.min.width, item.min.height),
                other => resolve_dimension(
                    other,
                    axis_main(layout.axis, measured.width, measured.height),
                    main_available,
                ),
            };
            let base = constrain(
                base,
                axis_main(layout.axis, item.min.width, item.min.height),
                axis_main(layout.axis, item.max.width, item.max.height),
            );
            taken += base;
            sizes.push((base, measured, item));
        }
        distribute_fill(&mut sizes, layout.axis, (main_available - taken).max(0.0));
        sizes
    }

    fn move_focus(&mut self, backwards: bool) -> bool {
        // Match keyboard order to visual tree order. Insertion order differs when a
        // nested branch is added before a later sibling.
        let mut focusable = Vec::new();
        if let Some(scope) = self.focus_scopes.last() {
            self.collect_focusable(scope.root, &mut focusable);
        } else {
            for root in &self.roots {
                self.collect_focusable(*root, &mut focusable);
            }
        }
        if focusable.is_empty() {
            self.change_focus(None);
            return false;
        }
        let current = self
            .context
            .focused()
            .and_then(|id| focusable.iter().position(|candidate| *candidate == id));
        let next = match (current, backwards) {
            (Some(0), true) => focusable.len() - 1,
            (Some(index), true) => index - 1,
            (Some(index), false) => (index + 1) % focusable.len(),
            (None, true) => focusable.len() - 1,
            (None, false) => 0,
        };
        self.change_focus(Some(focusable[next]));
        self.ensure_visible(focusable[next]);
        true
    }

    fn ensure_visible(&mut self, id: ComponentId) {
        let mut ancestor = self.node(id).and_then(|node| node.parent);
        while let Some(parent_id) = ancestor {
            let Some(parent_index) = self.node_index(parent_id) else {
                break;
            };
            let scrollable = self.nodes[parent_index]
                .container
                .filter(|layout| layout.scrollable);
            if let Some(layout) = scrollable {
                let viewport = self.nodes[parent_index].clip_bounds;
                let Some(target) = self.node(id).map(|node| node.component.bounds()) else {
                    break;
                };
                let current = self.nodes[parent_index].scroll_offset;
                let correction = match layout.axis {
                    crate::Axis::Vertical if target.height > viewport.height => {
                        target.y - viewport.y
                    }
                    crate::Axis::Vertical if target.y < viewport.y => target.y - viewport.y,
                    crate::Axis::Vertical
                        if target.y + target.height > viewport.y + viewport.height =>
                    {
                        target.y + target.height - viewport.y - viewport.height
                    }
                    crate::Axis::Horizontal if target.width > viewport.width => {
                        target.x - viewport.x
                    }
                    crate::Axis::Horizontal if target.x < viewport.x => target.x - viewport.x,
                    crate::Axis::Horizontal
                        if target.x + target.width > viewport.x + viewport.width =>
                    {
                        target.x + target.width - viewport.x - viewport.width
                    }
                    _ => 0.0,
                };
                if correction.abs() > f32::EPSILON {
                    let max = self.nodes[parent_index].scroll_max;
                    self.nodes[parent_index].scroll_offset = (current + correction).clamp(0.0, max);
                    let bounds = self.nodes[parent_index].component.bounds();
                    self.layout_node(parent_id, bounds);
                }
            }
            ancestor = self.node(parent_id).and_then(|node| node.parent);
        }
    }

    fn change_focus(&mut self, next: Option<ComponentId>) {
        let previous = self.context.focused();
        if previous == next {
            return;
        }
        self.context.set_focus(next);
        if let Some(id) = previous {
            self.dispatch_bubble(id, UiEvent::FocusChanged { focused: false });
        }
        if let Some(id) = next {
            self.dispatch_bubble(id, UiEvent::FocusChanged { focused: true });
        }
    }

    fn scroll_ancestor(&mut self, mut id: ComponentId, delta: f32) -> bool {
        loop {
            let Some(index) = self.node_index(id) else {
                return false;
            };
            if self.nodes[index]
                .container
                .is_some_and(|layout| layout.scrollable)
            {
                let bounds = self.nodes[index].component.bounds();
                let max = self.nodes[index].scroll_max;
                let next = (self.nodes[index].scroll_offset - delta * 18.0).clamp(0.0, max);
                if (next - self.nodes[index].scroll_offset).abs() < f32::EPSILON {
                    return false;
                }
                self.nodes[index].scroll_offset = next;
                self.layout_node(id, bounds);
                return true;
            }
            let Some(parent) = self.nodes[index].parent else {
                return false;
            };
            id = parent;
        }
    }

    fn broadcast(&mut self, event: UiEvent) -> bool {
        let mut handled = false;
        for node in &mut self.nodes {
            handled |= node.component.handle_event(event.clone(), &self.context);
        }
        handled
    }
    fn dispatch_bubble(&mut self, id: ComponentId, event: UiEvent) -> bool {
        self.dispatch_bubble_to(id, event).is_some()
    }
    fn dispatch_bubble_to(&mut self, mut id: ComponentId, event: UiEvent) -> Option<ComponentId> {
        loop {
            let index = self.node_index(id)?;
            if self.nodes[index]
                .component
                .handle_event(event.clone(), &self.context)
            {
                return Some(id);
            }
            id = self.nodes[index].parent?;
        }
    }
    fn collect_focusable(&self, id: ComponentId, out: &mut Vec<ComponentId>) {
        let Some(node) = self.node(id) else {
            return;
        };
        if node.component.focusable() && self.focusable_in_clips(id) {
            out.push(id);
        }
        for child in &node.children {
            self.collect_focusable(*child, out);
        }
    }

    fn is_descendant(&self, mut id: ComponentId, root: ComponentId) -> bool {
        loop {
            if id == root {
                return true;
            }
            let Some(parent) = self.node(id).and_then(|node| node.parent) else {
                return false;
            };
            id = parent;
        }
    }
    fn focusable_in_clips(&self, id: ComponentId) -> bool {
        let Some(node) = self.node(id) else {
            return false;
        };
        if node.component.bounds().is_empty() {
            return false;
        }
        let mut visible = node.component.bounds();
        let mut parent = node.parent;
        while let Some(parent_id) = parent {
            let Some(parent_node) = self.node(parent_id) else {
                return false;
            };
            if parent_node.container.is_some_and(|layout| layout.clip) {
                if parent_node
                    .container
                    .is_some_and(|layout| layout.scrollable)
                {
                    // Focus traversal can reach offscreen children and then scroll them into view.
                } else {
                    visible = visible.intersection(parent_node.clip_bounds);
                    if visible.is_empty() {
                        return false;
                    }
                }
            }
            parent = parent_node.parent;
        }
        true
    }
    fn hit_target(&self, point: Point) -> Option<ComponentId> {
        self.roots
            .iter()
            .rev()
            .find_map(|id| self.hit_overlay_node(*id, point))
            .or_else(|| {
                self.roots
                    .iter()
                    .rev()
                    .find_map(|id| self.hit_node(*id, point))
            })
    }
    fn hit_overlay_node(&self, id: ComponentId, point: Point) -> Option<ComponentId> {
        let node = self.node(id)?;
        // Child overlays paint after their parent's overlay; later siblings paint last.
        for child in node.children.iter().rev() {
            if let Some(hit) = self.hit_overlay_node(*child, point) {
                return Some(hit);
            }
        }
        (node.component.hit_test_visible() && node.component.hit_test_overlay(point, &self.context))
            .then_some(id)
    }
    fn hit_node(&self, id: ComponentId, point: Point) -> Option<ComponentId> {
        let node = self.node(id)?;
        let bounds = node.component.bounds();
        if node.container.is_some_and(|layout| layout.clip) && !node.clip_bounds.contains(point) {
            return None;
        }
        for child in node.children.iter().rev() {
            if let Some(hit) = self.hit_node(*child, point) {
                return Some(hit);
            }
        }
        (node.component.hit_test_visible() && bounds.contains(point)).then_some(id)
    }
    fn paint_node(&self, id: ComponentId, painter: &mut dyn Painter) {
        let Some(node) = self.node(id) else {
            return;
        };
        node.component.paint(painter, &self.context);
        let clip = node.container.is_some_and(|layout| layout.clip);
        if clip {
            painter.push_clip(node.clip_bounds);
        }
        for child in &node.children {
            self.paint_node(*child, painter);
        }
        if let Some(layout) = node.container.filter(|layout| layout.scrollable) {
            if let Some(scrollbar) = scrollbar_geometry(
                node.clip_bounds,
                node.content_extent,
                node.scroll_offset,
                layout.axis,
            ) {
                let hovered =
                    scrollbar_hit_bounds(scrollbar.track).contains(self.context.pointer());
                let track = if hovered {
                    Color(0x36_FFFFFF)
                } else {
                    Color(0x22_FFFFFF)
                };
                let thumb = if hovered {
                    self.context.theme().colors.primary
                } else {
                    Color(0x88_C8CDD4)
                };
                painter.rounded_rect(scrollbar.track, 2.0, track, Color::TRANSPARENT);
                painter.rounded_rect(scrollbar.thumb, 2.0, thumb, Color::TRANSPARENT);
            }
        }
        if clip {
            painter.pop_clip();
        }
    }

    fn begin_scrollbar_drag(&mut self, position: Point) -> bool {
        for index in (0..self.nodes.len()).rev() {
            let node = &self.nodes[index];
            let Some(layout) = node.container.filter(|layout| layout.scrollable) else {
                continue;
            };
            let Some(geometry) = scrollbar_geometry(
                node.clip_bounds,
                node.content_extent,
                node.scroll_offset,
                layout.axis,
            ) else {
                continue;
            };
            if !scrollbar_hit_bounds(geometry.track).contains(position) {
                continue;
            }
            let component = node.component.id();
            let coordinate = scrollbar_coordinate(geometry.axis, position);
            let thumb_start = scrollbar_axis_start(geometry.axis, geometry.thumb);
            let thumb_length = scrollbar_axis_length(geometry.axis, geometry.thumb);
            let grab_offset = if geometry.thumb.contains(position) {
                coordinate - thumb_start
            } else {
                thumb_length / 2.0
            };
            self.scrollbar_drag = Some(ScrollbarDrag {
                component,
                grab_offset,
            });
            self.update_scrollbar_drag(position);
            return true;
        }
        false
    }

    fn update_scrollbar_drag(&mut self, position: Point) -> bool {
        let Some(drag) = self.scrollbar_drag else {
            return false;
        };
        let Some(index) = self.node_index(drag.component) else {
            self.scrollbar_drag = None;
            return false;
        };
        let Some(layout) = self.nodes[index]
            .container
            .filter(|layout| layout.scrollable)
        else {
            self.scrollbar_drag = None;
            return false;
        };
        let Some(geometry) = scrollbar_geometry(
            self.nodes[index].clip_bounds,
            self.nodes[index].content_extent,
            self.nodes[index].scroll_offset,
            layout.axis,
        ) else {
            self.scrollbar_drag = None;
            return false;
        };
        let track_start = scrollbar_axis_start(geometry.axis, geometry.track);
        let track_length = scrollbar_axis_length(geometry.axis, geometry.track);
        let thumb_length = scrollbar_axis_length(geometry.axis, geometry.thumb);
        let travel = (track_length - thumb_length).max(0.0);
        if travel <= f32::EPSILON {
            return false;
        }
        let coordinate = scrollbar_coordinate(geometry.axis, position);
        let progress = ((coordinate - drag.grab_offset - track_start) / travel).clamp(0.0, 1.0);
        let max = self.nodes[index].scroll_max;
        let next = max * progress;
        if (next - self.nodes[index].scroll_offset).abs() < f32::EPSILON {
            return true;
        }
        self.nodes[index].scroll_offset = next;
        let bounds = self.nodes[index].component.bounds();
        self.layout_node(drag.component, bounds);
        true
    }

    fn paint_overlays(&self, id: ComponentId, painter: &mut dyn Painter) {
        let Some(node) = self.node(id) else {
            return;
        };
        // Popups belong to the screen: one opened near the end of a scrolling list reaches past it.
        node.component.paint_overlay(painter, &self.context);
        for child in &node.children {
            self.paint_overlays(*child, painter);
        }
    }
    fn node_index(&self, id: ComponentId) -> Option<usize> {
        self.indices.get(&id).copied()
    }
    fn node(&self, id: ComponentId) -> Option<&Node> {
        self.node_index(id).map(|index| &self.nodes[index])
    }
}

fn scrollbar_geometry(
    viewport: Rect,
    content_extent: f32,
    offset: f32,
    axis: crate::Axis,
) -> Option<ScrollbarGeometry> {
    let viewport_extent = match axis {
        crate::Axis::Horizontal => viewport.width,
        crate::Axis::Vertical => viewport.height,
    };
    if viewport_extent <= 24.0 || content_extent <= viewport_extent || !content_extent.is_finite() {
        return None;
    }
    let margin = 4.0;
    let thickness = 3.0;
    let track = match axis {
        crate::Axis::Vertical => Rect::new(
            viewport.x + viewport.width - margin - thickness,
            viewport.y + margin,
            thickness,
            (viewport.height - margin * 2.0).max(0.0),
        ),
        crate::Axis::Horizontal => Rect::new(
            viewport.x + margin,
            viewport.y + viewport.height - margin - thickness,
            (viewport.width - margin * 2.0).max(0.0),
            thickness,
        ),
    };
    let track_extent = match axis {
        crate::Axis::Horizontal => track.width,
        crate::Axis::Vertical => track.height,
    };
    if track_extent <= 0.0 {
        return None;
    }
    let thumb_extent = (track_extent * viewport_extent / content_extent)
        .clamp(16.0_f32.min(track_extent), track_extent);
    let scroll_max = (content_extent - viewport_extent).max(0.0);
    let travel = (track_extent - thumb_extent).max(0.0);
    let start = match axis {
        crate::Axis::Horizontal => track.x,
        crate::Axis::Vertical => track.y,
    } + travel * (offset / scroll_max).clamp(0.0, 1.0);
    let thumb = match axis {
        crate::Axis::Vertical => Rect::new(track.x, start, track.width, thumb_extent),
        crate::Axis::Horizontal => Rect::new(start, track.y, thumb_extent, track.height),
    };
    Some(ScrollbarGeometry { track, thumb, axis })
}

fn scrollbar_hit_bounds(track: Rect) -> Rect {
    Rect::new(
        track.x - 5.0,
        track.y - 2.0,
        track.width + 10.0,
        track.height + 4.0,
    )
}

fn scrollbar_coordinate(axis: crate::Axis, point: Point) -> f32 {
    match axis {
        crate::Axis::Horizontal => point.x,
        crate::Axis::Vertical => point.y,
    }
}

fn scrollbar_axis_start(axis: crate::Axis, rect: Rect) -> f32 {
    match axis {
        crate::Axis::Horizontal => rect.x,
        crate::Axis::Vertical => rect.y,
    }
}

fn scrollbar_axis_length(axis: crate::Axis, rect: Rect) -> f32 {
    match axis {
        crate::Axis::Horizontal => rect.width,
        crate::Axis::Vertical => rect.height,
    }
}

fn axis_main(axis: crate::Axis, width: f32, height: f32) -> f32 {
    if axis == crate::Axis::Horizontal {
        width
    } else {
        height
    }
}
fn axis_cross(axis: crate::Axis, width: f32, height: f32) -> f32 {
    if axis == crate::Axis::Horizontal {
        height
    } else {
        width
    }
}
fn resolve_dimension(dimension: Dimension, intrinsic: f32, available: f32) -> f32 {
    match dimension {
        Dimension::Content => intrinsic,
        Dimension::Fixed(value) => value.max(0.0),
        Dimension::Fill(_) => intrinsic,
        Dimension::Percent(value) => available * value.clamp(0.0, 1.0),
    }
}
fn constrain(value: f32, min: f32, max: f32) -> f32 {
    value.max(min.max(0.0)).min(max.max(min.max(0.0)))
}

/// Main-axis size, measured size and layout item of a child.
type ChildSize = (f32, Size, LayoutItem);

/// Distributes extra main-axis space among fill children while respecting maximum sizes.
/// Space rejected by a capped child is offered to the remaining fill children.
fn distribute_fill(sizes: &mut [ChildSize], axis: crate::Axis, mut remaining: f32) {
    while remaining > f32::EPSILON {
        let total_weight = sizes
            .iter()
            .filter_map(|(size, _, item)| {
                let dimension = if axis == crate::Axis::Horizontal {
                    item.width
                } else {
                    item.height
                };
                let Dimension::Fill(weight) = dimension else {
                    return None;
                };
                let minimum = axis_main(axis, item.min.width, item.min.height).max(0.0);
                let maximum = axis_main(axis, item.max.width, item.max.height).max(minimum);
                (weight.is_finite() && weight > 0.0 && *size < maximum).then_some(weight)
            })
            .sum::<f32>();
        if !total_weight.is_finite() || total_weight <= f32::EPSILON {
            break;
        }

        let mut has_capped_child = false;
        for (size, _, item) in sizes.iter() {
            let dimension = if axis == crate::Axis::Horizontal {
                item.width
            } else {
                item.height
            };
            let Dimension::Fill(weight) = dimension else {
                continue;
            };
            if !weight.is_finite() || weight <= 0.0 {
                continue;
            }
            let minimum = axis_main(axis, item.min.width, item.min.height).max(0.0);
            let maximum = axis_main(axis, item.max.width, item.max.height).max(minimum);
            if *size >= maximum {
                continue;
            }
            let capacity = maximum - *size;
            let share = remaining * weight / total_weight;
            if capacity <= share {
                has_capped_child = true;
            }
        }

        if !has_capped_child {
            for (size, _, item) in sizes.iter_mut() {
                let dimension = if axis == crate::Axis::Horizontal {
                    item.width
                } else {
                    item.height
                };
                if let Dimension::Fill(weight) = dimension {
                    if weight.is_finite() && weight > 0.0 {
                        let minimum = axis_main(axis, item.min.width, item.min.height).max(0.0);
                        let maximum = axis_main(axis, item.max.width, item.max.height).max(minimum);
                        if *size < maximum {
                            *size += remaining * weight / total_weight;
                        }
                    }
                }
            }
            break;
        }

        let mut consumed = 0.0;
        for (size, _, item) in sizes.iter_mut() {
            let dimension = if axis == crate::Axis::Horizontal {
                item.width
            } else {
                item.height
            };
            let Dimension::Fill(weight) = dimension else {
                continue;
            };
            if !weight.is_finite() || weight <= 0.0 {
                continue;
            }
            let minimum = axis_main(axis, item.min.width, item.min.height).max(0.0);
            let maximum = axis_main(axis, item.max.width, item.max.height).max(minimum);
            if *size >= maximum {
                continue;
            }
            let capacity = maximum - *size;
            let share = remaining * weight / total_weight;
            if capacity <= share {
                *size += capacity;
                consumed += capacity;
            }
        }
        if consumed <= f32::EPSILON {
            break;
        }
        remaining = (remaining - consumed).max(0.0);
    }
}

impl Drop for UiTree {
    fn drop(&mut self) {
        for node in &mut self.nodes {
            node.component.lifecycle(ComponentLifecycle::Unmounted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, TextAlign, TextSize};
    use std::cell::Cell;
    struct Probe {
        id: ComponentId,
        bounds: Rect,
        focusable: bool,
        hits: usize,
        pointer_ups: usize,
        measure_count: Cell<usize>,
    }
    impl Component for Probe {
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
            self.measure_count.set(self.measure_count.get() + 1);
            Size::new(
                self.bounds.width.min(available.width),
                self.bounds.height.min(available.height),
            )
        }
        fn focusable(&self) -> bool {
            self.focusable
        }
        fn handle_event(&mut self, event: UiEvent, _: &UiContext) -> bool {
            self.hits += 1;
            if matches!(event, UiEvent::PointerUp { .. }) {
                self.pointer_ups += 1;
            }
            true
        }
        fn paint(&self, _: &mut dyn Painter, _: &UiContext) {}
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    }
    struct NoopPainter;
    impl Painter for NoopPainter {
        fn rounded_rect(&mut self, _: Rect, _: f32, _: Color, _: Color) {}
        fn text(&mut self, _: &str, _: f32, _: f32, _: Color, _: TextAlign, _: TextSize) {}
        fn push_clip(&mut self, _: Rect) {}
        fn pop_clip(&mut self) {}
    }
    #[derive(Default)]
    struct ClipPainter(Vec<Rect>);
    impl Painter for ClipPainter {
        fn rounded_rect(&mut self, _: Rect, _: f32, _: Color, _: Color) {}
        fn text(&mut self, _: &str, _: f32, _: f32, _: Color, _: TextAlign, _: TextSize) {}
        fn push_clip(&mut self, rect: Rect) {
            self.0.push(rect);
        }
        fn pop_clip(&mut self) {}
    }
    #[derive(Default)]
    struct ShapePainter(Vec<Rect>);
    impl Painter for ShapePainter {
        fn rounded_rect(&mut self, rect: Rect, _: f32, _: Color, _: Color) {
            self.0.push(rect);
        }
        fn text(&mut self, _: &str, _: f32, _: f32, _: Color, _: TextAlign, _: TextSize) {}
        fn push_clip(&mut self, _: Rect) {}
        fn pop_clip(&mut self) {}
    }
    fn probe(id: u64, focusable: bool) -> Probe {
        Probe {
            id: ComponentId(id),
            bounds: Rect::default(),
            focusable,
            hits: 0,
            pointer_ups: 0,
            measure_count: Cell::new(0),
        }
    }

    #[test]
    fn nested_tree_routes_mouse_and_roving_focus() {
        let mut tree = UiTree::new(200.0, 100.0, 2.0);
        tree.add(None, Box::new(probe(1, false))).unwrap();
        tree.add(Some(ComponentId(1)), Box::new(probe(2, true)))
            .unwrap();
        tree.set_bounds(ComponentId(1), Rect::new(0.0, 0.0, 200.0, 100.0));
        tree.set_bounds(ComponentId(2), Rect::new(40.0, 30.0, 80.0, 32.0));
        assert!(tree.dispatch(UiEvent::PointerDown {
            position: Point::new(50.0, 40.0),
            button: 0
        }));
        assert_eq!(tree.context().focused(), Some(ComponentId(2)));
        assert!(tree.dispatch(UiEvent::KeyDown {
            key: Key::Tab,
            shift: false
        }));
        assert_eq!(tree.context().focused(), Some(ComponentId(2)));
        let mut painter = NoopPainter;
        tree.paint(&mut painter);
        assert!(tree.remove(ComponentId(1)));
        assert_eq!(tree.context().focused(), None);
    }

    #[test]
    fn flex_layout_distributes_space_and_resizes_in_logical_coordinates() {
        let mut tree = UiTree::new(100.0, 50.0, 2.0);
        tree.add(None, Box::new(probe(1, false))).unwrap();
        tree.add(Some(ComponentId(1)), Box::new(probe(2, false)))
            .unwrap();
        tree.add(Some(ComponentId(1)), Box::new(probe(3, false)))
            .unwrap();
        tree.set_container_layout(
            ComponentId(1),
            ContainerLayout::row(4.0).padded(crate::Padding::all(5.0)),
        );
        tree.set_layout_item(ComponentId(1), LayoutItem::fill());
        tree.set_layout_item(ComponentId(2), LayoutItem::fill());
        tree.set_layout_item(ComponentId(3), LayoutItem::fill());
        tree.layout();
        let left = tree.component::<Probe>(ComponentId(2)).unwrap().bounds;
        let right = tree.component::<Probe>(ComponentId(3)).unwrap().bounds;
        assert_eq!(left.x, 5.0);
        assert_eq!(left.width, 43.0);
        assert_eq!(left.height, 40.0);
        assert_eq!(right.x, 52.0);
        tree.dispatch(UiEvent::Resize {
            width: 200.0,
            height: 50.0,
            scale_factor: 4.0,
        });
        assert_eq!(
            tree.component::<Probe>(ComponentId(2))
                .unwrap()
                .bounds
                .width,
            93.0
        );
    }

    #[test]
    fn flex_layout_reallocates_space_after_a_child_reaches_its_maximum() {
        let mut tree = UiTree::new(100.0, 40.0, 1.0);
        tree.add(None, Box::new(probe(1, false))).unwrap();
        tree.add(Some(ComponentId(1)), Box::new(probe(2, false)))
            .unwrap();
        tree.add(Some(ComponentId(1)), Box::new(probe(3, false)))
            .unwrap();
        tree.set_container_layout(ComponentId(1), ContainerLayout::row(0.0));
        tree.set_layout_item(ComponentId(1), LayoutItem::fill());
        tree.set_layout_item(
            ComponentId(2),
            LayoutItem::fill().constrained(Size::ZERO, Size::new(20.0, 40.0)),
        );
        tree.set_layout_item(ComponentId(3), LayoutItem::fill());
        tree.layout();

        assert_eq!(
            tree.component::<Probe>(ComponentId(2))
                .unwrap()
                .bounds
                .width,
            20.0
        );
        assert_eq!(
            tree.component::<Probe>(ComponentId(3))
                .unwrap()
                .bounds
                .width,
            80.0
        );
    }

    #[test]
    fn layout_skips_measurement_until_geometry_is_invalidated() {
        let mut tree = UiTree::new(120.0, 50.0, 1.0);
        tree.add(None, Box::new(probe(1, false))).unwrap();
        tree.add(Some(ComponentId(1)), Box::new(probe(2, false)))
            .unwrap();
        tree.set_container_layout(ComponentId(1), ContainerLayout::row(0.0));
        tree.set_theme(crate::Theme::maple_graphite());

        tree.layout();
        assert_eq!(
            tree.component::<Probe>(ComponentId(2))
                .unwrap()
                .measure_count
                .get(),
            1
        );
        tree.set_theme(crate::Theme::maple_graphite());
        tree.layout();
        assert_eq!(
            tree.component::<Probe>(ComponentId(2))
                .unwrap()
                .measure_count
                .get(),
            1
        );

        tree.set_theme(crate::Theme::forest());
        tree.layout();
        assert_eq!(
            tree.component::<Probe>(ComponentId(2))
                .unwrap()
                .measure_count
                .get(),
            2
        );
        tree.invalidate_layout();
        tree.layout();
        assert_eq!(
            tree.component::<Probe>(ComponentId(2))
                .unwrap()
                .measure_count
                .get(),
            3
        );
    }

    #[test]
    fn pointer_up_returns_to_the_component_that_received_pointer_down() {
        let mut tree = UiTree::new(120.0, 50.0, 1.0);
        let mut first = probe(1, false);
        first.bounds = Rect::new(0.0, 0.0, 50.0, 40.0);
        let mut second = probe(2, false);
        second.bounds = Rect::new(60.0, 0.0, 50.0, 40.0);
        tree.add(None, Box::new(first)).unwrap();
        tree.add(None, Box::new(second)).unwrap();

        tree.dispatch(UiEvent::PointerDown {
            position: Point::new(20.0, 20.0),
            button: 0,
        });
        tree.dispatch(UiEvent::PointerUp {
            position: Point::new(70.0, 20.0),
            button: 0,
        });

        assert_eq!(
            tree.component::<Probe>(ComponentId(1)).unwrap().pointer_ups,
            1
        );
        assert_eq!(
            tree.component::<Probe>(ComponentId(2)).unwrap().pointer_ups,
            0
        );
    }

    #[test]
    fn tab_focus_follows_nested_paint_order_instead_of_storage_order() {
        let mut tree = UiTree::new(180.0, 80.0, 1.0);
        let mut root = probe(1, false);
        root.bounds = Rect::new(0.0, 0.0, 180.0, 80.0);
        let mut group = probe(2, false);
        group.bounds = Rect::new(0.0, 0.0, 80.0, 80.0);
        let mut later_sibling = probe(3, true);
        later_sibling.bounds = Rect::new(90.0, 0.0, 80.0, 40.0);
        let mut nested = probe(4, true);
        nested.bounds = Rect::new(8.0, 8.0, 60.0, 32.0);
        tree.add(None, Box::new(root)).unwrap();
        tree.add(Some(ComponentId(1)), Box::new(group)).unwrap();
        tree.add(Some(ComponentId(1)), Box::new(later_sibling))
            .unwrap();
        tree.add(Some(ComponentId(2)), Box::new(nested)).unwrap();

        assert!(tree.dispatch(UiEvent::KeyDown {
            key: Key::Tab,
            shift: false,
        }));
        assert_eq!(tree.context().focused(), Some(ComponentId(4)));
        assert!(tree.dispatch(UiEvent::KeyDown {
            key: Key::Tab,
            shift: false,
        }));
        assert_eq!(tree.context().focused(), Some(ComponentId(3)));
    }

    #[test]
    fn nested_focus_scope_traps_traversal_and_restores_previous_focus() {
        let mut tree = UiTree::new(200.0, 80.0, 1.0);
        for (id, parent) in [
            (1, None),
            (2, Some(1)),
            (3, Some(1)),
            (4, Some(3)),
            (5, Some(3)),
        ] {
            let mut item = probe(id, id != 1 && id != 3);
            item.bounds = Rect::new(id as f32 * 10.0, 4.0, 20.0, 24.0);
            tree.add(parent.map(ComponentId), Box::new(item)).unwrap();
        }
        assert!(tree.focus_component(ComponentId(2)));
        assert!(tree.push_focus_scope(ComponentId(3)));
        assert_eq!(tree.context().focused(), Some(ComponentId(4)));
        assert!(!tree.focus_component(ComponentId(2)));
        assert!(tree.dispatch(UiEvent::KeyDown {
            key: Key::Tab,
            shift: false
        }));
        assert_eq!(tree.context().focused(), Some(ComponentId(5)));
        assert!(tree.dispatch(UiEvent::KeyDown {
            key: Key::Tab,
            shift: false
        }));
        assert_eq!(tree.context().focused(), Some(ComponentId(4)));
        assert!(tree.pop_focus_scope());
        assert_eq!(tree.context().focused(), Some(ComponentId(2)));
    }

    #[test]
    fn clipped_container_uses_its_padded_content_viewport() {
        let mut tree = UiTree::new(100.0, 50.0, 1.0);
        tree.add(None, Box::new(probe(1, false))).unwrap();
        tree.add(Some(ComponentId(1)), Box::new(probe(2, false)))
            .unwrap();
        tree.set_container_layout(
            ComponentId(1),
            ContainerLayout::column(0.0)
                .padded(crate::Padding::xy(5.0, 10.0))
                .clipped(true),
        );
        tree.set_layout_item(ComponentId(1), LayoutItem::fill());
        tree.set_layout_item(ComponentId(2), LayoutItem::fixed(20.0, 60.0));
        tree.layout();

        let mut painter = ClipPainter::default();
        tree.paint(&mut painter);
        // Content is clipped once. Popups are not: they may reach past the container.
        assert_eq!(painter.0, vec![Rect::new(5.0, 10.0, 90.0, 30.0)]);
        assert!(!tree.dispatch(UiEvent::PointerDown {
            position: Point::new(10.0, 5.0),
            button: 0,
        }));
    }

    #[test]
    fn scrollable_container_paints_a_track_and_thumb_inside_its_clip() {
        let mut tree = UiTree::new(100.0, 48.0, 1.0);
        tree.add(None, Box::new(probe(1, false))).unwrap();
        for id in 2..5 {
            tree.add(Some(ComponentId(1)), Box::new(probe(id, false)))
                .unwrap();
            tree.set_layout_item(ComponentId(id), LayoutItem::fixed(100.0, 30.0));
        }
        tree.set_container_layout(
            ComponentId(1),
            ContainerLayout::column(0.0).scrollable(true),
        );
        tree.layout();

        let mut painter = ShapePainter::default();
        tree.paint(&mut painter);
        assert_eq!(painter.0.len(), 2);
        assert!(painter.0[1].height < painter.0[0].height);
        assert!(painter.0[0].x + painter.0[0].width <= 100.0);
    }

    #[test]
    fn keyboard_focus_reveals_offscreen_children_and_scrollbar_can_be_dragged() {
        let root = ComponentId(1);
        let mut tree = UiTree::new(100.0, 48.0, 1.0);
        tree.add(None, Box::new(probe(root.0, false))).unwrap();
        for id in 2..5 {
            tree.add(Some(root), Box::new(probe(id, true))).unwrap();
            tree.set_layout_item(ComponentId(id), LayoutItem::fixed(100.0, 30.0));
        }
        tree.set_container_layout(root, ContainerLayout::column(0.0).scrollable(true));
        tree.layout();

        for expected in 2..=4 {
            assert!(tree.dispatch(UiEvent::KeyDown {
                key: Key::Tab,
                shift: false,
            }));
            assert_eq!(tree.context().focused(), Some(ComponentId(expected)));
            let bounds = tree
                .component::<Probe>(ComponentId(expected))
                .unwrap()
                .bounds;
            assert!(bounds.y >= 0.0);
            assert!(bounds.y + bounds.height <= 48.0);
        }
        assert!(tree.scroll_offset(root).unwrap() > 0.0);

        assert!(tree.dispatch(UiEvent::PointerDown {
            position: Point::new(94.0, 5.0),
            button: 0,
        }));
        assert_eq!(tree.scroll_offset(root), Some(0.0));
        assert!(tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(94.0, 43.0),
        }));
        assert!(tree.scroll_offset(root).unwrap() > 0.0);
        assert!(tree.dispatch(UiEvent::PointerUp {
            position: Point::new(94.0, 43.0),
            button: 0,
        }));
    }

    #[test]
    fn overflowing_scroll_container_reserves_a_gutter_for_its_thumb() {
        let root = ComponentId(1);
        let child = ComponentId(2);
        let mut tree = UiTree::new(100.0, 48.0, 1.0);
        tree.add(None, Box::new(probe(root.0, false))).unwrap();
        tree.add(Some(root), Box::new(probe(child.0, false)))
            .unwrap();
        tree.set_layout_item(
            child,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(60.0),
                ..LayoutItem::default()
            },
        );
        tree.set_container_layout(root, ContainerLayout::column(0.0).scrollable(true));
        tree.layout();

        let child_bounds = tree.component::<Probe>(child).unwrap().bounds;
        assert_eq!(child_bounds.width, 90.0);
    }
}
