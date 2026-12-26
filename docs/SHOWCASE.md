# Maple-UI component showcase

These images are Minecraft 1.21.11 screenshots from the test-only Rust showcase. They were rendered through the Windows JNI adapter with the live Rust component tree, not assembled as static mockups. The screen keeps Maple's graphite surfaces and orange accent and does not replace Minecraft's background in production.

## GUI scale and viewport coverage

The standard logical layout was captured at GUI scales 1–4. A compact 1280×720 window at GUI scale 4 exercises the 320×180 logical viewport: search occupies its own row, the two selectors share the next row, and all content remains reachable in the scroll container.

| Minecraft window / GUI scale | Capture |
| --- | --- |
| 1280×720 / 1 | ![Showcase at GUI scale 1](screenshots/showcase-1280x720-gui1.png) |
| 1280×720 / 2 | ![Showcase at GUI scale 2](screenshots/showcase-1280x720-gui2.png) |
| 1920×1080 / 3 | ![Showcase at GUI scale 3](screenshots/showcase-1920x1080-gui3.png) |
| 1920×1080 / 4, scrolled | ![Showcase at GUI scale 4](screenshots/showcase-1920x1080-gui4-scrolled.png) |
| 1280×720 / 4, compact | ![Compact showcase at GUI scale 4](screenshots/showcase-1280x720-gui4-compact.png) |

## Scroll and interaction checks

Scrollable containers now reserve a narrow gutter when overflow exists, paint a track and thumb inside the clip, support pointer-wheel/keyboard scrolling, and let users drag or page-jump the thumb. Tab traversal includes offscreen focus targets and scrolls each ancestor to reveal the next control.

![Every lower control is reachable at GUI scale 2](screenshots/showcase-lower-1280x720-gui2.png)

![Keyboard focus reveals a previously clipped control](screenshots/showcase-keyboard-scrolled-1280x720-gui2.png)

![Lower controls remain reachable in the compact GUI scale 4 viewport](screenshots/showcase-lower-1280x720-gui4.png)

## Dialog

The dialog wraps body text with the host font measurer, clips long content within the available panel, stacks buttons in a narrow viewport, and traps modal Tab, arrow, Enter, Space, and Escape input. The focused action receives an animated accent outline. A small two-stop gradient is used only for the title divider; it is not applied as a general surface effect.

![Responsive dialog with focus and layered dim surface](screenshots/showcase-dialog-1280x720-gui2.png)

## Verification

The capture suite exercised the component showcase at GUI scales 1, 2, 3, and 4, plus GUI scale 4 at the compact 1280×720 window. Mouse activation, dropdown open/selection, text entry, context-menu dismissal, tooltip display, dialog dismissal, wheel scrolling, keyboard focus, and offscreen focus reveal are covered by the Minecraft client GameTest capture route. The full opt-in in-world suite is run separately and is not implied by these screenshot captures.
