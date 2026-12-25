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

| Component | Input and states | Notes |
| --- | --- | --- |
| `Panel` | surface/header paint | Container surface and title; tree owns child arrangement. Emits one low-elevation shadow before its surface. |
| `Button` | pointer capture, Enter/Space, hover/press/focus/selected/disabled | Primary, tonal, subtle, outline, text and danger styles; leading/trailing glyph slots; compact, standard and large geometry. |
| `IconButton` | same as button | Retains a separate action label and supports all button size/disabled/selected styles. Host accessibility narration is not wired yet. |
| `TextField` / `SearchField` | pointer cursor placement, Unicode text, Shift+arrow selection, Home/End, backspace/delete | Single-line editing, optional character limit and UTF-8-safe selection ranges. Clipboard, IME composition and scroll-to-caret for a selection beyond the visible text remain future work. |
| `Checkbox` / `Switch` | click, Space/Enter, disabled | Shared toggle state and animated progress. |
| `Slider` | click/drag, left/right, Home/End, focus, disabled | Finite bounded value, optional discrete step and larger Shift+arrow increments; no text allocation during paint. |
| `Dropdown` | click, arrows, Enter/Space, Escape, focus | Up to five visible options; overlay paints over siblings and animates open/close. |
| `SearchableDropdown` | text filter, click, arrows, Enter/Space, Escape, wheel, focus | Pre-normalized case-insensitive option search, five-row viewport and keyboard selection without allocating a filtered list during paint. |
| `Tabs` | click, left/right, Home/End, focus, disabled | Segmented selection with a time-based animated indicator. |
| `SelectionRow` | click, selected/hover/focus | Single selection target. |
| `ScrollList` | click, pointer wheel via container, keyboard focus | List clips and scrolls its rows. Overflowing tree containers paint a track/thumb, reserve a content gutter, support thumb drag and track paging, and can reveal an offscreen control during Tab traversal. |
| `ContextMenu` | right-click, wheel, arrows, Enter, Escape | Scrollable six-row popup, selected/hovered states and animated open/close with a shadow that fades with the popup. |
| `Tooltip` | hover delay, fade in/out | Clamped to viewport and painted in the overlay pass; owner can be a container to bind lifecycle/hit target. Keyboard-focus-only tooltips are future work. |
| `Dialog` | confirm/cancel click, Tab/Shift+Tab, arrows, Enter/Space, Escape, outside-click cancel | Screen-centered dim overlay with host-measured wrapped copy, clipped long messages, stacked actions on narrow screens, animated action focus, a subtle divider gradient, and explicit `DialogAction` result. The host routes modal keyboard and pointer input ahead of its background tree. |
| `HudWidgetRow` | select body, toggle enable, open settings, Space/Enter, disabled | Reusable HUD config row with animated enable switch and title/detail layout. Direct drag/resize/anchor editing belongs to a later HUD-editor component. |
| `StatusLabel` | passive | Small text/status output. |

Controls support keyboard focus through the shared tree. Tab order follows depth-first paint order; clipped non-scroll content is skipped, while offscreen scroll descendants remain in the order and are brought into view. Disabled controls opt out of focus and interaction. Selected and focused are separate states. Pointer-up returns to the component that handled the matching pointer-down, including after dragging outside its bounds.

## Text, clipping, and animation

`TextStyle` carries font size, line height, weight, color, and alignment. `layout_text` wraps words and splits overlong tokens only at UTF-8 character boundaries. Core layout currently uses a deterministic approximation unless a caller supplies another `TextMeasurer`. Maple Client's 1.21.11 adapter uses its Inter regular resource for regular text and existing Inter semibold resources for medium/bold, and measures the same styled `Component` it later draws. The existing vanilla-font setting continues to select Minecraft's default font.

Tree clips are pushed before children and popped after descendants. Popovers are painted in a second pass to remain above regular sibling content. `Transition` is based on `UiContext` frame time, so animation advances from the Minecraft screen's frame loop. Buttons, action cards, toggles, dropdowns, tabs, context menus, tooltips and dialogs use small host-driven transitions; there are no independent timer threads.

## Known scope limits

- Layout has horizontal/vertical stacks, nested containers, content/fixed/percent/weighted sizing, constraints, padding, alignment, spacing, clipping, and scroll. It does not yet provide a flex-wrap, grid, absolute/anchor, or intrinsic parent-to-child percentage solver.
- Text measurement is a pluggable core contract. The Maple Client 1.21.11 adapter passes native Minecraft font measurements through JNI and draws text natively.
- Components are reusable and testable, but not every component yet has a dedicated interaction test for every disabled/hover/press/focus state combination.
- Generic overlay placement/dismissal and accessibility narration remain follow-up work. The dialog's modal input trap is implemented by the current host route; other overlays do not yet expose a shared modal focus-scope API. Clipboard, IME composition, and horizontal scroll-to-caret are not implemented.
- The painter protocol has rounded rects, optional soft shadows, two-stop gradients, text, styled text, icon IDs, and clip commands. The Minecraft adapter maps gradients to GUI gradients and shadows to its five-layer rounded helper. Per-region blur, image/texture handles, and GPU batching are not part of the neutral contract; alpha fills are supported, and screen-level blur remains host-owned.
