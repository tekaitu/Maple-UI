# Maple-UI architecture

## Dependency graph

```text
                     ┌──────────────────────┐
                     │    maple-ui-core     │
                     │ tree / layout / event│
                     │ theme / text / motion│
                     └──────────▲───────────┘
                                │
             ┌──────────────────┴──────────────────┐
             │                                     │
┌────────────┴────────────┐           ┌────────────┴────────────┐
│ maple-ui-components     │           │ maple-ui-render         │
│ stateful widgets        │           │ Painter command buffer  │
└────────────▲────────────┘           └────────────▲────────────┘
             └──────────────────┬──────────────────┘
                                │
                     ┌──────────┴───────────┐
                     │    maple-ui-ffi      │
                     │ JNI session boundary │
                     └──────────────────────┘
```

There are no crate cycles. Core is platform-neutral. Components know only core contracts. Render knows the core `Painter` and data types, and components do not depend on the command-buffer implementation. FFI composes these crates; it is the only crate with JNI dependencies.

## Ownership and frame flow

1. The Minecraft `MapleUiRustDemoScreen` owns an optional Java `Session` wrapper and forwards logical GUI dimensions, scale factor, mouse/key/text/scroll input, and frame delta.
2. JNI identifies a Rust `Session` in a process-local map. A single mutex currently protects the session map and each session mutation. The session owns `UiTree`, `Dialog`, and a reusable `CommandBuffer`.
3. `UiTree` owns boxed `Component`s, IDs, parent/child relations, layout declarations, scroll state, and focus. A resize updates `UiContext` and recomputes layout.
4. The tree paints regular nodes, then paints component overlays to preserve popup Z-order. It writes into the backend-neutral command buffer.
5. FFI returns an encoded byte array. Java bounds-checks the stream and submits shapes, clipping, and text through Minecraft's native GUI APIs.

Rust has no GPU handles or native resource cleanup. Minecraft owns all actual rendering and text resources.

## Core API

- `Component`: identity, current bounds, measurement, focusability, input handling, normal paint, optional overlay paint, and lifecycle callbacks.
- `UiTree`: mount/remove components, arrange roots and nested containers, resize, dispatch events, query component state, and paint.
- `ContainerLayout`: main axis, padding, gap, cross alignment, justification, clipping, and vertical/horizontal scrolling.
- `LayoutItem`: content/fixed/fill/percent sizes, minimum and maximum bounds, and optional per-child cross alignment.
- `UiContext`: current logical viewport, safe scale factor, current pointer/focus, deterministic elapsed frame time, and selected theme.
- `Painter`: rounded rectangle, text/styled text, clip push/pop. A future backend implements this contract without changing widgets.
- `TextMeasurer`: adapter hook for backend-native width measurement. `ApproximateTextMeasurer` is deterministic and intended for headless layout/tests.
- `Transition`: frame-time-based target progress, duration, and easing. It does not allocate a clock/thread per component.

## Input/focus behavior

Pointer-down hit-tests back-to-front and bubbles from the leaf through its parents. Left click updates focus centrally. Pointer-up is broadcast so a control pressed on mouse-down can finish even if the pointer moved. Pointer movement updates the context before controls receive it. Scroll first offers the event to the target and then to the nearest scrollable ancestor. Tab and Shift+Tab cycle focusable components in mount order. Text input and keys route to the focused component. Components may consume events to stop bubbling.

Overlay surfaces paint and hit-test above regular nodes in matching reverse sibling order. Components opt into overlay hit testing with `hit_test_overlay`; dropdown and context-menu popup regions therefore receive clicks even when drawn over later siblings. A future generic popup host can make placement, outside-click dismissal, focus trapping, and viewport collision a shared service instead of per-control behavior.

## Minecraft adapter and transport

`maple-ui-render` encodes command count followed by little-endian command payloads. Existing command IDs remain stable: rounded rectangle `1`, legacy text `2`, clip push `3`, clip pop `4`; styled text is `5`. Text payloads are UTF-8 and include byte length. The Java parser validates available bytes before decoding each record. Layout and input use the Minecraft logical GUI coordinate space; `UiContext.scale_factor` retains the reported GUI scale for future scale-sensitive layout policy.

The Java adapter uses Minecraft's `GuiGraphics` for shape/clip drawing and Minecraft `Font` for actual text. Core's text measurement API can accept exact Minecraft metrics, but current JNI keeps rendering one-way and therefore uses the core approximation for sizing. No JNI call is made per primitive; the frame is sent as one encoded byte array.

## Themes

`Theme` is value data shared by widgets: palette colors, spacing steps, radii, control height, and body text style. `Theme::default()` is Maple Graphite. `Theme::forest()` is optional and changes the primary/selected tokens. Widgets read tokens at paint/measure time, so component code does not own Maple orange literals.

## Integration boundary

Maple Client's existing Java/Minecraft implementation remains the production implementation and fallback. Only the test-only showcase screen calls this FFI in the current phase. Moving a screen into Maple-UI requires a production use case, platform package checks, and runtime measurements first. The Gradle packaging task points at one native library for the active development OS; this phase does not claim that all platform packaging is complete.
