# Maple cosmetic runtime contract v1

`maple-ui-cosmetics` is the canonical implementation for compiling Blockbench geometry and
interpreting a published runtime package. Maple-Website owns cosmetic identity, immutable
revision IDs, entitlements, attachment configuration, and asset publication. Website publication
preflights the v1 subset, then launchers and Minecraft pass the package and its exact assets to
this parser. Consumers do not parse the original `.bbmodel` for a versioned package.

## Package identity and assets

The package envelope is `maple.cosmetic-package`, schema version `1`. `packageVersion` is
`sha256:<hex>`, where `<hex>` is SHA-256 of canonical UTF-8 JSON after replacing
`packageVersion` with the literal string `pending`. Canonical JSON sorts object keys recursively,
preserves array order, and uses compact JSON string, number, boolean, and null values. The
Website response's `packageSha256` is SHA-256 of canonical JSON with the final package version.
Both values are checked by clients before using or caching the package.

Model, texture, and optional preview assets carry SHA-256 and byte length. Runtime v1 accepts one
`maple-model-v1` model and one PNG atlas. The model asset and texture asset bytes must match their
references. The texture reference dimensions, when present, must match the PNG. A package part
must reference the exact model and sole texture. Extra references and missing or corrupt bytes
fail validation.

The model asset is UTF-8 JSON with `format: "maple-model-v1"`, `version: 1`, and
`coordinateSystem: "maple-player-blocks-v1"`. It contains one normalized PNG atlas, rendered
parts, and bounded preservation data for Blockbench groups, outliner, and animations. Preserved
animation metadata does not enable animation playback.

## Supported v1 envelope

Runtime v1 supports one static, third-person attachment with one model and one PNG atlas for:

- Headwear: fitted hats, head-top pieces, side headpieces, and floating halos at `head` or
  `head_top`.
- Facewear: glasses and masks at `face` or `head`.
- Back items: capes, wings, and backpacks at `back`, `body`, or `chest`.

Both classic and slim player models must be listed as supported. V1 does not accept model-specific
overrides, animation mappings, body-region overlays, first-person visibility, opaque rendering,
draw-over-armor policy, unknown required capabilities, pets, particles, or multiple parts/atlases.
Published packages must list Minecraft `1.21.11`, the version currently supported by Maple-Client.
The Website rejects these unsupported features at publish time, and Maple-UI rejects unsupported
package shapes at runtime as a second validation boundary. Unknown optional metadata may be
retained or ignored when it does not change the v1 rendering contract.

Required capabilities accepted by v1 are `behavior.static_attachment` and the exact anchor
capability used by the part, such as `anchor.head_top`. Any other required capability fails with a
specific validation error.

Attachment transforms use `model_pixel` units in `anchor_local` space. Position and pivot are
converted from pixels to model blocks by the host. Rotation channels apply X, then Y, then Z, with
scale around the declared pivot. The host resolves the named player anchor and applies the same
transform order. The Maple-UI parser rejects invalid coordinates, scales, enum values, asset
references, required features, content hashes, and package revision hashes.

## Consumer boundaries and previews

Minecraft's Java adapter passes package JSON, model bytes, and texture bytes to Maple-UI through
JNI. The launcher passes the same three inputs through the Maple-UI C ABI. Both use
`load_runtime_package`; the ABI has an explicit major version and paired memory-free function.
Client-side package metadata is cached only after Maple-UI accepts the package and both assets
pass their hash checks. An exact cached revision may be used after a transient network failure
while the signed-in account snapshot still advertises it. Authentication failures and explicit
unavailable responses do not use the cache.

The Launcher adapts Maple-UI's parsed geometry into its viewport. The Website editor still has an
approximate preview: it does not run the native Maple-UI parser or the Minecraft player renderer.
Shared compilation and transform rules reduce differences, but lighting, armor ordering, and
Minecraft camera/render state are not proven identical by the Website preview.

## Distribution

Maple-Website uses a statically linked Linux x64 `maple-model-compiler` from an immutable Maple-UI
revision. Its packaging script verifies the configured SHA-256 and the compiler's embedded source
revision/runtime version before including it in the API function. Request data cannot select an
executable. Compilation output stays in a function temp directory and is validated before R2
upload. Publication checks asset metadata and downloads the referenced R2 bytes to verify their
length and hash before a package becomes active.

The Client Windows workflow builds the Maple-UI native library from the full SHA in
`fabric-mod/maple-ui.ref`, then embeds that DLL in the launcher executable. At runtime the launcher
extracts the embedded library to its versioned application cache and loads it. A release build
configured with `MAPLE_REQUIRE_UI_RUNTIME=1` fails if the native library is missing. This branch
does not deploy the Website, run production migrations, or upload production assets.
