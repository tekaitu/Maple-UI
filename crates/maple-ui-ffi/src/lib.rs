//! Optional JNI edge. Rust owns reusable state/layout; Minecraft owns native text and drawing.
use std::{
    collections::{HashMap, VecDeque},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc, Mutex, OnceLock,
    },
};

use jni::{
    objects::{GlobalRef, JClass, JFloatArray, JObject, JObjectArray, JString, JValue},
    sys::{jboolean, jbyteArray, jdouble, jfloat, jint, jlong, jstring, JNI_FALSE, JNI_TRUE},
    JNIEnv, JavaVM,
};
use maple_ui_components::{
    ActionCard, Breadcrumbs, Button, ButtonStyle, Checkbox, ColorPicker, Container, ContextMenu,
    Dialog, Divider, Dropdown, EmptyState, ExpandableSection, HudWidgetRow, Icon, IconButton,
    Image, InfoRow, KeyChord, KeybindCapture, LoadingIndicator, NavigationItem, NavigationList,
    Panel, ProgressBar, RadioGroup, ScrollList, SearchField, SearchableDropdown,
    SearchableMultiSelect, SectionHeader, SegmentedControl, SelectionRow, Slider, StatusLabel,
    Switch, Tabs, TextField, ToastCenter, ToastTone, Tooltip, VirtualList,
};
use maple_ui_core::{
    Align, Component, ComponentId, ComponentSize, ContainerLayout, Dimension, FontMetrics, Key,
    LayoutItem, Modifiers, Padding, Point, Rect, TextMeasurer, TextStyle, Theme, UiEvent, UiTree,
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
const COMPACT_BUTTON: ComponentId = ComponentId(26);
const STANDARD_BUTTON: ComponentId = ComponentId(27);
const LARGE_BUTTON: ComponentId = ComponentId(28);
const SEARCHABLE_DROPDOWN: ComponentId = ComponentId(30);
const VARIANT_ROW: ComponentId = ComponentId(29);
const TONAL_BUTTON: ComponentId = ComponentId(31);
const OUTLINE_BUTTON: ComponentId = ComponentId(32);
const TEXT_BUTTON: ComponentId = ComponentId(33);
const DANGER_BUTTON: ComponentId = ComponentId(34);
const DISABLED_BUTTON: ComponentId = ComponentId(35);
const TEXT_SIZE_ROW: ComponentId = ComponentId(36);
const COMPACT_FIELD: ComponentId = ComponentId(37);
const STANDARD_FIELD: ComponentId = ComponentId(38);
const LARGE_FIELD: ComponentId = ComponentId(39);
const TOGGLE_SIZE_ROW: ComponentId = ComponentId(40);
const COMPACT_CHECK: ComponentId = ComponentId(41);
const STANDARD_SWITCH: ComponentId = ComponentId(42);
const LARGE_CHECK: ComponentId = ComponentId(43);
const HUD_WIDGET: ComponentId = ComponentId(44);
const ICON_SIZE_ROW: ComponentId = ComponentId(45);
const COMPACT_ICON: ComponentId = ComponentId(46);
const STANDARD_ICON: ComponentId = ComponentId(47);
const LARGE_ICON: ComponentId = ComponentId(48);
const DISABLED_ICON: ComponentId = ComponentId(49);
const ACTION_CARD: ComponentId = ComponentId(50);
const INFO_STATUS_ROW: ComponentId = ComponentId(51);
const INFO_ROW: ComponentId = ComponentId(52);
const STATUS_LABEL: ComponentId = ComponentId(53);
const SUBTLE_BUTTON: ComponentId = ComponentId(54);
const VARIANT_ROW_CONTINUED: ComponentId = ComponentId(55);
const SEARCH_OPTIONS_ROW: ComponentId = ComponentId(56);
const KEYBIND: ComponentId = ComponentId(60);
const PROGRESS: ComponentId = ComponentId(61);
const LOADING: ComponentId = ComponentId(62);
const MULTI_SELECT: ComponentId = ComponentId(63);
const RADIO_GROUP: ComponentId = ComponentId(64);
const SEGMENTS: ComponentId = ComponentId(65);
const BREADCRUMBS: ComponentId = ComponentId(66);
const COLOR_PICKER: ComponentId = ComponentId(67);
const EXPANDABLE: ComponentId = ComponentId(68);
const VIRTUAL_LIST: ComponentId = ComponentId(69);
const NAVIGATION_LIST: ComponentId = ComponentId(70);
const EMPTY_STATE: ComponentId = ComponentId(71);
const SECTION_HEADER: ComponentId = ComponentId(72);
const DIVIDER: ComponentId = ComponentId(73);
const GLYPH_ICON: ComponentId = ComponentId(74);
const MAPLE_IMAGE: ComponentId = ComponentId(75);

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
    actions: Vec<(ComponentId, i32)>,
    seen_actions: HashMap<ComponentId, u32>,
    pending_actions: VecDeque<i32>,
    dialog_scope: bool,
    toasts: ToastCenter,
}

struct DashboardData {
    in_world: bool,
    account: String,
    enabled_modules: u32,
    module_total: u32,
    unread: i32,
    featured: Vec<(String, String)>,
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
        let compact_showcase = width < 520.0;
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

        Self::add_row(&mut tree, 7, if compact_showcase { 62.0 } else { 30.0 });
        if compact_showcase {
            tree.set_container_layout(
                ComponentId(7),
                ContainerLayout::column(4.0).align(Align::Stretch),
            );
        }
        tree.add(
            Some(ComponentId(7)),
            Box::new(SearchField::search(SEARCH, "Search components")),
        )
        .unwrap();
        if compact_showcase {
            tree.add(
                Some(ComponentId(7)),
                Box::new(Container::new(SEARCH_OPTIONS_ROW)),
            )
            .unwrap();
            tree.set_container_layout(
                SEARCH_OPTIONS_ROW,
                ContainerLayout::row(7.0).align(Align::Center),
            );
            tree.set_layout_item(
                SEARCH_OPTIONS_ROW,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    height: Dimension::Fixed(28.0),
                    ..LayoutItem::default()
                },
            );
        }
        tree.add(
            Some(if compact_showcase {
                SEARCH_OPTIONS_ROW
            } else {
                ComponentId(7)
            }),
            Box::new(Dropdown::new(DROPDOWN, ["Graphite", "Forest"])),
        )
        .unwrap();
        tree.add(
            Some(if compact_showcase {
                SEARCH_OPTIONS_ROW
            } else {
                ComponentId(7)
            }),
            Box::new(
                SearchableDropdown::new(
                    SEARCHABLE_DROPDOWN,
                    [
                        "Maple Graphite",
                        "Forest",
                        "Ocean",
                        "Sunset",
                        "Dusk",
                        "Dawn",
                    ],
                )
                .with_size(ComponentSize::Compact),
            ),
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
        if compact_showcase {
            for id in [DROPDOWN, SEARCHABLE_DROPDOWN] {
                tree.set_layout_item(
                    id,
                    LayoutItem {
                        width: Dimension::Fill(1.0),
                        height: Dimension::Fixed(28.0),
                        ..LayoutItem::default()
                    },
                );
            }
        }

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

        Self::add_row(&mut tree, 25, 40.0);
        for (id, label, size) in [
            (COMPACT_BUTTON, "Compact", ComponentSize::Compact),
            (STANDARD_BUTTON, "Standard", ComponentSize::Standard),
            (LARGE_BUTTON, "Large", ComponentSize::Large),
        ] {
            tree.add(
                Some(ComponentId(25)),
                Box::new(
                    Button::new(id, label)
                        .with_style(maple_ui_components::ButtonStyle::Tonal)
                        .with_size(size),
                ),
            )
            .unwrap();
            tree.set_layout_item(
                id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    ..LayoutItem::default()
                },
            );
        }

        Self::add_row(&mut tree, 29, 34.0);
        let variants = [
            (TONAL_BUTTON, "Tonal", ButtonStyle::Tonal),
            (SUBTLE_BUTTON, "Subtle", ButtonStyle::Subtle),
            (OUTLINE_BUTTON, "Outline", ButtonStyle::Outline),
            (TEXT_BUTTON, "Text", ButtonStyle::Text),
            (DANGER_BUTTON, "Remove", ButtonStyle::Danger),
        ];
        let first_row_count = if compact_showcase { 3 } else { variants.len() };
        for (id, label, style) in variants.iter().take(first_row_count).copied() {
            tree.add(
                Some(VARIANT_ROW),
                Box::new(Button::new(id, label).with_style(style)),
            )
            .unwrap();
            tree.set_layout_item(
                id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    ..LayoutItem::default()
                },
            );
        }
        if compact_showcase {
            Self::add_row(&mut tree, VARIANT_ROW_CONTINUED.0, 34.0);
            for (id, label, style) in variants.iter().skip(first_row_count).copied() {
                tree.add(
                    Some(VARIANT_ROW_CONTINUED),
                    Box::new(Button::new(id, label).with_style(style)),
                )
                .unwrap();
                tree.set_layout_item(
                    id,
                    LayoutItem {
                        width: Dimension::Fill(1.0),
                        ..LayoutItem::default()
                    },
                );
            }
        }
        let mut disabled_button = Button::new(DISABLED_BUTTON, "Disabled");
        disabled_button.set_disabled(true);
        let disabled_parent = if compact_showcase {
            VARIANT_ROW_CONTINUED
        } else {
            VARIANT_ROW
        };
        tree.add(Some(disabled_parent), Box::new(disabled_button))
            .unwrap();
        tree.set_layout_item(
            DISABLED_BUTTON,
            LayoutItem {
                width: Dimension::Fill(1.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 36, 42.0);
        for (id, placeholder, size) in [
            (COMPACT_FIELD, "Compact", ComponentSize::Compact),
            (STANDARD_FIELD, "Standard", ComponentSize::Standard),
            (LARGE_FIELD, "Large", ComponentSize::Large),
        ] {
            tree.add(
                Some(TEXT_SIZE_ROW),
                Box::new(TextField::new(id, placeholder).with_size(size)),
            )
            .unwrap();
            tree.set_layout_item(
                id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    ..LayoutItem::default()
                },
            );
        }

        Self::add_row(&mut tree, 40, 44.0);
        for (id, label, size) in [
            (COMPACT_CHECK, "Compact", ComponentSize::Compact),
            (STANDARD_SWITCH, "Standard", ComponentSize::Standard),
            (LARGE_CHECK, "Large", ComponentSize::Large),
        ] {
            if id == STANDARD_SWITCH {
                tree.add(
                    Some(TOGGLE_SIZE_ROW),
                    Box::new(Switch::new(id, label).with_size(size)),
                )
                .unwrap();
            } else {
                tree.add(
                    Some(TOGGLE_SIZE_ROW),
                    Box::new(Checkbox::new(id, label).with_size(size)),
                )
                .unwrap();
            }
            tree.set_layout_item(
                id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    ..LayoutItem::default()
                },
            );
        }

        let mut hud_widget = HudWidgetRow::new(
            HUD_WIDGET,
            "FPS counter",
            "HUD widget · selected, enabled and editable",
        );
        hud_widget.set_selected(true);
        tree.add(Some(ROOT), Box::new(hud_widget)).unwrap();
        tree.set_layout_item(
            HUD_WIDGET,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(56.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 45, 42.0);
        for (id, size) in [
            (COMPACT_ICON, ComponentSize::Compact),
            (STANDARD_ICON, ComponentSize::Standard),
            (LARGE_ICON, ComponentSize::Large),
        ] {
            tree.add(
                Some(ICON_SIZE_ROW),
                Box::new(IconButton::new(id, "★", "Favorite").with_size(size)),
            )
            .unwrap();
        }
        let mut disabled_icon = IconButton::new(DISABLED_ICON, "×", "Unavailable");
        disabled_icon.set_disabled(true);
        tree.add(Some(ICON_SIZE_ROW), Box::new(disabled_icon))
            .unwrap();
        for id in [COMPACT_ICON, STANDARD_ICON, LARGE_ICON, DISABLED_ICON] {
            tree.set_layout_item(
                id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    ..LayoutItem::default()
                },
            );
        }
        tree.set_container_layout(
            ICON_SIZE_ROW,
            ContainerLayout::row(7.0).align(Align::Center),
        );
        tree.set_layout_item(
            ICON_SIZE_ROW,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(42.0),
                ..LayoutItem::default()
            },
        );

        tree.add(
            Some(ROOT),
            Box::new(ActionCard::new(
                ACTION_CARD,
                4,
                "Open wardrobe",
                "Action card · keyboard and pointer",
            )),
        )
        .unwrap();
        tree.set_layout_item(
            ACTION_CARD,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(54.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 51, 34.0);
        tree.add(
            Some(INFO_STATUS_ROW),
            Box::new(InfoRow::new(INFO_ROW, "Account", "Regular User")),
        )
        .unwrap();
        tree.add(
            Some(INFO_STATUS_ROW),
            Box::new(StatusLabel::new(STATUS_LABEL, "READY")),
        )
        .unwrap();
        tree.set_layout_item(
            INFO_ROW,
            LayoutItem {
                width: Dimension::Fill(1.0),
                ..LayoutItem::default()
            },
        );
        tree.set_layout_item(
            STATUS_LABEL,
            LayoutItem {
                width: Dimension::Fill(1.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 80, 38.0);
        let mut keybind = KeybindCapture::new(KEYBIND, "Open map")
            .with_chord(KeyChord::new(77, Modifiers::default()));
        keybind.set_conflicts([(
            String::from("Chat"),
            KeyChord::new(84, Modifiers::default()),
        )]);
        tree.add(Some(ComponentId(80)), Box::new(keybind)).unwrap();
        tree.add(
            Some(ComponentId(80)),
            Box::new(ProgressBar::new(PROGRESS, "Asset install", 0.64)),
        )
        .unwrap();
        for id in [KEYBIND, PROGRESS] {
            tree.set_layout_item(
                id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    height: Dimension::Fixed(34.0),
                    ..LayoutItem::default()
                },
            );
        }

        Self::add_row(&mut tree, 81, 34.0);
        tree.add(
            Some(ComponentId(81)),
            Box::new(SearchableMultiSelect::new(
                MULTI_SELECT,
                ["Graphite", "Forest", "Ocean", "Sunset", "Dusk", "Dawn"],
            )),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(81)),
            Box::new(
                RadioGroup::new(RADIO_GROUP, ["Off", "Auto", "On"])
                    .with_axis(maple_ui_core::Axis::Horizontal),
            ),
        )
        .unwrap();
        for id in [MULTI_SELECT, RADIO_GROUP] {
            tree.set_layout_item(
                id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    height: Dimension::Fixed(32.0),
                    ..LayoutItem::default()
                },
            );
        }

        Self::add_row(&mut tree, 82, 30.0);
        tree.add(
            Some(ComponentId(82)),
            Box::new(SegmentedControl::new(SEGMENTS, ["All", "New", "Saved"])),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(82)),
            Box::new(Breadcrumbs::new(BREADCRUMBS, ["Settings", "HUD", "FPS"])),
        )
        .unwrap();
        tree.set_layout_item(
            SEGMENTS,
            LayoutItem {
                width: Dimension::Fixed(186.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );
        tree.set_layout_item(
            BREADCRUMBS,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );

        Self::add_row(&mut tree, 83, 138.0);
        tree.add(
            Some(ComponentId(83)),
            Box::new(ColorPicker::new(
                COLOR_PICKER,
                maple_ui_core::Color(0xFFE25303),
            )),
        )
        .unwrap();
        tree.set_layout_item(
            COLOR_PICKER,
            LayoutItem {
                width: Dimension::Fixed(204.0),
                height: Dimension::Fixed(132.0),
                ..LayoutItem::default()
            },
        );

        tree.add(
            Some(ROOT),
            Box::new(
                SectionHeader::new(SECTION_HEADER, "Expandable settings")
                    .with_subtitle("Reusable content and layout primitives"),
            ),
        )
        .unwrap();
        tree.set_layout_item(
            SECTION_HEADER,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(32.0),
                ..LayoutItem::default()
            },
        );
        tree.add(Some(ROOT), Box::new(ExpandableSection::new(
            EXPANDABLE, "Advanced options", "Expand or collapse this section with Enter, Space, or a click. Its measured height updates the surrounding layout.",
        ))).unwrap();
        tree.set_layout_item(
            EXPANDABLE,
            LayoutItem {
                width: Dimension::Fill(1.0),
                ..LayoutItem::default()
            },
        );

        tree.add(
            Some(ROOT),
            Box::new(VirtualList::new(
                VIRTUAL_LIST,
                (0..500).map(|index| format!("Virtual item {index:03}")),
            )),
        )
        .unwrap();
        tree.set_layout_item(
            VIRTUAL_LIST,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(108.0),
                ..LayoutItem::default()
            },
        );
        tree.add(
            Some(ROOT),
            Box::new(NavigationList::new(
                NAVIGATION_LIST,
                [
                    NavigationItem::new("Overview").with_icon(0),
                    NavigationItem::new("Controls").with_icon(1),
                    NavigationItem::new("Unavailable").disabled(),
                ],
            )),
        )
        .unwrap();
        tree.set_layout_item(
            NAVIGATION_LIST,
            LayoutItem {
                width: Dimension::Fixed(220.0),
                height: Dimension::Fixed(92.0),
                ..LayoutItem::default()
            },
        );
        tree.add(
            Some(ROOT),
            Box::new(
                EmptyState::new(
                    EMPTY_STATE,
                    "No matching items",
                    "An empty state with a keyboard-accessible action.",
                )
                .with_icon(3)
                .with_action("Clear search"),
            ),
        )
        .unwrap();
        tree.set_layout_item(
            EMPTY_STATE,
            LayoutItem {
                width: Dimension::Fixed(240.0),
                height: Dimension::Fixed(96.0),
                ..LayoutItem::default()
            },
        );
        Self::add_row(&mut tree, 87, 70.0);
        tree.add(
            Some(ComponentId(87)),
            Box::new(Icon::new(GLYPH_ICON, 0, "Maple glyph")),
        )
        .unwrap();
        tree.add(
            Some(ComponentId(87)),
            Box::new(Image::new(
                MAPLE_IMAGE,
                maple_ui_core::TextureHandle(1),
                "Maple leaf brand asset",
            )),
        )
        .unwrap();
        tree.add(Some(ComponentId(87)), Box::new(Divider::vertical(DIVIDER)))
            .unwrap();
        tree.set_layout_item(
            GLYPH_ICON,
            LayoutItem {
                width: Dimension::Fixed(28.0),
                height: Dimension::Fixed(28.0),
                ..LayoutItem::default()
            },
        );
        tree.set_layout_item(
            MAPLE_IMAGE,
            LayoutItem {
                width: Dimension::Fixed(64.0),
                height: Dimension::Fixed(64.0),
                ..LayoutItem::default()
            },
        );
        tree.set_layout_item(
            DIVIDER,
            LayoutItem {
                width: Dimension::Fixed(1.0),
                height: Dimension::Fixed(48.0),
                ..LayoutItem::default()
            },
        );
        tree.add(
            Some(ROOT),
            Box::new(LoadingIndicator::new(LOADING, "Loading cosmetic catalog")),
        )
        .unwrap();
        tree.set_layout_item(
            LOADING,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(32.0),
                ..LayoutItem::default()
            },
        );

        let mut row_ids = vec![
            2_u64, 7, 10, 13, 18, 22, 25, 29, 36, 40, 51, 80, 81, 82, 83, 87,
        ];
        if compact_showcase {
            row_ids.push(VARIANT_ROW_CONTINUED.0);
            row_ids.push(SEARCH_OPTIONS_ROW.0);
        }
        for id in row_ids {
            tree.set_container_layout(
                ComponentId(id),
                if id == 7 && compact_showcase {
                    ContainerLayout::column(4.0).align(Align::Stretch)
                } else {
                    ContainerLayout::row(7.0).align(Align::Center)
                },
            );
            tree.set_layout_item(
                ComponentId(id),
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    height: Dimension::Fixed(match id {
                        7 => {
                            if compact_showcase {
                                62.0
                            } else {
                                30.0
                            }
                        }
                        10 | 80 | 81 => 34.0,
                        82 => 30.0,
                        83 => 138.0,
                        87 => 70.0,
                        25 => 40.0,
                        29 | 55 => 34.0,
                        56 => 28.0,
                        45 => 42.0,
                        51 => 34.0,
                        36 => 42.0,
                        40 => 44.0,
                        _ => 30.0,
                    }),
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
        let mut toasts = ToastCenter::new(ComponentId(90));
        toasts.set_bounds(Rect::new(0.0, 38.0, width, (height - 38.0).max(0.0)));
        for (tone, title, body) in [
            (ToastTone::Success, "Success", "Component library ready"),
            (ToastTone::Info, "Information", "Click a notice to dismiss"),
            (ToastTone::Warning, "Warning", "Review the disabled example"),
            (ToastTone::Error, "Error", "Example validation message"),
        ] {
            toasts.push(tone, title, body, 30.0);
        }
        Self {
            tree,
            commands: CommandBuffer::new(),
            dialog,
            seen_dialog_activation: 0,
            actions: Vec::new(),
            seen_actions: HashMap::new(),
            pending_actions: VecDeque::new(),
            dialog_scope: false,
            toasts,
        }
    }

    fn dashboard(
        width: f32,
        height: f32,
        scale: f32,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
        data: DashboardData,
    ) -> Self {
        let DashboardData {
            in_world,
            account,
            enabled_modules,
            module_total,
            unread,
            featured,
        } = data;
        const ROOT: ComponentId = ComponentId(100);
        const HERO: ComponentId = ComponentId(101);
        const HERO_COPY: ComponentId = ComponentId(102);
        const HERO_ACTION: ComponentId = ComponentId(103);
        const BODY: ComponentId = ComponentId(104);
        const MAIN: ComponentId = ComponentId(105);
        const QUICK: ComponentId = ComponentId(106);
        const SIDE: ComponentId = ComponentId(120);

        let split = width >= 440.0 && height >= 155.0;
        let hero_height = if height >= 205.0 { 66.0 } else { 52.0 };
        let side_width = if split {
            (width / 4.0).clamp(138.0, 190.0)
        } else {
            0.0
        };
        let main_width = (width - if split { side_width + 8.0 } else { 0.0 }).max(0.0);
        let two_columns = main_width >= 240.0;

        let mut tree = UiTree::new(width, height, scale);
        if let Some(text_measurer) = text_measurer {
            tree.set_text_measurer(text_measurer);
        }
        tree.set_theme(Theme::maple_graphite());
        tree.add(None, Box::new(Container::new(ROOT))).unwrap();
        tree.set_container_layout(ROOT, ContainerLayout::column(8.0));
        tree.add(
            Some(ROOT),
            Box::new(Panel::new(
                HERO,
                if in_world {
                    "HUD EDITOR"
                } else {
                    "MULTIPLAYER"
                },
            )),
        )
        .unwrap();
        tree.set_layout_item(HERO, LayoutItem::fixed(width, hero_height));
        tree.set_container_layout(
            HERO,
            ContainerLayout::row(8.0)
                .padded(Padding {
                    left: 12.0,
                    top: 28.0,
                    right: 12.0,
                    bottom: 6.0,
                })
                .align(Align::Center),
        );
        tree.add(
            Some(HERO),
            Box::new(StatusLabel::new(
                HERO_COPY,
                if in_world {
                    "Arrange your on-screen widgets."
                } else {
                    "Explore your saved and featured servers."
                },
            )),
        )
        .unwrap();
        tree.set_layout_item(
            HERO_COPY,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(18.0),
                ..LayoutItem::default()
            },
        );
        tree.add(
            Some(HERO),
            Box::new(Button::new(
                HERO_ACTION,
                if in_world {
                    "Edit HUD"
                } else {
                    "Browse servers"
                },
            )),
        )
        .unwrap();
        tree.set_layout_item(HERO_ACTION, LayoutItem::fixed(104.0, 28.0));

        tree.add(Some(ROOT), Box::new(Container::new(BODY)))
            .unwrap();
        tree.set_layout_item(
            BODY,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fill(1.0),
                ..LayoutItem::default()
            },
        );
        tree.set_container_layout(BODY, ContainerLayout::row(8.0).clipped(true));
        tree.add(Some(BODY), Box::new(Container::new(MAIN)))
            .unwrap();
        tree.set_layout_item(
            MAIN,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fill(1.0),
                ..LayoutItem::default()
            },
        );
        tree.set_container_layout(
            MAIN,
            ContainerLayout::column(6.0).clipped(true).scrollable(true),
        );
        tree.add(Some(MAIN), Box::new(Panel::new(QUICK, "QUICK ACCESS")))
            .unwrap();
        let card_height = if two_columns && main_width < 290.0 {
            36.0
        } else if two_columns {
            48.0
        } else {
            40.0
        };
        let row_count = if two_columns { 2 } else { 4 };
        tree.set_layout_item(
            QUICK,
            LayoutItem {
                width: Dimension::Fill(1.0),
                height: Dimension::Fixed(
                    36.0 + row_count as f32 * card_height + (row_count - 1) as f32 * 6.0,
                ),
                ..LayoutItem::default()
            },
        );
        tree.set_container_layout(
            QUICK,
            ContainerLayout::column(6.0).padded(Padding {
                left: 8.0,
                top: 28.0,
                right: 8.0,
                bottom: 8.0,
            }),
        );
        let labels = [
            ("Settings", "Modules & keys", 8_u32, 2_i32),
            ("Wardrobe", "Manage cosmetics", 2, 3),
            ("Friends", "Friends and chat", 7, 4),
            ("Edit HUD", "Arrange widgets", 27, 5),
        ];
        let mut actions = vec![(HERO_ACTION, 1)];
        let mut seen_actions = HashMap::new();
        for row in 0..row_count {
            let row_id = ComponentId(107 + row as u64);
            tree.add(Some(QUICK), Box::new(Container::new(row_id)))
                .unwrap();
            tree.set_layout_item(
                row_id,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    height: Dimension::Fixed(card_height),
                    ..LayoutItem::default()
                },
            );
            tree.set_container_layout(row_id, ContainerLayout::row(6.0).align(Align::Stretch));
            let items_per_row = if two_columns { 2 } else { 1 };
            for column in 0..items_per_row {
                let index = row * items_per_row + column;
                let (title, description, icon, action) = labels[index];
                let id = ComponentId(110 + index as u64);
                tree.add(
                    Some(row_id),
                    Box::new(ActionCard::new(id, icon, title, description)),
                )
                .unwrap();
                tree.set_layout_item(
                    id,
                    LayoutItem {
                        width: Dimension::Fill(1.0),
                        height: Dimension::Fixed(card_height),
                        ..LayoutItem::default()
                    },
                );
                actions.push((id, action));
                seen_actions.insert(id, 0);
            }
        }

        let featured_panel_height = 38.0 + featured.len().min(2) as f32 * 34.0;
        let minimum_quick_height =
            36.0 + row_count as f32 * card_height + (row_count - 1) as f32 * 6.0;
        let available_main_height = (height - hero_height - 8.0).max(0.0);
        if !in_world
            && !featured.is_empty()
            && height >= 205.0
            && available_main_height >= minimum_quick_height + 6.0 + featured_panel_height
        {
            let panel = ComponentId(114);
            tree.add(Some(MAIN), Box::new(Panel::new(panel, "FEATURED SERVERS")))
                .unwrap();
            tree.set_layout_item(
                panel,
                LayoutItem {
                    width: Dimension::Fill(1.0),
                    height: Dimension::Fixed(featured_panel_height),
                    ..LayoutItem::default()
                },
            );
            tree.set_container_layout(
                panel,
                ContainerLayout::column(4.0).padded(Padding {
                    left: 8.0,
                    top: 27.0,
                    right: 8.0,
                    bottom: 7.0,
                }),
            );
            for (index, (name, detail)) in featured.into_iter().take(2).enumerate() {
                let id = ComponentId(115 + index as u64);
                tree.add(Some(panel), Box::new(ActionCard::new(id, 22, name, detail)))
                    .unwrap();
                tree.set_layout_item(
                    id,
                    LayoutItem {
                        width: Dimension::Fill(1.0),
                        height: Dimension::Fixed(34.0),
                        ..LayoutItem::default()
                    },
                );
                actions.push((id, 6 + index as i32));
                seen_actions.insert(id, 0);
            }
        }

        if split {
            tree.add(Some(BODY), Box::new(Panel::new(SIDE, "SESSION")))
                .unwrap();
            tree.set_layout_item(
                SIDE,
                LayoutItem {
                    width: Dimension::Fixed(side_width),
                    height: Dimension::Fill(1.0),
                    ..LayoutItem::default()
                },
            );
            tree.set_container_layout(
                SIDE,
                ContainerLayout::column(7.0)
                    .padded(Padding {
                        left: 10.0,
                        top: 31.0,
                        right: 10.0,
                        bottom: 8.0,
                    })
                    .clipped(true),
            );
            let mut rows = vec![
                ("Minecraft", "1.21.11 · Fabric".to_owned()),
                (
                    "Modules",
                    format!("{enabled_modules} of {module_total} enabled"),
                ),
                ("Maple account", account),
            ];
            if unread >= 0 {
                rows.push(("Conversations", format!("{unread} unread")));
            }
            for (index, (label, value)) in rows.into_iter().enumerate() {
                let id = ComponentId(121 + index as u64);
                tree.add(Some(SIDE), Box::new(InfoRow::new(id, label, value)))
                    .unwrap();
                tree.set_layout_item(
                    id,
                    LayoutItem {
                        width: Dimension::Fill(1.0),
                        height: Dimension::Fixed(30.0),
                        ..LayoutItem::default()
                    },
                );
            }
        }
        tree.layout();
        let mut dialog = Dialog::new(ComponentId(199), "Maple", "");
        dialog.set_bounds(Rect::new(0.0, 0.0, width, height));
        let mut toasts = ToastCenter::new(ComponentId(90));
        toasts.set_bounds(Rect::new(0.0, 38.0, width, (height - 38.0).max(0.0)));
        Self {
            tree,
            commands: CommandBuffer::new(),
            dialog,
            seen_dialog_activation: 0,
            actions,
            seen_actions,
            pending_actions: VecDeque::new(),
            dialog_scope: false,
            toasts,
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
        self.toasts
            .set_bounds(Rect::new(0.0, 38.0, width, (height - 38.0).max(0.0)));
    }
    fn frame(&mut self, delta_seconds: f32) {
        self.tree.dispatch(UiEvent::Frame { delta_seconds });
        self.toasts
            .handle_event(UiEvent::Frame { delta_seconds }, self.tree.context());
        self.dialog
            .handle_event(UiEvent::Frame { delta_seconds }, self.tree.context());
        if self.dialog_scope && !self.dialog.is_open() {
            self.tree.pop_focus_scope();
            self.dialog_scope = false;
        }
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
            self.tree.push_focus_scope(ROOT);
            self.dialog_scope = true;
            self.dialog.open_at(self.tree.context().time_seconds());
            self.seen_dialog_activation = activations;
        }
        self.commands.clear();
        self.tree.paint(&mut self.commands);
        if self.dialog.is_open() {
            self.dialog.paint(&mut self.commands, self.tree.context());
        }
        self.toasts
            .paint_overlay(&mut self.commands, self.tree.context());
        self.commands.encode()
    }
    fn mouse(&mut self, x: f32, y: f32, button: u8, pressed: bool) -> bool {
        if pressed
            && self.toasts.handle_event(
                UiEvent::PointerDown {
                    position: Point::new(x, y),
                    button,
                },
                self.tree.context(),
            )
        {
            return true;
        }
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
        let handled = self.tree.dispatch(if pressed {
            UiEvent::PointerDown {
                position: Point::new(x, y),
                button,
            }
        } else {
            UiEvent::PointerUp {
                position: Point::new(x, y),
                button,
            }
        });
        self.collect_actions();
        handled
    }
    fn scroll(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32) -> bool {
        self.tree.dispatch(UiEvent::Scroll {
            position: Point::new(x, y),
            delta_x,
            delta_y,
        })
    }
    fn key(&mut self, key: u32, pressed: bool, shift: bool) -> bool {
        self.key_with_modifiers(
            key,
            pressed,
            Modifiers {
                shift,
                ..Modifiers::default()
            },
        )
    }
    fn key_with_modifiers(&mut self, key: u32, pressed: bool, modifiers: Modifiers) -> bool {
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
            88 if modifiers.control || modifiers.meta => Key::Cut,
            other => Key::Other(other),
        };
        if self.dialog.is_open() {
            let handled = self.dialog.handle_event(
                if pressed {
                    UiEvent::KeyDown {
                        key,
                        shift: modifiers.shift,
                    }
                } else {
                    UiEvent::KeyUp { key }
                },
                self.tree.context(),
            );
            return handled || pressed;
        }
        let handled = self.tree.dispatch(if pressed {
            if key == Key::Cut {
                UiEvent::KeyDown {
                    key,
                    shift: modifiers.shift,
                }
            } else if modifiers.control || modifiers.meta {
                UiEvent::KeyDownWithModifiers { key, modifiers }
            } else {
                UiEvent::KeyDown {
                    key,
                    shift: modifiers.shift,
                }
            }
        } else {
            UiEvent::KeyUp { key }
        });
        self.collect_actions();
        handled
    }
    fn text(&mut self, text: String) -> bool {
        if self.dialog.is_open() {
            return true;
        }
        self.tree.dispatch(UiEvent::TextInput { text })
    }
    fn composition_update(&mut self, text: String, cursor: usize) -> bool {
        self.tree
            .dispatch(UiEvent::CompositionUpdate { text, cursor })
    }
    fn composition_commit(&mut self, text: String) -> bool {
        self.tree.dispatch(UiEvent::CompositionCommit { text })
    }
    fn composition_cancel(&mut self) -> bool {
        self.tree.dispatch(UiEvent::CompositionCancel)
    }
    fn focused(&self) -> bool {
        self.tree.context().focused() == Some(BUTTON)
    }
    fn selected_text(&self) -> Option<String> {
        self.tree.focused_selected_text()
    }
    fn cut_selection(&mut self) -> bool {
        self.tree.dispatch(UiEvent::KeyDown {
            key: Key::Cut,
            shift: false,
        })
    }
    fn narration(&self) -> String {
        if let Some(dialog) = self.dialog.accessibility() {
            return format!(
                "Dialog. {}. {}",
                dialog.label,
                dialog.value.unwrap_or_default()
            );
        }
        self.tree
            .focused_accessibility()
            .map_or_else(String::new, |node| {
                let role = match node.role {
                    maple_ui_core::AccessibilityRole::Button => "Button",
                    maple_ui_core::AccessibilityRole::TextField => "Text field",
                    maple_ui_core::AccessibilityRole::Checkbox => "Checkbox",
                    maple_ui_core::AccessibilityRole::Switch => "Switch",
                    maple_ui_core::AccessibilityRole::Slider => "Slider",
                    maple_ui_core::AccessibilityRole::Tab => "Tab",
                    maple_ui_core::AccessibilityRole::List => "Selection",
                    maple_ui_core::AccessibilityRole::Menu => "Menu",
                    maple_ui_core::AccessibilityRole::Dialog => "Dialog",
                    maple_ui_core::AccessibilityRole::Tooltip => "Tooltip",
                    maple_ui_core::AccessibilityRole::RadioGroup => "Radio group",
                    maple_ui_core::AccessibilityRole::ColorPicker => "Color picker",
                    maple_ui_core::AccessibilityRole::Progress => "Progress",
                    maple_ui_core::AccessibilityRole::Navigation => "Navigation",
                    maple_ui_core::AccessibilityRole::Breadcrumb => "Breadcrumb",
                    maple_ui_core::AccessibilityRole::Separator => "Separator",
                    maple_ui_core::AccessibilityRole::Image => "Image",
                    maple_ui_core::AccessibilityRole::Alert => "Notification",
                    maple_ui_core::AccessibilityRole::Group => "Group",
                    maple_ui_core::AccessibilityRole::Generic => "Control",
                };
                format!("{role}. {}. {}", node.label, node.value.unwrap_or_default())
            })
    }
    fn scroll_offset(&self) -> f32 {
        self.tree.scroll_offset(ROOT).unwrap_or(0.0)
    }
    fn activations(&self) -> u32 {
        self.tree
            .component::<Button>(BUTTON)
            .map_or(0, Button::activation_count)
    }

    fn collect_actions(&mut self) {
        for (id, action) in &self.actions {
            let current = self.tree.component::<Button>(*id).map_or_else(
                || {
                    self.tree
                        .component::<ActionCard>(*id)
                        .map_or(0, ActionCard::activation_count)
                },
                Button::activation_count,
            );
            let previous = self.seen_actions.entry(*id).or_insert(0);
            if current > *previous {
                self.pending_actions.push_back(*action);
                *previous = current;
            }
        }
    }

    fn poll_action(&mut self) -> i32 {
        self.pending_actions.pop_front().unwrap_or(-1)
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCreateDashboard(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    scale: jfloat,
    in_world: jboolean,
    account: JString<'_>,
    enabled_modules: jint,
    module_total: jint,
    unread: jint,
    featured: JObjectArray<'_>,
    text_measurer: JObject<'_>,
) -> jlong {
    catch_unwind(AssertUnwindSafe(|| {
        let vm = env.get_java_vm().ok()?;
        let callback = env.new_global_ref(text_measurer).ok()?;
        let account: String = env.get_string(&account).ok()?.into();
        let values = java_strings(&mut env, &featured);
        let featured = values
            .chunks_exact(2)
            .map(|row| (row[0].clone(), row[1].clone()))
            .collect();
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        sessions().lock().ok()?.insert(
            id,
            Session::dashboard(
                width as f32,
                height as f32,
                scale,
                Some(Arc::new(JniTextMeasurer { vm, callback })),
                DashboardData {
                    in_world: in_world == JNI_TRUE,
                    account,
                    enabled_modules: enabled_modules.max(0) as u32,
                    module_total: module_total.max(0) as u32,
                    unread,
                    featured,
                },
            ),
        );
        Some(id)
    }))
    .ok()
    .flatten()
    .unwrap_or(0)
}

fn java_strings(env: &mut JNIEnv<'_>, values: &JObjectArray<'_>) -> Vec<String> {
    let Ok(length) = env.get_array_length(values) else {
        return Vec::new();
    };
    (0..length)
        .filter_map(|index| {
            let object = env.get_object_array_element(values, index).ok()?;
            let value = JString::from(object);
            env.get_string(&value).ok().map(Into::into)
        })
        .collect()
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCompositionUpdate(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    input: JString<'_>,
    cursor: jint,
) -> jboolean {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        let Ok(text) = env.get_string(&input) else {
            return false;
        };
        with_session(id, |session| {
            session.composition_update(text.into(), cursor.max(0) as usize)
        })
        .unwrap_or(false)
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCompositionCommit(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    input: JString<'_>,
) -> jboolean {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        let Ok(text) = env.get_string(&input) else {
            return false;
        };
        with_session(id, |session| session.composition_commit(text.into())).unwrap_or(false)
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCompositionCancel(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jboolean {
    if with_session(id, Session::composition_cancel).unwrap_or(false) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeSelectedText(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jstring {
    let selected = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| session.selected_text()).flatten()
    }))
    .ok()
    .flatten();
    selected
        .and_then(|text| env.new_string(text).ok())
        .map_or(std::ptr::null_mut(), JString::into_raw)
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCutSelection(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jboolean {
    if with_session(id, Session::cut_selection).unwrap_or(false) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeNarration(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jstring {
    let narration = with_session(id, |session| session.narration()).unwrap_or_default();
    env.new_string(narration)
        .map_or(std::ptr::null_mut(), JString::into_raw)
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeKeyWithModifiers(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    key: jint,
    pressed: jboolean,
    shift: jboolean,
    control: jboolean,
    alt: jboolean,
    meta: jboolean,
) -> jboolean {
    let handled = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            session.key_with_modifiers(
                key.max(0) as u32,
                pressed == JNI_TRUE,
                Modifiers {
                    shift: shift == JNI_TRUE,
                    control: control == JNI_TRUE,
                    alt: alt == JNI_TRUE,
                    meta: meta == JNI_TRUE,
                },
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeScrollOffset(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jfloat {
    catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| session.scroll_offset())
    }))
    .ok()
    .flatten()
    .unwrap_or(0.0)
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

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativePollAction(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jint {
    with_session(id, Session::poll_action).unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_components::TextField;
    #[test]
    fn showcase_contains_reusable_controls_and_resizes() {
        let mut session = Session::new(640.0, 360.0, 2.0);
        assert!(session.tree.component::<SearchField>(SEARCH).is_some());
        assert!(session.tree.component::<Button>(SUBTLE_BUTTON).is_some());
        assert!(session.tree.component::<Dropdown>(DROPDOWN).is_some());
        assert!(session
            .tree
            .component::<SearchableDropdown>(SEARCHABLE_DROPDOWN)
            .is_some());
        assert!(session.tree.component::<HudWidgetRow>(HUD_WIDGET).is_some());
        assert!(session.tree.component::<ActionCard>(ACTION_CARD).is_some());
        assert!(session.tree.component::<InfoRow>(INFO_ROW).is_some());
        assert!(session
            .tree
            .component::<StatusLabel>(STATUS_LABEL)
            .is_some());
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
        assert!(session.tree.component::<KeybindCapture>(KEYBIND).is_some());
        assert!(session
            .tree
            .component::<ColorPicker>(COLOR_PICKER)
            .is_some());
        assert!(session.tree.component::<ProgressBar>(PROGRESS).is_some());
        assert!(session
            .tree
            .component::<LoadingIndicator>(LOADING)
            .is_some());
        assert!(session
            .tree
            .component::<SearchableMultiSelect>(MULTI_SELECT)
            .is_some());
        assert!(session.tree.component::<RadioGroup>(RADIO_GROUP).is_some());
        assert!(session
            .tree
            .component::<SegmentedControl>(SEGMENTS)
            .is_some());
        assert!(session
            .tree
            .component::<ExpandableSection>(EXPANDABLE)
            .is_some());
        assert!(session
            .tree
            .component::<VirtualList>(VIRTUAL_LIST)
            .is_some());
        assert!(session
            .tree
            .component::<NavigationList>(NAVIGATION_LIST)
            .is_some());
        assert!(session.tree.component::<Breadcrumbs>(BREADCRUMBS).is_some());
        assert!(session.tree.component::<EmptyState>(EMPTY_STATE).is_some());
        assert!(session
            .tree
            .component::<SectionHeader>(SECTION_HEADER)
            .is_some());
        assert!(session.tree.component::<Divider>(DIVIDER).is_some());
        assert!(session.tree.component::<Image>(MAPLE_IMAGE).is_some());
        assert_eq!(session.toasts.len(), 4);
        session.render(0.0, 0.0);
        assert!(
            session
                .commands
                .commands()
                .iter()
                .any(|command| matches!(command, maple_ui_render::DrawCommand::Texture { .. })),
            "image component must emit a texture command"
        );
        assert_eq!(
            session
                .tree
                .component::<Button>(COMPACT_BUTTON)
                .unwrap()
                .size(),
            ComponentSize::Compact
        );
        assert_eq!(
            session
                .tree
                .component::<Button>(STANDARD_BUTTON)
                .unwrap()
                .size(),
            ComponentSize::Standard
        );
        assert_eq!(
            session
                .tree
                .component::<Button>(LARGE_BUTTON)
                .unwrap()
                .size(),
            ComponentSize::Large
        );
        assert!(session.render(0.0, 0.0).len() > 100);
        let dropdown = session
            .tree
            .component::<Dropdown>(DROPDOWN)
            .unwrap()
            .bounds();
        assert!(session.mouse(dropdown.x + 4.0, dropdown.y + 4.0, 0, true));
        // Arrow navigation exercises the popup state without assuming it opens above or below.
        assert!(session.key(264, true, false));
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
    fn keybind_multi_select_and_segmented_controls_route_real_input() {
        let mut session = Session::new(640.0, 360.0, 2.0);
        let keybind = session
            .tree
            .component::<KeybindCapture>(KEYBIND)
            .unwrap()
            .bounds();
        let amount = ((keybind.y - 175.0).max(0.0) / 18.0).ceil();
        if amount > 0.0 {
            session.scroll(140.0, 150.0, 0.0, -amount);
        }
        let keybind = session
            .tree
            .component::<KeybindCapture>(KEYBIND)
            .unwrap()
            .bounds();
        assert!(session.mouse(keybind.x + 3.0, keybind.y + 3.0, 0, true));
        assert!(session.key_with_modifiers(
            77,
            true,
            Modifiers {
                control: true,
                ..Modifiers::default()
            }
        ));
        assert_eq!(
            session
                .tree
                .component::<KeybindCapture>(KEYBIND)
                .unwrap()
                .chord(),
            Some(KeyChord::new(
                77,
                Modifiers {
                    control: true,
                    ..Modifiers::default()
                }
            ))
        );

        let segments = session
            .tree
            .component::<SegmentedControl>(SEGMENTS)
            .unwrap()
            .bounds();
        let amount = ((segments.y - 175.0).max(0.0) / 18.0).ceil();
        if amount > 0.0 {
            session.scroll(140.0, 150.0, 0.0, -amount);
        }
        let segments = session
            .tree
            .component::<SegmentedControl>(SEGMENTS)
            .unwrap()
            .bounds();
        assert!(session.mouse(
            segments.x + segments.width * 0.85,
            segments.y + 4.0,
            0,
            true
        ));
        assert_eq!(
            session
                .tree
                .component::<SegmentedControl>(SEGMENTS)
                .unwrap()
                .selected_index(),
            Some(2)
        );

        let multi = session
            .tree
            .component::<SearchableMultiSelect>(MULTI_SELECT)
            .unwrap()
            .bounds();
        let amount = ((multi.y - 175.0).max(0.0) / 18.0).ceil();
        if amount > 0.0 {
            session.scroll(140.0, 150.0, 0.0, -amount);
        }
        let multi = session
            .tree
            .component::<SearchableMultiSelect>(MULTI_SELECT)
            .unwrap()
            .bounds();
        assert!(session.mouse(multi.x + 4.0, multi.y + 4.0, 0, true));
        assert!(session.text("Forest".into()));
        let selection = session
            .tree
            .component::<SearchableMultiSelect>(MULTI_SELECT)
            .unwrap();
        assert_eq!(selection.query(), "Forest");
    }

    #[test]
    fn compact_showcase_gives_search_and_selectors_full_rows() {
        let session = Session::new(320.0, 180.0, 4.0);
        let search = session
            .tree
            .component::<SearchField>(SEARCH)
            .unwrap()
            .bounds();
        let dropdown = session
            .tree
            .component::<Dropdown>(DROPDOWN)
            .unwrap()
            .bounds();
        let palette = session
            .tree
            .component::<SearchableDropdown>(SEARCHABLE_DROPDOWN)
            .unwrap()
            .bounds();
        assert!(
            search.width >= 280.0,
            "search field must remain readable: {search:?}"
        );
        assert!(dropdown.width >= 135.0, "dropdown is cramped: {dropdown:?}");
        assert!(
            palette.width >= 135.0,
            "palette selector is cramped: {palette:?}"
        );
        assert!(dropdown.x + dropdown.width < palette.x);
        assert!(palette.x + palette.width <= 298.0);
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

    #[test]
    fn dialog_scope_traps_and_restores_tree_focus_after_close() {
        let mut session = Session::new(640.0, 360.0, 2.0);
        assert!(session.tree.focus_component(SEARCH));
        session
            .dialog
            .open_at(session.tree.context().time_seconds());
        assert!(session.tree.push_focus_scope(ROOT));
        session.dialog_scope = true;
        assert_ne!(session.tree.context().focused(), Some(SEARCH));
        session.dialog.handle_event(
            UiEvent::KeyDown {
                key: Key::Escape,
                shift: false,
            },
            session.tree.context(),
        );
        session.frame(1.0);
        assert_eq!(session.tree.context().focused(), Some(SEARCH));
        assert!(!session.dialog_scope);
    }

    #[test]
    fn text_selection_is_exposed_for_clipboard_and_cut_removes_only_the_selection() {
        let mut session = Session::new(640.0, 360.0, 2.0);
        assert!(session.tree.focus_component(SEARCH));
        assert!(session.text("Maple clipboard".into()));
        assert!(session.key_with_modifiers(
            65,
            true,
            Modifiers {
                control: true,
                ..Modifiers::default()
            },
        ));
        assert_eq!(session.selected_text().as_deref(), Some("Maple clipboard"));
        assert!(session.cut_selection());
        assert_eq!(
            session.tree.component::<TextField>(SEARCH).unwrap().value(),
            ""
        );
    }

    #[test]
    fn production_dashboard_uses_live_tree_components_and_routes_navigation_actions() {
        let mut session = Session::dashboard(
            620.0,
            240.0,
            2.0,
            None,
            DashboardData {
                in_world: false,
                account: "A Maple player".into(),
                enabled_modules: 7,
                module_total: 12,
                unread: 2,
                featured: vec![("Featured world".into(), "Survival".into())],
            },
        );
        assert!(session.tree.component::<Panel>(ComponentId(101)).is_some());
        assert!(session
            .tree
            .component::<ActionCard>(ComponentId(110))
            .is_some());
        assert!(session
            .tree
            .component::<InfoRow>(ComponentId(121))
            .is_some());
        assert!(session.render(0.0, 0.0).len() > 100);

        let hero = session
            .tree
            .component::<Button>(ComponentId(103))
            .unwrap()
            .bounds();
        let point = Point::new(hero.x + hero.width / 2.0, hero.y + hero.height / 2.0);
        assert!(session.mouse(point.x, point.y, 0, true));
        assert!(session.mouse(point.x, point.y, 0, false));
        assert_eq!(session.poll_action(), 1);

        let settings = session
            .tree
            .component::<ActionCard>(ComponentId(110))
            .unwrap()
            .bounds();
        let point = Point::new(
            settings.x + settings.width / 2.0,
            settings.y + settings.height / 2.0,
        );
        assert!(session.mouse(point.x, point.y, 0, true));
        assert!(session.mouse(point.x, point.y, 0, false));
        assert_eq!(session.poll_action(), 2);
    }
}
