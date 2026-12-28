//! The Waypoints page of the Mods screen: a form for adding or changing one, and the waypoints of the world the player is in.
//! The host fills it through [`ModsScreen::set_page_state`] and answers every event with the new state.
use maple_ui_components::{Button, ButtonStyle, ColorSwatch, EmptyState, SettingRow, TextField};
use maple_ui_core::{ComponentId, ContainerLayout, LayoutItem};

use super::pages::part;
use super::{parse_maple_color, row_item, ModsScreen, Page, CONTENT, NO_OPTIONS, OPTIONS};

pub(super) const TITLE_FIELD: ComponentId = ComponentId(60);
pub(super) const PLACE_FIELD: ComponentId = ComponentId(61);
pub(super) const SUBMIT: ComponentId = ComponentId(62);
pub(super) const CANCEL: ComponentId = ComponentId(63);
const TITLE_ROW: ComponentId = ComponentId(64);
const PLACE_ROW: ComponentId = ComponentId(65);
const MAX_NAME: usize = 32;
const MAX_PLACE: usize = 32;

const ICON_EDIT: u32 = 16;
const ICON_DELETE: u32 = 17;
const ICON_EYE: u32 = 26;
const ICON_EYE_OFF: u32 = 57;
pub(super) const ICON_PIN: u32 = 51;

/// The buttons of a waypoint, from left to right after its colour.
const TOGGLE: u64 = 2;
const EDIT: u64 = 3;
const DELETE: u64 = 4;

#[derive(Clone, Debug, PartialEq)]
struct Point {
    name: String,
    detail: String,
    color: String,
    shown: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Waypoints {
    status: String,
    in_world: bool,
    /// The waypoint in the form, or none while a new one is written.
    editing: Option<usize>,
    points: Vec<Point>,
}

/// What is typed into the form.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct WaypointForm {
    pub(super) name: String,
    pub(super) place: String,
}

impl ModsScreen {
    /// Takes a message, whether there is a world, the waypoint being changed with its name and position, then the name, detail,
    /// colour and state (`shown` or `hidden`) of each.
    pub(super) fn set_waypoints(&mut self, values: Vec<String>) {
        let mut values = values.into_iter();
        let status = values.next().unwrap_or_default();
        let in_world = values.next().is_some_and(|value| !value.is_empty());
        let editing = values.next().and_then(|index| index.parse().ok());
        let form = WaypointForm {
            name: values.next().unwrap_or_default(),
            place: values.next().unwrap_or_default(),
        };
        let values: Vec<String> = values.collect();
        let next = Waypoints {
            status,
            in_world,
            editing,
            points: values
                .chunks_exact(4)
                .map(|row| Point {
                    name: row[0].clone(),
                    detail: row[1].clone(),
                    color: row[2].clone(),
                    shown: row[3] == "shown",
                })
                .collect(),
        };
        // What is typed stays until it is used: a position that could not be read can be corrected.
        let added = self.waypoint_sent && next.points.len() > self.waypoints.points.len();
        let started = next.editing != self.waypoints.editing;
        self.waypoint_sent = false;
        if started || added {
            self.waypoint_form = form;
        }
        if next != self.waypoints {
            self.waypoints = next;
            if self.page == Page::Waypoints {
                self.rebuild();
                if started && self.waypoints.editing.is_some() {
                    self.tree.focus_component(TITLE_FIELD);
                }
            }
        }
    }

    pub(super) fn build_waypoints(&mut self) {
        self.build_header("Waypoints", false);
        if !self.waypoints.in_world {
            self.build_list();
            self.add(
                OPTIONS,
                EmptyState::new(
                    NO_OPTIONS,
                    "No world open",
                    "Join a world or server to see its waypoints.",
                )
                .with_icon(ICON_PIN),
                row_item(80.0),
            );
            return;
        }
        let editing = self.waypoints.editing.is_some();
        self.add_container(
            CONTENT,
            TITLE_ROW,
            ContainerLayout::row(6.0),
            row_item(24.0),
        );
        let mut name =
            TextField::new(TITLE_FIELD, "Name for a new waypoint").with_max_chars(MAX_NAME);
        name.set_value(self.waypoint_form.name.clone());
        self.add(TITLE_ROW, name, LayoutItem::fill());
        self.add(
            TITLE_ROW,
            Button::new(SUBMIT, if editing { "Save" } else { "Add" }),
            LayoutItem::fixed(64.0, 24.0),
        );
        self.add_container(
            CONTENT,
            PLACE_ROW,
            ContainerLayout::row(6.0),
            row_item(24.0),
        );
        let mut place =
            TextField::new(PLACE_FIELD, "X Y Z, or empty for here").with_max_chars(MAX_PLACE);
        place.set_value(self.waypoint_form.place.clone());
        self.add(PLACE_ROW, place, LayoutItem::fill());
        if editing {
            self.add(
                PLACE_ROW,
                Button::new(CANCEL, "Cancel").with_style(ButtonStyle::Outline),
                LayoutItem::fixed(64.0, 24.0),
            );
        }
        self.build_list();
        if self.waypoints.points.is_empty() {
            self.add(
                OPTIONS,
                EmptyState::new(
                    NO_OPTIONS,
                    "No waypoints here yet",
                    "Name one and press Add to mark where you stand.",
                )
                .with_icon(ICON_PIN),
                row_item(80.0),
            );
        }
        for index in 0..self.waypoints.points.len() {
            let point = self.waypoints.points[index].clone();
            let row = part(index, 0);
            self.add_row(
                index,
                SettingRow::new(row, point.name, point.detail, 4.0 * 28.0),
            );
            self.add(
                row,
                ColorSwatch::new(
                    part(index, 1),
                    "Next color",
                    parse_maple_color(&point.color),
                )
                .cycling(),
                LayoutItem::fixed(24.0, 20.0),
            );
            let (label, icon) = if point.shown {
                ("Hide", ICON_EYE)
            } else {
                ("Show", ICON_EYE_OFF)
            };
            self.add_icon_button(row, part(index, TOGGLE), label, icon);
            self.add_icon_button(row, part(index, EDIT), "Change", ICON_EDIT);
            self.add_icon_button(row, part(index, DELETE), "Delete", ICON_DELETE);
        }
    }

    pub(super) fn waypoints_summary(&self) -> String {
        let points = &self.waypoints.points;
        if !self.waypoints.status.is_empty() {
            return self.waypoints.status.clone();
        }
        let hidden = points.iter().filter(|point| !point.shown).count();
        match (self.waypoints.in_world, points.len(), hidden) {
            (false, ..) | (_, 0, _) => "Each world and server has its own".into(),
            (_, count, 0) => format!("{count} in this world"),
            (_, count, hidden) => format!("{count} in this world, {hidden} hidden"),
        }
    }

    pub(super) fn submit_waypoint(&mut self) {
        // Tabs separate the parts of an event.
        let clean = |text: &str| text.replace(['\t', '\n'], " ");
        let action = if self.waypoints.editing.is_some() {
            "save"
        } else {
            "add"
        };
        self.waypoint_sent = true;
        self.pending.push_back(format!(
            "waypoint\t{action}\t{}\t{}",
            clean(&self.waypoint_form.name),
            clean(&self.waypoint_form.place)
        ));
    }

    pub(super) fn after_waypoints_input(&mut self) {
        if let Some(field) = self.tree.component::<TextField>(TITLE_FIELD) {
            if field.value() != self.waypoint_form.name {
                self.waypoint_form.name = field.value().to_owned();
            }
        }
        if let Some(field) = self.tree.component::<TextField>(PLACE_FIELD) {
            if field.value() != self.waypoint_form.place {
                self.waypoint_form.place = field.value().to_owned();
            }
        }
        if self.button(SUBMIT) {
            self.submit_waypoint();
        }
        if self.button(CANCEL) {
            self.pending.push_back("waypoint\tcancel".into());
        }
        for index in 0..self.waypoints.points.len() {
            let swatch = part(index, 1);
            let count = self
                .tree
                .component::<ColorSwatch>(swatch)
                .map(ColorSwatch::activation_count);
            if self.activated(swatch, count) {
                self.pending.push_back(format!("waypoint\tcolor\t{index}"));
            }
            for (slot, action) in [(TOGGLE, "toggle"), (EDIT, "edit")] {
                if self.button(part(index, slot)) {
                    self.pending
                        .push_back(format!("waypoint\t{action}\t{index}"));
                }
            }
            if self.button(part(index, DELETE)) {
                let message = format!("Delete {}?", self.waypoints.points[index].name);
                self.confirm(
                    "Delete waypoint",
                    message,
                    "Delete",
                    format!("waypoint\tdelete\t{index}"),
                );
            }
        }
    }
}
