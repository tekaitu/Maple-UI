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
