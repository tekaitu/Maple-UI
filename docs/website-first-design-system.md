# Maple Website-first token integration

The canonical visual values are maintained in `Maple-Website/src/design/maple-design-tokens.json`. Brand colors, theme semantics, typography identity and motion principles are shared; Website, Launcher and Minecraft dimensions remain separate. This repository contains the generated `maple-ui-core::website_tokens` module and maps its Minecraft geometry preset into the host-independent `Theme` API.

`Theme::default()` is Website Light with Minecraft-sized components. `Theme::maple_dark()` follows Website Dark with the same Minecraft geometry. `Theme::forest()` remains an optional palette. `Theme::maple_graphite()` is retained as a compatibility entry point and follows the dark theme.

To refresh the generated module, run from the Website checkout:

```sh
node scripts/generate-design-tokens.mjs --ui-dir ../Maple-UI
```

Minecraft and rendering APIs remain outside `maple-ui-core`; the generated module contains only data values. Minecraft integration supplies the host's logical GUI measurements while components use the Minecraft platform token preset.

## Movement

`Theme::animations` is on by default. Components take the length of every transition from `UiContext::transition(seconds)`, which is 0 while it is off, so a control is at its end at once. Tooltip delays and the blinking text cursor stay. A host passes the player's choice as the last value of its palette (API version 9).
