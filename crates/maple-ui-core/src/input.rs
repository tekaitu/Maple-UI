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
    /// Deletes only the active selection; unlike Backspace it never removes adjacent text.
    Cut,
    Other(u32),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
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
    /// Cancels an active pointer gesture, for example when the host window loses focus.
    PointerCancelled {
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
    KeyDownWithModifiers {
        key: Key,
        modifiers: Modifiers,
    },
    KeyUp {
        key: Key,
    },
    TextInput {
        text: String,
    },
    /// Updates an in-progress host IME composition without committing it to the value.
    CompositionUpdate {
        text: String,
        cursor: usize,
    },
    /// Commits an IME composition. This is distinct from a preedit update so hosts may render it.
    CompositionCommit {
        text: String,
    },
    CompositionCancel,
    FocusChanged {
        focused: bool,
    },
    Frame {
        delta_seconds: f32,
    },
}
