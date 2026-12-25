use maple_ui_components::{Button, Panel};
use maple_ui_core::{Component, ComponentId, Point, UiEvent, UiTree};
use maple_ui_render::CommandBuffer;

fn main() {
    let mut tree = UiTree::new(360.0, 220.0, 1.0);
    tree.add(
        None,
        Box::new(Panel::new(ComponentId(1), "Maple component example")),
    )
    .expect("panel id is unique");
    let mut button = Button::new(ComponentId(2), "Press Enter or click");
    button.set_bounds(maple_ui_core::Rect::new(80.0, 80.0, 200.0, 36.0));
    tree.add(Some(ComponentId(1)), Box::new(button))
        .expect("button id is unique");
    tree.dispatch(UiEvent::KeyDown {
        key: maple_ui_core::Key::Tab,
        shift: false,
    });
    tree.dispatch(UiEvent::KeyDown {
        key: maple_ui_core::Key::Enter,
        shift: false,
    });
    let mut frame = CommandBuffer::new();
    tree.paint(&mut frame);
    println!(
        "{} commands, {} encoded bytes",
        frame.commands().len(),
        frame.encode().len()
    );
    let _pointer_for_next_frame = Point::new(180.0, 98.0);
}
