# Maple-UI

Independent Rust UI framework for Maple Client.

Maple UI is an independent Rust workspace for reusable, backend-neutral interface state and rendering commands. Its first milestone is a small, working UI tree with Maple-styled panels and an interactive button, rendered in Minecraft 1.21.11 through the game's `GuiGraphics` API.

The framework is intentionally small at this stage. Layout, text, input routing, and animation are modules and contracts inside the initial crates until real consumers justify separate crates. This repository does not replace or delete Maple Client's existing MapleComponentKit.

## Workspace

```text
maple-ui-core          UI tree, lifecycle, context, geometry, input and painter contract
maple-ui-render        backend-neutral draw commands and compact JNI transport encoding
maple-ui-components    stateful Panel, Button and IconButton components
maple-ui-ffi           optional JNI cdylib that owns UI sessions and exposes the Rust tree
```

Dependency direction:

```text
maple-ui-components ──► maple-ui-core ◄── maple-ui-render
          ▲                    ▲                 ▲
          └──────────── maple-ui-ffi ────────────┘
```

Core has no Minecraft, Fabric, JNI, windowing, or GPU dependency. `maple-ui-render` implements the core painting contract; components depend on that contract without depending on the render crate. The FFI crate composes core, renderer, and components behind the optional JNI edge.

## Build and test

Requires stable Rust 1.85 or newer and the platform linker for the active target.

```powershell
cargo fmt --all --check
cargo test --workspace
cargo build --workspace --release
cargo run -p maple-ui-components --example button_states
```

The CI workflow checks and builds the workspace on Windows, Linux, and macOS and publishes each native library as a workflow artifact. The Maple license in `LICENSE` is unchanged from Maple Client. JNI and its transitive crates remain external dependencies; see `THIRD_PARTY_NOTICES.md` and `Cargo.lock`.

## Minecraft integration

The Java adapter belongs to Maple Client because it owns Minecraft lifecycle, input and drawing. It extracts an optional platform library from the classpath, sends logical GUI coordinates to JNI, and paints the returned command buffer with Minecraft's current `GuiGraphics`. Rust never calls OpenGL or Minecraft APIs.

Build the native library from this repository, then point Maple Client's resource-processing task at it:

```powershell
cargo build --manifest-path ..\Maple-UI\Cargo.toml -p maple-ui-ffi --release
.\gradlew.bat runClientGameTest -PmapleUiNativeFile=..\Maple-UI\target\release\maple_ui_ffi.dll
```

The Gradle property accepts the native artifact for the current OS and places it at `natives/<os>-<arch>/` in the client resources. A normal client build still works when the optional library is absent; the test-only Rust demo screen reports that the native backend is unavailable. No Rust runtime is required on players' machines beyond the packaged shared library.

The JNI surface is deliberately narrow: create/destroy a session, resize in Minecraft GUI units, send pointer and key events, read focus/activation state for verification, and request a compact draw-command byte array. Key codes use GLFW values for Tab, Enter, Space, and Escape. The first prototype demonstrates native keyboard roving focus, mouse click, enter/space activation, scale-aware relayout, and actual Minecraft rendering.

## Minecraft screenshot proof

These are real Minecraft 1.21.11 client GameTest captures from the optional Rust screen. The four viewport/GUI-scale combinations exercise both small and large logical canvases; the two interaction captures show the focused and activated states.

![Maple UI native screen rendered at 1280×720, GUI scale 2](docs/screenshots/rust-ui-1280x720-gui2.png)

| Viewport | GUI scale | Capture |
| --- | ---: | --- |
| 854×480 | 3 | [Small viewport](docs/screenshots/rust-ui-854x480-gui3.png) |
| 1280×720 | 1 | [Large logical canvas](docs/screenshots/rust-ui-1280x720-gui1.png) |
| 1280×720 | 2 | [Default capture](docs/screenshots/rust-ui-1280x720-gui2.png) |
| 1920×1080 | 4 | [High GUI scale](docs/screenshots/rust-ui-1920x1080-gui4.png) |
| 1280×720 | 2 | [Keyboard focus](docs/screenshots/rust-ui-keyboard-focus-1280x720-gui2.png) · [Mouse activation](docs/screenshots/rust-ui-mouse-activated-1280x720-gui2.png) |

## Compatibility and scope

- Initial verified target: Minecraft 1.21.11 with Java 21 and Fabric.
- The renderer protocol is backend-neutral, but only the Minecraft `GuiGraphics` adapter is planned for the first integration.
- The first component set is real and interactive but intentionally limited to surfaces and buttons. Dropdowns, fields, toggles, sliders, and larger layout/text/animation modules remain future implementation work.
- JNI is an optional client integration, not a requirement of core or the ordinary Maple launch path.

## License and attribution

This project keeps Maple's existing `LICENSE` unchanged. No Polyfrost, OneConfig, PolyCompose, WalksyLib, Minecraft, or Fabric source or artwork is copied into this workspace. The component behavior and source here are Maple's implementation. Third-party dependency notices are listed in `THIRD_PARTY_NOTICES.md`.
