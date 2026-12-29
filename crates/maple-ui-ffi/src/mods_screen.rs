//! The Mods screen: a searchable catalogue of features, the options of each one, and the appearance options.
//!
//! The host owns the features and their values. It describes them with [`ModEntry`] and [`HudSetting`] rows, reads what the
//! player did from [`ModsScreen::poll`], applies it, and sends the new state back. Events are tab-separated:
//! `enabled <mod> <bool>`, `favorite <mod> <bool>`, `open <mod>`, `page mods|appearance`, `setting <key> <value>`, `reset`,
//! `position <mod>`, `navigate hud|done`, `page profiles|keys`, `profile create <name>`, `profile load|save|share|delete <row>`,
//! `profile share_current|import`, `key listen|clear <row>`, `key reset`.
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

use maple_ui_components::{
    Button, ButtonStyle, CardAction, CardGrid, ColorPicker, ColorSwatch, Container, Dialog,
    DialogAction, Dropdown, EmptyState, FeatureIcon, GridCard, HostPreview, NavigationItem,
    NavigationList, Panel, Paragraph, SearchField, SettingRow, Slider, Switch, Tabs, TextField,
    ThemeGallery,
};
use maple_ui_core::{
    Align, Color, Component, ComponentId, ComponentSize, ContainerLayout, Dimension, Justify, Key,
    LayoutItem, Modifiers, Padding, Point, Rect, TextMeasurer, TextStyle, TextureHandle, Theme,
    UiEvent, UiTree,
};
use maple_ui_render::CommandBuffer;

mod pages;
mod waypoints;
use pages::{Bindings, Profiles, NAME};
use waypoints::{WaypointForm, Waypoints, ICON_PIN, PLACE_FIELD, TITLE_FIELD};

use crate::{map_key, parse_maple_color, quantize, HudSetting};

const ROOT: ComponentId = ComponentId(1);
const WINDOW: ComponentId = ComponentId(2);
const SIDEBAR: ComponentId = ComponentId(3);
const EDIT_HUD: ComponentId = ComponentId(5);
const NAVIGATION: ComponentId = ComponentId(6);
const CONTENT: ComponentId = ComponentId(7);
const HEADER: ComponentId = ComponentId(8);
const TITLES: ComponentId = ComponentId(9);
const TITLE: ComponentId = ComponentId(10);
const SUBTITLE: ComponentId = ComponentId(11);
const BACK: ComponentId = ComponentId(12);
const CLOSE: ComponentId = ComponentId(13);
const FAVORITE: ComponentId = ComponentId(14);
const PAGE_ICON: ComponentId = ComponentId(15);
const FILTERS: ComponentId = ComponentId(20);
const TAB_WIDTH: f32 = 52.0;
const MIN_TAB_WIDTH: f32 = 48.0;
const MIN_SEARCH_WIDTH: f32 = 96.0;
const HEADER_SEARCH_WIDTH: f32 = 150.0;
const CATEGORIES: ComponentId = ComponentId(21);
const SEARCH: ComponentId = ComponentId(22);
const FAVORITES_ONLY: ComponentId = ComponentId(23);
const GRID: ComponentId = ComponentId(24);
const EMPTY: ComponentId = ComponentId(25);
const DETAIL: ComponentId = ComponentId(30);
const ABOUT: ComponentId = ComponentId(31);
const DESCRIPTION: ComponentId = ComponentId(32);
const NOTE: ComponentId = ComponentId(33);
const PREVIEW: ComponentId = ComponentId(34);
const ENABLED_ROW: ComponentId = ComponentId(35);
const ENABLED: ComponentId = ComponentId(36);
const SPACER: ComponentId = ComponentId(37);
const POSITION: ComponentId = ComponentId(38);
const RESET: ComponentId = ComponentId(39);
const OPTIONS: ComponentId = ComponentId(40);
const NO_OPTIONS: ComponentId = ComponentId(41);
const PICKER: ComponentId = ComponentId(42);
const DIALOG: ComponentId = ComponentId(43);
/// Option `n` uses `FIRST_ROW + 2n` for its row and the next id for its control.
const FIRST_ROW: u64 = 1000;
const FIRST_GROUP: u64 = 5000;

const ICON_SETTINGS: u32 = 8;
const ICON_LIST: u32 = 11;
const ICON_BACK: u32 = 14;
const ICON_STAR: u32 = 18;
pub(crate) const ICON_SEARCH: u32 = 21;
const ICON_CLOSE: u32 = 23;
const ICON_HUD: u32 = 27;
const ICON_APPEARANCE: u32 = 29;
const ICON_KEY: u32 = 60;
const KEY_F: u32 = 70;

/// Strings and numbers per feature in the host's flat arrays.
pub(crate) const MOD_STRINGS: usize = 5;
pub(crate) const MOD_NUMBERS: usize = 3;

pub(crate) struct ModEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    /// Why the feature cannot be switched, or empty.
    pub note: String,
    pub icon: u32,
    pub enabled: bool,
    pub favorite: bool,
    pub switchable: bool,
    /// The host widget to preview, for features that draw on the HUD.
    pub widget: Option<u32>,
}

impl ModEntry {
    pub fn parse(strings: &[String], numbers: &[i32]) -> Vec<Self> {
        strings
            .chunks_exact(MOD_STRINGS)
            .zip(numbers.chunks_exact(MOD_NUMBERS))
            .map(|(text, number)| Self {
                id: text[0].clone(),
                name: text[1].clone(),
                description: text[2].clone(),
                category: text[3].clone(),
                note: text[4].clone(),
                icon: number[0].max(0) as u32,
                enabled: number[1] & 1 != 0,
                favorite: number[1] & 2 != 0,
                switchable: number[1] & 4 != 0,
                widget: u32::try_from(number[2]).ok(),
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Page {
    Mods,
    Mod(usize),
    Appearance,
    Profiles,
    Waypoints,
    Keys,
}

impl Page {
    /// Its place in the navigation.
    fn destination(self) -> usize {
        match self {
            Self::Mods | Self::Mod(_) => 0,
            Self::Profiles => 1,
            Self::Waypoints => 2,
            Self::Keys => 3,
            Self::Appearance => 4,
        }
    }
}

pub(crate) struct ModsScreen {
    tree: UiTree,
    commands: CommandBuffer,
    dialog: Dialog,
    mods: Vec<ModEntry>,
    settings: Vec<HudSetting>,
    page: Page,
    /// The page the host opened the screen at, where Escape closes it instead of going back to the list.
    home: Option<Page>,
    category: String,
    favorites_only: bool,
    /// Width shared by the category tabs and the search field; zero in a narrow window, which has no tabs.
    filter_room: f32,
    query: String,
    grid_scroll: f32,
    /// The feature the keyboard is on, so returning from its options lands on the same card.
    grid_focus: usize,
    /// The mods behind the visible cards.
    shown: Vec<usize>,
    /// The color option whose picker is open.
    editing_color: Option<String>,
    activations: HashMap<ComponentId, u32>,
    /// The page the components belong to.
    built: Page,
    /// The page has to be built again once nothing is being dragged.
    stale: bool,
    pending: VecDeque<String>,
    /// The event to send when the player agrees to what the dialog asks.
    confirmed: String,
    profiles: Profiles,
    bindings: Bindings,
    /// The name being typed for a new profile.
    new_profile: String,
    waypoints: Waypoints,
    waypoint_form: WaypointForm,
    /// The form was sent and the host has not answered yet.
    waypoint_sent: bool,
}

impl ModsScreen {
    pub fn new(
        width: f32,
        height: f32,
        scale: f32,
        theme: Theme,
        text_measurer: Option<Arc<dyn TextMeasurer>>,
    ) -> Self {
        let mut tree = UiTree::new(width, height, scale);
        tree.set_theme(theme);
        if let Some(measurer) = text_measurer {
            tree.set_text_measurer(measurer);
        }
        let mut screen = Self {
            tree,
            commands: CommandBuffer::new(),
            dialog: Dialog::new(DIALOG, "Reset options", "").with_actions("Reset", "Cancel"),
            mods: Vec::new(),
            settings: Vec::new(),
            page: Page::Mods,
            home: None,
            category: String::new(),
            favorites_only: false,
            filter_room: 0.0,
            query: String::new(),
            grid_scroll: 0.0,
            grid_focus: 0,
            shown: Vec::new(),
            editing_color: None,
            activations: HashMap::new(),
            built: Page::Mods,
            stale: false,
            pending: VecDeque::new(),
            confirmed: String::new(),
            profiles: Profiles::default(),
            bindings: Bindings::default(),
            new_profile: String::new(),
            waypoints: Waypoints::default(),
            waypoint_form: WaypointForm::default(),
            waypoint_sent: false,
        };
        screen.rebuild();
        screen
    }

    pub fn tree(&self) -> &UiTree {
        &self.tree
    }
    pub fn tree_mut(&mut self) -> &mut UiTree {
        &mut self.tree
    }

    // ---- from the host -------------------------------------------------------------------------------------------------

    /// Replaces the features. The page stays open as long as its feature still exists.
    pub fn set_mods(&mut self, mods: Vec<ModEntry>) {
        let same =
            self.mods.len() == mods.len() && self.mods.iter().zip(&mods).all(|(a, b)| a.id == b.id);
        self.mods = mods;
        if same {
            self.refresh();
            return;
        }
        if matches!(self.page, Page::Mod(_)) {
            self.page = Page::Mods;
        }
        self.rebuild();
    }

    /// The options of the open page. Values are updated in place, so a slider can be dragged while they arrive.
    pub fn set_settings(&mut self, settings: Vec<HudSetting>) {
        let same = self.settings.len() == settings.len()
            && self
                .settings
                .iter()
                .zip(&settings)
                .all(|(a, b)| a.key == b.key && a.kind == b.kind && a.choices == b.choices);
        self.settings = settings;
        if same {
            self.show_values();
        } else {
            self.editing_color = None;
            self.rebuild();
        }
    }

    /// Opens a page as if the player had: a feature's index, -1 for the list, -2 for the appearance options,
    /// -3 for the profiles, -4 for the key binds. The first one is where the screen starts.
    pub fn open_page(&mut self, page: i32) {
        let page = match usize::try_from(page) {
            Ok(index) if index < self.mods.len() => Page::Mod(index),
            Err(_) if page == -2 => Page::Appearance,
            Err(_) if page == -3 => Page::Profiles,
            Err(_) if page == -4 => Page::Keys,
            Err(_) if page == -5 => Page::Waypoints,
            _ => Page::Mods,
        };
        self.home.get_or_insert(page);
        self.open(page);
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.tree.set_theme(theme);
        // The font may have changed too, so everything is built again, but never under a control that is being dragged.
        self.stale = true;
    }

    // ---- building ------------------------------------------------------------------------------------------------------

    fn add(&mut self, parent: ComponentId, component: impl Component + 'static, item: LayoutItem) {
        let id = component.id();
        self.tree
            .add(Some(parent), Box::new(component))
            .expect("unique id and mounted parent");
        self.tree.set_layout_item(id, item);
    }

    fn add_container(
        &mut self,
        parent: ComponentId,
        id: ComponentId,
        layout: ContainerLayout,
        item: LayoutItem,
    ) {
        self.add(parent, Container::new(id), item);
        self.tree.set_container_layout(id, layout);
    }

    fn add_icon_button(&mut self, parent: ComponentId, id: ComponentId, label: &str, icon: u32) {
        let colors = self.tree.context().theme().colors;
        let mut button = Button::new(id, label)
            .with_atlas_icon(icon)
            .with_atlas_icon_extent(11.0)
            .with_style(ButtonStyle::Outline);
        button.set_atlas_icon_color(colors.muted);
        button.set_atlas_icon_hover_color(colors.text);
        self.add(parent, button, LayoutItem::fixed(24.0, 24.0));
    }

    /// Creates the open page. Only called when what is on it changes, never for new values.
    fn rebuild(&mut self) {
        let focused = self.tree.context().focused();
        let scroll = (self.built == self.page)
            .then(|| self.tree.scroll_offset(OPTIONS))
            .flatten();
        self.built = self.page;
        self.stale = false;
        self.remember_grid();
        self.tree.remove(ROOT);
        self.activations.clear();
        let viewport = self.tree.context().viewport();
        self.dialog
            .set_bounds(Rect::new(0.0, 0.0, viewport.width, viewport.height));
        self.tree
            .add(None, Box::new(Container::new(ROOT)))
            .expect("the root was removed");
        self.tree.set_container_layout(
            ROOT,
            ContainerLayout::column(0.0)
                .align(Align::Center)
                .justify(Justify::Center),
        );
        let width = (viewport.width - 16.0).clamp(0.0, 620.0);
        let height = (viewport.height - 16.0).clamp(0.0, 344.0);
        let compact = width < 440.0;
        // The row of filters without the paddings, the sidebar and the favorites button.
        self.filter_room = if compact { 0.0 } else { width - 182.0 };
        self.add(
            ROOT,
            Panel::new(WINDOW, "").with_shadow_spread(10.0),
            LayoutItem::fixed(width, height),
        );
        self.tree.set_container_layout(
            WINDOW,
            ContainerLayout::row(10.0).padded(Padding::all(if compact { 6.0 } else { 10.0 })),
        );
        self.build_sidebar(compact);
        self.add_container(
            WINDOW,
            CONTENT,
            ContainerLayout::column(8.0),
            LayoutItem::fill(),
        );
        self.add_container(
            CONTENT,
            HEADER,
            ContainerLayout::row(6.0).align(Align::Center),
            row_item(28.0),
        );
        match self.page {
            Page::Mods => self.build_mods(),
            Page::Mod(index) => self.build_mod(index, width),
            Page::Appearance => self.build_appearance(),
            Page::Profiles => self.build_profiles(compact),
            Page::Keys => self.build_keys(),
            Page::Waypoints => self.build_waypoints(),
        }
        self.tree.layout();
        self.refresh();
        if let Some(scroll) = scroll {
            self.tree.set_scroll_offset(OPTIONS, scroll);
        }
        if let Some(id) = focused {
            self.tree.focus_component(id);
        }
    }

    fn build_sidebar(&mut self, compact: bool) {
        let background = self.tree.context().theme().colors.background;
        let mut sidebar = Panel::new(SIDEBAR, if compact { "" } else { "MAPLE" })
            .with_surface(background, self.tree.context().theme().corner_radius(1))
            .with_shadow_spread(0.0);
        if !compact {
            sidebar = sidebar.with_icon(TextureHandle(1)).with_title_y(8.0);
        }
        self.add(
            WINDOW,
            sidebar,
            LayoutItem {
                width: Dimension::Fixed(if compact { 38.0 } else { 122.0 }),
                ..LayoutItem::fill()
            },
        );
        self.tree.set_container_layout(
            SIDEBAR,
            ContainerLayout::column(8.0).padded(Padding {
                top: if compact { 4.0 } else { 36.0 },
                ..Padding::all(4.0)
            }),
        );
        let mut edit = Button::new(EDIT_HUD, "Edit HUD").with_style(ButtonStyle::Tonal);
        if compact {
            edit = edit.with_atlas_icon(ICON_HUD).with_atlas_icon_extent(12.0);
        }
        self.add(SIDEBAR, edit, row_item(26.0));
        let mut navigation = NavigationList::new(
            NAVIGATION,
            [
                NavigationItem::new("Mods").with_icon(ICON_SETTINGS),
                NavigationItem::new("Profiles").with_icon(ICON_LIST),
                NavigationItem::new("Waypoints").with_icon(ICON_PIN),
                NavigationItem::new("Key binds").with_icon(ICON_KEY),
                NavigationItem::new("Appearance").with_icon(ICON_APPEARANCE),
            ],
        );
        navigation.set_icons_only(compact);
        navigation.set_selected(self.page.destination());
        self.add(SIDEBAR, navigation, LayoutItem::default());
    }

    /// Back button, name and state of the page, and the buttons that belong to it.
    fn build_header(&mut self, title: &str, back: bool) {
        if back {
            self.add_icon_button(HEADER, BACK, "Back to all mods", ICON_BACK);
        }
        if let Page::Mod(index) = self.page {
            let icon = FeatureIcon::new(PAGE_ICON, self.mods[index].icon);
            self.add(HEADER, icon, LayoutItem::fixed(28.0, 28.0));
        }
        self.add_container(
            HEADER,
            TITLES,
            ContainerLayout::column(1.0).justify(Justify::Center),
            LayoutItem {
                height: Dimension::Fixed(25.0),
                align: None,
                ..LayoutItem::fill()
            },
        );
        self.add(
            TITLES,
            Paragraph::new(TITLE, title, TextStyle::heading())
                .strong()
                .with_max_lines(1),
            LayoutItem::default(),
        );
        self.add(
            TITLES,
            Paragraph::new(SUBTITLE, "", TextStyle::small()).with_max_lines(1),
            LayoutItem::default(),
        );
        if back {
            self.add_icon_button(HEADER, FAVORITE, "Favorite", ICON_STAR);
        }
        if self.search_in_header() {
            self.add_search(
                HEADER,
                LayoutItem {
                    width: Dimension::Fixed(HEADER_SEARCH_WIDTH),
                    height: Dimension::Fixed(24.0),
                    align: None,
                    ..LayoutItem::fill()
                },
            );
        }
        self.add_icon_button(HEADER, CLOSE, "Close", ICON_CLOSE);
    }

    /// With a single category there is nothing to choose, and tabs need room for their names.
    fn shows_tabs(&self) -> bool {
        let categories = self.categories().len();
        categories > 1 && self.filter_room >= (categories + 1) as f32 * MIN_TAB_WIDTH
    }

    /// Whether the tabs leave too little room beside them for the search field.
    fn search_in_header(&self) -> bool {
        let tabs = (self.categories().len() + 1) as f32 * TAB_WIDTH;
        self.page == Page::Mods && self.shows_tabs() && self.filter_room - tabs < MIN_SEARCH_WIDTH
    }

    fn add_search(&mut self, parent: ComponentId, item: LayoutItem) {
        let mut search = SearchField::search(SEARCH, "Search mods").with_search_icon(ICON_SEARCH);
        search.set_value(self.query.clone());
        self.add(parent, search, item);
    }

    fn build_mods(&mut self) {
        self.build_header("Mods", false);
        self.add_container(CONTENT, FILTERS, ContainerLayout::row(6.0), row_item(24.0));
        let categories = self.categories();
        if self.shows_tabs() {
            let mut tabs = Tabs::new(
                CATEGORIES,
                std::iter::once("All".to_owned()).chain(categories.iter().cloned()),
            );
            let selected = categories.iter().position(|name| *name == self.category);
            tabs.set_selected(selected.map_or(0, |index| index + 1));
            self.add(
                FILTERS,
                tabs,
                if self.search_in_header() {
                    LayoutItem::fill()
                } else {
                    LayoutItem {
                        width: Dimension::Fixed((categories.len() + 1) as f32 * TAB_WIDTH),
                        ..LayoutItem::fill()
                    }
                },
            );
        }
        if !self.search_in_header() {
            self.add_search(FILTERS, LayoutItem::fill());
        }
        self.add_icon_button(FILTERS, FAVORITES_ONLY, "Show favorites only", ICON_STAR);
        let mut grid = CardGrid::new(GRID);
        grid.set_scroll_offset(self.grid_scroll);
        self.add(CONTENT, grid, LayoutItem::fill());
        self.add(
            CONTENT,
            EmptyState::new(EMPTY, "", "").with_icon(ICON_SEARCH),
            row_item(0.0),
        );
    }

    fn build_mod(&mut self, index: usize, width: f32) {
        let entry = &self.mods[index];
        let (name, description, note, widget) = (
            entry.name.clone(),
            entry.description.clone(),
            entry.note.clone(),
            entry.widget,
        );
        self.build_header(&name, true);
        let wide = width >= 480.0;
        self.add_container(
            CONTENT,
            DETAIL,
            if wide {
                ContainerLayout::row(10.0)
            } else {
                ContainerLayout::column(6.0)
            },
            LayoutItem::fill(),
        );
        // On a small screen the description and buttons share the page with the options, so they are kept short.
        self.add_container(
            DETAIL,
            ABOUT,
            ContainerLayout::column(6.0),
            if wide {
                LayoutItem {
                    width: Dimension::Percent(0.36),
                    ..LayoutItem::fill()
                }
            } else {
                row_item(60.0)
            },
        );
        if wide {
            self.add(
                ABOUT,
                Paragraph::new(DESCRIPTION, description, TextStyle::small()).with_max_lines(5),
                LayoutItem::default(),
            );
            if let Some(widget) = widget {
                self.add(ABOUT, HostPreview::new(PREVIEW, widget), row_item(72.0));
            }
        }
        if !note.is_empty() {
            self.add(
                ABOUT,
                Paragraph::new(NOTE, note, TextStyle::small()).with_max_lines(3),
                LayoutItem::default(),
            );
        } else {
            self.add(
                ABOUT,
                SettingRow::new(ENABLED_ROW, "Enabled", "", 30.0),
                row_item(28.0),
            );
            self.tree
                .set_container_layout(ENABLED_ROW, control_layout());
            self.add(
                ENABLED_ROW,
                Switch::new(ENABLED, "Enabled").with_hidden_label(),
                LayoutItem::fixed(30.0, 20.0),
            );
        }
        let mut buttons = ABOUT;
        if wide {
            self.add(ABOUT, Container::new(SPACER), LayoutItem::fill());
        } else {
            self.add_container(ABOUT, SPACER, ContainerLayout::row(6.0), row_item(26.0));
            buttons = SPACER;
        }
        let item = if wide {
            row_item(26.0)
        } else {
            LayoutItem::fill()
        };
        if widget.is_some() {
            self.add(
                buttons,
                Button::new(POSITION, "Edit position").with_style(ButtonStyle::Tonal),
                item,
            );
        }
        if !self.settings.is_empty() {
            self.add(
                buttons,
                Button::new(RESET, "Reset options").with_style(ButtonStyle::Subtle),
                item,
            );
        }
        self.build_options(DETAIL);
    }

    fn build_appearance(&mut self) {
        self.build_header("Appearance", false);
        self.build_options(CONTENT);
        if !self.settings.is_empty() {
            self.add(
                CONTENT,
                Button::new(RESET, "Reset appearance").with_style(ButtonStyle::Subtle),
                row_item(24.0),
            );
        }
    }

    fn build_options(&mut self, parent: ComponentId) {
        self.add_container(
            parent,
            OPTIONS,
            ContainerLayout::column(4.0).scrollable(true),
            LayoutItem::fill(),
        );
        if self.settings.is_empty() {
            self.add(
                OPTIONS,
                EmptyState::new(
                    NO_OPTIONS,
                    "No options",
                    "Everything about this mod is on the left.",
                )
                .with_icon(ICON_SETTINGS),
                row_item(80.0),
            );
            return;
        }
        let mut group = None;
        for index in 0..self.settings.len() {
            let setting = &self.settings[index];
            if group.as_ref() != Some(&setting.group) {
                group = Some(setting.group.clone());
                let id = ComponentId(FIRST_GROUP + index as u64);
                let title = setting.group.to_uppercase();
                self.add(
                    OPTIONS,
                    Paragraph::new(id, title, TextStyle::small()).with_max_lines(1),
                    row_item(12.0),
                );
            }
            self.build_option(index);
        }
    }

    fn build_option(&mut self, index: usize) {
        let setting = &self.settings[index];
        let (row, control) = option_ids(index);
        let (label, value) = (setting.label.clone(), setting.value.clone());
        let (width, height) = match setting.kind.as_str() {
            "TOGGLE" => (30.0, 20.0),
            "SLIDER" => (112.0, 22.0),
            "COLOR" => (82.0, 22.0),
            "TEXT" => (150.0, 22.0),
            _ => (112.0, 22.0),
        };
        if setting.kind == "THEME" {
            let mut gallery = ThemeGallery::new(control, label, setting.themes());
            gallery.select(&value);
            self.add(OPTIONS, gallery, LayoutItem::default());
            return;
        }
        let component: Box<dyn Component> = match setting.kind.as_str() {
            "TOGGLE" => {
                let mut switch = Switch::new(control, label).with_hidden_label();
                switch.set_checked(value == "true");
                Box::new(switch)
            }
            "SLIDER" => Box::new(
                Slider::new(
                    control,
                    label,
                    setting.min,
                    setting.max,
                    value.parse().unwrap_or(setting.min),
                )
                .with_step(setting.step)
                .with_unit(setting.unit.clone())
                .with_size(ComponentSize::Compact)
                .with_hidden_label(),
            ),
            "COLOR" => {
                let mut swatch = ColorSwatch::new(control, label, parse_maple_color(&value));
                swatch.set_open(self.editing_color.as_ref() == Some(&setting.key));
                Box::new(swatch)
            }
            // The host sends the hint for an empty field where other options have their unit.
            "TEXT" => {
                let mut field = TextField::new(control, setting.unit.clone())
                    .with_max_chars(setting.max.max(1.0) as usize);
                field.set_value(value.clone());
                Box::new(field)
            }
            _ => Box::new(
                Dropdown::new(control, setting.choices.iter().map(String::as_str))
                    .with_size(ComponentSize::Compact)
                    .with_label(label),
            ),
        };
        let surface = SettingRow::new(row, setting.label.clone(), setting.hint.clone(), width);
        let color =
            (self.editing_color.as_ref() == Some(&setting.key)).then(|| parse_maple_color(&value));
        self.add(OPTIONS, surface, LayoutItem::default());
        self.tree.set_container_layout(row, control_layout());
        self.tree
            .add(Some(row), component)
            .expect("option ids are unique");
        self.tree
            .set_layout_item(control, LayoutItem::fixed(width, height));
        if let Some(color) = color {
            self.add(
                OPTIONS,
                ColorPicker::new(PICKER, color).opaque(),
                row_item(112.0),
            );
        }
    }

    // ---- showing state ---------------------------------------------------------------------------------------------------

    fn categories(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for entry in &self.mods {
            if !out.contains(&entry.category) {
                out.push(entry.category.clone());
            }
        }
        out
    }

    fn remember_grid(&mut self) {
        if let Some(grid) = self.tree.component::<CardGrid>(GRID) {
            self.grid_scroll = grid.scroll_offset();
            if let Some(index) = self.shown.get(grid.focused_card()) {
                self.grid_focus = *index;
            }
        }
    }

    fn refresh(&mut self) {
        match self.page {
            Page::Mods => self.show_cards(),
            Page::Mod(index) => self.show_mod(index),
            Page::Appearance => {
                self.set_subtitle("Colours, font and background of every Maple screen".into());
            }
            Page::Profiles | Page::Keys | Page::Waypoints => self.show_page_summary(),
        }
        self.show_values();
    }

    fn set_subtitle(&mut self, text: String) {
        if let Some(subtitle) = self.tree.component_mut::<Paragraph>(SUBTITLE) {
            if subtitle.text() != text {
                subtitle.set_text(text);
                self.tree.invalidate_layout();
            }
        }
        self.tree.layout();
    }

    fn show_cards(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.shown = (0..self.mods.len())
            .filter(|index| {
                let entry = &self.mods[*index];
                (self.category.is_empty() || entry.category == self.category)
                    && (!self.favorites_only || entry.favorite)
                    && (query.is_empty()
                        || entry.name.to_lowercase().contains(&query)
                        || entry.description.to_lowercase().contains(&query))
            })
            .collect();
        let cards = self
            .shown
            .iter()
            .map(|index| {
                let entry = &self.mods[*index];
                GridCard {
                    title: entry.name.clone(),
                    icon: entry.icon,
                    on: entry.enabled,
                    favorite: entry.favorite,
                    switchable: entry.switchable,
                    note: entry.note.clone(),
                }
            })
            .collect();
        let focus = self
            .shown
            .iter()
            .position(|index| *index == self.grid_focus);
        if let Some(grid) = self.tree.component_mut::<CardGrid>(GRID) {
            grid.set_cards(cards);
            grid.set_focused_card(focus.unwrap_or(0));
        }
        let colors = self.tree.context().theme().colors;
        if let Some(button) = self.tree.component_mut::<Button>(FAVORITES_ONLY) {
            button.set_selected(self.favorites_only);
            button.set_atlas_icon_color(if self.favorites_only {
                colors.primary
            } else {
                colors.muted
            });
        }
        let empty = self.shown.is_empty();
        let message = if self.mods.is_empty() {
            ("No mods", "This version has no mods yet.")
        } else if self.favorites_only && query.is_empty() {
            ("No favorites yet", "Use the star on a mod to keep it here.")
        } else {
            ("No matches", "Try another word or category.")
        };
        if let Some(state) = self.tree.component_mut::<EmptyState>(EMPTY) {
            state.set_text(message.0, message.1);
        }
        self.tree.set_layout_item(
            GRID,
            if empty {
                row_item(0.0)
            } else {
                LayoutItem::fill()
            },
        );
        self.tree
            .set_layout_item(EMPTY, row_item(if empty { 84.0 } else { 0.0 }));
        let on = self.mods.iter().filter(|entry| entry.enabled).count();
        self.set_subtitle(format!("{on} of {} on", self.mods.len()));
    }

    fn show_mod(&mut self, index: usize) {
        let entry = &self.mods[index];
        let (enabled, favorite) = (entry.enabled, entry.favorite);
        let state = if enabled { "On" } else { "Off" };
        let subtitle = format!("{} · {state}", entry.category);
        let colors = self.tree.context().theme().colors;
        if let Some(button) = self.tree.component_mut::<Button>(FAVORITE) {
            button.set_atlas_icon_color(if favorite {
                colors.primary
            } else {
                colors.muted
            });
            button.set_atlas_icon_hover_color(if favorite {
                colors.primary_hover
            } else {
                colors.text
            });
        }
        if let Some(switch) = self.tree.component_mut::<Switch>(ENABLED) {
            // Setting it again would cut its animation short.
            if switch.checked() != enabled {
                switch.set_checked(enabled);
            }
        }
        self.set_subtitle(subtitle);
    }

    /// Puts the host's values into the controls that show something else.
    fn show_values(&mut self) {
        for index in 0..self.settings.len() {
            let (row, control) = option_ids(index);
            let setting = &self.settings[index];
            let (active, value) = (setting.active, setting.value.clone());
            if let Some(surface) = self.tree.component_mut::<SettingRow>(row) {
                surface.set_active(active);
            }
            let differs = self
                .control_value(index)
                .is_some_and(|shown| shown != value);
            let setting = &self.settings[index];
            if let Some(switch) = self.tree.component_mut::<Switch>(control) {
                if differs {
                    switch.set_checked(value == "true");
                }
                switch.set_disabled(!active);
            } else if let Some(slider) = self.tree.component_mut::<Slider>(control) {
                if differs {
                    slider.set_value(value.parse().unwrap_or(setting.min));
                }
                slider.set_disabled(!active);
            } else if let Some(dropdown) = self.tree.component_mut::<Dropdown>(control) {
                if differs {
                    let at = setting.choices.iter().position(|choice| *choice == value);
                    dropdown.set_selected(at.unwrap_or(0));
                }
                dropdown.set_disabled(!active);
            } else if let Some(gallery) = self.tree.component_mut::<ThemeGallery>(control) {
                gallery.set_themes(setting.themes());
                gallery.select(&value);
                gallery.set_disabled(!active);
            } else if let Some(field) = self.tree.component_mut::<TextField>(control) {
                if differs {
                    field.set_value(value);
                }
                field.set_disabled(!active);
            } else if let Some(swatch) = self.tree.component_mut::<ColorSwatch>(control) {
                let color = parse_maple_color(&value);
                swatch.set_color(color);
                swatch.set_disabled(!active);
                if self.editing_color.as_ref() == Some(&setting.key) {
                    if let Some(picker) = self.tree.component_mut::<ColorPicker>(PICKER) {
                        if picker.color() != color {
                            picker.set_color(color);
                        }
                    }
                }
            }
        }
    }

    /// The value a control shows, written the way the host stores it.
    fn control_value(&self, index: usize) -> Option<String> {
        let setting = &self.settings[index];
        let (_, control) = option_ids(index);
        match setting.kind.as_str() {
            "TOGGLE" => Some(
                self.tree
                    .component::<Switch>(control)?
                    .checked()
                    .to_string(),
            ),
            "SLIDER" => Some(quantize(
                self.tree.component::<Slider>(control)?.value(),
                setting.min,
                setting.max,
                setting.step,
            )),
            "COLOR" if self.editing_color.as_ref() == Some(&setting.key) => Some(opaque_hex(
                self.tree.component::<ColorPicker>(PICKER)?.color(),
            )),
            "COLOR" => None,
            "THEME" => self
                .tree
                .component::<ThemeGallery>(control)?
                .selected()
                .map(str::to_owned),
            "TEXT" => Some(
                self.tree
                    .component::<TextField>(control)?
                    .value()
                    .to_owned(),
            ),
            _ => self
                .tree
                .component::<Dropdown>(control)?
                .selected()
                .map(str::to_owned),
        }
    }

    // ---- input -------------------------------------------------------------------------------------------------------------

    fn open(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.remember_grid();
        self.page = page;
        self.settings.clear();
        self.editing_color = None;
        self.rebuild();
        self.pending.push_back(match page {
            Page::Mods => "page\tmods".into(),
            Page::Appearance => "page\tappearance".into(),
            Page::Profiles => "page\tprofiles".into(),
            Page::Keys => "page\tkeys".into(),
            Page::Waypoints => "page\twaypoints".into(),
            Page::Mod(index) => format!("open\t{index}"),
        });
        self.tree.focus_component(match page {
            Page::Mods => GRID,
            Page::Mod(_) => BACK,
            Page::Appearance | Page::Profiles | Page::Keys | Page::Waypoints => NAVIGATION,
        });
    }

    fn set_enabled(&mut self, index: usize, enabled: bool) {
        self.mods[index].enabled = enabled;
        self.pending
            .push_back(format!("enabled\t{index}\t{enabled}"));
        self.refresh();
    }

    fn toggle_favorite(&mut self, index: usize) {
        let favorite = !self.mods[index].favorite;
        self.mods[index].favorite = favorite;
        self.pending
            .push_back(format!("favorite\t{index}\t{favorite}"));
        self.refresh();
    }

    fn activated(&mut self, id: ComponentId, count: Option<u32>) -> bool {
        let Some(count) = count else {
            return false;
        };
        let seen = self.activations.entry(id).or_insert(0);
        let fired = count > *seen;
        *seen = count;
        fired
    }

    fn button(&mut self, id: ComponentId) -> bool {
        let count = self
            .tree
            .component::<Button>(id)
            .map(Button::activation_count);
        self.activated(id, count)
    }

    fn after_input(&mut self) {
        if self.button(CLOSE) {
            self.pending.push_back("navigate\tdone".into());
        }
        if self.button(EDIT_HUD) {
            self.pending.push_back("navigate\thud".into());
        }
        let destination = self
            .tree
            .component::<NavigationList>(NAVIGATION)
            .and_then(NavigationList::selected_index);
        let chosen = destination.filter(|index| *index != self.page.destination());
        if let Some(index) = chosen {
            self.open(match index {
                0 => Page::Mods,
                1 => Page::Profiles,
                2 => Page::Waypoints,
                3 => Page::Keys,
                _ => Page::Appearance,
            });
            return;
        }
        match self.page {
            Page::Mods => self.after_mods_input(),
            Page::Mod(index) => self.after_mod_input(index),
            Page::Profiles => self.after_profiles_input(),
            Page::Keys => self.after_keys_input(),
            Page::Waypoints => self.after_waypoints_input(),
            Page::Appearance => {}
        }
        if self.page != Page::Mods {
            self.after_options_input();
        }
    }

    fn after_mods_input(&mut self) {
        let mut changed = false;
        if let Some(tabs) = self.tree.component::<Tabs>(CATEGORIES) {
            let category = tabs
                .selected_index()
                .checked_sub(1)
                .and_then(|index| self.categories().get(index).cloned())
                .unwrap_or_default();
            changed |= category != self.category;
            self.category = category;
        }
        if let Some(search) = self.tree.component::<SearchField>(SEARCH) {
            if search.value() != self.query {
                self.query = search.value().to_owned();
                changed = true;
            }
        }
        if self.button(FAVORITES_ONLY) {
            self.favorites_only = !self.favorites_only;
            changed = true;
        }
        if changed {
            if let Some(grid) = self.tree.component_mut::<CardGrid>(GRID) {
                grid.set_scroll_offset(0.0);
            }
            self.show_cards();
        }
        let action = self
            .tree
            .component_mut::<CardGrid>(GRID)
            .and_then(CardGrid::take_action);
        let Some((card, action)) = action else {
            return;
        };
        let Some(index) = self.shown.get(card).copied() else {
            return;
        };
        self.grid_focus = index;
        match action {
            CardAction::Toggle => self.set_enabled(index, !self.mods[index].enabled),
            CardAction::Favorite => self.toggle_favorite(index),
            CardAction::Open => self.open(Page::Mod(index)),
        }
    }

    fn after_mod_input(&mut self, index: usize) {
        if self.button(BACK) {
            self.open(Page::Mods);
            return;
        }
        if self.button(FAVORITE) {
            self.toggle_favorite(index);
        }
        if self.button(POSITION) {
            self.pending.push_back(format!("position\t{index}"));
        }
        let enabled = self.tree.component::<Switch>(ENABLED).map(Switch::checked);
        if let Some(enabled) = enabled.filter(|enabled| *enabled != self.mods[index].enabled) {
            self.set_enabled(index, enabled);
        }
    }

    fn after_options_input(&mut self) {
        if self.button(RESET) {
            let name = match self.page {
                Page::Mod(index) => self.mods[index].name.clone(),
                _ => "Maple's appearance".into(),
            };
            self.confirm(
                "Reset options",
                format!("Restore the default options for {name}?"),
                "Reset",
                "reset".into(),
            );
        }
        for index in 0..self.settings.len() {
            let (_, control) = option_ids(index);
            let count = self
                .tree
                .component::<ColorSwatch>(control)
                .map(ColorSwatch::activation_count);
            if self.activated(control, count) {
                let key = self.settings[index].key.clone();
                self.editing_color = (self.editing_color.as_ref() != Some(&key)).then_some(key);
                self.rebuild();
                self.tree.focus_component(control);
                if self.editing_color.is_some() {
                    self.tree.scroll_into_view(PICKER);
                }
                return;
            }
        }
        for index in 0..self.settings.len() {
            let Some(value) = self.control_value(index) else {
                continue;
            };
            let setting = &mut self.settings[index];
            // Colors compare as written by the host, which may use lower case.
            let same = if setting.kind == "COLOR" {
                value.eq_ignore_ascii_case(&setting.value)
            } else {
                value == setting.value
            };
            if !setting.active || same {
                continue;
            }
            self.pending
                .push_back(format!("setting\t{}\t{value}", setting.key));
            setting.value = value;
            self.show_values();
        }
    }

    /// Asks before doing something that cannot be undone; `event` is sent when the player agrees.
    fn confirm(&mut self, title: &str, message: String, action: &str, event: String) {
        self.dialog.set_content(title, message);
        self.dialog.set_actions(action, "Cancel");
        self.dialog.open(self.tree.context());
        self.confirmed = event;
    }

    fn after_dialog_input(&mut self) {
        if self.dialog.take_result() == Some(DialogAction::Confirmed) {
            self.pending.push_back(std::mem::take(&mut self.confirmed));
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.tree.dispatch(UiEvent::Resize {
            width,
            height,
            scale_factor: scale,
        });
        self.rebuild();
    }

    pub fn frame(&mut self, delta_seconds: f32) {
        let event = UiEvent::Frame { delta_seconds };
        self.tree.dispatch(event.clone());
        self.dialog.handle_event(event, self.tree.context());
        if self.stale && !self.tree.is_dragging() && !self.choosing() {
            self.rebuild();
        }
    }

    /// Whether a list of choices is open. Building again would close it under the player's arrow keys.
    fn choosing(&self) -> bool {
        (0..self.settings.len()).any(|index| {
            self.tree
                .component::<Dropdown>(option_ids(index).1)
                .is_some_and(Dropdown::is_open)
        })
    }

    pub fn render(&mut self, x: f32, y: f32) -> Vec<u8> {
        self.pointer_move(x, y);
        self.commands.clear();
        self.tree.paint(&mut self.commands);
        if self.dialog.is_open() {
            self.dialog.paint(&mut self.commands, self.tree.context());
        }
        self.commands.encode()
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) {
        if self.dialog.is_open() {
            return;
        }
        self.tree.dispatch(UiEvent::PointerMoved {
            position: Point::new(x, y),
        });
        self.after_input();
    }

    pub fn mouse(&mut self, x: f32, y: f32, button: u8, pressed: bool) -> bool {
        let position = Point::new(x, y);
        let event = if pressed {
            UiEvent::PointerDown { position, button }
        } else {
            UiEvent::PointerUp { position, button }
        };
        if self.dialog.is_open() {
            self.dialog.handle_event(event, self.tree.context());
            self.after_dialog_input();
            return true;
        }
        let handled = self.tree.dispatch(event);
        self.after_input();
        handled
    }

    pub fn scroll(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32) -> bool {
        if self.dialog.is_open() {
            return true;
        }
        self.tree.dispatch(UiEvent::Scroll {
            position: Point::new(x, y),
            delta_x,
            delta_y,
        })
    }

    pub fn key(&mut self, key: u32, pressed: bool, modifiers: Modifiers) -> bool {
        let mapped = if key == 88 && (modifiers.control || modifiers.meta) {
            Key::Cut
        } else {
            map_key(key)
        };
        let event = if pressed {
            UiEvent::KeyDown {
                key: mapped,
                shift: modifiers.shift,
            }
        } else {
            UiEvent::KeyUp { key: mapped }
        };
        if self.dialog.is_open() {
            self.dialog.handle_event(event, self.tree.context());
            self.after_dialog_input();
            return true;
        }
        if pressed && key == KEY_F && (modifiers.control || modifiers.meta) {
            self.open(Page::Mods);
            return self.tree.focus_component(SEARCH);
        }
        if pressed && mapped == Key::Enter && self.tree.context().focused() == Some(NAME) {
            self.create_profile();
            return true;
        }
        if pressed
            && mapped == Key::Enter
            && matches!(
                self.tree.context().focused(),
                Some(TITLE_FIELD | PLACE_FIELD)
            )
        {
            self.submit_waypoint();
            return true;
        }
        let event = if pressed && (modifiers.control || modifiers.meta) && mapped != Key::Cut {
            UiEvent::KeyDownWithModifiers {
                key: mapped,
                modifiers,
            }
        } else {
            event
        };
        // An open list of choices or a color being typed gets Escape first.
        let mut handled = self.tree.dispatch(event);
        self.after_input();
        if !handled && pressed && mapped == Key::Escape {
            handled = true;
            if self.page != Page::Mods && self.home != Some(self.page) {
                self.open(Page::Mods);
            } else if !self.query.is_empty() {
                if let Some(search) = self.tree.component_mut::<SearchField>(SEARCH) {
                    search.clear();
                }
                self.after_input();
            } else {
                self.pending.push_back("navigate\tdone".into());
            }
        }
        handled
    }

    pub fn text(&mut self, text: String) -> bool {
        if self.dialog.is_open() {
            return true;
        }
        let mut handled = self
            .tree
            .dispatch(UiEvent::TextInput { text: text.clone() });
        // Typing on the list searches it. The space bar already switches the card it is on.
        if !handled && self.page == Page::Mods && !text.trim().is_empty() {
            self.tree.focus_component(SEARCH);
            handled = self.tree.dispatch(UiEvent::TextInput { text });
        }
        self.after_input();
        handled
    }

    pub fn poll(&mut self) -> Option<String> {
        self.pending.pop_front()
    }

    /// Bounds of a named part, so that hosts can test the screen without knowing its layout.
    pub fn bounds(&self, id: u64) -> Option<Rect> {
        let id = ComponentId(id);
        if id == DIALOG {
            return Some(self.dialog.confirm_bounds(self.tree.context()));
        }
        self.tree.bounds(id)
    }
}

const fn option_ids(index: usize) -> (ComponentId, ComponentId) {
    let row = FIRST_ROW + index as u64 * 2;
    (ComponentId(row), ComponentId(row + 1))
}

/// Fills the row and is `height` tall.
const fn row_item(height: f32) -> LayoutItem {
    let mut item = LayoutItem::fill();
    item.height = Dimension::Fixed(height);
    item
}

/// Places an option's control at the right end of its row.
fn control_layout() -> ContainerLayout {
    ContainerLayout::row(0.0)
        .padded(Padding::xy(8.0, 0.0))
        .align(Align::Center)
        .justify(Justify::End)
}

/// Host colors have no alpha.
pub(crate) fn opaque_hex(color: Color) -> String {
    format!("#{:06X}", color.0 & 0x00FF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_render::DrawCommand;

    fn entry(name: &str, category: &str) -> ModEntry {
        ModEntry {
            id: name.to_lowercase(),
            name: name.into(),
            description: format!("Shows {name}."),
            category: category.into(),
            note: String::new(),
            icon: 1,
            enabled: false,
            favorite: false,
            switchable: true,
            widget: Some(3),
        }
    }

    fn setting(key: &str, kind: &str, value: &str) -> HudSetting {
        HudSetting {
            key: key.into(),
            label: key.into(),
            hint: "What it does.".into(),
            group: "Options".into(),
            kind: kind.into(),
            value: value.into(),
            default: value.into(),
            choices: vec!["Small".into(), "Large".into()],
            min: 0.0,
            max: 100.0,
            step: 5.0,
            active: true,
            unit: "%".into(),
        }
    }

    fn screen_of(width: f32, height: f32) -> ModsScreen {
        let mut screen = ModsScreen::new(width, height, 2.0, Theme::maple_dark(), None);
        screen.set_mods(vec![
            entry("FPS", "HUD"),
            entry("Keystrokes", "HUD"),
            entry("Zoom", "Render"),
        ]);
        screen
    }
    fn screen() -> ModsScreen {
        screen_of(640.0, 360.0)
    }

    fn click(screen: &mut ModsScreen, bounds: Rect) {
        let (x, y) = (
            bounds.x + bounds.width * 0.5,
            bounds.y + bounds.height * 0.5,
        );
        screen.mouse(x, y, 0, true);
        screen.mouse(x, y, 0, false);
    }
    fn click_id(screen: &mut ModsScreen, id: ComponentId) {
        let bounds = screen.bounds(id.0).unwrap();
        click(screen, bounds);
    }
    fn card(screen: &ModsScreen, index: usize) -> Rect {
        screen
            .tree
            .component::<CardGrid>(GRID)
            .unwrap()
            .card_bounds(index)
    }
    fn events(screen: &mut ModsScreen) -> Vec<String> {
        std::iter::from_fn(|| screen.poll()).collect()
    }
    fn press(screen: &mut ModsScreen, key: u32) -> bool {
        screen.key(key, true, Modifiers::default())
    }
    fn open_first(screen: &mut ModsScreen, settings: Vec<HudSetting>) {
        screen.open(Page::Mod(0));
        screen.set_settings(settings);
        events(screen);
    }

    #[test]
    fn a_card_switches_its_mod_and_its_gear_opens_the_options() {
        let mut screen = screen();
        let bounds = card(&screen, 1);
        click(
            &mut screen,
            Rect::new(bounds.x, bounds.y, 40.0, bounds.height),
        );
        assert_eq!(events(&mut screen), ["enabled\t1\ttrue"]);
        assert!(screen.tree.component::<CardGrid>(GRID).unwrap().cards()[1].on);
        click(
            &mut screen,
            Rect::new(
                bounds.x + bounds.width - 20.0,
                bounds.y + bounds.height - 20.0,
                18.0,
                18.0,
            ),
        );
        assert_eq!(events(&mut screen), ["open\t1"]);
        assert_eq!(screen.page, Page::Mod(1));
        click_id(&mut screen, ENABLED);
        assert_eq!(events(&mut screen), ["enabled\t1\tfalse"]);
        click_id(&mut screen, POSITION);
        assert_eq!(events(&mut screen), ["position\t1"]);
    }

    #[test]
    fn search_categories_and_favorites_narrow_the_list() {
        let mut screen = screen();
        screen.text("zoo".into());
        assert_eq!(screen.shown, [2]);
        assert!(press(&mut screen, 256), "Escape clears the search first");
        assert_eq!(screen.shown, [0, 1, 2]);
        assert!(events(&mut screen).is_empty());

        let tabs = screen.bounds(CATEGORIES.0).unwrap();
        click(
            &mut screen,
            Rect::new(tabs.x + 52.0, tabs.y, 52.0, tabs.height),
        );
        assert_eq!(screen.shown, [0, 1]);

        click_id(&mut screen, FAVORITES_ONLY);
        assert!(screen.shown.is_empty());
        assert!(
            screen.bounds(EMPTY.0).unwrap().height > 0.0,
            "an empty list explains itself"
        );
        assert!(screen.bounds(GRID.0).unwrap().height <= 0.0);
    }

    #[test]
    fn escape_goes_back_and_then_closes() {
        let mut screen = screen();
        open_first(&mut screen, vec![setting("shadow", "TOGGLE", "true")]);
        assert!(press(&mut screen, 256));
        assert_eq!(events(&mut screen), ["page\tmods"]);
        assert!(press(&mut screen, 256));
        assert_eq!(events(&mut screen), ["navigate\tdone"]);
    }

    #[test]
    fn escape_closes_a_screen_that_started_at_a_page() {
        let mut screen = screen();
        screen.open_page(-5);
        assert_eq!(events(&mut screen), ["page\twaypoints"]);
        assert!(press(&mut screen, 256));
        assert_eq!(events(&mut screen), ["navigate\tdone"]);
        screen.open_page(-3);
        assert!(press(&mut screen, 256));
        assert_eq!(events(&mut screen), ["page\tprofiles", "page\tmods"]);
    }

    #[test]
    fn typing_in_a_text_option_sends_every_change() {
        let mut screen = screen();
        let mut words = setting("words", "TEXT", "ab");
        words.max = 4.0;
        open_first(&mut screen, vec![words]);
        click_id(&mut screen, option_ids(0).1);
        screen.text(",".into());
        screen.text(" ".into());
        screen.text("c".into());
        assert_eq!(
            events(&mut screen),
            ["setting\twords\tab,", "setting\twords\tab, "],
            "and stops at the longest text allowed"
        );
        press(&mut screen, 259);
        assert_eq!(events(&mut screen), ["setting\twords\tab,"]);
        screen.text("C".into());
        screen.settings[0].value = "x".into();
        screen.show_values();
        let field = screen.tree.component::<TextField>(option_ids(0).1);
        assert_eq!(field.unwrap().value(), "x", "a reset reaches the field");
    }

    #[test]
    fn option_rows_leave_room_for_every_line_next_to_a_scrollbar() {
        for width in 440..640 {
            let mut screen = screen_of(width as f32, 200.0);
            let mut rows: Vec<HudSetting> = (0..6)
                .map(|index| setting(&format!("option{index}"), "TOGGLE", "true"))
                .collect();
            for row in &mut rows {
                row.hint = "Maple's own font, or the Minecraft font, for menus and widgets.".into();
            }
            open_first(&mut screen, rows);
            let row = screen
                .tree
                .component::<SettingRow>(option_ids(0).0)
                .unwrap();
            let bounds = row.bounds();
            let needed = row.measure(
                maple_ui_core::Size::new(bounds.width, 100.0),
                screen.tree.context(),
            );
            assert_eq!(bounds.height, needed.height, "in a window {width} wide");
        }
    }

    #[test]
    fn search_keeps_its_room_next_to_many_categories() {
        let names = ["HUD", "Movement", "Combat", "Render", "Player", "Utility"];
        for (width, height) in [(640.0, 360.0), (456.0, 300.0), (320.0, 240.0)] {
            let mut screen = screen_of(width, height);
            screen.set_mods(names.iter().map(|name| entry(name, name)).collect());
            let search = screen.bounds(SEARCH.0).unwrap();
            assert!(search.width >= 96.0, "{width}: {search:?}");
            if let Some(tabs) = screen.bounds(CATEGORIES.0) {
                assert!(tabs.y >= search.y + search.height, "in rows of their own");
                assert!(tabs.width / 7.0 >= 48.0, "{width}: {tabs:?}");
            }
            click_id(&mut screen, SEARCH);
            assert!(screen.text("rend".to_owned()));
            assert_eq!(screen.shown, [3]);
        }
    }

    #[test]
    fn options_report_values_the_host_understands() {
        let mut screen = screen();
        open_first(
            &mut screen,
            vec![
                setting("shadow", "TOGGLE", "true"),
                setting("scale", "SLIDER", "50"),
                setting("size", "CHOICE", "Small"),
                setting("color", "COLOR", "#E25303"),
            ],
        );
        click_id(&mut screen, option_ids(0).1);
        assert_eq!(events(&mut screen), ["setting\tshadow\tfalse"]);

        let slider = screen.bounds(option_ids(1).1 .0).unwrap();
        click(
            &mut screen,
            Rect::new(
                slider.x + slider.width * 0.79,
                slider.y,
                1.0,
                slider.height * 1.6,
            ),
        );
        assert_eq!(events(&mut screen), ["setting\tscale\t80"]);

        click_id(&mut screen, option_ids(2).1);
        assert!(press(&mut screen, 264));
        assert_eq!(events(&mut screen), ["setting\tsize\tLarge"]);
        press(&mut screen, 256);

        click_id(&mut screen, option_ids(3).1);
        assert!(
            events(&mut screen).is_empty(),
            "opening the picker changes nothing"
        );
        screen
            .tree
            .component_mut::<ColorPicker>(PICKER)
            .unwrap()
            .set_color(Color(0xFF12_34AB));
        screen.after_input();
        assert_eq!(events(&mut screen), ["setting\tcolor\t#1234AB"]);
    }

    #[test]
    fn an_inactive_option_cannot_be_changed() {
        let mut screen = screen();
        let mut option = setting("shadow", "TOGGLE", "true");
        option.active = false;
        open_first(&mut screen, vec![option]);
        click_id(&mut screen, option_ids(0).1);
        assert!(events(&mut screen).is_empty());
    }

    #[test]
    fn resetting_asks_first() {
        let mut screen = screen();
        open_first(&mut screen, vec![setting("shadow", "TOGGLE", "true")]);
        click_id(&mut screen, RESET);
        assert!(events(&mut screen).is_empty());
        for _ in 0..20 {
            screen.frame(0.05);
        }
        click_id(&mut screen, DIALOG);
        assert_eq!(events(&mut screen), ["reset"]);
    }

    #[test]
    fn a_theme_change_waits_until_a_dragged_control_is_released() {
        let mut screen = screen();
        open_first(&mut screen, vec![setting("scale", "SLIDER", "50")]);
        let slider = screen.bounds(option_ids(0).1 .0).unwrap();
        screen.mouse(slider.x + 10.0, slider.y + 15.0, 0, true);
        screen.set_theme(Theme::maple_light());
        screen.frame(0.05);
        events(&mut screen);
        screen.pointer_move(slider.x + slider.width, slider.y + 15.0);
        assert_eq!(events(&mut screen), ["setting\tscale\t100"]);
        screen.mouse(slider.x + slider.width, slider.y + 15.0, 0, false);
        screen.frame(0.05);
        assert!(!screen.stale);
    }

    #[test]
    fn a_theme_change_keeps_an_open_list_of_choices_open() {
        let mut screen = screen();
        let mut theme = setting("theme", "CHOICE", "Dark");
        theme.choices = vec!["Dark".into(), "Light".into()];
        open_first(&mut screen, vec![theme]);
        let control = option_ids(0).1;
        click_id(&mut screen, control);
        press(&mut screen, 264);
        assert_eq!(events(&mut screen), ["setting\ttheme\tLight"]);
        screen.set_theme(Theme::maple_light());
        screen.frame(0.05);
        assert!(screen.choosing());
        press(&mut screen, 257);
        assert!(!screen.choosing());
        screen.frame(0.05);
        assert!(!screen.stale);
        assert_eq!(screen.tree.context().focused(), Some(control));
    }

    #[test]
    fn a_theme_is_picked_from_its_picture() {
        let mut screen = screen();
        let mut theme = setting("theme", "THEME", "Dark");
        theme.choices = vec!["Dark".into(), "Light".into()];
        theme.unit =
            "FF101010FF202020FFFFFFFFFFE25303\u{1f}FFFFFFFFFFEEEEEEFF000000FFE25303".into();
        screen.open(Page::Appearance);
        screen.set_settings(vec![theme.clone(), setting("accent", "COLOR", "#E25303")]);
        events(&mut screen);
        assert_eq!(theme.themes()[1].text, maple_ui_core::Color(0xFF000000));
        let gallery = |screen: &ModsScreen| {
            let id = option_ids(0).1;
            let gallery = screen.tree.component::<ThemeGallery>(id).unwrap();
            (
                gallery.selected().unwrap().to_owned(),
                gallery.theme_bounds(1),
            )
        };
        let (selected, light) = gallery(&screen);
        assert_eq!(selected, "Dark");
        click(&mut screen, light);
        assert_eq!(events(&mut screen), ["setting\ttheme\tLight"]);
        // The host answers with another palette, which must not lose the choice.
        screen.set_theme(Theme::maple_light());
        screen.frame(0.05);
        assert_eq!(gallery(&screen).0, "Light");
        // Another accent color only changes the pictures.
        theme.value = "Light".into();
        theme.unit = theme.unit.replace("FFE25303", "FF00FF00");
        screen.set_settings(vec![theme, setting("accent", "COLOR", "#00FF00")]);
        assert!(!screen.stale);
        assert_eq!(gallery(&screen).0, "Light");
        assert!(events(&mut screen).is_empty());
    }

    #[test]
    fn a_choice_near_the_end_of_the_list_can_be_picked() {
        let mut screen = screen_of(640.0, 260.0);
        let mut options: Vec<_> = (0..12)
            .map(|index| setting(&format!("s{index}"), "CHOICE", "Small"))
            .collect();
        options[11].choices = (0..6).map(|index| format!("C{index}")).collect();
        options[11].value = "C0".into();
        open_first(&mut screen, options);
        let (_, control) = option_ids(11);
        screen.tree.scroll_into_view(control);
        click_id(&mut screen, control);
        for _ in 0..10 {
            screen.frame(0.05);
        }
        let list = screen.bounds(OPTIONS.0).unwrap();
        let anchor = screen.bounds(control.0).unwrap();
        // The choices do not fit below, so they open upwards, starting over other options.
        click(
            &mut screen,
            Rect::new(anchor.x + 10.0, anchor.y - 12.0, 4.0, 4.0),
        );
        assert_eq!(events(&mut screen), ["setting\ts11\tC5"], "{list:?}");
    }

    #[test]
    fn everything_stays_inside_the_window_at_every_size() {
        for (width, height) in [
            (320.0, 240.0),
            (427.0, 240.0),
            (640.0, 360.0),
            (960.0, 540.0),
        ] {
            let mut screen = screen_of(width, height);
            screen.set_page_state(-3, strings(&["Solo", "", "Solo", "Bed Wars"]));
            screen.set_page_state(-4, strings(&["Zoom", "", "C", "bound"]));
            screen.set_page_state(
                -5,
                strings(&[
                    "", "world", "0", "Base", "1 2 3", "Base", "1 2 3", "#E25303", "shown",
                ]),
            );
            for page in [
                Page::Mods,
                Page::Mod(0),
                Page::Appearance,
                Page::Profiles,
                Page::Keys,
                Page::Waypoints,
            ] {
                screen.open(page);
                if matches!(page, Page::Mod(_) | Page::Appearance) {
                    screen.set_settings(vec![
                        setting("shadow", "TOGGLE", "true"),
                        setting("scale", "SLIDER", "50"),
                    ]);
                }
                let window = screen.bounds(WINDOW.0).unwrap();
                assert!(window.x >= 0.0 && window.x + window.width <= width);
                for id in [
                    SIDEBAR,
                    EDIT_HUD,
                    NAVIGATION,
                    HEADER,
                    TITLES,
                    CLOSE,
                    BACK,
                    SEARCH,
                    GRID,
                    ABOUT,
                    PREVIEW,
                    ENABLED_ROW,
                    POSITION,
                    RESET,
                    OPTIONS,
                    NAME,
                    pages::CREATE,
                    pages::IMPORT,
                    pages::RESET_KEYS,
                    waypoints::TITLE_FIELD,
                    waypoints::PLACE_FIELD,
                    waypoints::SUBMIT,
                    waypoints::CANCEL,
                    pages::part(0, 1),
                    pages::part(0, 4),
                ] {
                    let Some(bounds) = screen.bounds(id.0) else {
                        continue;
                    };
                    assert!(
                        bounds.x >= window.x - 0.01
                            && bounds.y >= window.y - 0.01
                            && bounds.x + bounds.width <= window.x + window.width + 0.01
                            && bounds.y + bounds.height <= window.y + window.height + 0.01,
                        "{id:?} at {bounds:?} leaves {window:?} on {page:?} at {width}x{height}"
                    );
                }
                assert!(
                    screen
                        .bounds(OPTIONS.0)
                        .is_none_or(|area| area.height > 60.0),
                    "options need room at {width}x{height}"
                );
            }
        }
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn profiles_are_created_used_and_deleted() {
        let mut screen = screen();
        screen.open_page(-3);
        assert_eq!(events(&mut screen), ["page\tprofiles"]);
        assert!(screen.bounds(NO_OPTIONS.0).is_some());
        click_id(&mut screen, NAME);
        screen.text("Bed Wars".into());
        // A new state from the host must not lose what is being typed.
        screen.set_page_state(-3, strings(&["", "", "Solo", "Duels"]));
        assert!(screen.bounds(NO_OPTIONS.0).is_none());
        assert!(press(&mut screen, 257));
        assert_eq!(events(&mut screen), ["profile\tcreate\tBed Wars"]);
        assert!(screen.new_profile.is_empty());
        click_id(&mut screen, pages::part(1, 1));
        click_id(&mut screen, pages::part(0, 3));
        click_id(&mut screen, pages::SHARE_CURRENT);
        click_id(&mut screen, pages::IMPORT);
        assert_eq!(
            events(&mut screen),
            [
                "profile\tload\t1",
                "profile\tshare\t0",
                "profile\tshare_current",
                "profile\timport"
            ]
        );
        click_id(&mut screen, pages::part(1, 4));
        assert!(events(&mut screen).is_empty(), "deleting asks first");
        for _ in 0..20 {
            screen.frame(0.05);
        }
        click_id(&mut screen, DIALOG);
        assert_eq!(events(&mut screen), ["profile\tdelete\t1"]);
    }

    #[test]
    fn waypoints_are_added_changed_and_deleted() {
        let mut screen = screen();
        screen.open_page(-5);
        assert_eq!(events(&mut screen), ["page\twaypoints"]);
        assert!(screen.bounds(waypoints::SUBMIT.0).is_none(), "no world");
        screen.set_page_state(-5, strings(&["", "world", "", "", ""]));
        click_id(&mut screen, waypoints::TITLE_FIELD);
        screen.text("Base".into());
        click_id(&mut screen, waypoints::PLACE_FIELD);
        screen.text("1 2".into());
        assert!(press(&mut screen, 257));
        assert_eq!(events(&mut screen), ["waypoint\tadd\tBase\t1 2"]);
        // The host could not read the position, so it is still there to be corrected.
        screen.set_page_state(-5, strings(&["Three numbers", "world", "", "", ""]));
        assert_eq!(screen.waypoint_form.place, "1 2");
        screen.text(" 3".into());
        click_id(&mut screen, waypoints::SUBMIT);
        assert_eq!(events(&mut screen), ["waypoint\tadd\tBase\t1 2 3"]);
        let base = ["Base", "1 2 3", "#E25303", "shown"];
        let state = |form: [&str; 3]| {
            let mut values = vec!["", "world"];
            values.extend(form);
            values.extend(base);
            values.extend(["Farm", "9 9 9", "#3FB950", "hidden"]);
            strings(&values)
        };
        screen.set_page_state(-5, state(["", "", ""]));
        assert_eq!(screen.waypoint_form, WaypointForm::default());
        assert_eq!(screen.waypoints_summary(), "2 in this world, 1 hidden");
        click_id(&mut screen, pages::part(0, 1));
        click_id(&mut screen, pages::part(1, 2));
        click_id(&mut screen, pages::part(0, 3));
        assert_eq!(
            events(&mut screen),
            [
                "waypoint\tcolor\t0",
                "waypoint\ttoggle\t1",
                "waypoint\tedit\t0"
            ]
        );
        screen.set_page_state(-5, state(["0", "Base", "1 2 3"]));
        screen.text(" camp".into());
        assert!(press(&mut screen, 257));
        click_id(&mut screen, waypoints::CANCEL);
        assert_eq!(
            events(&mut screen),
            ["waypoint\tsave\tBase camp\t1 2 3", "waypoint\tcancel"]
        );
        screen.set_page_state(-5, state(["", "", ""]));
        assert_eq!(screen.waypoint_form, WaypointForm::default());
        click_id(&mut screen, pages::part(1, 4));
        assert!(events(&mut screen).is_empty(), "deleting asks first");
        for _ in 0..20 {
            screen.frame(0.05);
        }
        click_id(&mut screen, DIALOG);
        assert_eq!(events(&mut screen), ["waypoint\tdelete\t1"]);
    }

    #[test]
    fn keys_are_changed_cleared_and_reset() {
        let mut screen = screen();
        screen.open_page(-4);
        let rows = ["Zoom", "", "C", "bound", "Switch FPS", "", "None", ""];
        screen.set_page_state(-4, strings(&rows));
        events(&mut screen);
        click_id(&mut screen, pages::part(1, 1));
        click_id(&mut screen, pages::part(0, 2));
        assert_eq!(events(&mut screen), ["key\tlisten\t1", "key\tclear\t0"]);
        click_id(&mut screen, pages::part(1, 2));
        assert!(events(&mut screen).is_empty(), "there is no key to remove");
        click_id(&mut screen, pages::RESET_KEYS);
        for _ in 0..20 {
            screen.frame(0.05);
        }
        click_id(&mut screen, DIALOG);
        assert_eq!(events(&mut screen), ["key\treset"]);
    }

    #[test]
    fn the_host_can_return_to_a_page() {
        let mut screen = screen();
        screen.open_page(2);
        assert_eq!(events(&mut screen), ["open\t2"]);
        screen.open_page(-2);
        assert_eq!(events(&mut screen), ["page\tappearance"]);
        screen.open_page(99);
        assert_eq!(events(&mut screen), ["page\tmods"]);
    }

    #[test]
    fn a_hud_mod_is_previewed_by_the_host() {
        let mut screen = screen();
        open_first(&mut screen, Vec::new());
        screen.render(0.0, 0.0);
        assert!(screen
            .commands
            .commands()
            .iter()
            .any(|command| matches!(command, DrawCommand::HostWidget { id: 3, .. })));
    }

    #[test]
    fn new_state_from_the_host_keeps_the_open_page() {
        let mut screen = screen();
        open_first(&mut screen, Vec::new());
        let mut mods = vec![
            entry("FPS", "HUD"),
            entry("Keystrokes", "HUD"),
            entry("Zoom", "Render"),
        ];
        mods[0].enabled = true;
        screen.set_mods(mods);
        assert_eq!(screen.page, Page::Mod(0));
        assert!(screen.tree.component::<Switch>(ENABLED).unwrap().checked());
        assert!(events(&mut screen).is_empty(), "the host already knows");
        screen.set_mods(vec![entry("Other", "HUD")]);
        assert_eq!(screen.page, Page::Mods);
    }

    #[test]
    fn a_switch_stands_still_with_animations_off() {
        for animations in [true, false] {
            let mut screen = screen();
            open_first(&mut screen, Vec::new());
            screen.set_theme(Theme {
                animations,
                ..Theme::default()
            });
            screen.frame(0.05);
            let bounds = screen.bounds(ENABLED.0).unwrap();
            let (x, y) = (bounds.x + 10.0, bounds.y + bounds.height * 0.5);
            screen.render(x, y);
            for _ in 0..2 {
                screen.mouse(x, y, 0, true);
                screen.mouse(x, y, 0, false);
                let first = screen.render(x, y);
                screen.frame(0.05);
                assert_eq!(first != screen.render(x, y), animations);
                screen.frame(0.4);
            }
        }
    }
}
