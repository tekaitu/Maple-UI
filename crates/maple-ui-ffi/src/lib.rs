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
    objects::{
        GlobalRef, JByteArray, JByteBuffer, JClass, JFloatArray, JIntArray, JObject, JObjectArray,
        JString, JValue,
    },
    sys::{
        jboolean, jbyteArray, jdouble, jfloat, jfloatArray, jint, jintArray, jlong, jstring,
        JNI_FALSE, JNI_TRUE,
    },
    JNIEnv, JavaVM,
};
use maple_ui_components::{
    ActionCard, Breadcrumbs, Button, ButtonStyle, Checkbox, ColorPicker, Container, ContextMenu,
    Dialog, DialogAction, Divider, Dropdown, EmptyState, ExpandableSection, HudWidget,
    HudWidgetRow, Icon, IconButton, Image, InfoRow, KeyChord, KeybindCapture, LoadingIndicator,
    NavigationItem, NavigationList, Panel, ProgressBar, RadioGroup, RowContent, RowValue,
    ScrollList, SearchField, SearchableDropdown, SearchableMultiSelect, SectionHeader,
    SegmentedControl, SelectionRow, Slider, StatusLabel, Switch, Tabs, TextField, ThemePreview,
    ToastCenter, ToastTone, Tooltip, VirtualList,
};
use maple_ui_core::{
    website_tokens, Align, Component, ComponentId, ComponentSize, ContainerLayout, Dimension,
    FontMetrics, Key, LayoutItem, Modifiers, Padding, Point, Rect, Size, TextMeasurer, TextStyle,
    TextureHandle, Theme, UiEvent, UiTree,
};
use maple_ui_cosmetics::{Cosmetic, RuntimeAttachment};
use maple_ui_render::CommandBuffer;
use maple_ui_scenery::{self as scenery, Scenery};

mod clipboard;
mod cosmetic_runtime;
mod mods_screen;
use mods_screen::{opaque_hex, ModEntry, ModsScreen, MOD_NUMBERS, MOD_STRINGS};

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

/// 23 colours, then 1 or 0 for animations; both ends of the JNI contract check the length.
const PALETTE_LEN: usize = 24;

/// Maps the host's flat palette onto theme roles, so every native screen follows the player's chosen Maple theme.
fn theme_from_palette(palette: &[i32]) -> Theme {
    let color = |index: usize| maple_ui_core::Color(palette[index] as u32);
    let mut theme = Theme {
        radius: [
            maple_ui_core::website_tokens::MINECRAFT_RADIUS_CONTROL,
            maple_ui_core::website_tokens::MINECRAFT_RADIUS_CARD,
            maple_ui_core::website_tokens::MINECRAFT_RADIUS_PANEL,
        ],
        animations: palette[23] != 0,
        ..Theme::default()
    };
    theme.colors.background = color(13);
    theme.colors.surface = color(1);
    theme.colors.raised = color(2);
    theme.colors.border = color(3);
    theme.colors.border_focus = color(4);
    theme.colors.text = color(5);
    theme.colors.muted = color(6);
    theme.colors.primary = color(7);
    theme.colors.primary_hover = color(8);
    theme.colors.primary_pressed = color(9);
    theme.colors.selected = color(10);
    theme.colors.danger = color(11);
    theme.colors.disabled = color(0);
    theme.colors.on_primary = color(14);
    theme
}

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
    hud_editor: Option<HudEditorState>,
    mods: Option<ModsScreen>,
    dashboard_theme: Option<Theme>,
}

struct DashboardData {
    in_world: bool,
    hero_title: String,
    hero_description: String,
    primary_action: String,
    runtime_label: String,
    account: String,
    enabled_modules: u32,
    module_total: u32,
    unread: i32,
    quick_actions: Vec<DashboardAction>,
    featured: Vec<(String, String)>,
    geometry: Vec<f32>,
    palette: Vec<i32>,
}

struct DashboardAction {
    id: i32,
    icon: u32,
    title: String,
    description: String,
    enabled: bool,
}

const HUD_TOOLBAR_SETTINGS: ComponentId = ComponentId(310);
const HUD_TOOLBAR_WIDGETS: ComponentId = ComponentId(311);
const HUD_TOOLBAR_SOCIAL: ComponentId = ComponentId(312);
const HUD_TOOLBAR_COSMETICS: ComponentId = ComponentId(313);
const HUD_TOOLBAR_DONE: ComponentId = ComponentId(314);
const HUD_ACTION_CUSTOMIZE: ComponentId = ComponentId(320);
const HUD_ACTION_ENABLE: ComponentId = ComponentId(321);
const HUD_ACTION_LOCK: ComponentId = ComponentId(322);
const HUD_ACTION_REMOVE: ComponentId = ComponentId(323);
const HUD_ACTION_LINK: ComponentId = ComponentId(324);
const HUD_ACTION_PANEL: ComponentId = ComponentId(346);
const HUD_ACTION_CUSTOMIZE_TOOLTIP: ComponentId = ComponentId(347);
const HUD_ACTION_ENABLE_TOOLTIP: ComponentId = ComponentId(348);
const HUD_ACTION_LOCK_TOOLTIP: ComponentId = ComponentId(349);
const HUD_ACTION_REMOVE_TOOLTIP: ComponentId = ComponentId(350);
const HUD_ACTION_LINK_TOOLTIP: ComponentId = ComponentId(351);
const HUD_SEARCH: ComponentId = ComponentId(330);
const HUD_LIST: ComponentId = ComponentId(331);
const HUD_RESTORE: ComponentId = ComponentId(332);
const HUD_RESET_POSITION: ComponentId = ComponentId(333);
const HUD_RESET_OPTIONS: ComponentId = ComponentId(334);
const HUD_LAYOUTS: ComponentId = ComponentId(335);
const HUD_LAYOUTS_BACK: ComponentId = ComponentId(336);
const HUD_LOOK: ComponentId = ComponentId(337);
const HUD_LOOK_UNDO: ComponentId = ComponentId(338);
const HUD_TOOLBAR_PANEL: ComponentId = ComponentId(340);
const HUD_LIST_PANEL: ComponentId = ComponentId(341);
const HUD_SETTINGS_PANEL: ComponentId = ComponentId(342);
/// Height of the title row of the two panels above.
const HUD_POPUP_HEADER: f32 = 28.0;
const HUD_SETTINGS_LIST: ComponentId = ComponentId(343);
const HUD_SETTINGS_CONTROL: ComponentId = ComponentId(344);
const HUD_CONTEXT_MENU: ComponentId = ComponentId(345);
const ICON_DELETE: u32 = 17;
const ICON_SETTINGS: u32 = 8;
const ICON_COSMETICS: u32 = 2;
const ICON_CHAT: u32 = 7;
const ICON_EYE: u32 = 26;
const ICON_EYE_OFF: u32 = 57;
const ICON_LOCK: u32 = 53;
const ICON_LINK: u32 = 59;

#[derive(Clone)]
struct HudEditorItem {
    id: String,
    label: String,
    bounds: Rect,
    enabled: bool,
    removed: bool,
    locked: bool,
    /// Widgets with the same number move together; 0 is on its own.
    group: u32,
}

impl HudEditorItem {
    /// Reads the host's flags: 1 enabled, 2 removed, 4 locked, and the group from bit 8 on.
    fn with_state(mut self, state: i32) -> Self {
        self.enabled = state & 1 != 0;
        self.removed = state & 2 != 0;
        self.locked = state & 4 != 0;
        self.group = (state as u32) >> 8;
        self
    }

    fn moves_with(&self, other: &Self) -> bool {
        self.group != 0 && self.group == other.group && !self.removed && !other.removed
    }
}

/// How far apart two widgets may be to count as beside each other.
const HUD_LINK_REACH: f32 = 6.0;

fn hud_beside(a: Rect, b: Rect) -> bool {
    let across = (b.x - (a.x + a.width)).max(a.x - (b.x + b.width));
    let down = (b.y - (a.y + a.height)).max(a.y - (b.y + b.height));
    (across <= HUD_LINK_REACH && down < 0.0) || (down <= HUD_LINK_REACH && across < 0.0)
}

/// Production HUD editor state. Minecraft owns widget contents and configuration writes;
/// the framework owns the editor tree, all hit testing, controls, layout and preview frames.
/// Screens the host can open from the HUD editor toolbar. Buttons for the others are left out.
const HUD_FEATURE_SETTINGS: u32 = 1;
const HUD_FEATURE_SOCIAL: u32 = 2;
const HUD_FEATURE_COSMETICS: u32 = 4;
#[cfg(test)]
const HUD_FEATURES_ALL: u32 = HUD_FEATURE_SETTINGS | HUD_FEATURE_SOCIAL | HUD_FEATURE_COSMETICS;

/// Ready-made HUD layouts, as shown and as named to the host, which decides what each contains.
const HUD_LAYOUT_CHOICES: [(&str, &str); 4] = [
    ("Default", "default"),
    ("Minimal", "minimal"),
    ("PvP", "pvp"),
    ("Exploration", "exploration"),
];

struct HudEditorState {
    /// The widget list shows ready-made layouts instead.
    layouts_open: bool,
    /// A layout was applied and the host can still restore the one before it.
    layout_undo: bool,
    /// One widget's look was given to all and the host can still take it back.
    look_undo: bool,
    features: u32,
    tree: UiTree,
    commands: CommandBuffer,
    items: Vec<HudEditorItem>,
    selected: Option<usize>,
    list_open: bool,
    settings_open: bool,
    /// The options are on the left because the widget they belong to is on the right.
    settings_left: bool,
    search: String,
    visible_items: Vec<usize>,
    visible_layouts: Vec<(&'static str, &'static str)>,
    last_list_selection: Option<usize>,
    last_list_action: u32,
    activations: HashMap<ComponentId, u32>,
    context_activation: u32,
    pending: VecDeque<String>,
    last_bounds: Vec<Rect>,
    settings_labels: Vec<String>,
    settings_keys: Vec<String>,
    setting_values: Vec<String>,
    setting_defaults: Vec<String>,
    setting_kinds: Vec<String>,
    setting_choices: Vec<Vec<String>>,
    setting_ranges: Vec<(f32, f32, f32)>,
    setting_active: Vec<bool>,
    setting_units: Vec<String>,
    selected_setting: usize,
    last_setting_value: Option<String>,
    manual_pointer_capture: Option<usize>,
    resize_dialog: Dialog,
    /// What the open question is about: the widget and the event to send when it is confirmed.
    pending_confirm: Option<(usize, &'static str)>,
}

impl HudEditorState {
    #[allow(clippy::too_many_arguments)]
    fn new(
        width: f32,
        height: f32,
        scale: f32,
        theme: Theme,
        items: Vec<HudEditorItem>,
        selected: Option<usize>,
        features: u32,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
    ) -> Self {
        let mut tree = UiTree::new(width, height, scale);
        tree.set_theme(theme);
        if let Some(text_measurer) = text_measurer {
            tree.set_text_measurer(text_measurer);
        }
        let mut state = Self {
            features,
            tree,
            commands: CommandBuffer::new(),
            last_bounds: items.iter().map(|item| item.bounds).collect(),
            items,
            selected,
            list_open: false,
            layouts_open: false,
            layout_undo: false,
            look_undo: false,
            settings_open: false,
            settings_left: false,
            search: String::new(),
            visible_items: Vec::new(),
            visible_layouts: Vec::new(),
            last_list_selection: None,
            last_list_action: 0,
            activations: HashMap::new(),
            context_activation: 0,
            pending: VecDeque::new(),
            settings_labels: Vec::new(),
            settings_keys: Vec::new(),
            setting_values: Vec::new(),
            setting_defaults: Vec::new(),
            setting_kinds: Vec::new(),
            setting_choices: Vec::new(),
            setting_ranges: Vec::new(),
            setting_active: Vec::new(),
            setting_units: Vec::new(),
            selected_setting: 0,
            last_setting_value: None,
            manual_pointer_capture: None,
            resize_dialog: Dialog::new(
                ComponentId(350),
                "Reset HUD position",
                "Move this widget back to its default position?",
            )
            .with_actions("Reset position", "Cancel"),
            pending_confirm: None,
        };
        state.install();
        state.sync_selection();
        state.layout(width, height);
        state.refresh_widget_list();
        if let Some(index) = state.selected {
            state.tree.focus_component(ComponentId(2000 + index as u64));
        }
        state
    }

    fn add(&mut self, component: impl Component + 'static) {
        let id = component.id();
        self.tree
            .add(None, Box::new(component))
            .expect("unique HUD editor component id");
        self.activations.insert(id, 0);
    }

    fn install(&mut self) {
        let items = self.items.clone();
        for (index, item) in items.iter().enumerate() {
            self.add(
                HudWidget::new(
                    ComponentId(2000 + index as u64),
                    item.label.clone(),
                    item.bounds,
                )
                .with_host_id(index as u32)
                .with_constraints(Size::new(20.0, 16.0), Size::new(900.0, 500.0))
                .with_snap(4.0),
            );
        }
        self.add(
            Panel::new(HUD_TOOLBAR_PANEL, "")
                .with_icon(TextureHandle(1))
                .with_backdrop_blur(4.0),
        );
        self.add(Panel::new(HUD_ACTION_PANEL, "").with_shadow_spread(6.0));
        self.add(
            Panel::new(HUD_LIST_PANEL, "WIDGETS")
                .with_header(10.0, HUD_POPUP_HEADER)
                .with_backdrop_blur(4.0),
        );
        self.add(
            Panel::new(HUD_SETTINGS_PANEL, "WIDGET SETTINGS")
                .with_header(10.0, HUD_POPUP_HEADER)
                .with_backdrop_blur(4.0),
        );
        if self.features & HUD_FEATURE_SETTINGS != 0 {
            self.add(Button::new(HUD_TOOLBAR_SETTINGS, "Settings").with_style(ButtonStyle::Subtle));
        }
        self.add(Button::new(HUD_TOOLBAR_WIDGETS, "Widgets").with_style(ButtonStyle::Tonal));
        if self.features & HUD_FEATURE_SOCIAL != 0 {
            self.add(
                Button::new(HUD_TOOLBAR_SOCIAL, "Friends")
                    .with_atlas_icon(ICON_CHAT)
                    .with_atlas_icon_extent(10.0)
                    .with_style(ButtonStyle::Subtle),
            );
        }
        if self.features & HUD_FEATURE_COSMETICS != 0 {
            self.add(
                Button::new(HUD_TOOLBAR_COSMETICS, "Cosmetics")
                    .with_atlas_icon(ICON_COSMETICS)
                    .with_atlas_icon_extent(10.0)
                    .with_style(ButtonStyle::Subtle),
            );
        }
        self.add(Button::new(HUD_TOOLBAR_DONE, "Done").with_style(ButtonStyle::Primary));
        self.add(
            Button::new(HUD_ACTION_CUSTOMIZE, "Widget settings")
                .with_atlas_icon(ICON_SETTINGS)
                .with_style(ButtonStyle::Subtle),
        );
        self.add(
            Button::new(HUD_ACTION_ENABLE, "Toggle widget visibility")
                .with_atlas_icon(ICON_EYE)
                .with_style(ButtonStyle::Subtle),
        );
        self.add(
            Button::new(HUD_ACTION_LOCK, "Toggle widget position lock")
                .with_atlas_icon(ICON_LOCK)
                .with_style(ButtonStyle::Subtle),
        );
        self.add(
            Button::new(HUD_ACTION_LINK, "Link or unlink the widgets beside it")
                .with_atlas_icon(ICON_LINK)
                .with_style(ButtonStyle::Subtle),
        );
        self.add(
            Button::new(HUD_ACTION_REMOVE, "Remove widget")
                .with_atlas_icon(ICON_DELETE)
                .with_style(ButtonStyle::Subtle),
        );
        self.add(
            Tooltip::new(HUD_ACTION_CUSTOMIZE_TOOLTIP, "Widget settings")
                .for_focus(HUD_ACTION_CUSTOMIZE),
        );
        self.add(
            Tooltip::new(HUD_ACTION_ENABLE_TOOLTIP, "Toggle widget visibility")
                .for_focus(HUD_ACTION_ENABLE),
        );
        self.add(
            Tooltip::new(HUD_ACTION_LOCK_TOOLTIP, "Lock or unlock widget position")
                .for_focus(HUD_ACTION_LOCK),
        );
        self.add(Tooltip::new(HUD_ACTION_LINK_TOOLTIP, "").for_focus(HUD_ACTION_LINK));
        self.add(
            Tooltip::new(HUD_ACTION_REMOVE_TOOLTIP, "Remove widget").for_focus(HUD_ACTION_REMOVE),
        );
        self.add(
            SearchField::search(HUD_SEARCH, "Filter widgets")
                .with_search_icon(mods_screen::ICON_SEARCH),
        );
        self.add(VirtualList::new(HUD_LIST, std::iter::empty::<String>()));
        self.add(Button::new(HUD_RESTORE, "Add / remove").with_style(ButtonStyle::Tonal));
        self.add(Button::new(HUD_LAYOUTS, "Layouts").with_style(ButtonStyle::Tonal));
        self.add(Button::new(HUD_LAYOUTS_BACK, "Back to widgets").with_style(ButtonStyle::Tonal));
        self.add(Button::new(HUD_LOOK, "Apply to all").with_style(ButtonStyle::Tonal));
        self.add(Button::new(HUD_LOOK_UNDO, "Undo").with_style(ButtonStyle::Tonal));
        self.add(Button::new(HUD_RESET_POSITION, "Reset position").with_style(ButtonStyle::Subtle));
        self.add(Button::new(HUD_RESET_OPTIONS, "Reset options").with_style(ButtonStyle::Subtle));
        self.add(VirtualList::new(
            HUD_SETTINGS_LIST,
            std::iter::empty::<String>(),
        ));
        self.add(ContextMenu::new(
            HUD_CONTEXT_MENU,
            [
                "Toggle visibility",
                "Remove widget",
                "Widget settings",
                "Lock position",
                "Link to neighbours",
            ],
        ));
    }

    fn layout(&mut self, width: f32, height: f32) {
        let compact = width < website_tokens::MINECRAFT_HUD_EDITOR_COMPACT_BREAKPOINT_WIDTH
            || height < website_tokens::MINECRAFT_HUD_EDITOR_COMPACT_BREAKPOINT_HEIGHT;
        let margin = website_tokens::MINECRAFT_HUD_EDITOR_DOCK_MARGIN;
        let compact_margin = website_tokens::MINECRAFT_HUD_EDITOR_DOCK_COMPACT_SIDE_MARGIN;
        let minimum_width = 56.0;
        let available_width = (width - compact_margin * 2.0).max(minimum_width);
        let button_widths = if compact {
            [
                website_tokens::MINECRAFT_HUD_EDITOR_SETTINGS_BUTTON_COMPACT_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_WIDGETS_BUTTON_COMPACT_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_ICON_BUTTON_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_ICON_BUTTON_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_DONE_BUTTON_COMPACT_WIDTH,
            ]
        } else {
            [
                website_tokens::MINECRAFT_HUD_EDITOR_SETTINGS_BUTTON_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_WIDGETS_BUTTON_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_ICON_BUTTON_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_ICON_BUTTON_WIDTH,
                website_tokens::MINECRAFT_HUD_EDITOR_DONE_BUTTON_WIDTH,
            ]
        };
        let gap = website_tokens::MINECRAFT_HUD_EDITOR_DOCK_BUTTON_GAP;
        let toolbar_buttons = [
            HUD_TOOLBAR_SETTINGS,
            HUD_TOOLBAR_WIDGETS,
            HUD_TOOLBAR_SOCIAL,
            HUD_TOOLBAR_COSMETICS,
            HUD_TOOLBAR_DONE,
        ];
        let (present, missing): (Vec<_>, Vec<_>) = toolbar_buttons
            .into_iter()
            .zip(button_widths)
            .partition(|(id, _)| self.tree.component::<Button>(*id).is_some());
        // Without the borderless Settings button the mark needs its breathing room from somewhere else.
        let mark_gap = if missing.iter().any(|(id, _)| *id == HUD_TOOLBAR_SETTINGS) {
            gap
        } else {
            0.0
        };
        let missing_width: f32 =
            missing.iter().map(|(_, width)| width + gap).sum::<f32>() - mark_gap;
        let panel_width = if compact {
            (website_tokens::MINECRAFT_HUD_EDITOR_DOCK_COMPACT_WIDTH - missing_width)
                .min(available_width)
        } else {
            (website_tokens::MINECRAFT_HUD_EDITOR_DOCK_WIDTH - missing_width)
                .min((width - margin * 2.0).max(minimum_width))
        };
        let panel_x = ((width - panel_width) * 0.5).max(compact_margin);
        let panel_height = website_tokens::MINECRAFT_HUD_EDITOR_DOCK_HEIGHT;
        let button_height = website_tokens::MINECRAFT_HUD_EDITOR_DOCK_BUTTON_HEIGHT;
        let top_y = margin;
        let bottom_y = (height - margin - panel_height).max(margin);
        let overlap_count = |y: f32, items: &[HudEditorItem]| {
            items
                .iter()
                .filter(|item| {
                    !item.removed
                        && item.bounds.x < panel_x + panel_width
                        && item.bounds.x + item.bounds.width > panel_x
                        && item.bounds.y < y + panel_height
                        && item.bounds.y + item.bounds.height > y
                })
                .count()
        };
        // Match the Java fallback's tie-break: prefer the bottom dock when both edges are equally clear.
        // This keeps the editor chrome in the same place on an empty HUD and avoids a renderer-dependent jump.
        let bar_y = if overlap_count(bottom_y, &self.items) <= overlap_count(top_y, &self.items) {
            bottom_y
        } else {
            top_y
        };
        self.tree.set_bounds(
            HUD_TOOLBAR_PANEL,
            Rect::new(panel_x, bar_y, panel_width, panel_height),
        );
        let mut x = panel_x + website_tokens::MINECRAFT_HUD_EDITOR_DOCK_CONTENT_INSET + mark_gap;
        let button_y = bar_y + (panel_height - button_height) * 0.5;
        let palette = self.tree.context().theme().colors;
        for (id, button_width) in present {
            self.tree
                .set_bounds(id, Rect::new(x, button_y, button_width, button_height));
            if id == HUD_TOOLBAR_SOCIAL || id == HUD_TOOLBAR_COSMETICS {
                if let Some(button) = self.tree.component_mut::<Button>(id) {
                    button.set_atlas_icon_color(palette.muted);
                    button.set_atlas_icon_hover_color(palette.text);
                }
            }
            x += button_width + gap;
        }

        for (index, item) in self.items.iter().enumerate() {
            let id = ComponentId(2000 + index as u64);
            if let Some(widget) = self.tree.component_mut::<HudWidget>(id) {
                widget.set_bounds(item.bounds);
                widget.set_enabled(item.enabled);
                widget.set_removed(item.removed);
                widget.set_locked(item.locked);
                let targets = self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(other, candidate)| {
                        *other != index && !candidate.removed && !candidate.moves_with(item)
                    })
                    .map(|(_, candidate)| candidate.bounds)
                    .collect::<Vec<_>>();
                widget.set_snap_targets(targets, 5.0);
                widget.set_companions(
                    self.items
                        .iter()
                        .enumerate()
                        .filter(|(other, candidate)| *other != index && candidate.moves_with(item))
                        .map(|(_, candidate)| candidate.bounds),
                );
            }
        }
        let hidden = Rect::new(-10000.0, -10000.0, 0.0, 0.0);
        let popup_w = 218.0_f32.min((width - 16.0).max(140.0));
        let on_left = self.settings_open && self.settings_left;
        let popup_x = if on_left {
            8.0
        } else {
            (width - popup_w - 8.0).max(8.0)
        };
        let mut popup_h = (height - 64.0).clamp(164.0, 284.0);
        let above_dock = bar_y - 8.0 - 54.0;
        if bar_y == bottom_y
            && panel_x + panel_width > popup_x
            && popup_x + popup_w > panel_x
            && above_dock >= 164.0
        {
            // Otherwise the panel would cover the Done button.
            popup_h = popup_h.min(above_dock);
        }
        let popup_y = 54.0_f32.min((height - popup_h - 8.0).max(8.0));
        if self.list_open {
            self.tree.set_bounds(
                HUD_LIST_PANEL,
                Rect::new(popup_x, popup_y, popup_w, popup_h),
            );
            self.tree.set_bounds(
                HUD_SEARCH,
                Rect::new(popup_x + 10.0, popup_y + 34.0, popup_w - 20.0, 28.0),
            );
            self.tree.set_bounds(
                HUD_LIST,
                Rect::new(
                    popup_x + 10.0,
                    popup_y + 68.0,
                    popup_w - 20.0,
                    (popup_h - 110.0).max(36.0),
                ),
            );
            let row = Rect::new(
                popup_x + 10.0,
                popup_y + popup_h - 34.0,
                popup_w - 20.0,
                26.0,
            );
            let half = (row.width - 6.0) * 0.5;
            let (restore, layouts, back) = if self.layouts_open {
                (hidden, hidden, row)
            } else {
                (
                    Rect::new(row.x, row.y, half, row.height),
                    Rect::new(row.x + half + 6.0, row.y, half, row.height),
                    hidden,
                )
            };
            self.tree.set_bounds(HUD_RESTORE, restore);
            self.tree.set_bounds(HUD_LAYOUTS, layouts);
            self.tree.set_bounds(HUD_LAYOUTS_BACK, back);
        } else {
            for id in [
                HUD_LIST_PANEL,
                HUD_SEARCH,
                HUD_LIST,
                HUD_RESTORE,
                HUD_LAYOUTS,
                HUD_LAYOUTS_BACK,
            ] {
                self.tree.set_bounds(id, hidden);
            }
        }
        let Some(index) = self
            .selected
            .filter(|i| *i < self.items.len() && !self.items[*i].removed)
        else {
            for id in [
                HUD_ACTION_CUSTOMIZE,
                HUD_ACTION_ENABLE,
                HUD_ACTION_LOCK,
                HUD_ACTION_LINK,
                HUD_ACTION_REMOVE,
                HUD_ACTION_PANEL,
                HUD_ACTION_CUSTOMIZE_TOOLTIP,
                HUD_ACTION_ENABLE_TOOLTIP,
                HUD_ACTION_LOCK_TOOLTIP,
                HUD_ACTION_LINK_TOOLTIP,
                HUD_ACTION_REMOVE_TOOLTIP,
                HUD_RESET_POSITION,
                HUD_RESET_OPTIONS,
                HUD_LOOK,
                HUD_LOOK_UNDO,
            ] {
                self.tree.set_bounds(id, hidden);
            }
            if !self.settings_open {
                self.tree.set_bounds(HUD_SETTINGS_PANEL, hidden);
                self.tree.set_bounds(HUD_SETTINGS_LIST, hidden);
                self.tree.set_bounds(HUD_SETTINGS_CONTROL, hidden);
            }
            self.resize_dialog
                .set_bounds(Rect::new(0.0, 0.0, width, height));
            return;
        };
        let item = &self.items[index];
        let toolbar_width = 85.0;
        let toolbar_height = 19.0;
        let obstacles = self
            .items
            .iter()
            .enumerate()
            .filter(|(other, candidate)| *other != index && !candidate.removed)
            .map(|(_, candidate)| candidate.bounds)
            .collect::<Vec<_>>();
        let name_height = self
            .tree
            .component::<HudWidget>(ComponentId(2000 + index as u64))
            .and_then(|widget| widget.name_top())
            .map_or(0.0, |top| item.bounds.y - top);
        let toolbar = hud_toolbar_bounds(
            item.bounds,
            name_height,
            toolbar_width,
            toolbar_height,
            width,
            height,
            &obstacles,
        );
        self.tree.set_bounds(HUD_ACTION_PANEL, toolbar);
        let action_ids = [
            HUD_ACTION_CUSTOMIZE,
            HUD_ACTION_ENABLE,
            HUD_ACTION_LOCK,
            HUD_ACTION_LINK,
            HUD_ACTION_REMOVE,
        ];
        let action_tooltips = [
            HUD_ACTION_CUSTOMIZE_TOOLTIP,
            HUD_ACTION_ENABLE_TOOLTIP,
            HUD_ACTION_LOCK_TOOLTIP,
            HUD_ACTION_LINK_TOOLTIP,
            HUD_ACTION_REMOVE_TOOLTIP,
        ];
        let linked = item.group != 0;
        let linkable = linked || !self.link_targets(index).is_empty();
        let colors = self.tree.context().theme().colors;
        for (slot, (id, tooltip_id)) in action_ids.into_iter().zip(action_tooltips).enumerate() {
            let bounds = Rect::new(
                toolbar.x + 4.0 + slot as f32 * 16.0,
                toolbar.y + 3.0,
                13.0,
                13.0,
            );
            self.tree.set_bounds(id, bounds);
            self.tree.set_bounds(tooltip_id, bounds);
            if let Some(button) = self.tree.component_mut::<Button>(id) {
                button.set_atlas_icon(match slot {
                    0 => ICON_SETTINGS,
                    1 if item.enabled => ICON_EYE,
                    1 => ICON_EYE_OFF,
                    2 => ICON_LOCK,
                    3 => ICON_LINK,
                    _ => ICON_DELETE,
                });
                let on = (slot == 2 && item.locked) || (slot == 3 && linked);
                button.set_atlas_icon_color(if on {
                    colors.primary
                } else if slot == 3 && !linkable {
                    colors.disabled
                } else {
                    colors.muted
                });
                button.set_atlas_icon_hover_color(if slot == 4 {
                    colors.danger
                } else if slot == 3 && !linkable {
                    colors.disabled
                } else if on {
                    colors.primary_hover
                } else {
                    colors.text
                });
                button.set_selected(on);
            }
        }
        if let Some(tooltip) = self.tree.component_mut::<Tooltip>(HUD_ACTION_LINK_TOOLTIP) {
            tooltip.set_text(if linked {
                "Unlink, so it moves on its own"
            } else if linkable {
                "Link to the widgets beside it"
            } else {
                "Place it beside another widget to link them"
            });
        }
        if let Some(menu) = self.tree.component_mut::<ContextMenu>(HUD_CONTEXT_MENU) {
            menu.set_option(
                4,
                if linked {
                    "Unlink"
                } else {
                    "Link to neighbours"
                },
            );
        }
        self.tree.set_bounds(HUD_RESET_POSITION, hidden);
        self.tree.set_bounds(HUD_RESET_OPTIONS, hidden);
        self.tree.set_bounds(HUD_LOOK, hidden);
        self.tree.set_bounds(HUD_LOOK_UNDO, hidden);

        if self.settings_open {
            self.tree.set_bounds(
                HUD_SETTINGS_PANEL,
                Rect::new(popup_x, popup_y, popup_w, popup_h),
            );
            self.tree.set_bounds(
                HUD_RESET_POSITION,
                Rect::new(
                    popup_x + 10.0,
                    popup_y + popup_h - 34.0,
                    (popup_w - 26.0) * 0.5,
                    26.0,
                ),
            );
            self.tree.set_bounds(
                HUD_RESET_OPTIONS,
                Rect::new(
                    popup_x + popup_w * 0.5 + 3.0,
                    popup_y + popup_h - 34.0,
                    (popup_w - 26.0) * 0.5,
                    26.0,
                ),
            );
            if self.settings_keys.iter().any(|key| key == "background") {
                self.tree.set_bounds(
                    if self.look_undo {
                        HUD_LOOK_UNDO
                    } else {
                        HUD_LOOK
                    },
                    Rect::new(
                        popup_x + popup_w - 82.0,
                        popup_y + (HUD_POPUP_HEADER - 18.0) * 0.5,
                        72.0,
                        18.0,
                    ),
                );
            }
            self.position_setting_control(popup_x, popup_y, popup_w, popup_h);
        } else {
            self.tree.set_bounds(HUD_SETTINGS_PANEL, hidden);
            self.tree.set_bounds(HUD_SETTINGS_LIST, hidden);
            self.tree.set_bounds(HUD_SETTINGS_CONTROL, hidden);
            self.tree.set_bounds(HUD_RESET_POSITION, hidden);
            self.tree.set_bounds(HUD_RESET_OPTIONS, hidden);
        }
        if self.settings_open {
            for id in [
                HUD_ACTION_CUSTOMIZE,
                HUD_ACTION_ENABLE,
                HUD_ACTION_LOCK,
                HUD_ACTION_LINK,
                HUD_ACTION_REMOVE,
                HUD_ACTION_PANEL,
                HUD_ACTION_CUSTOMIZE_TOOLTIP,
                HUD_ACTION_ENABLE_TOOLTIP,
                HUD_ACTION_LOCK_TOOLTIP,
                HUD_ACTION_LINK_TOOLTIP,
                HUD_ACTION_REMOVE_TOOLTIP,
            ] {
                self.tree.set_bounds(id, hidden);
            }
        }
        self.resize_dialog
            .set_bounds(Rect::new(0.0, 0.0, width, height));
    }

    /// Stacks the options, the control for the chosen one and the reset buttons, giving the options all the room that is left.
    fn position_setting_control(&mut self, popup_x: f32, popup_y: f32, popup_w: f32, popup_h: f32) {
        const LIST_TOP: f32 = 34.0;
        const RESET: f32 = 42.0;
        const ROW: f32 = 24.0;
        let is_color = self
            .setting_kinds
            .get(self.selected_setting)
            .is_some_and(|kind| kind == "COLOR");
        let room = popup_h - LIST_TOP - 8.0 - RESET;
        let control_h = if is_color {
            (room - ROW * 2.0).clamp(76.0, 104.0)
        } else {
            28.0
        };
        let rows = ((room - control_h) / ROW).floor().max(1.0);
        let shown = rows.min(self.settings_labels.len().max(1) as f32);
        let list_bounds = Rect::new(
            popup_x + 10.0,
            popup_y + LIST_TOP,
            popup_w - 20.0,
            shown * ROW,
        );
        if let Some(list) = self.tree.component_mut::<VirtualList>(HUD_SETTINGS_LIST) {
            // Only when the room changes, so scrolling the list by hand is not undone.
            if list.bounds() != list_bounds {
                list.set_bounds(list_bounds);
                list.set_selected(self.selected_setting);
            }
        }
        self.tree.set_bounds(
            HUD_SETTINGS_CONTROL,
            Rect::new(
                popup_x + 10.0,
                popup_y + LIST_TOP + shown * ROW + 8.0,
                popup_w - 20.0,
                control_h,
            ),
        );
    }

    /// While Alt is held, widgets follow the pointer exactly instead of snapping.
    fn set_free_placement(&mut self, free: bool) {
        for index in 0..self.items.len() {
            if let Some(widget) = self
                .tree
                .component_mut::<HudWidget>(ComponentId(2000 + index as u64))
            {
                widget.set_free_placement(free);
            }
        }
    }

    fn refresh_widget_list(&mut self) {
        let query = self.search.trim().to_lowercase();
        if self.layouts_open {
            self.visible_items.clear();
            self.visible_layouts = HUD_LAYOUT_CHOICES
                .into_iter()
                .chain(self.layout_undo.then_some(("Previous layout", "undo")))
                .filter(|(label, _)| label.to_lowercase().contains(&query))
                .collect();
            if let Some(list) = self.tree.component_mut::<VirtualList>(HUD_LIST) {
                list.set_action_items(
                    self.visible_layouts.iter().map(|(label, _)| *label),
                    self.visible_layouts
                        .iter()
                        .map(|(_, key)| Some(if *key == "undo" { "Undo" } else { "Use" }.into())),
                );
                self.last_list_action = list.action_activations();
                self.last_list_selection = list.selected_index();
            }
            return;
        }
        self.visible_items = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                query.is_empty()
                    || item.label.to_lowercase().contains(&query)
                    || item.id.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        let labels = self
            .visible_items
            .iter()
            .map(|i| {
                let item = &self.items[*i];
                format!(
                    "{}{}",
                    item.label,
                    if !item.enabled && !item.removed {
                        " · Off"
                    } else {
                        ""
                    }
                )
            })
            .collect::<Vec<_>>();
        let actions = self
            .visible_items
            .iter()
            .map(|index| {
                Some(if self.items[*index].removed {
                    "Add".to_owned()
                } else {
                    "Remove".to_owned()
                })
            })
            .collect::<Vec<_>>();
        if let Some(list) = self.tree.component_mut::<VirtualList>(HUD_LIST) {
            list.set_action_items(labels, actions);
            self.last_list_action = list.action_activations();
            // Filtering must not change which widget is being edited, so follow it instead of selecting the first match.
            let row = self
                .selected
                .and_then(|index| self.visible_items.iter().position(|item| *item == index));
            list.set_selected(row.unwrap_or(0));
            self.last_list_selection = list.selected_index();
        }
    }

    fn sync_selection(&mut self) {
        let selected = self.selected.and_then(|index| self.items.get(index));
        for (index, item) in self.items.iter().enumerate() {
            if let Some(widget) = self
                .tree
                .component_mut::<HudWidget>(ComponentId(2000 + index as u64))
            {
                widget.set_selected(self.selected == Some(index));
                widget.set_companion_selected(selected.is_some_and(|other| other.moves_with(item)));
            }
        }
    }

    /// The widgets this one would be linked to: whatever it was placed beside.
    fn link_targets(&self, index: usize) -> Vec<usize> {
        let item = &self.items[index];
        self.items
            .iter()
            .enumerate()
            .filter(|(other, candidate)| {
                *other != index && !candidate.removed && hud_beside(item.bounds, candidate.bounds)
            })
            .map(|(other, _)| other)
            .collect()
    }

    /// The widget itself and everything it moves with.
    fn linked_with(&self, index: usize) -> Vec<usize> {
        (0..self.items.len())
            .filter(|other| *other == index || self.items[*other].moves_with(&self.items[index]))
            .collect()
    }

    fn confirm(
        &mut self,
        index: usize,
        event: &'static str,
        title: &str,
        question: String,
        action: &str,
    ) {
        self.pending_confirm = Some((index, event));
        self.resize_dialog.set_content(title, question);
        self.resize_dialog.set_actions(action, "Cancel");
        self.resize_dialog.open(self.tree.context());
    }

    fn answer_confirm(&mut self) {
        match self.resize_dialog.take_result() {
            Some(DialogAction::Confirmed) => {
                if let Some((index, event)) = self.pending_confirm.take() {
                    self.pending.push_back(format!("{event}\t{index}"));
                    if event == "look" {
                        self.look_undo = true;
                        let viewport = self.tree.context().viewport();
                        self.layout(viewport.width, viewport.height);
                    }
                }
            }
            Some(_) => self.pending_confirm = None,
            None if !self.resize_dialog.is_open() => self.pending_confirm = None,
            None => {}
        }
    }

    /// Keeps the options off the widget they change. Decided when they open, so that dragging does not move the panel.
    fn choose_settings_side(&mut self) {
        let middle = self.tree.context().viewport().width * 0.5;
        self.settings_left = self
            .selected
            .and_then(|index| self.items.get(index))
            .is_some_and(|item| item.bounds.x + item.bounds.width * 0.5 > middle);
    }

    fn open_settings(&mut self) {
        self.settings_open = true;
        self.list_open = false;
        self.choose_settings_side();
        if let Some(index) = self.selected {
            self.pending.push_back(format!("select\t{index}"));
        }
    }

    fn set_settings(&mut self, rows: Vec<HudSetting>) {
        let previous_key = self.settings_keys.get(self.selected_setting).cloned();
        self.settings_labels = rows.iter().map(|s| s.label.clone()).collect();
        self.settings_keys = rows.iter().map(|s| s.key.clone()).collect();
        self.setting_values = rows.iter().map(|s| s.value.clone()).collect();
        self.setting_defaults = rows.iter().map(|s| s.default.clone()).collect();
        self.setting_kinds = rows.iter().map(|s| s.kind.clone()).collect();
        self.setting_choices = rows.iter().map(|s| s.choices.clone()).collect();
        self.setting_ranges = rows.iter().map(|s| (s.min, s.max, s.step)).collect();
        self.setting_active = rows.iter().map(|s| s.active).collect();
        self.setting_units = rows.iter().map(|s| s.unit.clone()).collect();
        self.selected_setting = self.selected_setting.min(rows.len().saturating_sub(1));
        if let Some(list) = self.tree.component_mut::<VirtualList>(HUD_SETTINGS_LIST) {
            list.set_value_items(rows.iter().map(|s| (s.label.clone(), s.row_value())));
            list.set_selected(self.selected_setting);
        }
        let next_key = self.settings_keys.get(self.selected_setting).cloned();
        if previous_key == next_key && next_key.is_some() {
            let i = self.selected_setting;
            let value = self.setting_values[i].clone();
            let active = self.setting_active[i];
            match self.setting_kinds[i].as_str() {
                "TOGGLE" => {
                    if let Some(control) = self.tree.component_mut::<Switch>(HUD_SETTINGS_CONTROL) {
                        control.set_checked(value.eq_ignore_ascii_case("true"));
                        control.set_disabled(!active);
                        self.last_setting_value = Some(value);
                        return;
                    }
                }
                "CHOICE" => {
                    if let Some(control) = self.tree.component_mut::<Dropdown>(HUD_SETTINGS_CONTROL)
                    {
                        let at = self.setting_choices[i]
                            .iter()
                            .position(|choice| choice == &value)
                            .unwrap_or(0);
                        control.set_selected(at);
                        control.set_disabled(!active);
                        self.last_setting_value = Some(value);
                        return;
                    }
                }
                "SLIDER" => {
                    if let Some(control) = self.tree.component_mut::<Slider>(HUD_SETTINGS_CONTROL) {
                        control.set_value(value.parse::<f32>().unwrap_or(self.setting_ranges[i].0));
                        control.set_disabled(!active);
                        self.last_setting_value = Some(value);
                        return;
                    }
                }
                "COLOR" => {
                    if let Some(control) =
                        self.tree.component_mut::<ColorPicker>(HUD_SETTINGS_CONTROL)
                    {
                        control.set_color(parse_maple_color(&value));
                        control.set_disabled(!active);
                        self.last_setting_value = Some(value);
                        return;
                    }
                }
                _ => {}
            }
        }
        if self
            .tree
            .component::<Switch>(HUD_SETTINGS_CONTROL)
            .is_some()
            || self
                .tree
                .component::<Dropdown>(HUD_SETTINGS_CONTROL)
                .is_some()
            || self
                .tree
                .component::<Slider>(HUD_SETTINGS_CONTROL)
                .is_some()
            || self
                .tree
                .component::<ColorPicker>(HUD_SETTINGS_CONTROL)
                .is_some()
        {
            self.tree.remove(HUD_SETTINGS_CONTROL);
        }
        if self.settings_labels.is_empty() {
            self.last_setting_value = None;
            return;
        }
        let i = self.selected_setting;
        let value = self.setting_values[i].clone();
        let label = self.settings_labels[i].clone();
        let kind = self.setting_kinds[i].clone();
        match kind.as_str() {
            "TOGGLE" => {
                let mut control = Switch::new(HUD_SETTINGS_CONTROL, label.clone());
                control.set_checked(value.eq_ignore_ascii_case("true"));
                control.set_disabled(!self.setting_active[i]);
                self.add(control);
            }
            "CHOICE" => {
                let choices = self.setting_choices[i].clone();
                let mut control =
                    Dropdown::new(HUD_SETTINGS_CONTROL, choices.iter().map(String::as_str));
                if let Some(at) = choices.iter().position(|choice| choice == &value) {
                    control.set_selected(at);
                }
                control.set_disabled(!self.setting_active[i]);
                self.add(control);
            }
            "SLIDER" => {
                let (minimum, maximum, step) = self.setting_ranges[i];
                let number = value.parse::<f32>().unwrap_or(minimum);
                let mut control =
                    Slider::new(HUD_SETTINGS_CONTROL, label, minimum, maximum, number)
                        .with_step(step)
                        .with_unit(self.setting_units[i].clone())
                        .with_size(ComponentSize::Compact);
                control.set_disabled(!self.setting_active[i]);
                self.add(control);
            }
            "COLOR" => {
                let color = parse_maple_color(&value);
                let mut control = ColorPicker::new(HUD_SETTINGS_CONTROL, color).opaque();
                control.set_disabled(!self.setting_active[i]);
                self.add(control);
            }
            _ => {
                self.last_setting_value = None;
                return;
            }
        }
        self.last_setting_value = Some(value);
        // Also while the panel is closed: a new control starts at the screen's corner until it is placed.
        let viewport = self.tree.context().viewport();
        self.layout(viewport.width, viewport.height);
    }

    fn setting_value(&self) -> Option<String> {
        match self.setting_kinds.get(self.selected_setting)?.as_str() {
            "TOGGLE" => self
                .tree
                .component::<Switch>(HUD_SETTINGS_CONTROL)
                .map(|control| control.checked().to_string()),
            "CHOICE" => self
                .tree
                .component::<Dropdown>(HUD_SETTINGS_CONTROL)
                .and_then(|control| control.selected().map(str::to_owned)),
            "SLIDER" => self
                .tree
                .component::<Slider>(HUD_SETTINGS_CONTROL)
                .map(|control| {
                    let (min, max, step) = self.setting_ranges[self.selected_setting];
                    let value = control.value();
                    quantize(value, min, max, step)
                }),
            "COLOR" => self
                .tree
                .component::<ColorPicker>(HUD_SETTINGS_CONTROL)
                .map(|control| opaque_hex(control.color())),
            _ => None,
        }
    }

    fn sync_settings_after_input(&mut self) {
        let Some(value) = self.setting_value() else {
            return;
        };
        let Some(previous) = self.last_setting_value.as_ref() else {
            self.last_setting_value = Some(value);
            return;
        };
        if *previous != value {
            self.last_setting_value = Some(value.clone());
            // The changed look can be given to all again, which matters more than going back.
            self.look_undo = false;
            if let Some(key) = self.settings_keys.get(self.selected_setting) {
                self.pending.push_back(format!(
                    "setting\t{}\t{}",
                    key.replace('\t', " "),
                    value.replace('\t', " ")
                ));
            }
        }
    }

    fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.tree.dispatch(UiEvent::Resize {
            width,
            height,
            scale_factor: scale,
        });
        self.layout(width, height);
    }

    fn frame(&mut self, delta: f32) {
        self.tree.dispatch(UiEvent::Frame {
            delta_seconds: delta,
        });
        self.resize_dialog.handle_event(
            UiEvent::Frame {
                delta_seconds: delta,
            },
            self.tree.context(),
        );
        self.answer_confirm();
    }

    /// Every widget hears about the pointer, also those behind an open panel.
    fn keep_hover_off_covered_widgets(&mut self, pointer: Point) {
        let covered = [HUD_LIST_PANEL, HUD_SETTINGS_PANEL, HUD_TOOLBAR_PANEL]
            .into_iter()
            .filter_map(|id| self.tree.component::<Panel>(id))
            .any(|panel| panel.bounds().contains(pointer));
        if !covered {
            return;
        }
        for index in 0..self.items.len() {
            let id = ComponentId(2000 + index as u64);
            if let Some(widget) = self.tree.component_mut::<HudWidget>(id) {
                widget.clear_hover();
            }
        }
    }

    fn render(&mut self, mouse_x: f32, mouse_y: f32) -> Vec<u8> {
        self.tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(mouse_x, mouse_y),
        });
        self.keep_hover_off_covered_widgets(Point::new(mouse_x, mouse_y));
        self.commands.clear();
        self.tree.paint(&mut self.commands);
        if self.resize_dialog.is_open() {
            self.resize_dialog
                .paint(&mut self.commands, self.tree.context());
        }
        self.commands.encode()
    }

    fn mouse(&mut self, x: f32, y: f32, button: u8, pressed: bool) -> bool {
        if self.resize_dialog.is_open() {
            self.resize_dialog.handle_event(
                if pressed {
                    UiEvent::PointerDown {
                        position: Point::new(x, y),
                        button,
                    }
                } else {
                    UiEvent::PointerUp {
                        position: Point::new(x, y),
                        button,
                    }
                },
                self.tree.context(),
            );
            self.answer_confirm();
            return true;
        }
        let point = Point::new(x, y);
        if !pressed && button == 0 {
            if let Some(index) = self.manual_pointer_capture.take() {
                let context = self.tree.context().clone();
                let handled = self
                    .tree
                    .component_mut::<HudWidget>(ComponentId(2000 + index as u64))
                    .is_some_and(|widget| {
                        widget.handle_event(
                            UiEvent::PointerUp {
                                position: point,
                                button,
                            },
                            &context,
                        )
                    });
                self.after_input(handled);
                return handled;
            }
        }
        if pressed && button == 1 && !self.list_open && !self.settings_open {
            if let Some(index) = self
                .items
                .iter()
                .enumerate()
                .rev()
                .find(|(_, item)| !item.removed && item.bounds.contains(point))
                .map(|(i, _)| i)
            {
                if self.selected != Some(index) {
                    self.pending.push_back(format!("select\t{index}"));
                }
                self.selected = Some(index);
                self.sync_selection();
                let viewport = self.tree.context().viewport();
                if let Some(menu) = self.tree.component_mut::<ContextMenu>(HUD_CONTEXT_MENU) {
                    menu.set_bounds(Rect::new(
                        x.clamp(2.0, (viewport.width - 156.0).max(2.0)),
                        y.clamp(2.0, (viewport.height - 10.0).max(2.0)),
                        150.0,
                        1.0,
                    ));
                }
                let handled = self.tree.dispatch(UiEvent::PointerDown {
                    position: point,
                    button,
                });
                // Escape, the arrow keys and Enter belong to the menu while it is open.
                self.tree.focus_component(HUD_CONTEXT_MENU);
                self.layout(viewport.width, viewport.height);
                self.after_input(handled);
                return true;
            }
        }
        let handled = self.tree.dispatch(if pressed {
            UiEvent::PointerDown {
                position: point,
                button,
            }
        } else {
            UiEvent::PointerUp {
                position: point,
                button,
            }
        });
        if pressed && button == 0 && self.list_open {
            let in_list = self
                .tree
                .component::<VirtualList>(HUD_LIST)
                .is_some_and(|list| list.bounds().contains(point));
            if in_list {
                // A click selects its row even when that row was already highlighted.
                self.last_list_selection = None;
            }
        }
        let handled = if pressed && button == 0 && !handled {
            let index = self
                .items
                .iter()
                .enumerate()
                .rev()
                .find(|(_, item)| !item.removed && item.bounds.contains(point))
                .map(|(index, _)| index);
            if let Some(index) = index {
                if self.selected != Some(index) {
                    self.pending.push_back(format!("select\t{index}"));
                }
                self.selected = Some(index);
                self.sync_selection();
                let viewport = self.tree.context().viewport();
                self.layout(viewport.width, viewport.height);
                let id = ComponentId(2000 + index as u64);
                self.tree.focus_component(id);
                let context = self.tree.context().clone();
                let captured = self
                    .tree
                    .component_mut::<HudWidget>(id)
                    .is_some_and(|widget| {
                        widget.handle_event(
                            UiEvent::PointerDown {
                                position: point,
                                button,
                            },
                            &context,
                        )
                    });
                if captured {
                    self.manual_pointer_capture = Some(index);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            handled
        };
        if pressed && !handled && !self.list_open && !self.settings_open {
            // Between two of its buttons the toolbar still belongs to the widget.
            let on_toolbar = self
                .tree
                .component::<Panel>(HUD_ACTION_PANEL)
                .is_some_and(|panel| panel.bounds().contains(point));
            if !on_toolbar {
                self.selected = None;
                self.sync_selection();
                let viewport = self.tree.context().viewport();
                self.layout(viewport.width, viewport.height);
            }
        }
        self.after_input(handled);
        handled
    }

    fn pointer_move(&mut self, x: f32, y: f32) {
        self.tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(x, y),
        });
        self.after_input(true);
    }

    fn scroll(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32) -> bool {
        let handled = self.tree.dispatch(UiEvent::Scroll {
            position: Point::new(x, y),
            delta_x,
            delta_y,
        });
        self.after_input(handled);
        handled
    }

    fn key(&mut self, key: u32, pressed: bool, modifiers: Modifiers) -> bool {
        // Also ends when another key shows Alt is up, because switching windows can swallow the release.
        self.set_free_placement(match key {
            KEY_LEFT_ALT | KEY_RIGHT_ALT => pressed,
            _ => modifiers.alt,
        });
        if self.resize_dialog.is_open() {
            self.resize_dialog.handle_event(
                if pressed {
                    UiEvent::KeyDown {
                        key: map_key(key),
                        shift: modifiers.shift,
                    }
                } else {
                    UiEvent::KeyUp { key: map_key(key) }
                },
                self.tree.context(),
            );
            self.answer_confirm();
            return true;
        }
        let mapped = map_key(key);
        if pressed && (modifiers.control || modifiers.meta) && key == 70 {
            self.list_open = true;
            self.layouts_open = false;
            self.settings_open = false;
            self.refresh_widget_list();
            self.layout(
                self.tree.context().viewport().width,
                self.tree.context().viewport().height,
            );
            self.tree.focus_component(HUD_SEARCH);
            return true;
        }
        if self
            .tree
            .component::<ContextMenu>(HUD_CONTEXT_MENU)
            .is_some_and(ContextMenu::is_open)
        {
            let handled = self.tree.dispatch(if pressed {
                UiEvent::KeyDownWithModifiers {
                    key: mapped,
                    modifiers,
                }
            } else {
                UiEvent::KeyUp { key: mapped }
            });
            self.after_input(handled);
            let closed = self
                .tree
                .component::<ContextMenu>(HUD_CONTEXT_MENU)
                .is_some_and(|menu| !menu.is_open());
            if let Some(index) = self.selected.filter(|_| closed && !self.settings_open) {
                self.tree.focus_component(ComponentId(2000 + index as u64));
            }
            return true;
        }
        if pressed && mapped == Key::Escape {
            // An open list of choices closes before the panel it belongs to.
            if self
                .tree
                .component::<Dropdown>(HUD_SETTINGS_CONTROL)
                .is_some_and(Dropdown::is_open)
            {
                return self.tree.dispatch(UiEvent::KeyDown {
                    key: Key::Escape,
                    shift: false,
                });
            }
            if self.settings_open {
                self.settings_open = false;
                self.layout(
                    self.tree.context().viewport().width,
                    self.tree.context().viewport().height,
                );
                return true;
            }
            if self.list_open {
                self.list_open = false;
                self.layout(
                    self.tree.context().viewport().width,
                    self.tree.context().viewport().height,
                );
                return true;
            }
            if self.selected.is_some() {
                self.selected = None;
                self.sync_selection();
                self.layout(
                    self.tree.context().viewport().width,
                    self.tree.context().viewport().height,
                );
                return true;
            }
        }
        if pressed && mapped == Key::Delete && !self.settings_open && !self.list_open {
            if let Some(index) = self.selected {
                self.items[index].removed = true;
                self.pending.push_back(format!("removed\t{index}\ttrue"));
                self.selected = None;
                self.sync_selection();
                self.layout(
                    self.tree.context().viewport().width,
                    self.tree.context().viewport().height,
                );
                return true;
            }
        }
        let handled = self.tree.dispatch(if pressed {
            UiEvent::KeyDownWithModifiers {
                key: mapped,
                modifiers,
            }
        } else {
            UiEvent::KeyUp { key: mapped }
        });
        self.after_input(handled);
        handled
    }

    fn text(&mut self, text: String) -> bool {
        let handled = self.tree.dispatch(UiEvent::TextInput { text });
        if let Some(search) = self.tree.component::<SearchField>(HUD_SEARCH) {
            let next = search.value().to_owned();
            if next != self.search {
                self.search = next;
                self.refresh_widget_list();
            }
        }
        self.after_input(handled);
        handled
    }

    fn after_input(&mut self, _handled: bool) {
        let mut fired = Vec::new();
        for id in [
            HUD_TOOLBAR_SETTINGS,
            HUD_TOOLBAR_WIDGETS,
            HUD_TOOLBAR_SOCIAL,
            HUD_TOOLBAR_COSMETICS,
            HUD_TOOLBAR_DONE,
            HUD_ACTION_CUSTOMIZE,
            HUD_ACTION_ENABLE,
            HUD_ACTION_LOCK,
            HUD_ACTION_LINK,
            HUD_ACTION_REMOVE,
            HUD_RESTORE,
            HUD_LAYOUTS,
            HUD_LAYOUTS_BACK,
            HUD_RESET_POSITION,
            HUD_RESET_OPTIONS,
            HUD_LOOK,
            HUD_LOOK_UNDO,
        ] {
            let count = self
                .tree
                .component::<Button>(id)
                .map_or(0, Button::activation_count);
            let previous = self.activations.get(&id).copied().unwrap_or(0);
            if count > previous {
                self.activations.insert(id, count);
                fired.push(id);
            }
        }
        for id in fired {
            self.activate(id);
        }

        let (context_activation, context_selection) = self
            .tree
            .component::<ContextMenu>(HUD_CONTEXT_MENU)
            .map_or((0, 0), |menu| {
                (menu.activation_count(), menu.selected_index())
            });
        if context_activation > self.context_activation {
            self.context_activation = context_activation;
            match context_selection {
                0 => {
                    if let Some(index) = self.selected {
                        self.items[index].enabled = !self.items[index].enabled;
                        self.pending
                            .push_back(format!("enabled\t{index}\t{}", self.items[index].enabled));
                        self.layout(
                            self.tree.context().viewport().width,
                            self.tree.context().viewport().height,
                        );
                    }
                }
                1 => self.activate(HUD_ACTION_REMOVE),
                2 => self.activate(HUD_ACTION_CUSTOMIZE),
                3 => self.activate(HUD_ACTION_LOCK),
                4 => self.activate(HUD_ACTION_LINK),
                _ => {}
            }
        }

        if let Some(search) = self.tree.component::<SearchField>(HUD_SEARCH) {
            let next = search.value().to_owned();
            if next != self.search {
                self.search = next;
                self.refresh_widget_list();
            }
        }
        if self.list_open {
            if let Some(list) = self.tree.component::<VirtualList>(HUD_LIST) {
                let selection = list.selected_index();
                if selection != self.last_list_selection {
                    self.last_list_selection = selection;
                    if let Some(index) =
                        selection.and_then(|at| self.visible_items.get(at).copied())
                    {
                        self.select_item(index);
                    }
                }
            }
            let (action_count, selected_index) = self
                .tree
                .component::<VirtualList>(HUD_LIST)
                .map_or((0, None), |list| {
                    (list.action_activations(), list.selected_index())
                });
            if action_count > self.last_list_action {
                self.last_list_action = action_count;
                if self.layouts_open {
                    if let Some((_, key)) =
                        selected_index.and_then(|at| self.visible_layouts.get(at).copied())
                    {
                        self.use_layout(key);
                    }
                } else if let Some(index) =
                    selected_index.and_then(|at| self.visible_items.get(at).copied())
                {
                    self.select_item(index);
                    self.activate(HUD_RESTORE);
                }
            }
        }
        if self.settings_open {
            if let Some(list) = self.tree.component::<VirtualList>(HUD_SETTINGS_LIST) {
                let selection = list.selected_index().unwrap_or(0);
                if selection != self.selected_setting && selection < self.settings_labels.len() {
                    self.selected_setting = selection;
                    self.set_settings(self.current_settings());
                }
            }
            self.sync_settings_after_input();
        }

        let mut newly_selected = None;
        let mut changed_bounds = Vec::new();
        for index in 0..self.items.len() {
            let id = ComponentId(2000 + index as u64);
            if let Some(widget) = self.tree.component::<HudWidget>(id) {
                if widget.selected() && self.selected != Some(index) {
                    newly_selected = Some(index);
                }
                let bounds = widget.bounds();
                if bounds != self.last_bounds[index] {
                    changed_bounds.push((index, bounds));
                }
            }
        }
        if let Some(index) = newly_selected {
            self.select_item(index);
        }
        for (index, bounds) in changed_bounds {
            let before = self.last_bounds[index];
            let (dx, dy) = (bounds.x - before.x, bounds.y - before.y);
            self.moved(index, bounds);
            let resizing = self
                .tree
                .component::<HudWidget>(ComponentId(2000 + index as u64))
                .is_some_and(HudWidget::resizing);
            if resizing || (dx == 0.0 && dy == 0.0) {
                continue;
            }
            for other in self.linked_with(index) {
                if other == index {
                    continue;
                }
                let mut bounds = self.items[other].bounds;
                bounds.x += dx;
                bounds.y += dy;
                self.tree
                    .set_bounds(ComponentId(2000 + other as u64), bounds);
                self.moved(other, bounds);
            }
        }
    }

    fn moved(&mut self, index: usize, bounds: Rect) {
        self.last_bounds[index] = bounds;
        self.items[index].bounds = bounds;
        self.pending.push_back(format!(
            "move\t{index}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
            bounds.x, bounds.y, bounds.width, bounds.height
        ));
    }

    /// Asks the host for a layout. It answers by synchronizing every widget.
    fn use_layout(&mut self, key: &str) {
        self.pending.push_back(format!("layout\t{key}"));
        self.layout_undo = key != "undo";
        self.selected = None;
        self.sync_selection();
        self.refresh_widget_list();
        let viewport = self.tree.context().viewport();
        self.layout(viewport.width, viewport.height);
    }

    fn activate(&mut self, id: ComponentId) {
        match id {
            HUD_TOOLBAR_SETTINGS => self.pending.push_back("navigate\tsettings".into()),
            HUD_TOOLBAR_WIDGETS => {
                self.list_open = !self.list_open;
                self.layouts_open = false;
                self.settings_open = false;
                if self.list_open {
                    self.refresh_widget_list();
                }
                let viewport = self.tree.context().viewport();
                self.layout(viewport.width, viewport.height);
            }
            HUD_LAYOUTS | HUD_LAYOUTS_BACK => {
                self.layouts_open = id == HUD_LAYOUTS;
                // A filter typed for one list would hide most of the other.
                self.search.clear();
                if let Some(search) = self.tree.component_mut::<SearchField>(HUD_SEARCH) {
                    search.set_value("");
                }
                self.refresh_widget_list();
                let viewport = self.tree.context().viewport();
                self.layout(viewport.width, viewport.height);
            }
            HUD_TOOLBAR_SOCIAL => self.pending.push_back("navigate\tsocial".into()),
            HUD_TOOLBAR_COSMETICS => self.pending.push_back("navigate\tcosmetics".into()),
            HUD_TOOLBAR_DONE => self.pending.push_back("navigate\tdone".into()),
            HUD_ACTION_CUSTOMIZE => self.open_settings(),
            HUD_ACTION_ENABLE => {
                if let Some(index) = self.selected {
                    self.items[index].enabled = !self.items[index].enabled;
                    self.pending
                        .push_back(format!("enabled\t{index}\t{}", self.items[index].enabled));
                    self.layout(
                        self.tree.context().viewport().width,
                        self.tree.context().viewport().height,
                    );
                }
            }
            HUD_ACTION_LOCK => {
                if let Some(index) = self.selected {
                    let locked = !self.items[index].locked;
                    for item in self.linked_with(index) {
                        self.items[item].locked = locked;
                        self.pending.push_back(format!("locked\t{item}\t{locked}"));
                    }
                    self.layout(
                        self.tree.context().viewport().width,
                        self.tree.context().viewport().height,
                    );
                }
            }
            HUD_ACTION_REMOVE => {
                if let Some(index) = self.selected {
                    self.items[index].removed = true;
                    self.pending.push_back(format!("removed\t{index}\ttrue"));
                    self.selected = None;
                    self.sync_selection();
                    self.layout(
                        self.tree.context().viewport().width,
                        self.tree.context().viewport().height,
                    );
                }
            }
            HUD_RESTORE => {
                if let Some(index) = self.selected {
                    if self.items[index].removed {
                        self.items[index].removed = false;
                        self.items[index].enabled = true;
                        self.pending.push_back(format!("restore\t{index}"));
                    } else {
                        self.items[index].removed = true;
                        self.pending.push_back(format!("removed\t{index}\ttrue"));
                    }
                    self.list_open = false;
                    self.selected = self
                        .selected
                        .filter(|selected| !self.items[*selected].removed);
                    self.sync_selection();
                    self.layout(
                        self.tree.context().viewport().width,
                        self.tree.context().viewport().height,
                    );
                }
            }
            HUD_ACTION_LINK => {
                // The host decides who ends up in which group and synchronizes every widget.
                if let Some(index) = self.selected {
                    if self.items[index].group != 0 {
                        self.pending.push_back(format!("unlink\t{index}"));
                    } else {
                        let targets = self.link_targets(index);
                        if !targets.is_empty() {
                            let list: Vec<_> = targets.iter().map(usize::to_string).collect();
                            self.pending
                                .push_back(format!("link\t{index}\t{}", list.join("\t")));
                        }
                    }
                }
            }
            HUD_RESET_POSITION => {
                if let Some(index) = self.selected {
                    let question = format!(
                        "Move {} back to its default position?",
                        self.items[index].label
                    );
                    self.confirm(
                        index,
                        "reset-position",
                        "Reset HUD position",
                        question,
                        "Reset position",
                    );
                }
            }
            HUD_RESET_OPTIONS => {
                if let Some(index) = self.selected {
                    let question = format!(
                        "Restore the default options for {}?",
                        self.items[index].label
                    );
                    self.confirm(index, "reset-options", "Reset Options", question, "Reset");
                }
            }
            HUD_LOOK => {
                if let Some(index) = self.selected {
                    let question = format!(
                        "Give every widget the background, border and text colours of {}? Sizes and places stay.",
                        self.items[index].label
                    );
                    self.confirm(index, "look", "Apply to all widgets", question, "Apply");
                }
            }
            HUD_LOOK_UNDO => {
                self.look_undo = false;
                self.pending.push_back("look-undo".into());
            }
            _ => {}
        }
        if self.settings_open {
            self.layout(
                self.tree.context().viewport().width,
                self.tree.context().viewport().height,
            );
        }
    }

    fn select_item(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        self.selected = Some(index);
        self.pending.push_back(format!("select\t{index}"));
        self.sync_selection();
        // While a panel is open its search box or list keeps the keyboard.
        if !self.items[index].removed && !self.list_open && !self.settings_open {
            self.tree.focus_component(ComponentId(2000 + index as u64));
        }
        self.layout(
            self.tree.context().viewport().width,
            self.tree.context().viewport().height,
        );
    }

    fn current_settings(&self) -> Vec<HudSetting> {
        self.settings_keys
            .iter()
            .enumerate()
            .map(|(i, key)| HudSetting {
                key: key.clone(),
                label: self.settings_labels[i].clone(),
                kind: self.setting_kinds[i].clone(),
                value: self.setting_values[i].clone(),
                default: self.setting_defaults[i].clone(),
                choices: self.setting_choices[i].clone(),
                min: self.setting_ranges[i].0,
                max: self.setting_ranges[i].1,
                step: self.setting_ranges[i].2,
                active: self.setting_active[i],
                unit: self.setting_units[i].clone(),
                // The editor does not show these.
                hint: String::new(),
                group: String::new(),
            })
            .collect()
    }

    fn sync_widget(&mut self, index: usize, bounds: Rect, state: i32) {
        if index >= self.items.len() {
            return;
        }
        self.items[index] = HudEditorItem {
            bounds,
            ..self.items[index].clone()
        }
        .with_state(state);
        self.last_bounds[index] = bounds;
        self.layout(
            self.tree.context().viewport().width,
            self.tree.context().viewport().height,
        );
        self.sync_selection();
    }

    fn poll(&mut self) -> Option<String> {
        self.pending.pop_front()
    }
}

const KEY_LEFT_ALT: u32 = 342;
const KEY_RIGHT_ALT: u32 = 346;

/// A slider value in the host's whole steps.
fn quantize(value: f32, min: f32, max: f32, step: f32) -> String {
    let quantized = if step > 0.0 {
        min + ((value - min) / step).round() * step
    } else {
        value
    };
    if max - min <= 10000.0 {
        quantized.round().to_string()
    } else {
        quantized.to_string()
    }
}

/// Strings per option in the host's flat arrays.
const SETTING_STRINGS: usize = 12;

#[derive(Clone)]
struct HudSetting {
    key: String,
    label: String,
    hint: String,
    group: String,
    kind: String,
    value: String,
    default: String,
    choices: Vec<String>,
    min: f32,
    max: f32,
    step: f32,
    active: bool,
    unit: String,
}

impl HudSetting {
    fn parse(strings: &[String], ranges: &[i32]) -> Vec<Self> {
        strings
            .chunks_exact(SETTING_STRINGS)
            .enumerate()
            .map(|(index, fields)| {
                let range = |at: usize, missing: i32| {
                    ranges.get(index * 3 + at).copied().unwrap_or(missing)
                };
                Self {
                    key: fields[0].clone(),
                    label: fields[1].clone(),
                    kind: fields[2].clone(),
                    value: fields[3].clone(),
                    default: fields[4].clone(),
                    hint: fields[5].clone(),
                    unit: fields[6].clone(),
                    choices: fields[9]
                        .split('\u{1f}')
                        .filter(|choice| !choice.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    active: fields[10] == "true",
                    group: fields[11].clone(),
                    min: range(0, 0) as f32,
                    max: range(1, 100) as f32,
                    step: range(2, 1).max(1) as f32,
                }
            })
            .collect()
    }

    /// The pictures of a "THEME" option. The host sends background, surface, text and accent of each choice, as 32 hexadecimal
    /// digits, where other options have their unit.
    fn themes(&self) -> Vec<ThemePreview> {
        let color = |colors: &str, at: usize| {
            let digits = colors.get(at * 8..at * 8 + 8).unwrap_or("");
            maple_ui_core::Color(0xFF00_0000 | u32::from_str_radix(digits, 16).unwrap_or(0))
        };
        self.choices
            .iter()
            .zip(self.unit.split('\u{1f}').chain(std::iter::repeat("")))
            .map(|(name, colors)| ThemePreview {
                name: name.clone(),
                background: color(colors, 0),
                surface: color(colors, 1),
                text: color(colors, 2),
                accent: color(colors, 3),
            })
            .collect()
    }

    fn row_value(&self) -> RowValue {
        let content = match self.kind.as_str() {
            "TOGGLE" if self.value.eq_ignore_ascii_case("true") => RowContent::Text("On".into()),
            "TOGGLE" => RowContent::Text("Off".into()),
            "COLOR" => RowContent::Swatch(parse_maple_color(&self.value)),
            "SLIDER" => RowContent::Text(format!("{}{}", self.value, self.unit)),
            _ => RowContent::Text(self.value.clone()),
        };
        RowValue {
            content,
            active: self.active,
        }
    }
}

fn hud_rect_overlap(a: Rect, b: Rect) -> f32 {
    ((a.x + a.width).min(b.x + b.width) - a.x.max(b.x)).max(0.0)
        * ((a.y + a.height).min(b.y + b.height) - a.y.max(b.y)).max(0.0)
}

/// Mirrors the Minecraft adapter's compact selection toolbar placement order and collision scoring.
/// `name_height` is the space above the widget that its name takes.
fn hud_toolbar_bounds(
    widget: Rect,
    name_height: f32,
    toolbar_width: f32,
    toolbar_height: f32,
    screen_width: f32,
    screen_height: f32,
    obstacles: &[Rect],
) -> Rect {
    let gap = 6.0;
    let center_x = widget.x + (widget.width - toolbar_width) * 0.5;
    let center_y = widget.y + (widget.height - toolbar_height) * 0.5;
    let candidates = [
        Rect::new(
            center_x,
            widget.y + widget.height + gap,
            toolbar_width,
            toolbar_height,
        ),
        Rect::new(
            widget.x + widget.width + gap,
            center_y,
            toolbar_width,
            toolbar_height,
        ),
        Rect::new(
            widget.x - toolbar_width - gap,
            center_y,
            toolbar_width,
            toolbar_height,
        ),
        Rect::new(
            center_x,
            widget.y - toolbar_height - gap.max(name_height + 2.0),
            toolbar_width,
            toolbar_height,
        ),
    ];
    // The screen's edge can push the toolbar back onto the name.
    let named = Rect::new(
        widget.x,
        widget.y - name_height,
        widget.width,
        widget.height + name_height,
    );
    let mut best = Rect::default();
    let mut best_score = f32::INFINITY;
    for candidate in candidates {
        let x = candidate
            .x
            .clamp(4.0, (screen_width - toolbar_width - 4.0).max(4.0));
        let y = candidate
            .y
            .clamp(4.0, (screen_height - toolbar_height - 4.0).max(4.0));
        let bounded = Rect::new(x, y, toolbar_width, toolbar_height);
        let overlap = obstacles
            .iter()
            .fold(hud_rect_overlap(bounded, named), |total, obstacle| {
                total + hud_rect_overlap(bounded, *obstacle)
            });
        let score = overlap * 10.0 + (x - candidate.x).abs() + (y - candidate.y).abs();
        if score < best_score {
            best = bounded;
            best_score = score;
        }
    }
    best
}

fn parse_maple_color(value: &str) -> maple_ui_core::Color {
    let trimmed = value.trim().trim_start_matches('#');
    let rgba = u32::from_str_radix(trimmed, 16).unwrap_or(0xE25303FF);
    if trimmed.len() <= 6 {
        maple_ui_core::Color(0xFF00_0000 | (rgba & 0x00FF_FFFF))
    } else {
        maple_ui_core::Color(rgba)
    }
}

fn map_key(key: u32) -> Key {
    match key {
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
        88 => Key::Other(88),
        other => Key::Other(other),
    }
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
            Box::new(Dropdown::new(
                DROPDOWN,
                ["Maple Light", "Maple Dark", "Forest"],
            )),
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
                        "Maple Light",
                        "Maple Dark",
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
                [
                    "Maple Light",
                    "Maple Dark",
                    "Forest",
                    "Ocean",
                    "Sunset",
                    "Dawn",
                ],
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
            hud_editor: None,
            mods: None,
            dashboard_theme: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hud_editor(
        width: f32,
        height: f32,
        scale: f32,
        theme: Theme,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
        items: Vec<HudEditorItem>,
        selected: Option<usize>,
        features: u32,
    ) -> Self {
        let mut tree = UiTree::new(width, height, scale);
        if let Some(measurer) = text_measurer.clone() {
            tree.set_text_measurer(measurer.clone());
        }
        let mut dialog = Dialog::new(ComponentId(199), "Maple", "");
        dialog.set_bounds(Rect::new(0.0, 0.0, width, height));
        let mut toasts = ToastCenter::new(ComponentId(90));
        toasts.set_bounds(Rect::new(0.0, 0.0, width, height));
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
            hud_editor: Some(HudEditorState::new(
                width,
                height,
                scale,
                theme,
                items,
                selected,
                features,
                text_measurer,
            )),
            mods: None,
            dashboard_theme: None,
        }
    }

    fn mods(
        width: f32,
        height: f32,
        scale: f32,
        theme: Theme,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
    ) -> Self {
        Self {
            tree: UiTree::new(width, height, scale),
            commands: CommandBuffer::new(),
            dialog: Dialog::new(ComponentId(199), "Maple", ""),
            seen_dialog_activation: 0,
            actions: Vec::new(),
            seen_actions: HashMap::new(),
            pending_actions: VecDeque::new(),
            dialog_scope: false,
            toasts: ToastCenter::new(ComponentId(90)),
            hud_editor: None,
            mods: Some(ModsScreen::new(width, height, scale, theme, text_measurer)),
            dashboard_theme: None,
        }
    }

    fn dashboard(
        width: f32,
        height: f32,
        scale: f32,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
        data: DashboardData,
    ) -> Self {
        if data.geometry.len() == 72 && data.palette.len() == PALETTE_LEN {
            return Self::dashboard_from_shared_spec(width, height, scale, text_measurer, data);
        }
        Self::dashboard_legacy(width, height, scale, text_measurer, data)
    }

    fn dashboard_from_shared_spec(
        width: f32,
        height: f32,
        scale: f32,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
        data: DashboardData,
    ) -> Self {
        let DashboardData {
            in_world: _,
            hero_title,
            hero_description,
            primary_action,
            runtime_label,
            account,
            enabled_modules,
            module_total,
            unread,
            quick_actions,
            featured,
            geometry,
            palette,
        } = data;
        const HERO: ComponentId = ComponentId(101);
        const HERO_TITLE: ComponentId = ComponentId(102);
        const HERO_ACTION: ComponentId = ComponentId(103);
        const HERO_COPY: ComponentId = ComponentId(104);
        const HERO_ACCENT: ComponentId = ComponentId(105);
        const QUICK: ComponentId = ComponentId(106);
        const SIDE: ComponentId = ComponentId(120);
        const SESSION_HEADING: ComponentId = ComponentId(125);
        const SESSION_DIVIDER: ComponentId = ComponentId(126);
        const FEATURED_HEADING: ComponentId = ComponentId(127);

        let rect = |index: usize| {
            let offset = index * 4;
            Rect::new(
                geometry[offset],
                geometry[offset + 1],
                geometry[offset + 2],
                geometry[offset + 3],
            )
        };
        let color = |index: usize| maple_ui_core::Color(palette[index] as u32);
        let theme = theme_from_palette(&palette);
        let panel_radius = theme.corner_radius(2);

        let mut tree = UiTree::new(width, height, scale);
        if let Some(text_measurer) = text_measurer {
            tree.set_text_measurer(text_measurer);
        }
        tree.set_theme(theme);

        let mut hero = Panel::new(HERO, "")
            .with_surface(color(0), panel_radius)
            .with_shadow_spread(0.0);
        hero.set_bounds(rect(0));
        tree.add(None, Box::new(hero)).unwrap();
        let mut accent = Panel::new(HERO_ACCENT, "")
            .with_surface(color(7), 1.5)
            .with_border_color(maple_ui_core::Color::TRANSPARENT)
            .with_shadow_spread(0.0);
        accent.set_bounds(rect(17));
        tree.add(None, Box::new(accent)).unwrap();
        let session_rect = rect(7);
        if session_rect.width > 0.0 && session_rect.height > 0.0 {
            let mut session = Panel::new(SIDE, "")
                .with_surface(color(0), panel_radius)
                .with_shadow_spread(0.0);
            session.set_bounds(session_rect);
            tree.add(None, Box::new(session)).unwrap();
        }

        let title_rect = rect(0);
        let action_rect = rect(1);
        let title_y = title_rect.y + (title_rect.height - 26.0) / 2.0;
        let mut heading = StatusLabel::new(HERO_TITLE, hero_title)
            .with_style(TextStyle::heading())
            .with_color(color(5));
        heading.set_bounds(Rect::new(
            13.0,
            title_y,
            (action_rect.x - 25.0).max(0.0),
            14.0,
        ));
        tree.add(None, Box::new(heading)).unwrap();
        let mut subtitle = StatusLabel::new(HERO_COPY, hero_description)
            .with_style(TextStyle::small().with_weight(maple_ui_core::FontWeight::Medium))
            .with_color(color(6));
        subtitle.set_bounds(Rect::new(
            13.0,
            title_y + 13.0,
            (action_rect.x - 25.0).max(0.0),
            9.0,
        ));
        tree.add(None, Box::new(subtitle)).unwrap();

        let mut primary = Button::new(HERO_ACTION, primary_action)
            .with_style(ButtonStyle::Primary)
            .with_primary_fill_color(color(20))
            .with_primary_text_color(color(14));
        primary = primary.with_primary_border_color(color(21));
        primary.set_bounds(action_rect);
        tree.add(None, Box::new(primary)).unwrap();

        let mut quick = StatusLabel::new(QUICK, "QUICK ACCESS")
            .with_style(TextStyle::small().with_weight(maple_ui_core::FontWeight::Medium))
            .with_color(color(22));
        quick.set_bounds(rect(2));
        tree.add(None, Box::new(quick)).unwrap();

        let mut actions = vec![(HERO_ACTION, 1)];
        let mut seen_actions = HashMap::new();
        for (index, action) in quick_actions.into_iter().take(4).enumerate() {
            let id = ComponentId(110 + index as u64);
            let mut card = ActionCard::new(id, action.icon, action.title, action.description);
            card.set_disabled(!action.enabled);
            card.set_bounds(rect(3 + index));
            tree.add(None, Box::new(card)).unwrap();
            actions.push((id, action.id));
            seen_actions.insert(id, 0);
        }

        let session_heading_bounds = rect(8);
        if session_heading_bounds.width > 0.0 && session_heading_bounds.height > 0.0 {
            let mut session_heading = StatusLabel::new(SESSION_HEADING, "SESSION")
                .with_style(TextStyle::small().with_weight(maple_ui_core::FontWeight::Medium))
                .with_color(color(6));
            session_heading.set_bounds(session_heading_bounds);
            tree.add(None, Box::new(session_heading)).unwrap();
        }
        let session_divider_bounds = rect(9);
        if session_divider_bounds.width > 0.0 && session_divider_bounds.height > 0.0 {
            let mut divider = Divider::horizontal(SESSION_DIVIDER).with_color(color(15));
            divider.set_bounds(session_divider_bounds);
            tree.add(None, Box::new(divider)).unwrap();
        }
        let session_values = [
            Some(("Minecraft", runtime_label)),
            Some((
                "Modules",
                format!("{enabled_modules} of {module_total} enabled"),
            )),
            Some(("Maple account", account)),
            (unread >= 0).then(|| ("Conversations", format!("{unread} unread"))),
        ];
        for (index, row) in session_values.into_iter().enumerate() {
            if let Some((label, value)) = row {
                let bounds = rect(10 + index);
                if bounds.width <= 0.0 || bounds.height <= 0.0 {
                    continue;
                }
                let id = ComponentId(121 + index as u64);
                let mut info = InfoRow::new(id, label, value);
                info.set_bounds(bounds);
                tree.add(None, Box::new(info)).unwrap();
            }
        }

        let mut featured_heading = StatusLabel::new(FEATURED_HEADING, "FEATURED SERVERS")
            .with_style(TextStyle::small().with_weight(maple_ui_core::FontWeight::Medium))
            .with_color(color(22));
        featured_heading.set_bounds(rect(14));
        if rect(14).width > 0.0 && rect(14).height > 0.0 {
            tree.add(None, Box::new(featured_heading)).unwrap();
        }
        for (index, (name, detail)) in featured.into_iter().take(2).enumerate() {
            let bounds = rect(15 + index);
            if bounds.width <= 0.0 || bounds.height <= 0.0 {
                continue;
            }
            let id = ComponentId(115 + index as u64);
            let mut card = ActionCard::new(id, 22, name, detail);
            card.set_bounds(bounds);
            tree.add(None, Box::new(card)).unwrap();
            actions.push((id, 6 + index as i32));
            seen_actions.insert(id, 0);
        }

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
            hud_editor: None,
            mods: None,
            dashboard_theme: Some(theme),
        }
    }

    fn dashboard_legacy(
        width: f32,
        height: f32,
        scale: f32,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
        data: DashboardData,
    ) -> Self {
        let DashboardData {
            in_world,
            hero_title,
            hero_description,
            primary_action,
            runtime_label,
            account,
            enabled_modules,
            module_total,
            unread,
            quick_actions,
            featured,
            geometry: _,
            palette: _,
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
        tree.set_theme(Theme::default());
        tree.add(None, Box::new(Container::new(ROOT))).unwrap();
        tree.set_container_layout(ROOT, ContainerLayout::column(8.0));
        tree.add(Some(ROOT), Box::new(Panel::new(HERO, hero_title)))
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
            Box::new(StatusLabel::new(HERO_COPY, hero_description)),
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
            Box::new(Button::new(HERO_ACTION, primary_action)),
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
                let Some(action) = quick_actions.get(index) else {
                    continue;
                };
                let id = ComponentId(110 + index as u64);
                tree.add(
                    Some(row_id),
                    Box::new(ActionCard::new(
                        id,
                        action.icon,
                        action.title.clone(),
                        action.description.clone(),
                    )),
                )
                .unwrap();
                if !action.enabled {
                    tree.component_mut::<ActionCard>(id)
                        .unwrap()
                        .set_disabled(true);
                }
                tree.set_layout_item(
                    id,
                    LayoutItem {
                        width: Dimension::Fill(1.0),
                        height: Dimension::Fixed(card_height),
                        ..LayoutItem::default()
                    },
                );
                actions.push((id, action.id));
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
                ("Minecraft", runtime_label),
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
            hud_editor: None,
            mods: None,
            dashboard_theme: None,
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
        if let Some(mods) = &mut self.mods {
            mods.resize(width, height, scale);
            return;
        }
        if let Some(editor) = &mut self.hud_editor {
            editor.resize(width, height, scale);
            return;
        }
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
        if let Some(mods) = &mut self.mods {
            mods.frame(delta_seconds);
            return;
        }
        if let Some(editor) = &mut self.hud_editor {
            editor.frame(delta_seconds);
            return;
        }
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
        if let Some(mods) = &mut self.mods {
            return mods.render(mouse_x, mouse_y);
        }
        if let Some(editor) = &mut self.hud_editor {
            return editor.render(mouse_x, mouse_y);
        }
        self.tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(mouse_x, mouse_y),
        });
        let theme = self.dashboard_theme.unwrap_or_else(|| {
            match self
                .tree
                .component::<Dropdown>(DROPDOWN)
                .map_or(0, Dropdown::selected_index)
            {
                1 => Theme::maple_dark(),
                2 => Theme::forest(),
                _ => Theme::maple_light(),
            }
        });
        self.tree.set_theme(theme);
        let activations = self
            .tree
            .component::<Button>(DIALOG_BUTTON)
            .map_or(0, Button::activation_count);
        if activations > self.seen_dialog_activation {
            self.tree.push_focus_scope(ROOT);
            self.dialog_scope = true;
            self.dialog.open(self.tree.context());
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
        if let Some(mods) = &mut self.mods {
            return mods.mouse(x, y, button, pressed);
        }
        if let Some(editor) = &mut self.hud_editor {
            return editor.mouse(x, y, button, pressed);
        }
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
        if let Some(mods) = &mut self.mods {
            return mods.scroll(x, y, delta_x, delta_y);
        }
        if let Some(editor) = &mut self.hud_editor {
            return editor.scroll(x, y, delta_x, delta_y);
        }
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
        if let Some(mods) = &mut self.mods {
            return mods.key(key, pressed, modifiers);
        }
        if let Some(editor) = &mut self.hud_editor {
            return editor.key(key, pressed, modifiers);
        }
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
        if let Some(mods) = &mut self.mods {
            return mods.text(text);
        }
        if let Some(editor) = &mut self.hud_editor {
            return editor.text(text);
        }
        if self.dialog.is_open() {
            return true;
        }
        self.tree.dispatch(UiEvent::TextInput { text })
    }
    /// The tree of the screen this session shows.
    fn active_tree(&self) -> &UiTree {
        if let Some(editor) = &self.hud_editor {
            &editor.tree
        } else if let Some(mods) = &self.mods {
            mods.tree()
        } else {
            &self.tree
        }
    }
    fn active_tree_mut(&mut self) -> &mut UiTree {
        if let Some(editor) = &mut self.hud_editor {
            &mut editor.tree
        } else if let Some(mods) = &mut self.mods {
            mods.tree_mut()
        } else {
            &mut self.tree
        }
    }
    fn composition_update(&mut self, text: String, cursor: usize) -> bool {
        self.active_tree_mut()
            .dispatch(UiEvent::CompositionUpdate { text, cursor })
    }
    fn composition_commit(&mut self, text: String) -> bool {
        self.active_tree_mut()
            .dispatch(UiEvent::CompositionCommit { text })
    }
    fn composition_cancel(&mut self) -> bool {
        self.active_tree_mut().dispatch(UiEvent::CompositionCancel)
    }
    fn focused(&self) -> bool {
        if self.hud_editor.is_some() || self.mods.is_some() {
            return self.active_tree().context().focused().is_some();
        }
        self.tree.context().focused() == Some(BUTTON)
    }
    fn selected_text(&self) -> Option<String> {
        self.active_tree().focused_selected_text()
    }
    fn cut_selection(&mut self) -> bool {
        self.active_tree_mut().dispatch(UiEvent::KeyDown {
            key: Key::Cut,
            shift: false,
        })
    }
    fn narration(&self) -> String {
        if self.hud_editor.is_some() || self.mods.is_some() {
            return self
                .active_tree()
                .focused_accessibility()
                .map_or_else(String::new, |node| {
                    format!("{}. {}", node.label, node.value.unwrap_or_default())
                });
        }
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
        if let Some(editor) = &self.hud_editor {
            return editor.tree.scroll_offset(HUD_LIST).unwrap_or(0.0);
        }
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

    fn poll_hud_event(&mut self) -> Option<String> {
        if let Some(mods) = &mut self.mods {
            return mods.poll();
        }
        self.hud_editor.as_mut()?.poll()
    }

    fn component_bounds(&self, id: u64) -> Option<[f32; 4]> {
        let bounds = if let Some(mods) = &self.mods {
            mods.bounds(id)?
        } else if let Some(editor) = &self.hud_editor {
            if id >= 2000 {
                editor
                    .tree
                    .component::<HudWidget>(ComponentId(id))?
                    .bounds()
            } else if id == HUD_LIST.0 || id == HUD_SETTINGS_LIST.0 {
                editor
                    .tree
                    .component::<VirtualList>(ComponentId(id))?
                    .bounds()
            } else if id == HUD_SEARCH.0 {
                editor
                    .tree
                    .component::<SearchField>(ComponentId(id))?
                    .bounds()
            } else if id == HUD_CONTEXT_MENU.0 {
                editor
                    .tree
                    .component::<ContextMenu>(ComponentId(id))?
                    .popup_bounds(editor.tree.context())
            } else if id == 350 {
                editor.resize_dialog.confirm_bounds(editor.tree.context())
            } else if id == HUD_TOOLBAR_SETTINGS.0
                || id == HUD_TOOLBAR_WIDGETS.0
                || id == HUD_TOOLBAR_SOCIAL.0
                || id == HUD_TOOLBAR_COSMETICS.0
                || id == HUD_TOOLBAR_DONE.0
                || (HUD_ACTION_CUSTOMIZE.0..=HUD_LOOK_UNDO.0).contains(&id)
            {
                editor.tree.component::<Button>(ComponentId(id))?.bounds()
            } else {
                return None;
            }
        } else {
            self.tree.component::<Button>(ComponentId(id))?.bounds()
        };
        Some([bounds.x, bounds.y, bounds.width, bounds.height])
    }

    fn hud_popup(&self) -> i32 {
        self.hud_editor.as_ref().map_or(0, |editor| {
            if editor.settings_open {
                2
            } else if editor.list_open {
                1
            } else if editor
                .tree
                .component::<ContextMenu>(HUD_CONTEXT_MENU)
                .is_some_and(ContextMenu::is_open)
            {
                3
            } else {
                0
            }
        })
    }

    fn pointer_move(&mut self, x: f32, y: f32) {
        if let Some(mods) = &mut self.mods {
            mods.pointer_move(x, y);
        } else if let Some(editor) = &mut self.hud_editor {
            editor.pointer_move(x, y);
        } else {
            self.tree.dispatch(UiEvent::PointerMoved {
                position: Point::new(x, y),
            });
        }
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
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeApiVersion(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jint {
    14
}

/// There is one background in the game, so its state is kept here and goes on when the player comes back to it.
static SCENERY: OnceLock<Mutex<(Scenery, [f32; scenery::MAX_QUADS * scenery::QUAD])>> =
    OnceLock::new();

/// Fills `out` with the quads of the next frame and returns their number; see `maple_ui_scenery`.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeSceneryFrame(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jfloat,
    height: jfloat,
    seconds: jfloat,
    pointer_x: jfloat,
    pointer_y: jfloat,
    out: JFloatArray<'_>,
) -> jint {
    catch_unwind(AssertUnwindSafe(|| {
        let mut state = SCENERY
            .get_or_init(|| {
                Mutex::new((
                    Scenery::default(),
                    [0.0; scenery::MAX_QUADS * scenery::QUAD],
                ))
            })
            .lock()
            .ok()?;
        let (scene, quads) = &mut *state;
        let count = scene.frame(width, height, seconds, (pointer_x, pointer_y), quads);
        // An array that is too short raises a Java exception.
        env.set_float_array_region(&out, 0, &quads[..count * scenery::QUAD])
            .ok()?;
        Some(count as jint)
    }))
    .ok()
    .flatten()
    .unwrap_or(0)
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
    hero_title: JString<'_>,
    hero_description: JString<'_>,
    primary_action: JString<'_>,
    runtime_label: JString<'_>,
    account: JString<'_>,
    enabled_modules: jint,
    module_total: jint,
    unread: jint,
    featured: JObjectArray<'_>,
    action_rows: JObjectArray<'_>,
    action_ids: JIntArray<'_>,
    action_icons: JIntArray<'_>,
    action_enabled: JIntArray<'_>,
    geometry: JFloatArray<'_>,
    palette: JIntArray<'_>,
    text_measurer: JObject<'_>,
) -> jlong {
    catch_unwind(AssertUnwindSafe(|| {
        let vm = env.get_java_vm().ok()?;
        let callback = env.new_global_ref(text_measurer).ok()?;
        let hero_title: String = env.get_string(&hero_title).ok()?.into();
        let hero_description: String = env.get_string(&hero_description).ok()?.into();
        let primary_action: String = env.get_string(&primary_action).ok()?.into();
        let runtime_label: String = env.get_string(&runtime_label).ok()?.into();
        let account: String = env.get_string(&account).ok()?.into();
        let values = java_strings(&mut env, &featured);
        let featured = values
            .chunks_exact(2)
            .map(|row| (row[0].clone(), row[1].clone()))
            .collect();
        let action_text = java_strings(&mut env, &action_rows);
        let action_count = env.get_array_length(&action_ids).ok()? as usize;
        let icon_count = env.get_array_length(&action_icons).ok()? as usize;
        let enabled_count = env.get_array_length(&action_enabled).ok()? as usize;
        let geometry_len = env.get_array_length(&geometry).ok()? as usize;
        let palette_len = env.get_array_length(&palette).ok()? as usize;
        if action_text.len() != 8
            || action_count != 4
            || icon_count != 4
            || enabled_count != 4
            || geometry_len != 72
            || palette_len != PALETTE_LEN
        {
            return None;
        }
        let mut action_id_values = vec![0_i32; action_count];
        let mut action_icon_values = vec![0_i32; icon_count];
        let mut action_enabled_values = vec![0_i32; enabled_count];
        let mut geometry_values = vec![0.0_f32; geometry_len];
        let mut palette_values = vec![0_i32; palette_len];
        env.get_int_array_region(&action_ids, 0, &mut action_id_values)
            .ok()?;
        env.get_int_array_region(&action_icons, 0, &mut action_icon_values)
            .ok()?;
        env.get_int_array_region(&action_enabled, 0, &mut action_enabled_values)
            .ok()?;
        env.get_float_array_region(&geometry, 0, &mut geometry_values)
            .ok()?;
        env.get_int_array_region(&palette, 0, &mut palette_values)
            .ok()?;
        if geometry_values
            .iter()
            .any(|value| !value.is_finite() || value.abs() > 8192.0)
        {
            return None;
        }
        if action_id_values.iter().any(|value| *value <= 0)
            || action_icon_values.iter().any(|value| *value < 0)
        {
            return None;
        }
        let quick_actions = (0..4)
            .map(|index| DashboardAction {
                id: action_id_values[index],
                icon: action_icon_values[index] as u32,
                title: action_text[index * 2].clone(),
                description: action_text[index * 2 + 1].clone(),
                enabled: action_enabled_values[index] != 0,
            })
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
                    hero_title,
                    hero_description,
                    primary_action,
                    runtime_label,
                    account,
                    enabled_modules: enabled_modules.max(0) as u32,
                    module_total: module_total.max(0) as u32,
                    unread,
                    quick_actions,
                    featured,
                    geometry: geometry_values,
                    palette: palette_values,
                },
            ),
        );
        Some(id)
    }))
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCreateHudEditor(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    scale: jfloat,
    widget_ids: JObjectArray<'_>,
    widget_labels: JObjectArray<'_>,
    geometry: JFloatArray<'_>,
    states: JIntArray<'_>,
    selected: jint,
    features: jint,
    palette: JIntArray<'_>,
    text_measurer: JObject<'_>,
) -> jlong {
    catch_unwind(AssertUnwindSafe(|| {
        let vm = env.get_java_vm().ok()?;
        let callback = env.new_global_ref(text_measurer).ok()?;
        let ids = java_strings(&mut env, &widget_ids);
        let labels = java_strings(&mut env, &widget_labels);
        let geometry_len = env.get_array_length(&geometry).ok()? as usize;
        let state_len = env.get_array_length(&states).ok()? as usize;
        let palette_len = env.get_array_length(&palette).ok()? as usize;
        if ids.len() != labels.len()
            || ids.len() > 2048
            || geometry_len != ids.len() * 4
            || state_len != ids.len()
            || palette_len != PALETTE_LEN
        {
            return None;
        }
        let mut geometry_values = vec![0.0_f32; geometry_len];
        let mut state_values = vec![0_i32; state_len];
        env.get_float_array_region(&geometry, 0, &mut geometry_values)
            .ok()?;
        env.get_int_array_region(&states, 0, &mut state_values)
            .ok()?;
        let mut palette_values = [0_i32; PALETTE_LEN];
        env.get_int_array_region(&palette, 0, &mut palette_values)
            .ok()?;
        let items = ids
            .into_iter()
            .zip(labels)
            .enumerate()
            .map(|(index, (id, label))| {
                let offset = index * 4;
                HudEditorItem {
                    id,
                    label,
                    bounds: Rect::new(
                        geometry_values[offset],
                        geometry_values[offset + 1],
                        geometry_values[offset + 2].max(1.0),
                        geometry_values[offset + 3].max(1.0),
                    ),
                    enabled: true,
                    removed: false,
                    locked: false,
                    group: 0,
                }
                .with_state(state_values[index])
            })
            .collect();
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        sessions().lock().ok()?.insert(
            id,
            Session::hud_editor(
                width as f32,
                height as f32,
                scale,
                theme_from_palette(&palette_values),
                Some(Arc::new(JniTextMeasurer { vm, callback })),
                items,
                (selected >= 0).then_some(selected as usize),
                features as u32,
            ),
        );
        Some(id)
    }))
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeHudEditorSyncWidget(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    index: jint,
    x: jfloat,
    y: jfloat,
    width: jfloat,
    height: jfloat,
    state: jint,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            if let Some(editor) = &mut session.hud_editor {
                editor.sync_widget(
                    index.max(0) as usize,
                    Rect::new(x, y, width.max(1.0), height.max(1.0)),
                    state,
                );
            }
        })
    }));
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeHudEditorSetSettings(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    rows: JObjectArray<'_>,
    ranges: JIntArray<'_>,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let parsed = HudSetting::parse(
            &java_strings(&mut env, &rows),
            &java_ints(&mut env, &ranges),
        );
        let _ = with_session(id, |session| {
            if let Some(editor) = &mut session.hud_editor {
                editor.set_settings(parsed);
            } else if let Some(mods) = &mut session.mods {
                mods.set_settings(parsed);
            }
        });
    }));
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCreateModsScreen(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    width: jint,
    height: jint,
    scale: jfloat,
    palette: JIntArray<'_>,
    text_measurer: JObject<'_>,
) -> jlong {
    catch_unwind(AssertUnwindSafe(|| {
        let vm = env.get_java_vm().ok()?;
        let callback = env.new_global_ref(text_measurer).ok()?;
        let palette = java_ints(&mut env, &palette);
        if palette.len() != PALETTE_LEN {
            return None;
        }
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        sessions().lock().ok()?.insert(
            id,
            Session::mods(
                width as f32,
                height as f32,
                scale,
                theme_from_palette(&palette),
                Some(Arc::new(JniTextMeasurer { vm, callback })),
            ),
        );
        Some(id)
    }))
    .ok()
    .flatten()
    .unwrap_or(0)
}

/// Describes every feature: five strings (id, name, description, category, note) and three numbers (icon, state, widget) each.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeModsSetMods(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    strings: JObjectArray<'_>,
    numbers: JIntArray<'_>,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let strings = java_strings(&mut env, &strings);
        let numbers = java_ints(&mut env, &numbers);
        if strings.len() / MOD_STRINGS != numbers.len() / MOD_NUMBERS {
            return;
        }
        let parsed = ModEntry::parse(&strings, &numbers);
        with_session(id, |session| {
            if let Some(mods) = &mut session.mods {
                mods.set_mods(parsed);
            }
        });
    }));
}

/// Returns to a page of the Mods screen: a feature's index, -1 for the list, -2 for the appearance options,
/// -3 for the profiles, -4 for the key binds, -5 for the waypoints.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeModsOpen(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    page: jint,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        with_session(id, |session| {
            if let Some(mods) = &mut session.mods {
                mods.open_page(page);
            }
        })
    }));
}

/// Fills the profiles (-3), key binds (-4) or waypoints (-5) page of the Mods screen; see `ModsScreen::set_page_state`.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeModsSetPageState(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    page: jint,
    values: JObjectArray<'_>,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let values = java_strings(&mut env, &values);
        with_session(id, |session| {
            if let Some(mods) = &mut session.mods {
                mods.set_page_state(page, values);
            }
        });
    }));
}

/// Puts a PNG file on the clipboard, for game versions whose Java has none for pictures. Takes a moment: call it away from the
/// game's own thread. Returns what went wrong, or null.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCopyPicture(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    path: JString<'_>,
) -> jstring {
    let Ok(path) = env.get_string(&path).map(String::from) else {
        return std::ptr::null_mut();
    };
    let copied = catch_unwind(|| clipboard::copy_picture(path.as_ref()))
        .unwrap_or_else(|_| Err("the picture could not be handed over".into()));
    match copied {
        Ok(()) => std::ptr::null_mut(),
        Err(reason) => env
            .new_string(reason)
            .map_or(std::ptr::null_mut(), JString::into_raw),
    }
}

struct LoadedNativeCosmetic {
    cosmetic: Cosmetic,
    attachment: Option<RuntimeAttachment>,
    preserved: Option<serde_json::Value>,
}

static COSMETICS: OnceLock<Mutex<HashMap<i64, Arc<LoadedNativeCosmetic>>>> = OnceLock::new();
fn cosmetics() -> &'static Mutex<HashMap<i64, Arc<LoadedNativeCosmetic>>> {
    COSMETICS.get_or_init(Mutex::default)
}
/// Without keeping the others waiting: a picture can take a few milliseconds to copy.
fn cosmetic(id: jlong) -> Option<Arc<LoadedNativeCosmetic>> {
    cosmetics().lock().ok()?.get(&id).cloned()
}

/// Reads the files of a cosmetic; see `maple_ui_cosmetics::load`. Takes a moment: call it away from the game's own thread. What is
/// wrong with the files is thrown as an `IllegalArgumentException`. The result stays until `nativeFreeCosmetic`.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeLoadCosmetic(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    model: JByteArray<'_>,
    picture: JByteArray<'_>,
    kind: JString<'_>,
) -> jlong {
    let bytes = |array: &JByteArray<'_>| {
        if array.is_null() {
            Ok(None)
        } else {
            env.convert_byte_array(array).map(Some)
        }
    };
    let (Ok(model), Ok(picture)) = (bytes(&model), bytes(&picture)) else {
        return 0;
    };
    let Ok(kind) = env.get_string(&kind).map(String::from) else {
        return 0;
    };
    let loaded =
        catch_unwind(|| maple_ui_cosmetics::load(model.as_deref(), picture.as_deref(), &kind))
            .unwrap_or_else(|_| Err("the cosmetic could not be read".into()));
    match loaded {
        Ok(loaded) => {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            cosmetics().lock().map_or(0, |mut cosmetics| {
                cosmetics.insert(
                    id,
                    Arc::new(LoadedNativeCosmetic {
                        cosmetic: loaded,
                        attachment: None,
                        preserved: None,
                    }),
                );
                id
            })
        }
        Err(reason) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", reason);
            0
        }
    }
}

/// Reads the immutable `maple-model-v1` representation and its separately stored PNG atlas.
/// Raw Blockbench documents are rejected by this entry point.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeLoadRuntimeCosmetic(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    model: JByteArray<'_>,
    picture: JByteArray<'_>,
) -> jlong {
    let (Ok(model), Ok(picture)) = (
        env.convert_byte_array(&model),
        env.convert_byte_array(&picture),
    ) else {
        return 0;
    };
    let loaded = catch_unwind(|| maple_ui_cosmetics::load_runtime_model(&model, &picture))
        .unwrap_or_else(|_| Err("the runtime cosmetic could not be read".into()));
    match loaded {
        Ok(loaded) => {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            cosmetics().lock().map_or(0, |mut cosmetics| {
                cosmetics.insert(
                    id,
                    Arc::new(LoadedNativeCosmetic {
                        cosmetic: loaded,
                        attachment: None,
                        preserved: None,
                    }),
                );
                id
            })
        }
        Err(reason) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", reason);
            0
        }
    }
}

/// Validates a complete immutable Website package and its content-addressed assets. The returned
/// native handle owns the parsed Maple-UI geometry, texture, attachment, and render policy.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeLoadRuntimePackage(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    package: JByteArray<'_>,
    model: JByteArray<'_>,
    picture: JByteArray<'_>,
) -> jlong {
    let (Ok(package), Ok(model), Ok(picture)) = (
        env.convert_byte_array(&package),
        env.convert_byte_array(&model),
        env.convert_byte_array(&picture),
    ) else {
        return 0;
    };
    let loaded =
        catch_unwind(|| maple_ui_cosmetics::load_runtime_package(&package, &model, &picture))
            .unwrap_or_else(|_| Err("the runtime package could not be read".into()));
    match loaded {
        Ok(loaded) => {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            cosmetics().lock().map_or(0, |mut cosmetics| {
                cosmetics.insert(
                    id,
                    Arc::new(LoadedNativeCosmetic {
                        cosmetic: loaded.cosmetic,
                        attachment: Some(loaded.attachment),
                        preserved: Some(loaded.preserved),
                    }),
                );
                id
            })
        }
        Err(reason) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", reason);
            0
        }
    }
}

/// The width and height of the picture and whether it is see-through, then for each part: bone, motion and number of corners.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCosmeticLayout(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jintArray {
    let Some(cosmetic) = cosmetic(id) else {
        return std::ptr::null_mut();
    };
    let picture = &cosmetic.cosmetic.picture;
    let mut layout = vec![
        picture.width as jint,
        picture.height as jint,
        jint::from(picture.see_through()),
    ];
    for part in &cosmetic.cosmetic.parts {
        layout.extend([
            part.bone as jint,
            part.motion as jint,
            (part.corners.len() / maple_ui_cosmetics::CORNER) as jint,
        ]);
    }
    env.new_int_array(layout.len() as jint)
        .and_then(|array| {
            env.set_int_array_region(&array, 0, &layout)?;
            Ok(array.into_raw())
        })
        .unwrap_or(std::ptr::null_mut())
}

/// For each part the 3 numbers of its hinge, followed by its corners.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCosmeticCorners(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jfloatArray {
    let Some(cosmetic) = cosmetic(id) else {
        return std::ptr::null_mut();
    };
    let numbers: Vec<f32> = cosmetic
        .cosmetic
        .parts
        .iter()
        .flat_map(|part| part.hinge.iter().chain(&part.corners))
        .copied()
        .collect();
    env.new_float_array(numbers.len() as jint)
        .and_then(|array| {
            env.set_float_array_region(&array, 0, &numbers)?;
            Ok(array.into_raw())
        })
        .unwrap_or(std::ptr::null_mut())
}

/// Normalized, Maple-UI-validated package attachment and rendering metadata. Legacy model loads
/// return null; runtime-package callers must receive this before rendering.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCosmeticRuntimeMetadata(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jstring {
    let Some(loaded) = cosmetic(id) else {
        return std::ptr::null_mut();
    };
    let Some(attachment) = loaded.attachment.clone() else {
        return std::ptr::null_mut();
    };
    let value = serde_json::json!({
        "packageVersion": attachment.package_version,
        "cosmeticId": attachment.cosmetic_id,
        "anchor": attachment.anchor,
        "pivot": attachment.pivot,
        "position": attachment.position,
        "rotationDegrees": attachment.rotation_degrees,
        "scale": attachment.scale,
        "layer": attachment.layer,
        "firstPerson": attachment.first_person,
        "thirdPerson": attachment.third_person,
        "multiplayer": attachment.multiplayer,
        "armorPolicy": attachment.armor_policy,
        "priority": attachment.priority,
        "behavior": attachment.behavior,
        "preserved": loaded.preserved,
    });
    env.new_string(value.to_string())
        .map_or(std::ptr::null_mut(), JString::into_raw)
}

/// Copies the pixels of the picture into a direct buffer of exactly that size: red, green, blue and opacity.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeCosmeticPixels(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    out: JByteBuffer<'_>,
) -> jboolean {
    let copied = cosmetic(id).and_then(|cosmetic| {
        let pixels = &cosmetic.cosmetic.picture.pixels;
        if env.get_direct_buffer_capacity(&out).ok()? != pixels.len() {
            return None;
        }
        let address = env.get_direct_buffer_address(&out).ok()?;
        // SAFETY: Java holds the buffer during this call, it has room for exactly these bytes, and nothing else knows them yet.
        unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), address, pixels.len()) };
        Some(())
    });
    jboolean::from(copied.is_some())
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeFreeCosmetic(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) {
    if let Ok(mut cosmetics) = cosmetics().lock() {
        cosmetics.remove(&id);
    }
}

/// Follows a theme that changes while the Mods screen is open.
#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeModsSetPalette(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    palette: JIntArray<'_>,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let palette = java_ints(&mut env, &palette);
        if palette.len() != PALETTE_LEN {
            return;
        }
        with_session(id, |session| {
            if let Some(mods) = &mut session.mods {
                mods.set_theme(theme_from_palette(&palette));
            }
        });
    }));
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativePollHudEvent(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jstring {
    with_session(id, Session::poll_hud_event)
        .flatten()
        .and_then(|event| env.new_string(event).ok())
        .map_or(std::ptr::null_mut(), JString::into_raw)
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeComponentBounds(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
    component_id: jint,
) -> jni::sys::jfloatArray {
    let Some(bounds) = with_session(id, |session| {
        session.component_bounds(component_id.max(0) as u64)
    })
    .flatten() else {
        return std::ptr::null_mut();
    };
    let Ok(array) = env.new_float_array(4) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&array, 0, &bounds).is_err() {
        return std::ptr::null_mut();
    }
    array.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_dev_mapleclient_client_nativeui_MapleUiNative_nativeHudPopup(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    id: jlong,
) -> jint {
    with_session(id, |session| session.hud_popup()).unwrap_or(0)
}

fn java_ints(env: &mut JNIEnv<'_>, values: &JIntArray<'_>) -> Vec<i32> {
    let length = env.get_array_length(values).unwrap_or(0).max(0) as usize;
    let mut out = vec![0_i32; length];
    match env.get_int_array_region(values, 0, &mut out) {
        Ok(()) => out,
        Err(_) => Vec::new(),
    }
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
        with_session(id, |session| session.pointer_move(x as f32, y as f32));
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

    fn dashboard_actions() -> Vec<DashboardAction> {
        vec![
            DashboardAction {
                id: 2,
                icon: 8,
                title: "Settings".into(),
                description: "Modules & keys".into(),
                enabled: true,
            },
            DashboardAction {
                id: 3,
                icon: 2,
                title: "Wardrobe".into(),
                description: "Manage cosmetics".into(),
                enabled: true,
            },
            DashboardAction {
                id: 4,
                icon: 7,
                title: "Friends".into(),
                description: "Friends and chat".into(),
                enabled: true,
            },
            DashboardAction {
                id: 5,
                icon: 27,
                title: "Edit HUD".into(),
                description: "Arrange widgets".into(),
                enabled: true,
            },
        ]
    }

    fn hud_session() -> Session {
        Session::hud_editor(
            640.0,
            360.0,
            2.0,
            Theme::maple_graphite(),
            None,
            vec![HudEditorItem {
                id: "fps".into(),
                label: "FPS".into(),
                bounds: Rect::new(80.0, 90.0, 54.0, 18.0),
                enabled: true,
                removed: false,
                locked: false,
                group: 0,
            }],
            Some(0),
            HUD_FEATURES_ALL,
        )
    }

    #[test]
    fn production_hud_toolbar_prefers_bottom_when_edges_are_equally_clear() {
        let session = hud_session();
        let editor = session.hud_editor.as_ref().unwrap();
        let toolbar = editor
            .tree
            .component::<Panel>(HUD_TOOLBAR_PANEL)
            .unwrap()
            .bounds();
        assert_eq!(toolbar, Rect::new(174.0, 320.0, 292.0, 32.0));
        assert_eq!(
            editor
                .tree
                .component::<Button>(HUD_TOOLBAR_SETTINGS)
                .unwrap()
                .bounds(),
            Rect::new(201.0, 325.0, 80.0, 22.0)
        );
        assert_eq!(
            editor
                .tree
                .component::<Button>(HUD_TOOLBAR_DONE)
                .unwrap()
                .bounds(),
            Rect::new(403.0, 325.0, 42.0, 22.0)
        );
    }

    #[test]
    fn compact_hud_dock_uses_minecraft_dimensions_at_small_gui_sizes() {
        let mut session = hud_session();
        let editor = session.hud_editor.as_mut().unwrap();
        editor.layout(284.0, 160.0);
        let dock = editor
            .tree
            .component::<Panel>(HUD_TOOLBAR_PANEL)
            .unwrap()
            .bounds();
        assert_eq!(dock, Rect::new(21.0, 120.0, 242.0, 32.0));
        assert_eq!(
            editor
                .tree
                .component::<Button>(HUD_TOOLBAR_SETTINGS)
                .unwrap()
                .bounds(),
            Rect::new(48.0, 125.0, 66.0, 22.0)
        );
    }

    #[test]
    fn hud_selection_toolbar_matches_fallback_placement_and_avoids_neighbor_widgets() {
        let toolbar = hud_toolbar_bounds(
            Rect::new(8.0, 8.0, 56.0, 16.0),
            0.0,
            69.0,
            19.0,
            480.0,
            270.0,
            &[Rect::new(8.0, 28.0, 110.0, 16.0)],
        );
        assert_eq!(toolbar, Rect::new(70.0, 6.5, 69.0, 19.0));
    }

    #[test]
    fn hud_selection_toolbar_goes_above_the_name_when_there_is_no_other_place() {
        let widget = Rect::new(200.0, 100.0, 60.0, 16.0);
        let around = [
            Rect::new(100.0, 90.0, 96.0, 40.0),
            Rect::new(264.0, 90.0, 96.0, 40.0),
            Rect::new(150.0, 120.0, 160.0, 40.0),
        ];
        let toolbar = hud_toolbar_bounds(widget, 14.0, 85.0, 19.0, 480.0, 270.0, &around);
        assert!(toolbar.y + toolbar.height <= widget.y - 14.0, "{toolbar:?}");
    }

    fn click(session: &mut Session, bounds: Rect) {
        let x = bounds.x + bounds.width * 0.5;
        let y = bounds.y + bounds.height * 0.5;
        session.mouse(x, y, 0, true);
        session.mouse(x, y, 0, false);
    }

    #[test]
    fn production_hud_editor_emits_host_widget_and_routes_drag_events() {
        let mut session = hud_session();
        let frame = session.render(0.0, 0.0);
        assert!(!frame.is_empty());
        assert!(session
            .hud_editor
            .as_ref()
            .unwrap()
            .commands
            .commands()
            .iter()
            .any(|command| matches!(
                command,
                maple_ui_render::DrawCommand::HostWidget {
                    id: 0,
                    flags: 3,
                    ..
                }
            )));

        let before = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        session.mouse(before.x + 12.0, before.y + 8.0, 0, true);
        session.pointer_move(before.x + 31.0, before.y + 24.0);
        session.mouse(before.x + 31.0, before.y + 24.0, 0, false);
        let after = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        assert!(after.x > before.x && after.y > before.y);
        assert!(session
            .poll_hud_event()
            .is_some_and(|event| event.starts_with("move\t0\t")));
    }

    #[test]
    fn production_hud_settings_popup_keeps_the_host_synced_settings_rows() {
        let mut session = hud_session();
        let editor = session.hud_editor.as_mut().unwrap();
        editor.set_settings(vec![HudSetting {
            hint: String::new(),
            group: String::new(),
            key: "format".into(),
            label: "Format".into(),
            kind: "CHOICE".into(),
            value: "Maple".into(),
            default: "Maple".into(),
            choices: vec!["Maple".into(), "Compact".into()],
            min: 0.0,
            max: 1.0,
            step: 1.0,
            active: true,
            unit: String::new(),
        }]);
        let options = editor
            .tree
            .component::<Button>(HUD_ACTION_CUSTOMIZE)
            .unwrap()
            .bounds();
        click(&mut session, options);
        assert_eq!(session.hud_popup(), 2);
        assert_eq!(
            session
                .hud_editor
                .as_ref()
                .unwrap()
                .tree
                .component::<VirtualList>(HUD_SETTINGS_LIST)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn production_hud_editor_keeps_widget_dragging_when_a_surface_overlaps_its_hit_region() {
        let mut session = hud_session();
        let before = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        session
            .hud_editor
            .as_mut()
            .unwrap()
            .tree
            .set_bounds(HUD_TOOLBAR_PANEL, before);

        session.mouse(before.x + 12.0, before.y + 8.0, 0, true);
        session.pointer_move(before.x + 31.0, before.y + 24.0);
        session.mouse(before.x + 31.0, before.y + 24.0, 0, false);
        let after = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        assert!(after.x > before.x && after.y > before.y);
        assert!(session
            .poll_hud_event()
            .is_some_and(|event| event.starts_with("move\t0\t")));
    }

    #[test]
    fn production_hud_editor_routes_resizing_through_the_shared_component() {
        let mut session = hud_session();
        session
            .hud_editor
            .as_mut()
            .unwrap()
            .sync_widget(0, Rect::new(80.0, 90.0, 54.0, 18.0), 9);
        let before = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        session.mouse(
            before.x + before.width - 2.0,
            before.y + before.height - 2.0,
            0,
            true,
        );
        assert!(session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .resizing());
        session.pointer_move(
            before.x + before.width + 22.0,
            before.y + before.height + 10.0,
        );
        session.mouse(
            before.x + before.width + 22.0,
            before.y + before.height + 10.0,
            0,
            false,
        );
        let after = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        assert!(after.width > before.width && after.height > before.height);
        assert!(session
            .poll_hud_event()
            .is_some_and(|event| event.starts_with("move\t0\t")));
    }

    #[test]
    fn production_hud_editor_routes_modifier_aware_keyboard_nudging() {
        let mut session = hud_session();
        assert_eq!(
            session
                .hud_editor
                .as_ref()
                .unwrap()
                .tree
                .context()
                .focused(),
            Some(ComponentId(2000))
        );
        assert!(session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .selected());
        assert!(session.key_with_modifiers(262, true, Modifiers::default()));
        let bounds = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        assert_eq!(bounds.x, 81.0);
        assert!(session
            .poll_hud_event()
            .is_some_and(|event| event.starts_with("move\t0\t81.00")));

        // The Minecraft adapter drains the move event and echoes the committed bounds back
        // through sync_widget before the next key event. Exercise that exact round trip here.
        session
            .hud_editor
            .as_mut()
            .unwrap()
            .sync_widget(0, bounds, 9);
        assert!(!session.key_with_modifiers(262, false, Modifiers::default()));
        assert!(session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .selected());
        assert!(session.key_with_modifiers(264, true, Modifiers::default()));
        let bounds = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();
        assert_eq!(bounds.y, 91.0);
        assert!(session
            .poll_hud_event()
            .is_some_and(|event| event.starts_with("move\t0\t81.00\t91.00")));
    }

    #[test]
    fn production_hud_context_menu_keeps_remove_and_customize_actions_aligned() {
        let mut session = hud_session();
        let widget = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .bounds();

        session.mouse(widget.x + 6.0, widget.y + 6.0, 1, true);
        assert!(session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<ContextMenu>(HUD_CONTEXT_MENU)
            .unwrap()
            .is_open());
        let popup = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<ContextMenu>(HUD_CONTEXT_MENU)
            .unwrap()
            .popup_bounds(session.hud_editor.as_ref().unwrap().tree.context());
        assert!(
            popup.width >= 138.0
                && popup.contains(Point::new(popup.x + 8.0, popup.y + popup.height * 0.375))
        );
        session.mouse(popup.x + 8.0, popup.y + popup.height * 0.375, 0, true);
        assert_eq!(
            session
                .hud_editor
                .as_ref()
                .unwrap()
                .tree
                .component::<ContextMenu>(HUD_CONTEXT_MENU)
                .unwrap()
                .activation_count(),
            1
        );
        let mut events = Vec::new();
        while let Some(event) = session.poll_hud_event() {
            events.push(event);
        }
        assert!(
            events.iter().any(|event| event == "removed\t0\ttrue"),
            "{events:?}"
        );
        assert!(session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .removed());
    }

    #[test]
    fn production_hud_widget_list_actions_remove_and_restore_live_widgets() {
        let mut session = hud_session();
        let widgets = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<Button>(HUD_TOOLBAR_WIDGETS)
            .unwrap()
            .bounds();
        click(&mut session, widgets);
        assert_eq!(session.hud_popup(), 1);
        let list = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<VirtualList>(HUD_LIST)
            .unwrap()
            .bounds();
        let action_x = list.x + list.width - 34.0;
        let action_y = list.y + 12.0;
        session.mouse(action_x, action_y, 0, true);
        assert!(
            session
                .hud_editor
                .as_ref()
                .unwrap()
                .tree
                .component::<VirtualList>(HUD_LIST)
                .unwrap()
                .action_activations()
                == 0
        );
        session.mouse(action_x, action_y, 0, false);
        assert_eq!(
            session
                .hud_editor
                .as_ref()
                .unwrap()
                .tree
                .component::<VirtualList>(HUD_LIST)
                .unwrap()
                .action_activations(),
            1
        );
        let mut events = Vec::new();
        while let Some(event) = session.poll_hud_event() {
            events.push(event);
        }
        assert!(
            events.iter().any(|event| event == "removed\t0\ttrue"),
            "{events:?}"
        );
        assert!(session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .removed());

        let widgets = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<Button>(HUD_TOOLBAR_WIDGETS)
            .unwrap()
            .bounds();
        click(&mut session, widgets);
        assert_eq!(session.hud_popup(), 1);
        let list = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<VirtualList>(HUD_LIST)
            .unwrap()
            .bounds();
        let action_x = list.x + list.width - 34.0;
        let action_y = list.y + 12.0;
        assert_eq!(
            session
                .hud_editor
                .as_ref()
                .unwrap()
                .tree
                .component::<VirtualList>(HUD_LIST)
                .unwrap()
                .action_activations(),
            1
        );
        assert!(
            session.mouse(action_x, action_y, 0, true),
            "second list down: {list:?} at {action_x},{action_y}"
        );
        session.mouse(action_x, action_y, 0, false);
        assert_eq!(
            session
                .hud_editor
                .as_ref()
                .unwrap()
                .tree
                .component::<VirtualList>(HUD_LIST)
                .unwrap()
                .action_activations(),
            2
        );
        let mut events = Vec::new();
        while let Some(event) = session.poll_hud_event() {
            events.push(event);
        }
        assert!(
            events.iter().any(|event| event == "restore\t0"),
            "{events:?}"
        );
        assert!(!session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<HudWidget>(ComponentId(2000))
            .unwrap()
            .removed());
    }

    #[test]
    fn production_hud_widget_drawer_opens_without_a_selected_widget() {
        let mut session = Session::hud_editor(
            640.0,
            360.0,
            2.0,
            Theme::maple_graphite(),
            None,
            vec![HudEditorItem {
                id: "fps".into(),
                label: "FPS".into(),
                bounds: Rect::new(80.0, 90.0, 54.0, 18.0),
                enabled: true,
                removed: false,
                locked: false,
                group: 0,
            }],
            None,
            HUD_FEATURES_ALL,
        );
        let widgets = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .component::<Button>(HUD_TOOLBAR_WIDGETS)
            .unwrap()
            .bounds();
        click(&mut session, widgets);
        let editor = session.hud_editor.as_ref().unwrap();
        assert!(editor.list_open);
        let list = editor
            .tree
            .component::<VirtualList>(HUD_LIST)
            .unwrap()
            .bounds();
        assert!(list.width > 100.0 && list.height > 36.0, "{list:?}");
    }

    #[test]
    fn a_removed_hud_widget_leaves_its_place_to_the_one_shown_there() {
        let item = |id: &str, x: f32, removed: bool| HudEditorItem {
            id: id.into(),
            label: id.into(),
            bounds: Rect::new(x, 90.0, 54.0, 18.0),
            enabled: true,
            removed,
            locked: false,
            group: 0,
        };
        let mut session = Session::hud_editor(
            640.0,
            360.0,
            2.0,
            Theme::maple_graphite(),
            None,
            vec![item("fps", 80.0, false), item("combo", 70.0, true)],
            None,
            HUD_FEATURES_ALL,
        );
        let alone = session.render(600.0, 20.0);
        assert_eq!(
            session.render(72.0, 98.0),
            alone,
            "no outline for what is not shown"
        );
        click(&mut session, Rect::new(90.0, 92.0, 10.0, 10.0));
        let editor = session.hud_editor.as_mut().unwrap();
        assert_eq!(editor.selected, Some(0));
        let toolbar = editor.tree.component::<Panel>(HUD_ACTION_PANEL).unwrap();
        assert!(toolbar.bounds().x >= 0.0, "{:?}", toolbar.bounds());
        let selects = std::iter::from_fn(|| editor.poll())
            .filter(|event| event.starts_with("select"))
            .count();
        assert_eq!(selects, 1);
    }

    #[test]
    fn production_hud_editor_keeps_the_host_theme_through_layout_and_render() {
        let theme = Theme::forest();
        let mut session = Session::hud_editor(
            640.0,
            360.0,
            2.0,
            theme,
            None,
            vec![HudEditorItem {
                id: "fps".into(),
                label: "FPS".into(),
                bounds: Rect::new(80.0, 90.0, 54.0, 18.0),
                enabled: true,
                removed: false,
                locked: false,
                group: 0,
            }],
            Some(0),
            HUD_FEATURES_ALL,
        );

        let _ = session.render(8.0, 8.0);
        let colors = session
            .hud_editor
            .as_ref()
            .unwrap()
            .tree
            .context()
            .theme()
            .colors;
        assert_eq!(colors.primary, theme.colors.primary);
        assert_eq!(colors.surface, theme.colors.surface);
        assert_eq!(colors.text, theme.colors.text);
    }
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
        session.dialog.open(session.tree.context());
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
                hero_title: "Multiplayer".into(),
                hero_description: "Explore your saved and featured servers.".into(),
                primary_action: "Browse servers".into(),
                runtime_label: "1.8.9 · Legacy Fabric".into(),
                account: "A Maple player".into(),
                enabled_modules: 7,
                module_total: 12,
                unread: 2,
                quick_actions: dashboard_actions(),
                featured: vec![("Featured world".into(), "Survival".into())],
                geometry: {
                    let rects = [
                        [0.0, 0.0, 430.0, 64.0],
                        [302.0, 18.0, 116.0, 28.0],
                        [0.0, 69.0, 430.0, 10.0],
                        [0.0, 83.0, 212.0, 48.0],
                        [218.0, 83.0, 212.0, 48.0],
                        [0.0, 137.0, 212.0, 48.0],
                        [218.0, 137.0, 212.0, 48.0],
                        [438.0, 72.0, 182.0, 168.0],
                        [450.0, 84.0, 158.0, 9.0],
                        [450.0, 99.0, 158.0, 1.0],
                        [450.0, 108.0, 158.0, 30.0],
                        [450.0, 142.0, 158.0, 30.0],
                        [450.0, 176.0, 158.0, 30.0],
                        [450.0, 210.0, 158.0, 26.0],
                        [0.0, 193.0, 430.0, 10.0],
                        [0.0, 207.0, 430.0, 28.0],
                        [0.0, 239.0, 0.0, 0.0],
                        [1.0, 10.0, 3.0, 44.0],
                    ];
                    rects.into_iter().flatten().collect()
                },
                palette: vec![
                    0xFF191C21u32 as i32,
                    0xFF262A31u32 as i32,
                    0xFF30353Du32 as i32,
                    0x24464F58,
                    0x528EA0B2,
                    0xFFF3F1E9u32 as i32,
                    0xFFB5B8BEu32 as i32,
                    0xFFE25303u32 as i32,
                    0xFFFF9A57u32 as i32,
                    0xFFB94000u32 as i32,
                    0xFF4B3327u32 as i32,
                    0xFFEF5350u32 as i32,
                    0xFF2D1619u32 as i32,
                    0xFF25292Fu32 as i32,
                    0xFF171717u32 as i32,
                    0x1EFFFFFF,
                    0xFF25292Fu32 as i32,
                    0xFF25292Fu32 as i32,
                    0xFF30343Bu32 as i32,
                    0xFF78A487u32 as i32,
                    0xF5E25303u32 as i32,
                    0x38FFFFFFu32 as i32,
                    0xFFA5A09Bu32 as i32,
                    1,
                ],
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
        let frame = session.render(0.0, 0.0);
        assert!(frame.len() > 100);
        let runtime_label = "1.8.9 · Legacy Fabric".as_bytes();
        assert!(frame
            .windows(runtime_label.len())
            .any(|window| window == runtime_label));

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

    #[test]
    fn dashboard_omits_hidden_session_heading_and_divider_on_compact_viewports() {
        let session = Session::dashboard(
            284.0,
            160.0,
            3.0,
            None,
            DashboardData {
                in_world: false,
                hero_title: "Multiplayer".into(),
                hero_description: "Saved and featured servers.".into(),
                primary_action: "Browse servers".into(),
                runtime_label: "1.21.11 · Fabric".into(),
                account: "Player".into(),
                enabled_modules: 1,
                module_total: 1,
                unread: 0,
                quick_actions: dashboard_actions(),
                featured: Vec::new(),
                geometry: vec![0.0; 72],
                palette: vec![0; PALETTE_LEN],
            },
        );

        assert!(session
            .tree
            .component::<StatusLabel>(ComponentId(125))
            .is_none());
        assert!(session
            .tree
            .component::<Divider>(ComponentId(126))
            .is_none());
    }

    #[test]
    fn hud_editor_follows_the_host_palette() {
        let palette: Vec<i32> = (0..PALETTE_LEN as i32)
            .map(|index| 0x7F00_0000 | index)
            .collect();
        let theme = theme_from_palette(&palette);
        let session = Session::hud_editor(640.0, 360.0, 2.0, theme, None, Vec::new(), None, 0);
        let editor = session.hud_editor.as_ref().unwrap();
        assert_eq!(editor.tree.context().theme().colors.surface.0, 0x7F00_0001);
        assert_eq!(editor.tree.context().theme().colors.text.0, 0x7F00_0005);
        assert!(editor.tree.context().theme().animations);

        let mut still = palette;
        still[PALETTE_LEN - 1] = 0;
        assert!(!theme_from_palette(&still).animations);
    }

    #[test]
    fn hud_editor_offers_only_the_screens_the_host_has() {
        let editor = |features| {
            Session::hud_editor(
                640.0,
                360.0,
                2.0,
                Theme::maple_graphite(),
                None,
                Vec::new(),
                None,
                features,
            )
            .hud_editor
            .unwrap()
        };
        let full = editor(HUD_FEATURES_ALL);
        let bare = editor(0);
        for id in [
            HUD_TOOLBAR_SETTINGS,
            HUD_TOOLBAR_SOCIAL,
            HUD_TOOLBAR_COSMETICS,
        ] {
            assert!(full.tree.component::<Button>(id).is_some());
            assert!(bare.tree.component::<Button>(id).is_none());
        }
        let panel = bare.tree.component::<Panel>(HUD_TOOLBAR_PANEL).unwrap();
        let done = bare.tree.component::<Button>(HUD_TOOLBAR_DONE).unwrap();
        let full_panel = full.tree.component::<Panel>(HUD_TOOLBAR_PANEL).unwrap();
        let full_done = full.tree.component::<Button>(HUD_TOOLBAR_DONE).unwrap();
        let right_inset = |panel: &Panel, done: &Button| {
            panel.bounds().x + panel.bounds().width - done.bounds().x - done.bounds().width
        };
        assert!(panel.bounds().width < full_panel.bounds().width);
        assert_eq!(right_inset(panel, done), right_inset(full_panel, full_done));
    }

    fn editor_with_fps(selected: Option<usize>) -> HudEditorState {
        HudEditorState::new(
            640.0,
            360.0,
            2.0,
            Theme::maple_graphite(),
            vec![HudEditorItem {
                id: "fps".into(),
                label: "FPS".into(),
                bounds: Rect::new(80.0, 90.0, 54.0, 18.0),
                enabled: true,
                removed: false,
                locked: false,
                group: 0,
            }],
            selected,
            0,
            None,
        )
    }

    #[test]
    fn hud_editor_context_menu_owns_the_keyboard_until_it_closes() {
        let mut editor = editor_with_fps(None);
        let is_open = |editor: &HudEditorState| {
            editor
                .tree
                .component::<ContextMenu>(HUD_CONTEXT_MENU)
                .unwrap()
                .is_open()
        };
        editor.mouse(100.0, 98.0, 1, true);
        assert!(is_open(&editor));
        assert!(editor.key(256, true, Modifiers::default()));
        assert!(!is_open(&editor));
        assert_eq!(editor.selected, Some(0), "Escape closes only the menu");

        editor.mouse(100.0, 98.0, 1, true);
        editor.key(264, true, Modifiers::default());
        editor.key(257, true, Modifiers::default());
        assert!(
            editor.items[0].removed,
            "the second entry removes the widget"
        );
    }

    #[test]
    fn hud_editor_hides_the_setting_control_while_settings_are_closed() {
        let mut editor = editor_with_fps(Some(0));
        editor.set_settings(vec![HudSetting {
            hint: String::new(),
            group: String::new(),
            key: "format".into(),
            label: "Format".into(),
            kind: "CHOICE".into(),
            value: "Maple".into(),
            default: "Maple".into(),
            choices: vec!["Maple".into()],
            min: 0.0,
            max: 0.0,
            step: 0.0,
            active: true,
            unit: String::new(),
        }]);
        let bounds = |editor: &HudEditorState| {
            editor
                .tree
                .component::<Dropdown>(HUD_SETTINGS_CONTROL)
                .unwrap()
                .bounds()
        };
        assert!(bounds(&editor).x < 0.0);
        editor.activate(HUD_ACTION_CUSTOMIZE);
        assert!(bounds(&editor).x > 0.0);
    }

    #[test]
    fn hud_editor_settings_show_their_values_and_fit_the_panel() {
        let row = |key: &str, kind: &str, value: &str, active: bool| HudSetting {
            hint: String::new(),
            group: String::new(),
            key: key.into(),
            label: key.into(),
            kind: kind.into(),
            value: value.into(),
            default: value.into(),
            choices: Vec::new(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            active,
            unit: "%".into(),
        };
        assert_eq!(
            row("scale", "SLIDER", "80", true).row_value(),
            RowValue {
                content: RowContent::Text("80%".into()),
                active: true
            }
        );
        assert_eq!(
            row("border", "TOGGLE", "false", false).row_value(),
            RowValue {
                content: RowContent::Text("Off".into()),
                active: false
            }
        );
        let mut editor = editor_with_fps(Some(0));
        let rows = || {
            let mut rows = vec![row("color", "COLOR", "#FF0000", true)];
            rows.extend((0..9).map(|i| row(&format!("option {i}"), "SLIDER", "80", true)));
            rows
        };
        editor.set_settings(rows());
        editor.activate(HUD_ACTION_CUSTOMIZE);
        for selected in [0, 9] {
            editor.selected_setting = selected;
            editor.set_settings(rows());
            let tree = &editor.tree;
            let list = tree
                .component::<VirtualList>(HUD_SETTINGS_LIST)
                .unwrap()
                .bounds();
            let control = tree
                .component::<ColorPicker>(HUD_SETTINGS_CONTROL)
                .map(|picker| picker.bounds())
                .or_else(|| {
                    tree.component::<Slider>(HUD_SETTINGS_CONTROL)
                        .map(|slider| slider.bounds())
                })
                .unwrap();
            let reset = tree
                .component::<Button>(HUD_RESET_POSITION)
                .unwrap()
                .bounds();
            assert!(list.y + list.height <= control.y, "{selected}");
            assert!(control.y + control.height <= reset.y, "{selected}");
        }
    }

    #[test]
    fn hud_editor_controls_survive_the_host_sending_their_value_back() {
        let mut editor = editor_with_fps(Some(0));
        editor.open_settings();
        let row = |kind: &str, value: &str| HudSetting {
            key: "option".into(),
            label: "Option".into(),
            hint: String::new(),
            group: String::new(),
            kind: kind.into(),
            value: value.into(),
            default: value.into(),
            choices: Vec::new(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            active: true,
            unit: "%".into(),
        };
        editor.set_settings(vec![row("SLIDER", "50")]);
        let slider = editor.tree.bounds(HUD_SETTINGS_CONTROL).unwrap();
        let y = slider.y + slider.height * 0.5;
        editor.mouse(slider.x, y, 0, true);
        editor.set_settings(vec![row("SLIDER", "0")]);
        editor.pending.clear();
        editor.pointer_move(slider.x + slider.width, y);
        assert_eq!(editor.poll().as_deref(), Some("setting\toption\t100"));
        editor.mouse(slider.x + slider.width, y, 0, false);

        // Maple stores colors as #RRGGBB; anything else would fall back to the option's default.
        editor.set_settings(vec![row("COLOR", "#E25303")]);
        editor.pending.clear();
        let picker = editor.tree.bounds(HUD_SETTINGS_CONTROL).unwrap();
        editor.mouse(picker.x + 9.0, picker.y + 9.0, 0, true);
        let event = editor.poll().unwrap();
        let color = event.strip_prefix("setting\toption\t#").unwrap();
        assert_eq!(color.len(), 6, "{event}");
    }

    #[test]
    fn holding_alt_places_a_widget_without_snapping() {
        let dragged = |alt: bool| {
            let mut editor = editor_with_fps(Some(0));
            if alt {
                editor.key(KEY_LEFT_ALT, true, Modifiers::default());
            }
            editor.mouse(90.0, 95.0, 0, true);
            editor.pointer_move(101.0, 108.0);
            editor.mouse(101.0, 108.0, 0, false);
            editor.items[0].bounds
        };
        let free = dragged(true);
        assert_eq!((free.x, free.y), (91.0, 103.0));
        let snapped = dragged(false);
        assert_ne!((snapped.x, snapped.y), (91.0, 103.0));
    }

    #[test]
    fn hud_editor_settings_open_beside_the_widget_they_change() {
        for x in [20.0, 520.0] {
            let mut editor = editor_with_fps(Some(0));
            let widget = Rect::new(x, 200.0, 54.0, 18.0);
            editor.items[0].bounds = widget;
            editor.activate(HUD_ACTION_CUSTOMIZE);
            let panel = editor
                .tree
                .component::<Panel>(HUD_SETTINGS_PANEL)
                .unwrap()
                .bounds();
            assert_eq!(hud_rect_overlap(panel, widget), 0.0, "{x}");
        }
    }

    #[test]
    fn hud_editor_offers_layouts_and_undo() {
        let mut editor = editor_with_fps(Some(0));
        editor.activate(HUD_TOOLBAR_WIDGETS);
        editor.activate(HUD_LAYOUTS);
        assert_eq!(editor.visible_layouts.len(), 4);
        editor.pending.clear();
        let list = editor
            .tree
            .component::<VirtualList>(HUD_LIST)
            .unwrap()
            .bounds();
        let use_row = |editor: &mut HudEditorState, row: f32| {
            let (x, y) = (list.x + list.width - 20.0, list.y + 24.0 * row + 12.0);
            editor.mouse(x, y, 0, true);
            editor.mouse(x, y, 0, false);
        };
        use_row(&mut editor, 2.0);
        assert_eq!(
            editor.pending.drain(..).collect::<Vec<_>>(),
            ["layout\tpvp"]
        );
        assert_eq!(editor.selected, None);
        assert_eq!(editor.visible_layouts.len(), 5);
        use_row(&mut editor, 4.0);
        assert_eq!(
            editor.pending.drain(..).collect::<Vec<_>>(),
            ["layout\tundo"]
        );
        assert_eq!(editor.visible_layouts.len(), 4);
        editor.activate(HUD_LAYOUTS_BACK);
        assert_eq!(editor.visible_items, [0]);
    }

    fn editor_with_widgets(items: &[(&str, Rect)]) -> HudEditorState {
        let items = items
            .iter()
            .map(|(id, bounds)| HudEditorItem {
                id: (*id).into(),
                label: (*id).into(),
                bounds: *bounds,
                enabled: true,
                removed: false,
                locked: false,
                group: 0,
            })
            .collect();
        HudEditorState::new(
            640.0,
            360.0,
            2.0,
            Theme::maple_graphite(),
            items,
            Some(0),
            HUD_FEATURES_ALL,
            None,
        )
    }

    fn events(editor: &mut HudEditorState) -> Vec<String> {
        editor.pending.drain(..).collect()
    }

    #[test]
    fn hud_editor_links_a_widget_to_whatever_it_touches() {
        let fps = Rect::new(80.0, 90.0, 54.0, 18.0);
        let mut editor = editor_with_widgets(&[
            ("fps", fps),
            ("below", Rect::new(80.0, 112.0, 40.0, 18.0)),
            ("right", Rect::new(134.0, 90.0, 40.0, 18.0)),
            ("corner", Rect::new(136.0, 110.0, 40.0, 18.0)),
            ("far", Rect::new(300.0, 90.0, 40.0, 18.0)),
        ]);
        editor.activate(HUD_ACTION_LINK);
        assert_eq!(events(&mut editor), ["link\t0\t1\t2"]);
        editor.sync_widget(0, fps, 1 | (1 << 8));
        editor.activate(HUD_ACTION_LINK);
        assert_eq!(events(&mut editor), ["unlink\t0"]);
        let toolbar = |editor: &HudEditorState| {
            let panel = editor.tree.component::<Panel>(HUD_ACTION_PANEL).unwrap();
            panel.bounds()
        };
        let bar = toolbar(&editor);
        editor.mouse(bar.x + 1.0, bar.y + 9.0, 0, true);
        editor.mouse(bar.x + 1.0, bar.y + 9.0, 0, false);
        assert_eq!(editor.selected, Some(0));
        editor.mouse(500.0, 250.0, 0, true);
        editor.mouse(500.0, 250.0, 0, false);
        assert_eq!(editor.selected, None);
        assert_eq!(toolbar(&editor).width, 0.0, "it goes with the selection");
        editor.select_item(4);
        editor.pending.clear();
        editor.activate(HUD_ACTION_LINK);
        assert!(editor.pending.is_empty(), "nothing is beside it");
    }

    #[test]
    fn hud_editor_moves_and_locks_linked_widgets_together() {
        let fps = Rect::new(80.0, 90.0, 54.0, 18.0);
        let ping = Rect::new(80.0, 108.0, 40.0, 18.0);
        let clock = Rect::new(300.0, 200.0, 40.0, 18.0);
        let mut editor = editor_with_widgets(&[("fps", fps), ("ping", ping), ("clock", clock)]);
        editor.sync_widget(0, fps, 1 | (1 << 8));
        editor.sync_widget(1, ping, 1 | (1 << 8));
        editor.pending.clear();
        editor.mouse(90.0, 95.0, 0, true);
        editor.pending.clear();
        editor.pointer_move(130.0, 135.0);
        editor.mouse(130.0, 135.0, 0, false);
        assert_eq!(
            events(&mut editor),
            [
                "move\t0\t120.00\t132.00\t54.00\t18.00",
                "move\t1\t120.00\t150.00\t40.00\t18.00"
            ]
        );
        assert_eq!(editor.items[2].bounds, clock);
        assert_eq!(
            editor
                .tree
                .component::<HudWidget>(ComponentId(2001))
                .unwrap()
                .bounds(),
            Rect::new(120.0, 150.0, 40.0, 18.0)
        );
        editor.activate(HUD_ACTION_LOCK);
        assert_eq!(events(&mut editor), ["locked\t0\ttrue", "locked\t1\ttrue"]);
    }

    #[test]
    fn hud_editor_gives_a_look_to_all_after_asking_and_takes_it_back() {
        let mut editor = editor_with_fps(Some(0));
        let toggle = |value: &str| HudSetting {
            key: "background".into(),
            label: "Background".into(),
            kind: "TOGGLE".into(),
            value: value.into(),
            default: "false".into(),
            choices: Vec::new(),
            min: 0.0,
            max: 1.0,
            step: 1.0,
            active: true,
            unit: String::new(),
            hint: String::new(),
            group: String::new(),
        };
        let place = |editor: &HudEditorState, id| {
            let bounds = editor.tree.component::<Button>(id).unwrap().bounds();
            (bounds.width > 0.0).then_some(bounds)
        };
        editor.open_settings();
        assert_eq!(place(&editor, HUD_LOOK), None, "it has no look to give");
        editor.set_settings(vec![toggle("true")]);
        editor.pending.clear();
        let apply = place(&editor, HUD_LOOK).unwrap();
        let click = |editor: &mut HudEditorState, at: Rect| {
            let (x, y) = (at.x + at.width * 0.5, at.y + at.height * 0.5);
            editor.mouse(x, y, 0, true);
            editor.mouse(x, y, 0, false);
        };
        click(&mut editor, apply);
        assert!(editor.pending.is_empty(), "it asks first");
        let yes = editor.resize_dialog.confirm_bounds(editor.tree.context());
        click(&mut editor, yes);
        assert_eq!(events(&mut editor), ["look\t0"]);
        for _ in 0..4 {
            editor.frame(0.2);
        }
        assert_eq!(place(&editor, HUD_LOOK), None);
        let undo = place(&editor, HUD_LOOK_UNDO).unwrap();
        click(&mut editor, undo);
        assert_eq!(events(&mut editor), ["look-undo"]);
        assert!(place(&editor, HUD_LOOK).is_some());
    }

    #[test]
    fn hud_editor_does_not_highlight_widgets_behind_a_panel() {
        let mut editor = editor_with_widgets(&[
            ("fps", Rect::new(80.0, 90.0, 54.0, 18.0)),
            ("armor", Rect::new(560.0, 100.0, 54.0, 18.0)),
        ]);
        let hovered = |editor: &mut HudEditorState| {
            editor.render(580.0, 109.0);
            let id = ComponentId(2001);
            editor.tree.component::<HudWidget>(id).unwrap().hovered()
        };
        assert!(hovered(&mut editor));
        editor.activate(HUD_ACTION_CUSTOMIZE);
        assert!(!hovered(&mut editor));
    }

    #[test]
    fn hud_editor_find_shortcut_types_into_the_filter() {
        let mut editor = editor_with_fps(Some(0));
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        assert!(editor.key(70, true, control));
        editor.key(70, false, control);
        editor.key(80, true, Modifiers::default());
        assert!(editor.text("p".into()));
        editor.key(80, false, Modifiers::default());
        editor.render(10.0, 10.0);
        assert!(editor.text("z".into()));
        assert_eq!(editor.search, "pz");
        assert!(editor.visible_items.is_empty());
        assert_eq!(editor.selected, Some(0));
        assert!(
            editor.pending.is_empty(),
            "filtering changes nothing on the HUD"
        );
    }

    #[test]
    fn hud_editor_panels_leave_the_toolbar_reachable() {
        let mut session = hud_session();
        let editor = session.hud_editor.as_mut().unwrap();
        editor.activate(HUD_TOOLBAR_WIDGETS);
        let panel = editor.tree.component::<Panel>(HUD_LIST_PANEL).unwrap();
        let done = editor.tree.component::<Button>(HUD_TOOLBAR_DONE).unwrap();
        assert!(panel.bounds().intersection(done.bounds()).is_empty());
        assert!(panel.bounds().height >= 164.0);
    }
}
