# Maple-UI

Maple-UI is a reusable Rust UI framework with a backend-neutral component tree and painter contract. The Maple Client integration runs it inside Minecraft 1.21.11: Rust owns layout, component state, focus, input routing, themes, and animations; the Java adapter maps drawing commands to Minecraft's `GuiGraphics` and `Font` APIs.

This is an incremental framework foundation, not a replacement for Maple Client's production `MapleComponentKit`. The Minecraft showcase remains test-only until the APIs have more production consumers.

## Workspace

```text
maple-ui-core          tree, lifecycle, layout, events, text contracts, themes, animation
maple-ui-render        backend-neutral draw commands and JNI transport encoding
maple-ui-components    reusable panels, buttons, inputs, selectors, lists, menus and dialogs
maple-ui-ffi           optional JNI session owner and Minecraft showcase composition
```

Dependency direction:

```text
maple-ui-components ──► maple-ui-core ◄── maple-ui-render
          ▲                    ▲                 ▲
          └──────────── maple-ui-ffi ────────────┘
```

`maple-ui-core` has no Minecraft, Fabric, JNI, windowing, or graphics dependency. `maple-ui-components` and `maple-ui-render` both depend on the core contract and do not depend on each other. The optional FFI crate composes the tree, components, and command buffer. Details and the Java/Rust boundary are in [Architecture](docs/ARCHITECTURE.md).

## Build, lint and test

Stable Rust 1.85 or newer and the platform linker for the active target are required.

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo run -p maple-ui-components --example button_states --locked
```

The existing GitHub Actions workflow builds Windows, Linux, and macOS artifacts. Platform support is only verified when those respective jobs complete. JNI dependencies and their notices are listed in `THIRD_PARTY_NOTICES.md`; the Maple license is unchanged.

## Framework surface

- `UiTree` owns component lifecycle, measurement/layout, nested hit testing, focus traversal, event bubbling, scroll clipping, and overlay paint order.
- `ContainerLayout` supports horizontal/vertical stacks, padding, gap, alignment, justification, clipping, and scroll. `LayoutItem` supports content, fixed, weighted fill, percent, min/max constraints, and per-child alignment.
- `UiContext` supplies the logical viewport, GUI scale factor, pointer/focus state, theme, and monotonic frame time.
- `Painter` is the backend contract. Its primitives are rounded rectangles, text, clipping, and pop; it is not coupled to a graphics API.
- Components include panels, buttons and icon buttons, text/search fields, checkboxes, switches, sliders, dropdowns, tabs, selection rows, scroll lists, context menus, tooltips, dialogs, and status labels.
- Text has style, alignment, weight, clipping, and a measurement hook. `layout_text` supplies UTF-8-safe word wrapping.
- `Transition` supplies deterministic easing for component state and overlays. Themes include Maple Graphite by default and Forest as an optional palette.

See [Component and layout guide](docs/COMPONENTS.md) for usage and current capability boundaries.

## Minecraft integration

The Java adapter stays in Maple Client because it owns Minecraft lifecycle, input and drawing. It loads an optional platform library from the mod resources and sends Minecraft GUI coordinates through JNI. The adapter validates and consumes a length-prefixed, little-endian command stream. Rust does not call OpenGL or Minecraft APIs, and a missing native library leaves the ordinary client launch path available.

Build the native library and run the dedicated showcase GameTest from the Maple Client checkout:

```powershell
cargo build --manifest-path ..\Maple-UI\Cargo.toml -p maple-ui-ffi --release
.\gradlew.bat runClientGameTest -PmapleUiNativeFile=..\Maple-UI\target\release\maple_ui_ffi.dll
```

The showcase exercises nested layouts, controls, scrolling, keyboard focus, Unicode text input, popovers, dialog input, and logical resizing. Set `MAPLE_RUST_UI_CAPTURE=1` to run the focused showcase captures. World GameTests are controlled by `-Dmaple.worldTests=true` in the Minecraft test JVM. The showcase screen itself is test-only.

## Minecraft screenshot proof

The current captures under [screenshots](docs/screenshots/) come from the real Minecraft 1.21.11 client and the optional Rust screen. They include GUI scales 1–4, keyboard focus, mouse activation, text entry, dropdown, context menu, tooltip, modal, nested scrolling, and a compact scale-4 scroll state. Run the focused capture task to regenerate them; the committed images are evidence from the Windows development runtime, not a claim of cross-platform verification.

| Viewport | GUI scale | Capture |
| --- | ---: | --- |
| 854×480 | 3 | [Compact viewport](docs/screenshots/components-854x480-gui3.png) |
| 1280×720 | 1 | [Scale 1](docs/screenshots/components-1280x720-gui1.png) |
| 1280×720 | 2 | [Default showcase](docs/screenshots/components-1280x720-gui2.png) |
| 1920×1080 | 4 | [Scale 4](docs/screenshots/components-1920x1080-gui4.png) · [Scrolled](docs/screenshots/components-scrolled-gui4-1920x1080.png) |
| 1280×720 | 2 | [Focus](docs/screenshots/components-keyboard-focus-gui2.png) · [Text entry](docs/screenshots/components-text-entry-gui2.png) · [Dropdown open](docs/screenshots/components-dropdown-gui2.png) · [Forest selected](docs/screenshots/components-dropdown-selected-gui2.png) |
| 1280×720 | 2 | [Context menu](docs/screenshots/components-context-menu-gui2.png) · [Tooltip](docs/screenshots/components-tooltip-gui2.png) · [Dialog](docs/screenshots/components-dialog-gui2.png) · [Scrolled list](docs/screenshots/components-scrolled-list-gui2.png) |

## Runtime measurement

The final full Windows Minecraft GameTest sampled 599 frames at 1280×720, GUI scale 2. The Rust showcase recorded 0.421 ms average screen draw time, 0.561 ms p95, 0.695 ms p99, 0.900 ms max, and 229 Maple draw operations per frame. Existing Maple menu variants in that run measured 3.284 ms (`menu`), 3.184 ms (`menu-fps`), and 1.061 ms (`menu-profiles`) average. These are one host's CPU-side screen measurements, not a GPU benchmark or a cross-hardware performance claim.

## Current boundaries

- `maple-ui-core::ApproximateTextMeasurer` is the deterministic headless default. Minecraft paints text with its native `Font`; font-aware measurement is exposed as `TextMeasurer` but the current JNI adapter does not round-trip per-frame Minecraft font metrics into Rust layout.
- Text inputs are single-line. Word wrapping is available as a core text-layout helper, but multi-line editing and caret/selection rendering are not part of the current controls.
- The command protocol currently includes rounded rectangles, legacy and styled text, and clip push/pop. Gradients, textures, blur, and model previews are not implemented in this phase.
- Rust is optional and only the current Windows development runtime is verified here. CI artifacts are required to verify other platforms.
- The framework showcase is isolated from shipped Maple screens; production migration is intentionally deferred.

## License and attribution

The existing Maple `LICENSE` is unchanged. No Polyfrost, OneConfig, PolyCompose, WalksyLib, Minecraft, or Fabric implementation or artwork is copied into this workspace. Component behavior here is Maple's implementation. External dependency notices are in `THIRD_PARTY_NOTICES.md`.
