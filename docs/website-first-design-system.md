# Maple Website-first token integration

The canonical visual values are maintained in `Maple-Website/src/design/maple-design-tokens.json`. This repository contains the generated `maple-ui-core::website_tokens` module and maps it into the host-independent `Theme` API.

`Theme::default()` is Website Light. `Theme::maple_dark()` follows Website Dark. `Theme::forest()` remains an optional palette. `Theme::maple_graphite()` is retained as a compatibility entry point and follows the dark theme.

To refresh the generated module, run from the Website checkout:

```sh
node scripts/generate-design-tokens.mjs --ui-dir ../Maple-UI
```

Minecraft and rendering APIs remain outside `maple-ui-core`; the generated module only contains colors and geometry values. The Minecraft adapter may scale Website geometry into logical GUI units while consuming the same semantic palette.
