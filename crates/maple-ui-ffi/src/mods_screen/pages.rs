//! The Profiles and Key binds pages of the Mods screen. Both are lists the host fills through [`ModsScreen::set_page_state`]; every
//! button reports an event and the host answers with the new state.
use maple_ui_components::{Button, ButtonStyle, EmptyState, SettingRow, TextField};
use maple_ui_core::{
    Align, ComponentId, ComponentSize, ContainerLayout, Justify, LayoutItem, Padding,
};

use super::{row_item, ModsScreen, Page, CONTENT, NO_OPTIONS, OPTIONS};

pub(super) const NAME: ComponentId = ComponentId(50);
pub(super) const CREATE: ComponentId = ComponentId(51);
pub(super) const SHARE_CURRENT: ComponentId = ComponentId(52);
pub(super) const IMPORT: ComponentId = ComponentId(53);
pub(super) const RESET_KEYS: ComponentId = ComponentId(54);
const NAME_ROW: ComponentId = ComponentId(55);
const CODE_ROW: ComponentId = ComponentId(56);
const MAX_NAME: usize = 24;

const ICON_BOX: u32 = 10;
const ICON_LIST: u32 = 11;
const ICON_EXTERNAL: u32 = 15;
const ICON_DELETE: u32 = 17;
const ICON_CHECK: u32 = 20;
const ICON_CLOSE: u32 = 23;
const ICON_KEY: u32 = 60;

/// The label, event and small-screen icon of each button of a profile, from left to right.
const PROFILE_ACTIONS: [(&str, &str, u32); 4] = [
    ("Load", "load", ICON_CHECK),
    ("Save", "save", ICON_BOX),
    ("Share", "share", ICON_EXTERNAL),
    ("Delete", "delete", ICON_DELETE),
];

/// The part `slot` of row `index`; slot 0 is the row itself.
pub(super) const fn part(index: usize, slot: u64) -> ComponentId {
    ComponentId(10_000 + index as u64 * 8 + slot)
}

/// The saved profiles, the one in use, and what the last action did.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Profiles {
    active: String,
    status: String,
    names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Binding {
    name: String,
    /// What else uses the key, or empty.
    warning: String,
    key: String,
    bound: bool,
    listening: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Bindings {
    rows: Vec<Binding>,
}

impl ModsScreen {
    /// Fills a page: -3 takes the active profile, a message, and the names; -4 takes name, warning, key and state of each binding,
    /// where the state is `bound`, `listening` or empty; -5 takes the waypoints.
    pub fn set_page_state(&mut self, page: i32, values: Vec<String>) {
        if page == -5 {
            self.set_waypoints(values);
            return;
        }
        let mut values = values.into_iter();
        let open = match page {
            -3 => {
                let next = Profiles {
                    active: values.next().unwrap_or_default(),
                    status: values.next().unwrap_or_default(),
                    names: values.collect(),
                };
                let changed = next != self.profiles;
                self.profiles = next;
                changed && self.page == Page::Profiles
            }
            -4 => {
                let values: Vec<String> = values.collect();
                let next = Bindings {
                    rows: values
                        .chunks_exact(4)
                        .map(|row| Binding {
                            name: row[0].clone(),
                            warning: row[1].clone(),
                            key: row[2].clone(),
                            bound: row[3] == "bound",
                            listening: row[3] == "listening",
                        })
                        .collect(),
                };
                let changed = next != self.bindings;
                self.bindings = next;
                changed && self.page == Page::Keys
            }
            _ => false,
        };
        if open {
            self.rebuild();
        }
    }

    pub(super) fn build_profiles(&mut self, compact: bool) {
        self.build_header("Profiles", false);
        self.add_container(CONTENT, NAME_ROW, ContainerLayout::row(6.0), row_item(24.0));
        let mut name = TextField::new(NAME, "Name for a new profile").with_max_chars(MAX_NAME);
        name.set_value(self.new_profile.clone());
        self.add(NAME_ROW, name, LayoutItem::fill());
        self.add(
            NAME_ROW,
            Button::new(CREATE, "Create"),
            LayoutItem::fixed(64.0, 24.0),
        );
        self.add_container(CONTENT, CODE_ROW, ContainerLayout::row(6.0), row_item(24.0));
        let (share, import) = if compact {
            ("Share current", "Import code")
        } else {
            ("Share current settings", "Import from clipboard")
        };
        for (id, label) in [(SHARE_CURRENT, share), (IMPORT, import)] {
            self.add(
                CODE_ROW,
                Button::new(id, label).with_style(ButtonStyle::Tonal),
                LayoutItem::fill(),
            );
        }
        self.build_list();
        if self.profiles.names.is_empty() {
            self.add(
                OPTIONS,
                EmptyState::new(
                    NO_OPTIONS,
                    "No profiles yet",
                    "Name one and press Create to keep your current settings.",
                )
                .with_icon(ICON_LIST),
                row_item(80.0),
            );
        }
        let width = if compact { 24.0 } else { 44.0 };
        for index in 0..self.profiles.names.len() {
            let name = self.profiles.names[index].clone();
            let hint = if self.is_active(index) {
                "In use"
            } else {
                "Saved settings"
            };
            let control = PROFILE_ACTIONS.len() as f32 * (width + 4.0);
            self.add_row(index, SettingRow::new(part(index, 0), name, hint, control));
            for (slot, (label, _, icon)) in PROFILE_ACTIONS.into_iter().enumerate() {
                let id = part(index, slot as u64 + 1);
                if compact {
                    self.add_icon_button(part(index, 0), id, label, icon);
                    continue;
                }
                let style = if slot == 0 {
                    ButtonStyle::Tonal
                } else {
                    ButtonStyle::Outline
                };
                self.add(
                    part(index, 0),
                    Button::new(id, label)
                        .with_style(style)
                        .with_size(ComponentSize::Compact),
                    LayoutItem::fixed(width, 20.0),
                );
            }
        }
    }

    pub(super) fn build_keys(&mut self) {
        self.build_header("Key binds", false);
        self.build_list();
        if self.bindings.rows.is_empty() {
            self.add(
                OPTIONS,
                EmptyState::new(NO_OPTIONS, "No keys", "This version has no Maple keys yet.")
                    .with_icon(ICON_KEY),
                row_item(80.0),
            );
            return;
        }
        for index in 0..self.bindings.rows.len() {
            let binding = self.bindings.rows[index].clone();
            let row = part(index, 0);
            self.add_row(
                index,
                SettingRow::new(row, binding.name, binding.warning, 122.0),
            );
            let (label, style) = if binding.listening {
                ("Press a key".to_owned(), ButtonStyle::Primary)
            } else if binding.bound {
                (binding.key, ButtonStyle::Tonal)
            } else {
                (binding.key, ButtonStyle::Outline)
            };
            self.add(
                row,
                Button::new(part(index, 1), label)
                    .with_style(style)
                    .with_size(ComponentSize::Compact),
                LayoutItem::fixed(94.0, 20.0),
            );
            if binding.bound {
                self.add_icon_button(row, part(index, 2), "Remove the key", ICON_CLOSE);
            } else {
                // Keeps the keys in one column.
                self.add(
                    row,
                    maple_ui_components::Container::new(part(index, 2)),
                    LayoutItem::fixed(24.0, 20.0),
                );
            }
        }
        self.add(
            CONTENT,
            Button::new(RESET_KEYS, "Reset all keys").with_style(ButtonStyle::Subtle),
            row_item(24.0),
        );
    }

    pub(super) fn build_list(&mut self) {
        self.add_container(
            CONTENT,
            OPTIONS,
            ContainerLayout::column(4.0).scrollable(true),
            LayoutItem::fill(),
        );
    }

    pub(super) fn add_row(&mut self, index: usize, row: SettingRow) {
        self.add(OPTIONS, row, LayoutItem::default());
        self.tree.set_container_layout(
            part(index, 0),
            ContainerLayout::row(4.0)
                .padded(Padding::xy(6.0, 0.0))
                .align(Align::Center)
                .justify(Justify::End),
        );
    }

    fn is_active(&self, index: usize) -> bool {
        self.profiles.names[index].eq_ignore_ascii_case(&self.profiles.active)
    }

    pub(super) fn show_page_summary(&mut self) {
        let text = match self.page {
            Page::Profiles if !self.profiles.status.is_empty() => self.profiles.status.clone(),
            Page::Profiles => "Key binds are not part of a profile".into(),
            Page::Waypoints => self.waypoints_summary(),
            _ if self.bindings.rows.iter().any(|row| row.listening) => {
                "Press a key. Escape cancels, Backspace removes the key".into()
            }
            _ => "Click a key to change it".into(),
        };
        self.set_subtitle(text);
    }

    pub(super) fn create_profile(&mut self) {
        let name = std::mem::take(&mut self.new_profile);
        if let Some(field) = self.tree.component_mut::<TextField>(NAME) {
            field.clear();
        }
        // Tabs separate the parts of an event.
        let name = name.replace(['\t', '\n'], " ");
        self.pending.push_back(format!("profile\tcreate\t{name}"));
    }

    pub(super) fn after_profiles_input(&mut self) {
        if let Some(field) = self.tree.component::<TextField>(NAME) {
            if field.value() != self.new_profile {
                self.new_profile = field.value().to_owned();
            }
        }
        if self.button(CREATE) {
            self.create_profile();
        }
        if self.button(SHARE_CURRENT) {
            self.pending.push_back("profile\tshare_current".into());
        }
        if self.button(IMPORT) {
            self.pending.push_back("profile\timport".into());
        }
        for index in 0..self.profiles.names.len() {
            for (slot, (_, action, _)) in PROFILE_ACTIONS.into_iter().enumerate() {
                if !self.button(part(index, slot as u64 + 1)) {
                    continue;
                }
                let event = format!("profile\t{action}\t{index}");
                if action == "delete" {
                    let name = &self.profiles.names[index];
                    let message = format!("Delete the profile {name}? Your current settings stay.");
                    self.confirm("Delete profile", message, "Delete", event);
                } else {
                    self.pending.push_back(event);
                }
            }
        }
    }

    pub(super) fn after_keys_input(&mut self) {
        for index in 0..self.bindings.rows.len() {
            if self.button(part(index, 1)) {
                self.pending.push_back(format!("key\tlisten\t{index}"));
            }
            if self.button(part(index, 2)) {
                self.pending.push_back(format!("key\tclear\t{index}"));
            }
        }
        if self.button(RESET_KEYS) {
            self.confirm(
                "Reset all keys",
                "Give every Maple key its default again?".into(),
                "Reset",
                "key\treset".into(),
            );
        }
    }
}
