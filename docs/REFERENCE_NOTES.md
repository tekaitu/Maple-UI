# Minecraft UI reference notes

This note records implementation sources and which parts informed Maple-UI. It is intentionally separate from Maple's component API: external names, artwork, layouts, and code are not imported into Maple.

## Systems inspected

| System | Public material inspected | Useful pattern for Maple-UI | Reuse status |
| --- | --- | --- | --- |
| OneClient / OneConfig | [OneClient repository](https://github.com/Polyfrost/OneLauncher), [OneConfig source](https://github.com/Polyfrost/OneConfig), [option model docs](https://github.com/Polyfrost/OneConfig-Documentation/blob/master/config/adding-options/README.md) | Config categories and subcategories keep settings navigable; options distinguish full and dual-column widths; disabled dependencies remain visible and explain state. | No source copied. OneConfig has LGPL-3.0 plus Polyfrost additional terms, and its implementation is Kotlin/JVM and Minecraft-integrated. |
| PolyCompose | [source repository](https://github.com/Polyfrost/PolyCompose), [host hooks](https://github.com/Polyfrost/PolyCompose/blob/main/docs/hooks.md), [supported versions and runtime dependencies](https://github.com/Polyfrost/PolyCompose/blob/main/README.md) | Shared per-library options unify theme, motion, input interception, screen lifecycle, overlays, and host scale; profiling and explicit cleanup are first-class. | No source copied or runtime added. Its Compose/Fabric/Kotlin host stack is not a fit for Maple's Rust-first, Minecraft-independent framework. Review license and additional terms before any future linking or porting. |
| Lunar Client | [official setup and HUD guide](https://www.lunarclient.com/news/getting-started-with-lunar-client) | Search and favorites reduce cost of finding settings; HUD placement and per-widget settings remain contextual. | Product documentation only; no public implementation source was identified in this review. |
| Feather Client | [official product page](https://feathermc.com/a/) and [third-party notices](https://feathermc.com/third-party) | The visible mod-menu entry point and launcher/client pairing are useful product references. | Product material only; the official notices disclose dependencies but do not provide the UI implementation. No Feather code or assets copied. |
| LabyMod | [custom GUI protocol documentation](https://docs.labymod.net/pages/server/minecraft/screen/) | Logical percentage anchors and serializable widget state are useful for responsive host adapters. The cited GUI protocol is documented as unavailable in LabyMod 4, so it is not treated as current-client source. | No code or assets copied. |
| Essential | [official source repository](https://github.com/SparkUniverse/Essential-Mod), [source license](https://github.com/SparkUniverse/Essential-Mod/blob/main/LICENSE) | Public source can clarify product behavior and lifecycle boundaries. | The repository uses a source-available license with restrictions on reuse and derivatives. No source copied or ported. |

## Maple decisions applied

- Keep shared component state, layout, focus, pointer capture, animation, theme values, and draw-command creation in Rust. Host font and rendering work stays behind replaceable contracts.
- Use named `Compact`, `Standard`, and `Large` component sizes backed by theme metric tokens. The host may tune logical dimensions, and parent constraints remain the final authority.
- Keep information density composable through row/column layouts and per-child constraints. When a fill item hits its maximum, remaining space is redistributed instead of leaving a gap.
- Match keyboard traversal to depth-first paint order and route pointer release to the control that received the press. These preserve reliable interaction when controls are nested or a drag ends outside the initial hit rectangle.
- Continue Maple's graphite surfaces, orange `#E25303`, and optional Forest theme. External branding, assets, and exact screen compositions are not used.

The component and layout implementations are Maple-owned code. Reference projects inform interaction and architecture choices; they are not dependencies of the Rust workspace.
