//! Optional JNI edge. Rust owns reusable state/layout; Minecraft owns native text and drawing.
use std::{
    collections::HashMap,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc, Mutex, OnceLock,
    },
};

use jni::{
    objects::{GlobalRef, JClass, JFloatArray, JObject, JString, JValue},
    sys::{jboolean, jbyteArray, jdouble, jfloat, jint, jlong, JNI_FALSE, JNI_TRUE},
    JNIEnv, JavaVM,
};
use maple_ui_components::{
    Button, Checkbox, Container, ContextMenu, Dialog, Dropdown, IconButton, Panel, ScrollList,
    SearchField, SelectionRow, Slider, Switch, Tabs, Tooltip,
};
use maple_ui_core::{
    Align, Component, ComponentId, ContainerLayout, Dimension, FontMetrics, Key, LayoutItem,
    Padding, Point, Rect, TextMeasurer, TextStyle, Theme, UiEvent, UiTree,
};
use maple_ui_render::CommandBuffer;

const ROOT: ComponentId = ComponentId(1);
const BUTTON: ComponentId = ComponentId(3);
const ICON: ComponentId = ComponentId(4);
const SWITCH: ComponentId = ComponentId(5);
const SEARCH: ComponentId = ComponentId(8);
const DROPDOWN: ComponentId = ComponentId(9);
const CHECKBOX: ComponentId = ComponentId(11);
const SLIDER: ComponentId = ComponentId(12);
const TABS: ComponentId = ComponentId(14);
const SELECTION: ComponentId = ComponentId(15);
const LIST: ComponentId = ComponentId(17);
const CONTEXT_MENU: ComponentId = ComponentId(19);
const TOOLTIP_TRIGGER: ComponentId = ComponentId(20);
const TOOLTIP: ComponentId = ComponentId(21);
const DIALOG_BUTTON: ComponentId = ComponentId(23);

/// JNI adapter for the host-neutral `HostTextMeasurer.measure(String,float,int):float[]` contract.
struct JniTextMeasurer {
    vm: JavaVM,
    callback: GlobalRef,
}

impl TextMeasurer for JniTextMeasurer {
    fn measure(&self, text: &str, style: TextStyle) -> FontMetrics {
        self.measure_on_java(text, style).unwrap_or(FontMetrics {
            advance: 0.0,
            line_height: style.line_height.max(1.0),
        })
    }
}

impl JniTextMeasurer {
    fn measure_on_java(&self, text: &str, style: TextStyle) -> Option<FontMetrics> {
        let mut env = self.vm.get_env().ok()?;
        let java_text = match env.new_string(text) {
            Ok(value) => value,
            Err(_) => {
                let _ = env.exception_clear();
                return None;
            }
        };
        let java_text: JObject<'_> = java_text.into();
        let weight = match style.weight {
            maple_ui_core::FontWeight::Regular => 0,
            maple_ui_core::FontWeight::Medium => 1,
            maple_ui_core::FontWeight::Bold => 2,
        };
        let args = [
            JValue::Object(&java_text),
            JValue::Float(style.font_size),
            JValue::Int(weight),
        ];
        let measured = match env.call_method(
            self.callback.as_obj(),
            "measure",
            "(Ljava/lang/String;FI)[F",
            &args,
        ) {
            Ok(value) => match value.l() {
                Ok(value) => value,
                Err(_) => {
                    let _ = env.exception_clear();
                    return None;
                }
            },
            Err(_) => {
                let _ = env.exception_clear();
                return None;
            }
        };
        let measured = JFloatArray::from(measured);
        let Ok(length) = env.get_array_length(&measured) else {
            let _ = env.exception_clear();
            return None;
        };
        if length < 2 {
            return None;
        }
        let mut values = [0.0_f32; 2];
        if env
            .get_float_array_region(&measured, 0, &mut values)
            .is_err()
        {
            let _ = env.exception_clear();
            return None;
        }
        if !values[0].is_finite() || values[0] < 0.0 || !values[1].is_finite() || values[1] <= 0.0 {
            return None;
        }
        Some(FontMetrics {
            advance: values[0],
            line_height: values[1],
        })
    }
}

struct Session {
    tree: UiTree,
    commands: CommandBuffer,
    dialog: Dialog,
    seen_dialog_activation: u32,
}

impl Session {
    #[cfg(test)]
    fn new(width: f32, height: f32, scale: f32) -> Self {
        Self::with_text_measurer(width, height, scale, None)
    }

    fn with_text_measurer(
        width: f32,
        height: f32,
        scale: f32,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
    ) -> Self {
        let mut tree = UiTree::new(width, height, scale);
        if let Some(text_measurer) = text_measurer {
            tree.set_text_measurer(text_measurer);
        }
        tree.add(
            None,
            Box::new(Panel::new(ROOT, "MAPLE UI · COMPONENT SHOWCASE")),
        )
        .expect("unique root id");
        tree.set_container_layout(
            ROOT,
            ContainerLayout::column(6.0)
                .padded(Padding {
                    left: 12.0,
                    top: 42.0,
                    right: 12.0,
                    bottom: 10.0,
                })
                .clipped(true)
                .scrollable(true),
        );

        Self::add_row(&mut tree, 2, 30.0);
        tree.add(
            Some(ComponentId(2)),
            Box::new(Button::new(BUTTON, "Primary action")),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(2)),
            Box::new(IconButton::new(ICON, "★", "Favorite")),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(2)),
            Box::new(Switch::new(SWITCH, "Online")),
        )
        .unwrap();

        Self::add_row(&mut tree, 7, 30.0);
        tree.add(
            Some(ComponentId(7)),
            Box::new(SearchField::search(SEARCH, "Search components")),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(7)),
            Box::new(Dropdown::new(DROPDOWN, ["Graphite", "Forest"])),
        )
        .unwrap();
        tree.set_layout_item(
            SEARCH,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 10, 34.0);
        tree.add(
            Some(ComponentId(10)),
            Box::new(Checkbox::new(CHECKBOX, "Hints")),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(10)),
            Box::new(Slider::new(SLIDER, "Scale", 0.0, 100.0, 64.0)),
        )
        .unwrap();
        tree.set_layout_item(
            SLIDER,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(34.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 13, 30.0);
        tree.add(
            Some(ComponentId(13)),
            Box::new(Tabs::new(TABS, ["Home", "Mods", "HUD"])),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(13)),
            Box::new(SelectionRow::new(SELECTION, "Selected row")),
        )
        .unwrap();
        tree.set_layout_item(
            TABS,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );
        tree.set_layout_item(
            SELECTION,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );

        tree.add(
            Some(ROOT),
            Box::new(ScrollList::new(
                LIST,
                [
                    "Friends",
                    "Cosmetics",
                    "Keybinds",
                    "Performance",
                    "Accessibility",
                    "About Maple",
                ],
            )),
        )
        .unwrap();
        tree.set_layout_item(
            LIST,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(66.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 18, 30.0);
        tree.add(
            Some(ComponentId(18)),
            Box::new(ContextMenu::new(
                CONTEXT_MENU,
                ["Open profile", "Copy name", "Invite"],
            )),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(18)),
            Box::new(IconButton::new(TOOLTIP_TRIGGER, "i", "Information")),
        )
        .unwrap();
        tree.add(
            Some(TOOLTIP_TRIGGER),
            Box::new(Tooltip::new(TOOLTIP, "Keyboard and mouse supported")),
        )
        .unwrap();
        tree.set_container_layout(TOOLTIP_TRIGGER, ContainerLayout::row(0.0));
        tree.set_layout_item(TOOLTIP, LayoutItem::fill());

        Self::add_row(&mut tree, 22, 30.0);
        tree.add(
            Some(ComponentId(22)),
            Box::new(
                Button::new(DIALOG_BUTTON, "Open dialog")
                    .with_style(maple_ui_components::ButtonStyle::Outline),
            ),
        )
        .unwrap();
        tree.set_layout_item(
            DIALOG_BUTTON,
            LayoutItem {
                width: Dimension::Fixed(108.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );

        for id in [2, 7, 10, 13, 18, 22] {
            tree.set_container_layout(
                ComponentId(id),
                ContainerLayout::row(7.0).align(Align::Center),
            );
            tree.set_layout_item(
                ComponentId(id),
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    height: Dimension::Fixed(if id == 10 { 34.0 } else { 30.0 }),
                    ..LayoutItem::default()
                },
            );
        }
        tree.layout();
        let mut dialog = Dialog::new(
            ComponentId(24),
            "Maple UI",
            "This overlay is rendered by the shared component API.",
        );
        dialog.set_bounds(Rect::new(0.0, 0.0, width, height));
        Self {
            tree,
            commands: CommandBuffer::new(),
            dialog,
            seen_dialog_activation: 0,
        }
    }

    fn add_row(tree: &mut UiTree, id: u64, height: f32) {
        tree.add(Some(ROOT), Box::new(Container::new(ComponentId(id))))
            .expect("unique row id");
        tree.set_container_layout(
            ComponentId(id),
            ContainerLayout::row(7.0).align(Align::Center),
        );
        tree.set_layout_item(
            ComponentId(id),
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(height),
                ..LayoutItem::default()
            },
        );
    }

    fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.tree.dispatch(UiEvent::Resize {
            width,
            height,
            scale_factor: scale,
        });
        self.dialog.set_bounds(Rect::new(0.0, 0.0, width, height));
    }
    fn frame(&mut self, delta_seconds: f32) {
        self.tree.dispatch(UiEvent::Frame { delta_seconds });
        self.dialog
            .handle_event(UiEvent::Frame { delta_seconds }, self.tree.context());
    }
    fn render(&mut self, mouse_x: f32, mouse_y: f32) -> Vec<u8> {
        self.tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(mouse_x, mouse_y),
        });
        let theme = if self
            .tree
            .component::<Dropdown>(DROPDOWN)
            .is_some_and(|dropdown| dropdown.selected_index() == 1)
        {
            Theme::forest()
        } else {
            Theme::maple_graphite()
        };
        self.tree.set_theme(theme);
        let activations = self
            .tree
            .component::<Button>(DIALOG_BUTTON)
            .map_or(0, Button::activation_count);
        if activations > self.seen_dialog_activation {
            self.dialog.open_at(self.tree.context().time_seconds());
            self.seen_dialog_activation = activations;
        }
        self.commands.clear();
        self.tree.paint(&mut self.commands);
        if self.dialog.is_open() {
            self.dialog.paint(&mut self.commands, self.tree.context());
        }
        self.commands.encode()
    }
    fn mouse(&mut self, x: f32, y: f32, button: u8, pressed: bool) -> bool {
        if self.dialog.is_open() {
            let event = if pressed {
                UiEvent::PointerDown {
                    position: Point::new(x, y),
                    button,
                }
            } else {
                UiEvent::PointerUp {
                    position: Point::new(x, y),
                    button,
                }
            };
            self.dialog.handle_event(event, self.tree.context());
            return true;
        }
        self.tree.dispatch(if pressed {
            UiEvent::PointerDown {
                position: Point::new(x, y),
                button,
            }
        } else {
            UiEvent::PointerUp {
                position: Point::new(x, y),
                button,
            }
        })
    }
    fn scroll(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32) -> bool {
        self.tree.dispatch(UiEvent::Scroll {
            position: Point::new(x, y),
            delta_x,
            delta_y,
        })
    }
    fn key(&mut self, key: u32, pressed: bool, shift: bool) -> bool {
        let key = match key {
            258 => Key::Tab,
            257 => Key::Enter,
            32 => Key::Space,
            256 => Key::Escape,
            259 => Key::Backspace,
            261 => Key::Delete,
            263 => Key::ArrowLeft,
            262 => Key::ArrowRight,
            265 => Key::ArrowUp,
            264 => Key::ArrowDown,
            268 => Key::Home,
            269 => Key::End,
            other => Key::Other(other),
        };
        if self.dialog.is_open() {
            let handled = self.dialog.handle_event(
                if pressed {
                    UiEvent::KeyDown { key, shift }
                } else {
                    UiEvent::KeyUp { key }
                },
                self.tree.context(),
            );
            return handled || pressed;
        }
        self.tree.dispatch(if pressed {
            UiEvent::KeyDown { key, shift }
        } else {
            UiEvent::KeyUp { key }
        })
    }
    fn text(&mut self, text: String) -> bool {
        if self.dialog.is_open() {
            return true;
        }
        self.tree.dispatch(UiEvent::TextInput { text })
    }
    fn focused(&self) -> bool {
        self.tree.context().focused() == Some(BUTTON)
    }
    fn activations(&self) -> u32 {
        self.tree
            .component::<Button>(BUTTON)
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
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    scale: jfloat,
    text_measurer: JObject<'_>,
) -> jlong {
    catch_unwind(AssertUnwindSafe(|| {
        let vm = env.get_java_vm().ok()?;
        let callback = env.new_global_ref(text_measurer).ok()?;
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        sessions().lock().ok()?.insert(
            id,
            Session::with_text_measurer(
                width as f32,
                height as f32,
                scale,
                Some(Arc::new(JniTextMeasurer { vm, callback })),
            ),
        );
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeFrame(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    delta: jfloat,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| session.frame(delta));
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
            session.mouse(
                x as f32,
                y as f32,
                button.clamp(0, 255) as u8,
                pressed == JNI_TRUE,
            )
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativePointerMove(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    x: jdouble,
    y: jdouble,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            session.tree.dispatch(UiEvent::PointerMoved {
                position: Point::new(x as f32, y as f32),
            });
        });
    }));
}
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeScroll(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    x: jdouble,
    y: jdouble,
    delta_x: jdouble,
    delta_y: jdouble,
) -> jboolean {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            session.scroll(x as f32, y as f32, delta_x as f32, delta_y as f32)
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeText(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    input: JString<'_>,
) -> jboolean {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        let Ok(text) = env.get_string(&input) else {
            return false;
        };
        with_session(id, |session| session.text(text.into())).unwrap_or(false)
    }))
    .ok()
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
    use maple_ui_components::TextField;
    #[test]
    fn showcase_contains_reusable_controls_and_resizes() {
        let mut session = Session::new(640.0, 360.0, 2.0);
        assert!(session.tree.component::<SearchField>(SEARCH).is_some());
        assert!(session.tree.component::<Dropdown>(DROPDOWN).is_some());
        assert!(session.tree.component::<Switch>(SWITCH).is_some());
        assert!(session.tree.component::<Checkbox>(CHECKBOX).is_some());
        assert!(session.tree.component::<Slider>(SLIDER).is_some());
        assert!(session.tree.component::<Tabs>(TABS).is_some());
        assert!(session.tree.component::<SelectionRow>(SELECTION).is_some());
        assert!(session.tree.component::<ScrollList>(LIST).is_some());
        assert!(session
            .tree
            .component::<ContextMenu>(CONTEXT_MENU)
            .is_some());
        assert!(session.tree.component::<Tooltip>(TOOLTIP).is_some());
        assert!(session.render(0.0, 0.0).len() > 100);
        let dropdown = session
            .tree
            .component::<Dropdown>(DROPDOWN)
            .unwrap()
            .bounds();
        assert!(session.mouse(dropdown.x + 4.0, dropdown.y + 4.0, 0, true));
        assert!(session.mouse(
            dropdown.x + 4.0,
            dropdown.y + dropdown.height + 24.0,
            0,
            true
        ));
        assert_eq!(
            session
                .tree
                .component::<Dropdown>(DROPDOWN)
                .unwrap()
                .selected(),
            Some("Forest")
        );
        session.render(0.0, 0.0);
        assert_eq!(
            session.tree.context().theme().variant,
            maple_ui_core::ThemeVariant::Forest
        );
        session.resize(284.0, 160.0, 3.0);
        assert!(session.render(0.0, 0.0).len() > 100);
        assert!(session.scroll(80.0, 120.0, 0.0, -1.0));
        assert!(session.tree.scroll_offset(ROOT).unwrap() > 0.0);
        session.resize(480.0, 270.0, 4.0);
        assert!(session.render(0.0, 0.0).len() > 100);
    }

    #[test]
    fn session_routes_text_dropdown_and_button_input() {
        let mut session = Session::new(640.0, 360.0, 2.0);
        let field = session
            .tree
            .component::<TextField>(SEARCH)
            .unwrap()
            .bounds();
        session.mouse(field.x + 4.0, field.y + 4.0, 0, true);
        session.text("café 世界".into());
        assert_eq!(
            session.tree.component::<TextField>(SEARCH).unwrap().value(),
            "café 世界"
        );
        session.key(259, true, false);
        assert_eq!(
            session.tree.component::<TextField>(SEARCH).unwrap().value(),
            "café 世"
        );
        let button = session.tree.component::<Button>(BUTTON).unwrap().bounds();
        session.mouse(button.x + 4.0, button.y + 4.0, 0, true);
        session.mouse(button.x + 4.0, button.y + 4.0, 0, false);
        assert_eq!(session.activations(), 1);
    }
}
