//! Narrow JNI adapter. The Java/Minecraft side owns the graphics context; Rust owns
//! UI state and emits backend-neutral commands for Java to draw with GuiGraphics.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{
    atomic::{AtomicI64, Ordering},
    Mutex, OnceLock,
};

use jni::objects::JClass;
use jni::sys::{jboolean, jbyteArray, jdouble, jfloat, jint, jlong, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use maple_ui_components::{Button, Panel};
use maple_ui_core::{ComponentId, Key, Point, Rect, UiEvent, UiTree};
use maple_ui_render::CommandBuffer;

const PANEL_ID: ComponentId = ComponentId(1);
const BUTTON_ID: ComponentId = ComponentId(2);

struct Session {
    tree: UiTree,
    commands: CommandBuffer,
}

impl Session {
    fn new(width: f32, height: f32, scale: f32) -> Self {
        let mut tree = UiTree::new(width, height, scale);
        tree.add(None, Box::new(Panel::new(PANEL_ID, "MAPLE UI · RUST CORE")))
            .expect("unique panel id");
        tree.add(
            Some(PANEL_ID),
            Box::new(Button::new(BUTTON_ID, "Try mouse or press Enter")),
        )
        .expect("unique button id");
        let mut session = Self {
            tree,
            commands: CommandBuffer::new(),
        };
        session.resize(width, height, scale);
        session
    }

    fn resize(&mut self, width: f32, height: f32, scale: f32) {
        let width = width.max(0.0);
        let height = height.max(0.0);
        self.tree.dispatch(UiEvent::Resize {
            width,
            height,
            scale_factor: scale,
        });
        let panel_width = (width * 0.62).min(540.0).min((width - 16.0).max(88.0));
        let panel_height = (height * 0.34)
            .clamp(80.0, 144.0)
            .min((height - 16.0).max(64.0));
        let panel = Rect::new(
            (width - panel_width) / 2.0,
            (height - panel_height) / 2.0,
            panel_width,
            panel_height,
        );
        let button = Rect::new(
            panel.x + 14.0,
            panel.y + 36.0,
            (panel.width - 28.0).max(60.0),
            34.0_f32.min((panel.height - 50.0).max(20.0)),
        );
        self.tree.set_bounds(PANEL_ID, panel);
        self.tree.set_bounds(BUTTON_ID, button);
    }

    fn render(&mut self, mouse_x: f32, mouse_y: f32) -> Vec<u8> {
        self.tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(mouse_x, mouse_y),
        });
        self.commands.clear();
        self.tree.paint(&mut self.commands);
        self.commands.encode()
    }

    fn mouse(&mut self, x: f32, y: f32, button: u8, pressed: bool) -> bool {
        let position = Point::new(x, y);
        self.tree.dispatch(if pressed {
            UiEvent::PointerDown { position, button }
        } else {
            UiEvent::PointerUp { position, button }
        })
    }

    fn key(&mut self, key: u32, pressed: bool, shift: bool) -> bool {
        let key = match key {
            258 => Key::Tab,
            257 => Key::Enter,
            32 => Key::Space,
            256 => Key::Escape,
            other => Key::Other(other),
        };
        self.tree.dispatch(if pressed {
            UiEvent::KeyDown { key, shift }
        } else {
            UiEvent::KeyUp { key }
        })
    }

    fn focused(&self) -> bool {
        self.tree.context().focused() == Some(BUTTON_ID)
    }
    fn activations(&self) -> u32 {
        self.tree
            .component::<Button>(BUTTON_ID)
            .map_or(0, Button::activation_count)
    }
}

static NEXT_ID: AtomicI64 = AtomicI64::new(1);
static SESSIONS: OnceLock<Mutex<HashMap<i64, Session>>> = OnceLock::new();

fn sessions() -> &'static Mutex<HashMap<i64, Session>> {
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_session<R>(id: jlong, f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    if id <= 0 {
        return None;
    }
    let mut sessions = sessions().lock().ok()?;
    sessions.get_mut(&id).map(f)
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCreate(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    scale: jfloat,
) -> jlong {
    catch_unwind(AssertUnwindSafe(|| {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        sessions()
            .lock()
            .ok()?
            .insert(id, Session::new(width as f32, height as f32, scale));
        Some(id)
    }))
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeDestroy(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if id > 0 {
            if let Ok(mut sessions) = sessions().lock() {
                sessions.remove(&id);
            }
        }
    }));
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeResize(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    width: jint,
    height: jint,
    scale: jfloat,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            session.resize(width as f32, height as f32, scale)
        });
    }));
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeRender(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    mouse_x: jfloat,
    mouse_y: jfloat,
) -> jbyteArray {
    let bytes = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| session.render(mouse_x, mouse_y))
    }))
    .ok()
    .flatten();
    let Some(bytes) = bytes else {
        return std::ptr::null_mut();
    };
    match env.byte_array_from_slice(&bytes) {
        Ok(array) => array.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeMouse(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    x: jdouble,
    y: jdouble,
    button: jint,
    pressed: jboolean,
) -> jboolean {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            session.mouse(x as f32, y as f32, button.max(0) as u8, pressed == JNI_TRUE)
        })
    }))
    .ok()
    .flatten()
    .unwrap_or(false);
    if handled {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeKey(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    key: jint,
    pressed: jboolean,
    shift: jboolean,
) -> jboolean {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            session.key(key.max(0) as u32, pressed == JNI_TRUE, shift == JNI_TRUE)
        })
    }))
    .ok()
    .flatten()
    .unwrap_or(false);
    if handled {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeFocused(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jboolean {
    if with_session(id, |session| session.focused()).unwrap_or(false) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeActivationCount(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jint {
    with_session(id, |session| session.activations())
        .unwrap_or(0)
        .min(jint::MAX as u32) as jint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_resizes_renders_focuses_and_activates_button() {
        let mut session = Session::new(320.0, 180.0, 1.0);
        let frame = session.render(0.0, 0.0);
        assert!(frame.len() > 64);
        session.key(258, true, false);
        assert!(session.focused());
        session.key(257, true, false);
        assert_eq!(session.activations(), 1);
        session.resize(640.0, 360.0, 2.0);
        assert!(session.render(320.0, 180.0).len() > 64);
    }
}
