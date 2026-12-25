use crate::Point;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Tab,
    Enter,
    Space,
    Escape,
    Backspace,
    Delete,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    Other(u32),
}

#[derive(Clone, Debug, PartialEq)]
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
    Scroll {
        position: Point,
        delta_x: f32,
        delta_y: f32,
    },
    KeyDown {
        key: Key,
        shift: bool,
    },
    KeyUp {
        key: Key,
    },
    TextInput {
        text: String,
    },
    FocusChanged {
        focused: bool,
    },
    Frame {
        delta_seconds: f32,
    },
}
