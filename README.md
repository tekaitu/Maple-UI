# Maple-UI

Maple-UI is a reusable, host-neutral Rust UI framework with a backend-neutral component tree and painter contract. The verified Maple Client adapter runs it inside Minecraft 1.21.11: Rust owns layout, component state, focus, neutral input routing, themes, and animations; the Java adapter maps commands to Minecraft's `GuiGraphics` and supplies actual `Font` metrics through a callback. Supporting another Minecraft version requires an adapter/runtime verification, not changes to shared widgets.

This is an incremental framework foundation. Maple Client has migrated its dashboard as the first production consumer; the showcase remains test-only, and `MapleComponentKit` stays available for other screens during migration.

## Workspace

```text
maple-ui-core          tree, lifecycle, layout, events, text contracts, themes, animation
maple-ui-render        backend-neutral draw commands and JNI transport encoding
maple-ui-components    reusable panels, buttons, inputs, selectors, lists, menus and dialogs
maple-ui-scenery       movement of the title background: layers, lights and leaves as plain quads, without dependencies
maple-ui-cosmetics     reads Blockbench models and PNG pictures of cosmetics into corners that a game can draw
maple-ui-ffi           optional JNI session owner and Minecraft showcase composition
```

Dependency direction:

```text
maple-ui-components ──► maple-ui-core ◄── maple-ui-render
          ▲                    ▲                 ▲
          └──────────── maple-ui-ffi ────────────┘
```

`maple-ui-core` has no Minecraft, Fabric, JNI, windowing, or graphics dependency. `maple-ui-components` and `maple-ui-render` both depend on the core contract and do not depend on each other. The optional FFI crate composes the tree, components, and command buffer. Details and the Java/Rust boundary are in [Architecture](docs/ARCHITECTURE.md). Public client/component references and reuse boundaries are in [Reference Notes](docs/REFERENCE_NOTES.md).

## Build, lint and test

Stable Rust 1.85 or newer and the platform linker for the active target are required.

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo bench -p maple-ui-components --bench ui_hot_paths --locked
cargo run -p maple-ui-components --example button_states --locked
```

The benchmark workloads and latest single-host results are in [Microbenchmarks](docs/BENCHMARKS.md). They measure layout, routed input, component state updates, painter command generation and transport encoding; the reported timings are baselines, not cross-platform or historical improvement claims.

The existing GitHub Actions workflow builds Windows, Linux, and macOS artifacts. Platform support is only verified when those respective jobs complete. JNI dependencies and their notices are listed in `THIRD_PARTY_NOTICES.md`; the Maple license is unchanged.

## Framework surface

- `UiTree` owns component lifecycle, measurement/layout, nested hit testing, paint-order focus traversal, per-button pointer capture, event bubbling, scroll clipping, and overlay paint order.
- `ContainerLayout` supports horizontal/vertical stacks, padding, gap, alignment, justification, clipping, and scroll. `LayoutItem` supports content, fixed, weighted fill, percent, min/max constraints, and per-child alignment. Fill space is redistributed when children reach maximum constraints.
- `ComponentSize::{Compact, Standard, Large}` and shared theme metrics provide reusable control heights, button dimensions, icon-button extents, list rows, and menu rows. Buttons, fields, toggles, sliders, dropdowns, tabs, lists, and selection rows consume these tokens.
- `UiContext` supplies the logical viewport, GUI scale factor, pointer/focus state, theme, and monotonic frame time.
- `Painter` is the backend contract. Its primitives are rounded rectangles, host-atlas glyphs, text, clipping, and pop; it is not coupled to a graphics API.
- Components include panels, button variants and icon buttons, action cards, information rows, text/search fields with selection and limits, checkboxes, switches, stepped sliders, dropdowns and searchable selectors, animated tabs, selection rows, scroll lists, context menus, delayed tooltips, action dialogs, HUD configuration rows, and status labels.
- Text has style, alignment, weight, clipping, and an injectable `TextMeasurer` contract. Hosts can provide real metrics; standalone use has a deterministic approximate fallback. `layout_text` supplies UTF-8-safe word wrapping.
- `Transition` supplies deterministic easing for component state and overlays. Themes include Maple Graphite by default and Forest as an optional palette.

See [Component and layout guide](docs/COMPONENTS.md) for usage and current capability boundaries.

## Minecraft integration

The Java adapter stays in Maple Client because it owns Minecraft lifecycle, input and drawing. It loads an optional platform library from the mod resources, sends logical GUI coordinates through JNI, and supplies a `HostTextMeasurer` callback based on the current Minecraft `Font`. The adapter validates and consumes a length-prefixed, little-endian command stream. Rust does not call graphics or Minecraft APIs, and a missing native library leaves the ordinary client launch path available.

Build the native library and run the dedicated showcase GameTest from the Maple Client checkout:

```powershell
cargo build --manifest-path ..\Maple-UI\Cargo.toml -p maple-ui-ffi --release
.\gradlew.bat runClientGameTest -PmapleUiNativeFile=..\Maple-UI\target\release\maple_ui_ffi.dll
```

The component showcase uses the real component types and exercises nested layouts, button variants and sizes, icon sizes, text field sizes/selection, toggles, stepped sliders, regular and searchable selectors, tabs, lists, context menus, tooltips, action dialogs and HUD configuration rows. It also exercises keyboard focus, mouse states, Unicode text input, scrolling and logical resize. Set `MAPLE_RUST_UI_CAPTURE=1` to run the focused showcase captures. Fresh Minecraft 1.21.11 captures at GUI scales 1–4 and interactive states are documented in [the showcase gallery](docs/SHOWCASE.md). `MAPLE_DASHBOARD_CAPTURE=1` captures Maple's production dashboard at GUI scales 1–4 and verifies keyboard/mouse navigation through the Rust tree. World GameTests are controlled by `-Dmaple.worldTests=true` in the Minecraft test JVM. The showcase screen itself is test-only.

The production `MapleDashboardScreen` now uses Maple-UI for its hero action, quick-access cards, featured partner rows, session summary, responsive layout, component interactions, and navigation action queue. Minecraft continues to own the shared Maple chrome, background, fonts, input translation, and draw-command rendering. If the optional library is unavailable, that screen returns to its previous Java implementation; all other production screens continue using `MapleComponentKit`.

## Minecraft screenshot proof

The current captures under [screenshots](docs/screenshots/) come from the real Minecraft 1.21.11 client and the optional Rust screen. They include GUI scales 1–4, keyboard focus, mouse activation, text entry, dropdown, context menu, tooltip, modal, nested scrolling, and a compact scale-4 scroll state. Run the focused capture task to regenerate them; the committed images are evidence from the Windows development runtime, not a claim of cross-platform verification.

| Viewport | GUI scale | Capture |
| --- | ---: | --- |
| 854×480 | 3 | [Compact viewport](docs/screenshots/components-854x480-gui3.png) |
| 1280×720 | 1 | [Scale 1](docs/screenshots/components-1280x720-gui1.png) |
| 1280×720 | 2 | [Default showcase](docs/screenshots/components-1280x720-gui2.png) |
| 1920×1080 | 4 | [Scale 4](docs/screenshots/components-1920x1080-gui4.png) · [Scrolled](docs/screenshots/components-scrolled-gui4-1920x1080.png) · [Compact/standard/large controls](docs/screenshots/component-sizes-1920x1080-gui4.png) |
| 1280×720 | 2 | [Focus](docs/screenshots/components-keyboard-focus-gui2.png) · [Text entry](docs/screenshots/components-text-entry-gui2.png) · [Dropdown open](docs/screenshots/components-dropdown-gui2.png) · [Forest selected](docs/screenshots/components-dropdown-selected-gui2.png) |
| 1280×720 | 2 | [Context menu](docs/screenshots/components-context-menu-gui2.png) · [Tooltip](docs/screenshots/components-tooltip-gui2.png) · [Dialog](docs/screenshots/components-dialog-gui2.png) · [Scrolled list](docs/screenshots/components-scrolled-list-gui2.png) |

## Runtime measurement

The recorded Phase 3 Windows Minecraft GameTest baseline sampled 530 Rust showcase frames at 1280×720, GUI scale 2. It recorded 0.456 ms average screen draw time, 0.639 ms p95, 0.746 ms p99, 1.210 ms max, and 229 Maple draw operations per frame. Existing Maple menu variants measured 3.393 ms (`menu`), 2.966 ms (`menu-fps`), and 1.068 ms (`menu-profiles`) average in that run. These are historical one-host CPU-side screen measurements, not a benchmark of the current component-size/input changes, a GPU benchmark, or a cross-hardware performance claim.

## Compatibility and current boundaries

- Core, components, and render have no Minecraft, Fabric, Java, or JVM dependency. `maple-ui-ffi` is an optional JNI adapter; Maple Client's Java adapter owns Minecraft integration.
- Verified Minecraft runtime: 1.21.11 with Fabric and Java 21. Other Minecraft versions are designed for but unverified and are not claimed supported.
- Verified platform in this development session: Windows x86_64. Linux and macOS need completed platform CI/runtime jobs before support is claimed.
- `maple-ui-core::ApproximateTextMeasurer` remains the deterministic headless default. Minecraft 1.21.11 now supplies actual host width and line-height metrics to Rust sizing. The provider is called synchronously by UI work and must remain on the host UI thread if its font backend is thread-affine.
- Text inputs are single-line. Word wrapping is available as a core text-layout helper, but multi-line editing and caret/selection rendering are not part of the current controls.
- The command protocol includes rounded rectangles, Maple atlas glyphs, legacy and styled text, and clip push/pop. Gradients, blur, and model previews are not implemented in this phase.
- The dashboard is the first production migration. Other screens remain on the Java implementation pending their own complete migration and verification.

See [Architecture](docs/ARCHITECTURE.md) for crate boundaries, JNI details, the compatibility matrix, and steps for adding another version adapter.

## License and attribution

The existing Maple `LICENSE` is unchanged. No Polyfrost, OneConfig, PolyCompose, WalksyLib, Minecraft, or Fabric implementation or artwork is copied into this workspace. Component behavior here is Maple's implementation. External dependency notices are in `THIRD_PARTY_NOTICES.md`.
