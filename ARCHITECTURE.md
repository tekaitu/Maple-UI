# Maple-UI architecture

## Scope and current implementation

Maple-UI is a host-neutral Rust workspace. It provides UI contracts and cosmetic package parsing/compiler code. It does not own Minecraft lifecycle, HTTP, account identity, entitlement checks, graphics APIs, or player state.

| Crate | Owns | Boundary |
| --- | --- | --- |
| maple-ui-core | Component tree/lifecycle, layout, input/focus, geometry, text contracts, themes and animation | No Minecraft, JVM, windowing, or graphics API |
| maple-ui-render | Generic draw commands, clipping/layers and compact wire encoding | No renderer or Minecraft mapping |
| maple-ui-components | Reusable widgets implemented through the core Painter contract | No host APIs or native calls |
| maple-ui-scenery | Backend-neutral scene primitives | No host renderer |
| maple-ui-cosmetics | Blockbench input validation, compiled model/package and runtime validation | No network, player attachment, texture upload, or game movement |
| maple-ui-ffi | Optional JNI session/transport and cosmetics runtime C/JNI boundary | Adapter boundary only; not framework policy |

Dependency direction is core outward: components and render depend on core; FFI composes framework crates. Maple-Client Java owns Minecraft lifecycle, input translation, actual GuiGraphics rendering, font metrics, resource reloads, native library discovery, player attachments, and GPU resource creation.

## Consumers and integration

Maple-Client contains the launcher consumer and the Java Fabric adapter. Launcher Website API access and entitlement checks stay outside Maple-UI. Consumer adapters pass validated package JSON, model bytes, and texture bytes to the runtime, and must verify package/asset identity before caching or rendering.

The runtime package schema and canonical hash behavior are shared contracts. Website validates before publication; Maple-UI validates again at runtime. Preserved Blockbench animation metadata does not mean animation playback exists. Current v1 supports the exact documented static attachments and Minecraft version constraints; read docs/COSMETIC_RUNTIME_V1.md before changing fields or capabilities.

## Build, testing and CI

The workspace uses Cargo with stable Rust 1.85 or newer. CI runs formatting, clippy with warnings denied, workspace tests, clipboard tests on an available display, and release builds on Windows, Linux, and macOS. Compiler release packaging is a separate workflow using immutable revisions and checksums. Cross-platform crate compilation is not proof that every host adapter or Minecraft runtime is verified on each platform.

The benchmark in docs/BENCHMARKS.md covers host-neutral UI hot paths. Minecraft screenshots/GameTests and host frame instrumentation live in Maple-Client, not this repository.

## Decisions and unresolved items

- Host-specific UI geometry is maintained in platform presets. The Website generator updates only the marked shared-token region in Maple-UI Rust output and preserves declarations outside it. Run the cross-repository token check after shared-token changes; it proves source synchronization, not visual parity across hosts.
- The current native consumer/runtime verification matrix is narrower than the workspace build matrix. State supported runtime combinations only from actual CI/GameTest evidence.
- New ABI fields need explicit versioning and memory ownership rules. Keep the C header, Rust implementation, and Java/JNI adapter synchronized.
- Keep model parsing/compiler data bounded and deterministic; no new rendering or cosmetic feature is implied by package metadata.

Use docs/ARCHITECTURE.md, docs/COMPONENTS.md, docs/COSMETIC_RUNTIME_V1.md and docs/REFERENCE_NOTES.md for detailed current contracts. Verify plans and historical screenshots against source and current CI.
