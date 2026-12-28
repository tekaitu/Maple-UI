# Rendering and input foundations

The framework remains host-independent. `maple-ui-core` owns the logical interactions and
semantics; `maple-ui-render` encodes backend-neutral draw commands; `maple-ui-components`
contains reusable widgets. The Minecraft adapter owns GPU calls, clipboard access, and the
Minecraft screen lifecycle.

## Rendering commands

`Painter::linear_gradient` accepts two to eight normalized, ordered stops. The command stream
uses opcode 10 and keeps coordinates in logical GUI units. `Painter::backdrop_blur` emits opcode
9. Hosts that do not support blur may omit it without changing layout or input behavior. The command ends
with the corner radius of the surface, so that the blur keeps inside rounded corners.

The 1.21.11 adapter copies the screen once per frame, runs Minecraft's `post/box_blur` shader over the
copy in two passes, and draws the part behind each surface from it. It keeps at most four blur radii.
The copies belong to the adapter session and are released when that screen closes. The screen-level
background remains owned by Minecraft and Maple; the component framework never replaces it.

## Text input

`UiEvent::CompositionUpdate`, `CompositionCommit`, and `CompositionCancel` separate IME preedit
from committed text. Text components render preedit text and its caret without inserting it into
the stored value. `Component::selected_text` exposes the focused selection to a host clipboard
adapter. Clipboard copy, cut, and paste stay outside the framework.

Minecraft 1.21.11's `Screen` callback provides committed character events, but no public live IME
preedit callback. The Minecraft adapter sends committed characters through `CompositionCommit`;
other hosts can provide full preedit updates through the same API.

## Focus and accessibility

`UiTree` owns tab traversal, focus changes, clipping-aware traversal, nested focus scopes, and
scope restoration. A host can query the focused component's `AccessibilityNode` or retrieve an
ordered snapshot. Components provide roles, labels, values, hints, enabled state, and selection
state. Narration remains a host responsibility.

## HUD editing

`HudWidget` is a backend-neutral interaction component for selection, pointer dragging, resizing
from a corner handle, viewport clamping, grid snapping, and keyboard nudging. It paints only an
edit frame and label; the host supplies the actual HUD content and persists bounds through its own
configuration service.

## Validation

Run `cargo fmt --all`, `cargo test --workspace --locked`,
`cargo clippy --workspace --all-targets --locked -- -D warnings`, and
`cargo build --workspace --release --locked`. Minecraft rendering and texture lifecycle must be
verified with the native library present on each target platform; the Java UI fallback is tested
separately and does not establish native renderer coverage.
