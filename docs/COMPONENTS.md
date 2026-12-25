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

`Dimension::Content` asks for the component's measurement. `Fixed(n)` uses logical units. `Fill(weight)` divides the remaining main-axis space among weighted children. `Percent(fraction)` resolves against that axis. `LayoutItem::constrained(min, max)` clamps resolved dimensions. `Align` controls cross-axis placement; `Justify` distributes main-axis free space. Scrollable containers clip descendants and retain a bounded offset across relayout.

## Component inventory

| Component | Input and states | Notes |
| --- | --- | --- |
| `Panel` | surface/header paint | Container surface and title; tree owns child arrangement. |
| `Button` | pointer, Enter/Space, hover/press/focus/selected/disabled | Primary, subtle, and outline styles; content measurement; activation count for the demo. |
| `IconButton` | same as button | Separate accessible label from compact visual glyph. |
| `TextField` / `SearchField` | click focus, Unicode text, arrows, Home/End, backspace/delete | Single-line editing with UTF-8-safe cursor boundaries. Selection range, clipboard, IME composition, and caret scroll are future work. |
| `Checkbox` / `Switch` | click, Space/Enter, disabled | Shared toggle state and animated progress. |
| `Slider` | click/drag, left/right, focus, disabled | Bounded scalar value and keyboard increments. |
| `Dropdown` | click, arrows, Enter/Space, Escape, focus | Up to five visible options; overlay paints over sibling content and animates open/close. |
| `Tabs` | click, left/right, focus | Segmented selection and selected state. |
| `SelectionRow` | click, selected/hover/focus | Single selection target. |
| `ScrollList` | click, pointer wheel via container, keyboard focus | List clips and scrolls its rows. A tree container can also scroll arbitrary nested content. |
| `ContextMenu` | right-click, click, Enter, Escape | Test component demonstrates context actions and overlay Z-order. |
| `Tooltip` | hover/focus of owner | Painted as overlay; owner can be a container to bind lifecycle/hit target. |
| `Dialog` | click, Escape, close | Screen-centered overlay with dim and transition. Current showcase routes its modal outside the normal component tree. |
| `StatusLabel` | passive | Small text/status output. |

Controls support keyboard focus through the shared tree. Disabled controls opt out of focus and interaction. Selected and focused are separate states.

## Text, clipping, and animation

`TextStyle` carries font size, line height, weight, color, and alignment. `layout_text` wraps words and splits overlong tokens only at UTF-8 character boundaries. The Minecraft renderer draws with the game's native font. Core layout currently uses a deterministic approximation unless a caller supplies another `TextMeasurer`.

Tree clips are pushed before children and popped after descendants. Popovers are painted in a second pass to remain above regular sibling content. `Transition` is based on `UiContext` frame time, so animation advances from the Minecraft screen's frame loop. Current components use ease-out cubic for hover/focus/press and dropdown/dialog transitions; there are no independent timer threads.

## Known scope limits

- Layout has horizontal/vertical stacks, nested containers, content/fixed/percent/weighted sizing, constraints, padding, alignment, spacing, clipping, and scroll. It does not yet provide a flex-wrap, grid, absolute/anchor, or intrinsic parent-to-child percentage solver.
- Text measurement is a pluggable core contract but exact Minecraft font metrics are not queried over JNI in this phase. The Minecraft backend does use native text rendering and Unicode strings.
- Components are reusable and testable, but not every component yet has a dedicated interaction test for all disabled/hover/press/focus states.
- Generic overlay placement, outside-click dismissal, focus trapping, accessibility narration, and clipboard/IME support remain follow-up work.
- Current painter protocol has rounded rects, text, styled text, and clip commands. Gradients, image/texture handles, blur, and GPU batching are not part of this phase.
