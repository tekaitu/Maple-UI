# Component and layout guide

All geometry is in logical Minecraft GUI units. Components are created with a stable `ComponentId`, added to a `UiTree`, and measured/arranged by a parent container. A component can still expose intrinsic size via `measure`, but its final bounds come from `LayoutItem` and `ContainerLayout`.

## Layout example

```rust
use maple_ui_core::{Align, ComponentId, ContainerLayout, Dimension, LayoutItem, Padding, UiTree};
use maple_ui_components::{Button, Container, TextField};

let mut ui = UiTree::new(640.0, 360.0, 2.0);
ui.add(None, Box::new(Container::new(ComponentId(1))))?;
ui.set_container_layout(
    ComponentId(1),
    ContainerLayout::column(8.0)
        .padded(Padding::all(12.0))
        .align(Align::Stretch)
        .clipped(true)
        .scrollable(true),
);

ui.add(Some(ComponentId(1)), Box::new(TextField::new(ComponentId(2), "Search")))?;
ui.set_layout_item(ComponentId(2), LayoutItem {
    width: Dimension::Fill(1.0),
    height: Dimension::Fixed(28.0),
    ..LayoutItem::default()
});
ui.add(Some(ComponentId(1)), Box::new(Button::new(ComponentId(3), "Apply")))?;
ui.layout();
```

`Dimension::Content` asks for the component's measurement. `Fixed(n)` uses logical units. `Fill(weight)` divides the remaining main-axis space among weighted children. When a fill child reaches its maximum, the leftover is redistributed to other fill children. `Percent(fraction)` resolves against that axis. `LayoutItem::constrained(min, max)` clamps resolved dimensions. `Align::Stretch` fills the cross axis subject to child constraints; the other alignments preserve the child's measured cross size. `Justify` distributes main-axis free space. Scrollable containers clip descendants and retain a bounded offset across relayout.

`UiTree::layout()` skips work while geometry is clean. Adding or removing components, changing container or child layout specs, resizing, changing the theme, and replacing the text measurer invalidate the layout automatically. If application-owned component state changes its intrinsic size, call `invalidate_layout()` before the next layout pass. Fill redistribution uses tree storage directly and creates no temporary allocation lists.

## Shared component sizes

`ComponentSize::{Compact, Standard, Large}` selects named intrinsic geometry from `Theme::metrics`. The default graphite theme provides consistent control heights (24/28/36 logical units), button padding and minimum widths, icon button extents, list row heights, and menu option heights. Buttons, icon buttons, text/search fields, toggles, sliders, dropdowns, tabs, selection rows, scroll lists, and context menus accept these variants with `with_size`. A host can tune the public metric arrays without changing individual components. Parent `LayoutItem` constraints still determine the final measured bounds.

```rust
use maple_ui_components::{Button, IconButton, TextField};
use maple_ui_core::{ComponentId, ComponentSize};

let compact = Button::new(ComponentId(1), "Join")
    .with_size(ComponentSize::Compact);
let large_search = TextField::search(ComponentId(2), "Search mods…")
    .with_size(ComponentSize::Large);
let close = IconButton::new(ComponentId(3), "×", "Close")
    .with_size(ComponentSize::Compact);
```

## Component inventory

| Component / API | Purpose and variants | Interaction and keyboard | Accessibility and limits |
| --- | --- | --- | --- |
| `Panel`, `Container` | Surface/header and transparent layout parent. | Children use shared `ContainerLayout` and `LayoutItem`. | Panel is a generic surface; its title is not an interactive heading role. |
| `Button`, `IconButton` | Primary, tonal, subtle, outline, text, danger; compact/standard/large; optional leading/trailing glyphs. | Pointer capture, Enter/Space, hover, pressed, focus, selected and disabled. Cancellation clears pressed state without activation. | Exposes a button label, value and enabled/selected state. Icon labels are required for useful narration. |
| `TextField`, `SearchField` | Single-line text and search variants, sizes, character limits, placeholder and selection. | Unicode input, cursor placement, Shift+arrows, Home/End, backspace/delete, clipboard copy/cut/paste in the Minecraft adapter; composition update/commit/cancel contract. | Exposes current value, label and edit hint. IME preedit display depends on host callbacks; Minecraft 1.21.11 currently supplies committed characters. Long horizontal text scrolling is not implemented. |
| `Checkbox`, `Switch` | Shared boolean toggle behavior with checkbox and switch visuals. | Pointer, Space/Enter, disabled state and animated check/knob progress. Pointer cancellation clears a pending press. | Checkbox/switch role and current value. |
| `Slider` | Bounded scalar with optional step and compact/standard/large metrics. | Pointer drag, cancellation, arrows, Home/End and Shift for larger steps. | Exposes range value. Numeric text entry and host-specific value announcements are not built in. |
| `Dropdown`, `SearchableDropdown` | Single selection; searchable variant filters case-insensitively. | Click, arrows, Enter/Space, Escape, wheel, focus, animated popup; popup flips and clamps to viewport. Search cache avoids per-frame filter allocation. | Exposes current selection and expanded state. Search text is component-local; no remote/async option provider. |
| `SearchableMultiSelect` | Multi-choice options with persistent selection across search filters. | Pointer selection, text filtering, Backspace, Escape, select-all with Ctrl/Cmd+A, popup scrolling and animation. | Announces selected labels and expansion. Options are owned in memory; no async provider. |
| `RadioGroup`, `SegmentedControl`, `Tabs` | Exclusive choices in radio, compact joined, or tab presentation. | Pointer, arrow keys, Home/End, focus and disabled states; segmented hover/selection transitions. | Radio and segmented expose group role/current selection. Tabs retain selected state; host controls the associated page content. |
| `ThemeGallery` | One choice between color themes, each shown as a small picture of a menu. | Click, arrow keys, Home/End, focus and disabled states; columns follow the width. | Exposes the radio group role with the name of the chosen theme. |
| `SelectionRow`, `ScrollList`, `VirtualList`, `NavigationList` | Selectable row, small list, lazy-painted list and navigation list. | Pointer, arrows, Home/End and wheel where applicable; list clipping and scroll reveal. | Selection and labels are exposed. `VirtualList` bounds paint commands but still owns its item strings; it is not a remote data virtualization provider. |
| `ContextMenu`, `Tooltip`, `Dialog` | Popup actions, contextual hints, and modal confirmation. | Context menu opens by right-click and supports wheel/arrows/Enter/Escape. Tooltip delays/fades and clamps. Dialog supports Tab/Shift+Tab, arrows, Enter/Space, Escape, cancel/confirm. | Roles/labels exist. Dialog has a host-routed focus scope. Tooltip is currently pointer-hover driven. Narration for all nonfocused transient overlays is host-limited. |
| `KeybindCapture` | Captures a key chord and checks supplied conflicts. | Click or Enter/Space to capture; modifiers, Escape cancel, Backspace/Delete clear; conflict leaves the prior chord intact. | Announces action, chord and conflict. Conflict detection is against the binding snapshot supplied by the caller; it does not own a global key registry. |
| `ColorPicker` | HSV saturation/value, hue, alpha and `#RRGGBBAA` editing. | Pointer drag, text editing, validation error state and cancellation of a drag. | Announces color and invalid input. Theme color parsing/serialization remains application-owned. |
| `ProgressBar`, `LoadingIndicator` | Determinate percentage and animated indeterminate stripe. | Time advances through host `Frame` events; disabled styles are available. | Exposes progress or loading status. Motion-reduction setting is host-owned. |
| `ExpandableSection`, `SectionHeader`, `Divider` | Measured collapsible content summary, reusable heading, horizontal/vertical separator. | Expand/collapse by click or Enter/Space; tree relayouts after handled input. | Group expanded state and separator role are provided. Section body is descriptive text; interactive children should be separate tree nodes. |
| `Breadcrumbs`, `EmptyState` | Parent-location navigation and empty collection state with optional action. | Breadcrumb click/arrows; empty-state action supports pointer and Enter/Space. | Breadcrumb path and empty-state action are labeled. Application navigation is callback/action routing owned by the host. |
| `Icon`, `Image` | Host glyph-atlas icon and host-registered texture. | Passive, theme-tintable rendering. | Alternative labels are exposed. Texture handles are host-owned and only referenced by the framework. |
| `FeatureIcon` | Large two-colour icon of a feature: lines and details are icons `1000 + n` and `2000 + n` of the host. | Passive; both colours come from the theme. | None of its own; the title beside it names the feature. |
| `ToastCenter` | Four severity tones and a bounded queue of four notices. It paints only the newest cards that fit the current viewport. | Frame-timed dismissal, click dismissal, Escape dismissal and fade. | Alert role exposes the newest notice. Host narration of notices that do not own focus is not automatic. |
| `HudWidget`, `HudWidgetRow` | Generic HUD edit frame/row. | Selection, move, corner resize, viewport clamp, optional grid snap, arrow-key nudge and cancellation; row supports enable/settings actions. | Exposes widget name and geometry. Persisting HUD configuration and mapping drag output to a game widget remain host tasks. |
| `InfoRow`, `StatusLabel`, `ActionCard` | Content rows, passive status, and a keyboard/pointer action surface. | Action card supports pointer and Enter/Space; status and info are passive. | Content labels are exposed; application action dispatch remains host-owned. |

## Advanced component examples

These controls are regular `Component` values: register them in a `UiTree`, then give them a `LayoutItem` or put them in a container. Use a host-owned callback/action mapping for application behavior.

```rust
use maple_ui_components::{
    ColorPicker, ExpandableSection, KeybindCapture, KeyChord, ProgressBar,
    RadioGroup, SearchableMultiSelect, SegmentedControl, ToastCenter, ToastTone, VirtualList,
};
use maple_ui_core::{Axis, Color, ComponentId, Modifiers, UiEvent};

let binding = KeybindCapture::new(ComponentId(10), "Open menu")
    .with_chord(KeyChord::new(
        77,
        Modifiers { control: true, ..Modifiers::default() },
    ));
let palette = ColorPicker::new(ComponentId(11), Color(0xFFE25303));
let progress = ProgressBar::new(ComponentId(12), "Downloading", 0.42);
let multi = SearchableMultiSelect::new(ComponentId(13), ["Graphite", "Forest", "Ocean"]);
let radios = RadioGroup::new(ComponentId(14), ["Default", "Compact"]).with_axis(Axis::Horizontal);
let sections = ExpandableSection::new(ComponentId(15), "Advanced", "Optional settings");
let rows = VirtualList::new(ComponentId(16), (0..10_000).map(|n| format!("Entry {n}")));
let tabs = SegmentedControl::new(ComponentId(17), ["Home", "Mods", "HUD"]);

let mut notices = ToastCenter::new(ComponentId(18));
notices.push(ToastTone::Success, "Saved", "Preferences updated", 4.0);
// The host sends Frame, PointerDown, and KeyDown events through the same tree/event contract.
let _example_event = UiEvent::Frame { delta_seconds: 1.0 / 60.0 };
```

`ColorPicker` exposes `color()`/`set_color()` and validated hexadecimal editing. `KeybindCapture::set_conflicts` accepts the application's current binding snapshot. `VirtualList` keeps paint work proportional to visible rows, while source data and remote paging remain application concerns. `ToastCenter` automatically reduces the number of simultaneously painted notices on shorter logical screens and uses the same visible-card geometry for pointer hit testing.

Tab traversal follows depth-first paint order. Clipped non-scroll content is skipped, while offscreen scroll descendants remain focusable and are revealed when traversed. Nested focus scopes trap navigation and restore the previously focused component when popped. Pointer-up and cancellation are routed back to the captured component. Resize cancels active pointer capture. Disabled controls opt out of focus and interaction. Selected and focused states remain distinct.

## Text, clipping, and animation

`TextStyle` carries font size, line height, weight, color, and alignment. `layout_text` wraps words and splits overlong tokens only at UTF-8 character boundaries. Core layout uses a deterministic approximation unless the host supplies a `TextMeasurer`. Maple Client's 1.21.11 adapter measures and draws with the same Minecraft font setting. Clipboard operations stay in the Java adapter; Rust only exposes selected text and cut behavior. IME preedit/update and commit/cancel are separate neutral events.

Tree clips are pushed before children and popped after descendants. Popovers are painted in a second pass to remain above regular sibling content. Popup placement uses the same flipped/clamped geometry for drawing and hit testing. Before pointer routing, `UiTree` asks open popovers whether a press landed outside; a dismissed popup does not consume the press, so the underlying target still receives it. This prevents stale context menus and selectors from remaining under newly opened dialogs. `Transition` is based on `UiContext` frame time, so animation advances from the host's frame loop; components do not create timer threads. Rendering commands include rounded surfaces, shadows, two/multi-stop gradients, per-region backdrop blur, icons, host texture handles, styled text and clips. A host may omit an optional effect while retaining layout and input behavior.

## Known scope limits

- Layout has horizontal/vertical stacks, nested containers, content/fixed/percent/weighted sizing, constraints, padding, alignment, spacing, clipping, and scroll. It does not yet provide a flex-wrap, grid, absolute/anchor, or intrinsic parent-to-child percentage solver.
- Text measurement is a pluggable core contract. The Maple Client 1.21.11 adapter passes native Minecraft font measurements through JNI and draws text natively.
- Component-specific tests cover keybind conflict/cancel/clear, color conversion/hex validation, virtualized paint bounds, toast capacity/expiry, popup placement, pointer cancellation, and existing keyboard/mouse controls. The showcase is an integration sample, not a claim that every state combination has been visually captured.
- `VirtualList` virtualizes paint work but not source data storage. Remote paging, multi-line text editing, caret auto-scroll, and host-specific key-name presentation are not included.
- The core exposes accessibility nodes and narration strings; platform screen-reader APIs and automatic announcements for transient overlays are host integrations. Minecraft's current screen API exposes committed character input in this path, so richer operating-system IME preedit behavior is adapter-limited.
- The renderer records blur/texture/gradient commands. Minecraft's adapter owns resource lookup, blur execution and GPU lifetime. GPU command batching and a backend-independent texture loader are not part of this phase.
