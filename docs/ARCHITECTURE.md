# Maple-UI architecture

Maple-UI is a host-neutral Rust framework. Minecraft and Fabric are integration targets, not framework dependencies. The shared Rust crates contain no Minecraft, Fabric, Java, JVM, graphics, or screen-lifecycle types. `maple-ui-ffi` is an optional JNI adapter crate and is the only workspace crate that depends on the JVM boundary.

## Dependency graph and boundaries

```text
maple-ui-core
  tree, layout, input, focus, text contracts, themes, animation
       ▲                    ▲
       │                    │
maple-ui-components   maple-ui-render
   stateful widgets      Painter commands / host transport
       ▲                    ▲
       └─────────┬──────────┘
           maple-ui-ffi
     optional JNI adapter + demo tree
```

| Crate | Owns | Must not own |
| --- | --- | --- |
| `maple-ui-core` | geometry, component lifecycle, tree, layout, events, focus, theme values, text styles/measurement contracts, animation | Minecraft/Fabric/JVM types, drawing APIs, screen lifecycle |
| `maple-ui-components` | reusable widget behavior and painting through the core `Painter` contract | host APIs, direct native calls, version-specific policies |
| `maple-ui-render` | generic draw commands, clipping/layer data, compact command encoding | a graphics backend, Minecraft mappings, Java classes |
| `maple-ui-cosmetics` | reading and checking the files of cosmetics, and their shape at rest | textures, players, movement with the player, downloads |
| `maple-ui-ffi` | optional JNI session ownership, host text-measurement callback bridge, showcase composition | reusable framework policy or Minecraft classes |

Maple Client's Java adapter owns Minecraft screen lifecycle, Minecraft input translation, actual `GuiGraphics` rendering, `Font` integration, resource reload hooks, and optional native library loading. The showcase remains isolated as a test/demo screen. `MapleDashboardScreen` and `HudEditorScreen` use Maple-UI in production; other production screens continue to use `MapleComponentKit` as their migration fallback.

For the production HUD editor, Rust owns the reusable `UiTree`, `HudWidget` components, layout, selection, pointer/keyboard interactions, popup/dialog state, and framework draw commands. The Java adapter snapshots the real `HudElementRegistry` and setting metadata into the session, renders live HUD previews through the host-widget command, and applies returned editor actions via the existing Maple config and `ModSettings` APIs. Widget IDs, config keys, defaults, and save behavior remain Maple-owned and unchanged. The host-widget command is an adapter callback: Minecraft-specific HUD rendering does not enter the Rust framework.

The Java class currently has a package-specific JNI symbol name because it is the host adapter entry point. The callable contract beneath it is version-neutral: logical viewport and pointer coordinates, numeric key/button values, UTF-8 text, a host metrics callback, and a bounded command byte stream. A new Minecraft adapter can retain this bridge class/API or provide a small JNI forwarding shim. No shared component needs changing for that choice.

## Runtime and data flow

1. A host adapter creates a `UiTree` with logical viewport dimensions and its GUI scale, then installs a `TextMeasurer` implementation if the host has native fonts.
2. The adapter translates pointer, scroll, text, key, resize, and frame events into `UiEvent`. Coordinates are in the same logical units as the viewport; the adapter maps physical input to these units once.
3. `UiTree` owns mounted components, tree relations, layout specs, scroll state, focus, pointer capture, and event propagation. Resize recomputes layout. Widgets use the shared context for theme, time, and text metrics.
4. Components emit backend-neutral `Painter` calls. `maple-ui-render` stores these as drawing commands and encodes them for the host boundary.
5. The host validates and executes commands using its rendering APIs. Rust does not own GPU handles or host resources.

## Text measurement contract

`TextMeasurer::measure(text, style) -> FontMetrics` returns horizontal advance and line-box height in logical UI units. `TextStyle` carries requested size, weight, color, and alignment. Layout and intrinsic component sizing consult the active provider through `UiContext`; widget code does not guess the host font width.

The deterministic `ApproximateTextMeasurer` is the default for standalone/headless use and tests where no font backend exists. It is not the preferred production font integration. A Minecraft adapter supplies its `Font` metrics and scales them to the requested logical text size. In the current 1.21.11 adapter, Java's `Font.width(Component)` and `Font.lineHeight` are returned synchronously through a small callback when Rust measures text. Drawing remains host-native. If that callback fails or returns invalid values, the JNI edge uses a safe zero-advance/style-height fallback for that measurement; it does not leak a pending Java exception across JNI.

Providers should be deterministic for the duration of a layout pass and be called on the host UI/render thread when their backend has thread affinity. `TextMeasurer` is `Send + Sync` to permit storage in a host session and headless use; this does not authorize a host adapter to call thread-affine font APIs from worker threads. Maple Client's adapter resolves Maple's regular Inter resources for regular text and its existing semibold body/small/display resources for medium and bold text (or vanilla text when the Maple font preference is enabled) for both the metrics callback and draw commands, keeping measured advances aligned with the font that Minecraft actually renders.

## Input and focus

The host adapter translates native input into the neutral `UiEvent` types. The framework uses logical pointer coordinates, button indices, key values, text strings, scroll deltas, resize dimensions, and frame delta. It does not inspect GLFW or Minecraft classes. Pointer hit testing and bubbling, per-button pointer capture, focus changes, paint-order tab traversal, and component handling live in core. Pointer-up is delivered to the component that handled the matching pointer-down, so a drag release outside a control still clears its pressed/dragging state. Scrollable containers include offscreen descendants in focus traversal and reveal the next focus target; their visible thumb supports drag and track paging. The JNI adapter currently receives GLFW-compatible numeric key/button values from Maple Client and maps common key values to core `Key` variants at the edge. Another host/version must preserve this wire mapping or translate its native codes before calling the bridge; raw `Key::Other` values are opaque to shared components.

## Layout and component sizing

The tree uses logical GUI coordinates and computes stack positions from intrinsic measurements and `LayoutItem` constraints. Weighted fill children honor minimum and maximum values; space left by a child that reached its maximum is redistributed among remaining fill children. Stretch alignment fills the cross axis within the child's limits. Layout is invalidated by tree/spec changes, resize, theme changes, and text-measurer changes, so repeated paint-side layout calls can return without remeasuring. Application-owned intrinsic size changes can call `invalidate_layout()`. Fill redistribution scans existing layout storage without temporary allocation lists. Theme metrics include compact, standard, and large control heights, button padding/minimum widths, icon extents, list row heights, and option row heights. Component variants consume these tokens, while parent constraints remain authoritative for final geometry.

## Rendering contract and JNI command stream

`Painter` exposes rounded rectangles, soft shadows, two-stop and multi-stop gradients, backdrop-blur regions, text/styled text, icons, textures, host-widget callbacks, and balanced clip push/pop operations. It is independent of a GPU API. The render crate encodes command count plus little-endian payloads. IDs are rounded rect `1`, legacy text `2`, clip push `3`, clip pop `4`, styled text `5`, icon `6`, shadow `7`, two-stop gradient `8`, backdrop blur `9`, multi-stop gradient `10`, texture `11`, and host widget `12`. Shadow payloads contain a logical rect, corner radius, spread, and ARGB tint. Gradient payloads carry logical geometry, ordered ARGB stops, and an axis. Host-widget payloads carry an opaque host ID, logical rectangle, and state flags; they do not carry Minecraft types or framework-owned resources. Strings are UTF-8 and length-prefixed. The receiver validates count, lengths, enum values, geometry, and clip balancing before issuing draws. New command IDs must be additive and documented; do not silently change existing payloads.

Shadow support is optional on the core `Painter` trait so standalone and older custom backends can deliberately omit it. Maple's command buffer emits it, and Maple Client 1.21.11 executes it through the existing five-layer rounded soft-shadow helper. The host caps spread at 64 logical units. This path is intended for panels and transient overlays, not per-frame gameplay HUD widgets.

Alpha is carried in ARGB colors for fills and borders. The Minecraft adapter uses it for graphite surfaces and controlled translucency. The generic Painter can request a bounded per-region blur; Minecraft's adapter performs the capture and compositing through its rendering pipeline. Hosts without a blur backend may omit the effect while retaining the surface tint and border. Maple's glass-sheen is a small bounded highlight, not a blur substitute.

Horizontal/vertical gradients are optional painter calls and are encoded additively as commands `8` and `10`. The Minecraft adapter draws them through GUI gradient operations; components use them sparingly and do not assume that every host supports a gradient backend. Texture handles and host-widget IDs are host-owned references; the Rust framework does not own GPU resources or call game-specific rendering code.

The optional JNI adapter exposes an opaque `long` session handle. Operations include create, destroy, resize, frame, render, mouse, pointer move, scroll, text, key, focus query, dashboard snapshots, HUD widget/settings synchronization, host action polling, and showcase diagnostics. Rust owns no Java local references beyond a call; the text callback is held as a `GlobalRef` until its session is destroyed. The host callback descriptor is `measure(String, float, int): float[]`, returning `[advance, lineHeight]`. The first float is logical horizontal advance; the second is the logical line box. The callback runs synchronously during measurement, not once per draw command.

JNI is optional and belongs only in `maple-ui-ffi`. A host without JNI can use core, components, and render directly. Missing native libraries leave Maple Client's ordinary launch path available.

### Cosmetics

`nativeLoadCosmetic(model, picture, kind)` reads one cosmetic beside the game, on a thread of the host's choice, and returns a handle. The host asks for the layout (numbers per part: bone, motion, corners), the corners themselves and the picture as RGBA bytes, then frees the handle. A file that is damaged, too large or not supported raises an `IllegalArgumentException` with the reason. Every group and cube is already turned and moved, and in the axes of the game's player model, so the host only moves each part with its bone and draws it. Nothing is called per frame.

## Minecraft version compatibility

| Target | Status | Evidence / boundary |
| --- | --- | --- |
| Rust framework standalone | Verified on Windows x86_64 with the workspace toolchain and headless tests | Core/components/render have no Minecraft or JVM dependencies |
| Minecraft 1.21.11 + Fabric, Java 21 | Verified integration target | Maple Client adapter uses native `GuiGraphics` and `Font`; test-only Rust showcase/GameTests exercise the bridge |
| Other Minecraft versions | Designed for; not verified or claimed supported | A version adapter and its actual runtime/GameTests are required before support is declared |
| Linux and macOS | Not verified in this local session | Platform CI jobs or native runtime tests must complete before claiming support |

The Rust framework has no Minecraft version number. Version compatibility is a property of each Minecraft adapter and its build/runtime checks. Do not branch shared widgets on Minecraft versions.

## Adding a Minecraft version

1. Add a version-specific client adapter/source set in Maple Client with the version's Fabric/Minecraft dependencies and mappings.
2. Implement the same logical viewport, resize, frame, input, text callback, and draw-command contract. Keep Minecraft types in that adapter.
3. Map native pointer coordinates to the framework's logical UI coordinate space once. Translate key/button codes into neutral event values.
4. Implement `HostTextMeasurer` using that version's font API and preserve requested size/weight semantics.
5. Execute the version-neutral draw buffer using that version's rendering API. Validate command bounds, clip lifecycle, and text decoding.
6. Build/remap the mod, inspect production JAR isolation, run interactive showcase/GameTests (including world tests), and capture the target runtime. Add the version to the verified matrix only after those checks pass.

No shared core/component/render changes should be needed unless the version reveals a genuinely missing host-neutral capability. If one is needed, add it to a neutral contract and test it without Minecraft.

## Standalone Rust use

The crates can be used without Maple Client, Java, or Fabric. A simple host supplies a painter and optional font metrics:

```rust
use maple_ui_components::{Button, Panel};
use maple_ui_core::{Component, ComponentId, Rect, UiTree};
use maple_ui_render::CommandBuffer;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = UiTree::new(360.0, 220.0, 1.0);
    ui.add(None, Box::new(Panel::new(ComponentId(1), "Standalone")))?;
    ui.add(Some(ComponentId(1)), Box::new(Button::new(ComponentId(2), "Continue")))?;
    ui.set_bounds(ComponentId(1), Rect::new(0.0, 0.0, 360.0, 220.0));
    ui.set_bounds(ComponentId(2), Rect::new(80.0, 80.0, 200.0, 36.0));
    let mut commands = CommandBuffer::new();
    ui.paint(&mut commands);
    let encoded = commands.encode();
    Ok(())
}
```

`cargo run -p maple-ui-components --example button_states` is a runnable headless example. A standalone host can implement `TextMeasurer` and `Painter` without using the command buffer or JNI.

## Themes and production migration

Theme values are supplied through `UiContext`. Default is Maple Graphite with Maple orange `#E25303`; Forest is optional. Components use theme tokens rather than owning brand literals. The dashboard and HUD editor are production adopters and each falls back to its existing Java UI if the optional Rust library cannot load. `MapleComponentKit` remains the production fallback for the rest of Maple's screens while migrations are verified incrementally.
