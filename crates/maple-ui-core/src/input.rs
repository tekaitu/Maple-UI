use crate::Point;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Tab,
    Enter,
    Space,
    Escape,
    Other(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiEvent {
    Resize {
        width: f32,
        height: f32,
        scale_factor: f32,
    },
    PointerMoved {
        position: Point,
    },
    PointerDown {
        position: Point,
        button: u8,
    },
    PointerUp {
        position: Point,
        button: u8,
    },
    KeyDown {
        key: Key,
        shift: bool,
    },
    KeyUp {
        key: Key,
    },
}
