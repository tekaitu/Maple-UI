# Minecraft UI reference notes

This note records implementation sources and which parts informed Maple-UI. It is intentionally separate from Maple's component API: external names, artwork, layouts, and code are not imported into Maple.

## Systems inspected

| System | Public material inspected | Useful pattern for Maple-UI | Reuse status |
| --- | --- | --- | --- |
| OneClient / OneConfig | [OneLauncher source](https://github.com/Polyfrost/OneLauncher), [OneConfig source](https://github.com/Polyfrost/OneConfig), [button and keybind docs](https://github.com/Polyfrost/OneConfig-Documentation/blob/master/config/adding-options/buttons-colors-and-keybinds.md), [example with switches, sliders, dropdown and HUD](https://github.com/Polyfrost/OneConfigExampleMod/blob/v0/src/main/java/org/polyfrost/example/config/TestConfig.java) | OneConfig exposes explicit single/dual option widths, stepped slider configuration, button actions, keybind capture, and HUD settings alongside ordinary switches and dropdowns. OneLauncher is launcher/backend source, not the in-game component kit. | No source copied. OneConfig's Kotlin/JVM and Minecraft integration do not fit the Rust framework boundary; its LGPL-3.0 plus Polyfrost additional terms would need to be preserved for any future reuse. |
| PolyCompose | [source repository](https://github.com/Polyfrost/PolyCompose), [host hooks](https://github.com/Polyfrost/PolyCompose/blob/main/docs/hooks.md), [HUD layer docs](https://github.com/Polyfrost/PolyCompose/blob/main/docs/hud.md) | Per-library options share theme, motion and input behavior. HUD layers expose visibility, scale, order, input acceptance and close lifecycle; unchanged layers can avoid redraw. | No source copied or runtime added. Compose, Fabric API and Fabric Language Kotlin are not appropriate dependencies for Maple's host-neutral Rust crates. |
| Lunar Client | [official setup, mod-menu and HUD guide](https://www.lunarclient.com/news/getting-started-with-lunar-client), [official mod-menu recap and screenshot](https://www.lunarclient.com/news/lunar-client-monthly-recap-july-2026) | Search and favorites shorten mod discovery; each mod owns its settings; HUD customization keeps size/color/background near the individual widget. | Product documentation and public screenshots only; no public implementation source was identified in this review. |
| Feather Client | [official product page and mod/HUD editor imagery](https://feathermc.com/a/), [third-party notices](https://feathermc.com/third-party) | Mod library and HUD editor are presented as distinct tasks; the product page specifically demonstrates repositioning and resizing HUD elements. | Product material only; no official component implementation source was identified. No Feather code or assets copied. |
| LabyMod | [LabyMod 4.6 settings update](https://laby.net/it/blog/85.the-settings-update---labymod-4-6), [legacy custom GUI protocol](https://docs.labymod.net/pages/server/minecraft/screen/) | The current settings update centralizes mods, widgets and addons, puts favorites first, supports search, and starts widget placement from settings. Legacy protocol provides percentage anchors and serializable widget state, but is not current LabyMod 4 implementation source. | No code or assets copied. |
| Essential | [official source repository](https://github.com/SparkUniverse/Essential-Mod), [source license](https://github.com/SparkUniverse/Essential-Mod/blob/main/LICENSE) | Public source can clarify product behavior and lifecycle boundaries. | The repository uses a source-available license with restrictions on reuse and derivatives. No source copied or ported. |

## Source-level component observations

These notes come from the checked-out source trees, not only screenshots. PolyUI's `component/Inputtable.kt` centralizes enabled/input acceptance and focus lifecycle: disabling drops the component from input routing, hover entry/exit are state transitions, and its default palette recolor timing is 0.08 seconds. `renderer/Renderer.kt` includes a `dropShadow(x, y, width, height, blur, spread, radius)` contract, so shadows belong to the renderer surface contract rather than to individual button implementations. Maple previously had no corresponding neutral paint operation; this increment adds `Painter::shadow` and a versioned command which the 1.21.11 host maps to Maple's established five-layer rounded shadow.

OneConfig's current `modules/ui` source places option rows and UI-specific bridges in separate packages, while `ui-compat` carries theme compatibility. Its theme includes shadow enable/color and an 0.06 light / 0.08 dark hover-overlay alpha. This supports keeping shared interaction states and surface tokens in the component/theme layer. Maple now centralizes a shadow tint in `ThemePalette`; popup/dialog shadows inherit their animation alpha and do not hardcode separate brand colors.

PolyPlus is the OneClient ecosystem's user-facing Fabric mod and has a GPL-3.0 license with a Minecraft linking exception. Its build depends on PolyUI and OneConfig, whose own source has LGPL-3.0 terms and a separate accreditation request. The OneClient repository itself is not the general widget library. Maple uses the source to understand ownership boundaries and behavior; no PolyUI, OneConfig, PolyPlus, or OneClient source/assets were copied. Direct source reuse remains inappropriate for this separate Maple framework without an explicit licensing review.

## Concrete Maple comparison and implementation

| Reference behavior | Maple before this increment | Change made | Remaining difference |
| --- | --- | --- | --- |
| PolyUI renderer accepts a drop shadow with blur, spread, and radius; elevated surfaces can share one host renderer effect. | Rust `Painter` could emit only rounded fill/border, text, icons, and clips. Java's `Gfx.shadow` existed but Rust components could not reach it. | Added a neutral shadow paint operation, stable command ID 7, Graphite theme shadow tint, Java adapter validation, and forwarding to `Gfx.shadow`. Panels, action cards on hover, dropdown/context-menu popups, and dialogs now emit shadows. | Maple's current host effect is a five-layer soft shadow, not a Gaussian blur renderer. It is intentionally bounded to transient/elevated UI so the Minecraft GUI path does not multiply shadow work across HUD elements. |
| PolyUI `Inputtable` provides shared hover/pressed/focus states and 0.08 s default recolor transition. | Maple already had central Rust input, focus and animation behavior; its main mismatches were missing renderer capability for elevation and use of Minecraft's default font in the Rust adapter. | Preserve current state and motion code; use the new renderer effect for surfaces, fade popup shadow alpha with the popup transition, and resolve Maple's regular Inter and semibold body/small/display resources in both host measurement and drawing. The current dialog also animates action focus. | PolyUI supports renderer-specific blur and richer operations that Maple has not added to the neutral contract. Maple font metrics still inherit Minecraft's base line-height API. |
| OneConfig theme exposes reusable shadow and hover-overlay tokens. | Maple's theme had color levels, borders, radius, density and spacing, but no shadow token. | Add `ThemePalette::shadow` shared by both Maple Graphite and Forest palettes. | No per-component shadow enable/blur theme controls yet; callers opt into the primitive where elevation is appropriate. |

## Effect capability and fallback

- **Rounded fill and border:** implemented using Minecraft's GUI draw pipeline.
- **Alpha/translucent fill:** supported through ARGB colors. Screen backdrop blur is host-owned and runs before the component command list.
- **Soft shadow:** implemented as five expanding rounded layers by the existing Minecraft helper; custom backends may omit the optional painter call.
- **Per-region blur:** not present in the neutral command contract. The deliberate host fallback is the requested translucent fill, existing screen-level blur when available, plus the crisp edge/shadow. This avoids an expensive capture/blur allocation for each widget and does not label a sheen as blur.
- **Gradient:** the neutral painter and command buffer now carry horizontal/vertical two-stop gradients; the 1.21.11 host validates and draws them with Minecraft GUI operations. The dialog divider is the only current use, keeping the effect restrained.

The screenshot review found that the scrollbar could cover a right-aligned slider value, and that three controls were too compressed in the 320×180 logical viewport. Scrollable layouts now reserve a 10 logical-unit gutter only when overflow exists; the compact showcase puts search on its own row and places the selectors side by side below it. The capture route scrolls to the true lower extent so the HUD row, icon buttons, action card, account and status controls are all visible without clipping.

## Maple decisions applied

- Keep shared component state, layout, focus, pointer capture, animation, theme values, and draw-command creation in Rust. Host font and rendering work stays behind replaceable contracts.
- Use named `Compact`, `Standard`, and `Large` component sizes backed by theme metric tokens. The host may tune logical dimensions, and parent constraints remain the final authority.
- Keep information density composable through row/column layouts and per-child constraints. When a fill item hits its maximum, remaining space is redistributed instead of leaving a gap.
- Match keyboard traversal to depth-first paint order and route pointer release to the control that received the press. These preserve reliable interaction when controls are nested or a drag ends outside the initial hit rectangle.
- Continue Maple's graphite surfaces, orange `#E25303`, and optional Forest theme. External branding, assets, and exact screen compositions are not used.

## Widget study to implementation map

| Observed widget pattern | Maple implementation in this increment | Still not implemented |
| --- | --- | --- |
| Button actions, paired glyph/text actions, explicit styles and enabled state from OneConfig's option docs and example | `ButtonStyle` now covers primary, tonal, subtle, outline, text and danger. `Button` supports leading/trailing glyph slots; `IconButton` exposes disabled, selected and activation state. | Rebind/key-capture button, asynchronous loading state, and semantic screen-reader label transport. |
| OneConfig's stepped sliders and documented Dropdown/Switch/Checkbox/HUD options | `Slider::with_step`, range-safe values, shift-sensitive keyboard steps, Home/End, and `HudWidgetRow` with select/enable/edit actions. | Color picker, keybind capture and direct drag/resize handles for a HUD item. |
| Search-first discovery and per-widget customization in Lunar and LabyMod | `SearchableDropdown` filters options as text arrives and supports arrow/Enter/Escape navigation; `HudWidgetRow` keeps enable and edit actions with the item. | Persistent favorites, categories and multi-field setting search. |
| Shared motion/input settings and disposable/ordered HUD layers in PolyCompose | Maple controls use shared theme metrics and host-driven `Transition`s; the HUD configuration row is a reusable Rust component. | A multi-layer HUD scene manager and owner lifecycle hooks. |
| Feather's separately shown mod-library and draggable/resizable HUD editor | Maple showcase now includes a real action card, scroll list, HUD row and control variants. | No Feather layout or asset reuse; Maple's production HUD editor remains outside this phase. |

No new crate was added. These controls share `Component`, `UiContext`, `Theme`, `UiEvent` and `Painter`, and do not yet have an independent release/dependency boundary that would justify splitting the component crate.

The component and layout implementations are Maple-owned code. Reference projects inform interaction and architecture choices; they are not dependencies of the Rust workspace.
