use std::{any::Any, collections::HashMap};

use crate::{
    Align, Component, ComponentId, ComponentLifecycle, ContainerLayout, Dimension, Justify, Key,
    LayoutItem, Painter, Point, Rect, Size, TextMeasurer, UiContext, UiEvent,
};
use std::sync::Arc;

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

/// Owned component tree with layout, lifecycle, clipping, event bubbling and keyboard focus.
pub struct UiTree {
    nodes: Vec<Node>,
    indices: HashMap<ComponentId, usize>,
    roots: Vec<ComponentId>,
    pointer_capture: HashMap<u8, ComponentId>,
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

    pub fn dispatch(&mut self, event: UiEvent) -> bool {
        match event {
            UiEvent::Resize {
                width,
                height,
                scale_factor,
            } => {
                self.context.resize(width, height, scale_factor);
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
                self.broadcast(UiEvent::PointerMoved { position })
            }
            UiEvent::PointerDown { position, button } => {
                self.context.move_pointer(position);
                let target = self.hit_target(position);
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
                    true
                } else {
                    false
                }
            }
            UiEvent::PointerUp { position, button } => {
                self.context.move_pointer(position);
                // Hover state follows the release position even when the pointer is captured.
                self.broadcast(UiEvent::PointerMoved { position });
                let captured = self.pointer_capture.remove(&button);
                let target = captured.or_else(|| self.hit_target(position));
                target.is_some_and(|id| {
                    self.dispatch_bubble(id, UiEvent::PointerUp { position, button })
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
            UiEvent::KeyDown { key, shift } => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, UiEvent::KeyDown { key, shift })),
            UiEvent::KeyUp { key } => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, UiEvent::KeyUp { key })),
            UiEvent::TextInput { text } => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, UiEvent::TextInput { text })),
            UiEvent::FocusChanged { .. } => false,
        }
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
        let cross_available = axis_cross(layout.axis, inner.width, inner.height);
        let gap = layout.gap.max(0.0);
        let mut sizes = Vec::with_capacity(children.len());
        let mut fixed_total = 0.0;
        let mut fill_min_total = 0.0;
        for child in &children {
            let child_index = self.node_index(*child).unwrap();
            let measured = self.nodes[child_index]
                .component
                .measure(Size::new(inner.width, inner.height), &self.context);
            let item = self.nodes[child_index].item;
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
            if matches!(dim, Dimension::Fill(_)) {
                fill_min_total += base;
            } else {
                fixed_total += base;
            }
            sizes.push((base, measured, item));
        }
        let gaps_total = gap * children.len().saturating_sub(1) as f32;
        distribute_fill(
            &mut sizes,
            layout.axis,
            (main_available - fixed_total - gaps_total - fill_min_total).max(0.0),
        );
        let content_main = sizes.iter().map(|(size, _, _)| *size).sum::<f32>() + gaps_total;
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

    fn move_focus(&mut self, backwards: bool) -> bool {
        // Match keyboard order to visual tree order. Insertion order differs when a
        // nested branch is added before a later sibling.
        let mut focusable = Vec::new();
        for root in &self.roots {
            self.collect_focusable(*root, &mut focusable);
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
        true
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
        if node.component.focusable() && self.visible_in_clips(id) {
            out.push(id);
        }
        for child in &node.children {
            self.collect_focusable(*child, out);
        }
    }
    fn visible_in_clips(&self, id: ComponentId) -> bool {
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
                visible = visible.intersection(parent_node.clip_bounds);
                if visible.is_empty() {
                    return false;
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
        if node.container.is_some_and(|layout| layout.clip) && !node.clip_bounds.contains(point) {
            return None;
        }
        // Child overlays paint after their parent's overlay; later siblings paint last.
        for child in node.children.iter().rev() {
            if let Some(hit) = self.hit_overlay_node(*child, point) {
                return Some(hit);
            }
        }
        (node.component.hit_test_visible() && node.component.hit_test_overlay(point)).then_some(id)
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
        if clip {
            painter.pop_clip();
        }
    }

    fn paint_overlays(&self, id: ComponentId, painter: &mut dyn Painter) {
        let Some(node) = self.node(id) else {
            return;
        };
        let clip = node.container.is_some_and(|layout| layout.clip);
        if clip {
            painter.push_clip(node.clip_bounds);
        }
        node.component.paint_overlay(painter, &self.context);
        for child in &node.children {
            self.paint_overlays(*child, painter);
        }
        if clip {
            painter.pop_clip();
        }
    }
    fn node_index(&self, id: ComponentId) -> Option<usize> {
        self.indices.get(&id).copied()
    }
    fn node(&self, id: ComponentId) -> Option<&Node> {
        self.node_index(id).map(|index| &self.nodes[index])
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

/// Distributes extra main-axis space among fill children while respecting maximum sizes.
/// Space rejected by a capped child is offered to the remaining fill children.
fn distribute_fill(sizes: &mut [(f32, Size, LayoutItem)], axis: crate::Axis, mut remaining: f32) {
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
        assert_eq!(painter.0, vec![Rect::new(5.0, 10.0, 90.0, 30.0); 2]);
        assert!(!tree.dispatch(UiEvent::PointerDown {
            position: Point::new(10.0, 5.0),
            button: 0,
        }));
    }
}
