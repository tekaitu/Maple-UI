use std::{any::Any, collections::HashMap};

use crate::{Component, ComponentId, ComponentLifecycle, Key, Painter, Point, UiContext, UiEvent};

struct Node {
    component: Box<dyn Component>,
    parent: Option<ComponentId>,
    children: Vec<ComponentId>,
}

/// Owned component tree with deterministic paint order, reverse-order hit testing,
/// bubbling to parents, and a single roving keyboard focus target.
pub struct UiTree {
    nodes: Vec<Node>,
    indices: HashMap<ComponentId, usize>,
    roots: Vec<ComponentId>,
    context: UiContext,
}

impl UiTree {
    pub fn new(width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            nodes: Vec::new(),
            indices: HashMap::new(),
            roots: Vec::new(),
            context: UiContext::new(width, height, scale_factor),
        }
    }

    pub fn context(&self) -> &UiContext {
        &self.context
    }

    pub fn set_bounds(&mut self, id: ComponentId, bounds: crate::Rect) -> bool {
        let Some(index) = self.node_index(id) else {
            return false;
        };
        self.nodes[index].component.set_bounds(bounds);
        true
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
        });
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
            self.context.set_focus(None);
        }
        let mut component = node.component;
        component.lifecycle(ComponentLifecycle::Unmounted);
        true
    }

    pub fn component<T: Any>(&self, id: ComponentId) -> Option<&T> {
        self.node_index(id)
            .and_then(|index| self.nodes[index].component.as_any().downcast_ref())
    }

    pub fn dispatch(&mut self, event: UiEvent) -> bool {
        match event {
            UiEvent::Resize {
                width,
                height,
                scale_factor,
            } => {
                self.context.resize(width, height, scale_factor);
                self.broadcast(event)
            }
            UiEvent::PointerMoved { position } => {
                self.context.move_pointer(position);
                self.broadcast(event)
            }
            UiEvent::PointerDown { position, button } => {
                self.context.move_pointer(position);
                let target = self.hit_target(position);
                if button == 0 {
                    let focus = target.filter(|id| {
                        self.node(*id)
                            .is_some_and(|node| node.component.focusable())
                    });
                    self.context.set_focus(focus);
                }
                target.is_some_and(|id| self.dispatch_bubble(id, event))
            }
            UiEvent::PointerUp { position, .. } => {
                self.context.move_pointer(position);
                self.broadcast(event)
            }
            UiEvent::KeyDown {
                key: Key::Tab,
                shift,
            } => self.move_focus(shift),
            UiEvent::KeyDown { .. } | UiEvent::KeyUp { .. } => self
                .context
                .focused()
                .is_some_and(|id| self.dispatch_bubble(id, event)),
        }
    }

    pub fn paint(&self, painter: &mut dyn Painter) {
        for root in &self.roots {
            self.paint_node(*root, painter);
        }
    }

    fn move_focus(&mut self, backwards: bool) -> bool {
        let focusable: Vec<ComponentId> = self
            .nodes
            .iter()
            .filter(|node| node.component.focusable())
            .map(|node| node.component.id())
            .collect();
        if focusable.is_empty() {
            self.context.set_focus(None);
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
        self.context.set_focus(Some(focusable[next]));
        true
    }

    fn broadcast(&mut self, event: UiEvent) -> bool {
        let mut handled = false;
        for node in &mut self.nodes {
            handled |= node.component.handle_event(event, &self.context);
        }
        handled
    }

    fn dispatch_bubble(&mut self, mut id: ComponentId, event: UiEvent) -> bool {
        loop {
            let Some(index) = self.node_index(id) else {
                return false;
            };
            if self.nodes[index]
                .component
                .handle_event(event, &self.context)
            {
                return true;
            }
            let Some(parent) = self.nodes[index].parent else {
                return false;
            };
            id = parent;
        }
    }

    fn hit_target(&self, point: Point) -> Option<ComponentId> {
        self.nodes
            .iter()
            .rev()
            .find(|node| node.component.bounds().contains(point))
            .map(|node| node.component.id())
    }

    fn paint_node(&self, id: ComponentId, painter: &mut dyn Painter) {
        let Some(node) = self.node(id) else {
            return;
        };
        node.component.paint(painter, &self.context);
        for child in &node.children {
            self.paint_node(*child, painter);
        }
    }

    fn node_index(&self, id: ComponentId) -> Option<usize> {
        self.indices.get(&id).copied()
    }

    fn node(&self, id: ComponentId) -> Option<&Node> {
        self.node_index(id).map(|index| &self.nodes[index])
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
    use crate::{Color, Rect, TextAlign, TextSize};

    struct Probe {
        id: ComponentId,
        bounds: crate::Rect,
        focusable: bool,
        hits: usize,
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
        fn focusable(&self) -> bool {
            self.focusable
        }
        fn handle_event(&mut self, _: UiEvent, _: &UiContext) -> bool {
            self.hits += 1;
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

    #[test]
    fn nested_tree_routes_mouse_and_roving_focus() {
        let mut tree = UiTree::new(200.0, 100.0, 2.0);
        tree.add(
            None,
            Box::new(Probe {
                id: ComponentId(1),
                bounds: Rect::new(0.0, 0.0, 200.0, 100.0),
                focusable: false,
                hits: 0,
            }),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(1)),
            Box::new(Probe {
                id: ComponentId(2),
                bounds: Rect::new(40.0, 30.0, 80.0, 32.0),
                focusable: true,
                hits: 0,
            }),
        )
        .unwrap();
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
}
