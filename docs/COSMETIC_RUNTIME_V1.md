# Maple cosmetic runtime contract v1

`maple-ui-cosmetics` is the reference implementation for Blockbench compilation and runtime
model interpretation. The Website owns cosmetic identity, package revisions, entitlements,
attachment configuration, and asset publication. It must publish the output of this compiler;
consumers must not reinterpret the original `.bbmodel` source for a versioned package.

## Runtime model asset

The model asset is UTF-8 JSON with `format: "maple-model-v1"`, `version: 1`, and
`coordinateSystem: "maple-player-blocks-v1"`. Its top-level fields are:

- `compilerVersion`: positive compiler format revision.
- `sourceSha256`: lowercase SHA-256 of the original source bytes.
- `texture`: the single PNG atlas reference (`texture-0`) and its pixel dimensions.
- `parts`: the rendered parts produced by Maple-UI's existing geometry reader.
- `preserved`: bounded source `groups`, `outliner`, and `animations` data. This is opaque
  preservation data in v1; it does not enable animation playback.

Each part has an ID, a body bone, a motion kind, a hinge, and a flat `corners` array. Every
corner contains eight finite floats, in order: position `x,y,z`, atlas `u,v`, and normal
`x,y,z`. Positions use player-model blocks, with x toward the player's left, y down, and z
toward the player's back. The compiler triangulates supported faces into the renderer's
four-corner face representation. UVs address the normalized PNG atlas. The supported body bones
are `head`, `body`, `right_arm`, `left_arm`, `right_leg`, and `left_leg`.

The raw source hash, serialized model hash, and PNG hash are SHA-256 over the exact bytes stored
and delivered. JSON serialization and source traversal are deterministic. Consumers must check
asset byte lengths and hashes before handing bytes to this parser.

## Website package envelope

The Website-owned envelope is `maple.cosmetic-package` schema version 1. It references immutable
model and texture asset IDs and hashes, and gives each part an anchor, transform, rendering
policy, behavior, and optional animation mapping. The envelope is distinct from
`maple-model-v1`: the envelope describes ownership-facing package configuration while the model
asset describes compiled geometry. Category names never select an attachment transform.

Attachment transforms use `model_pixel` units in `anchor_local` space. Position and pivot are
converted from pixels to model blocks by the host. Rotation channels are X, then Y, then Z, with
scale applied around the declared pivot. The host first resolves the named player anchor, then
applies the package transform. Invalid coordinates, scales, enum values, asset references, and
hashes are rejected.

## Implemented limits

The compiler accepts bounded Blockbench 4.x and 5.x sources, cubes and supported mesh faces,
bounded textures/groups/animation metadata, and emits one PNG atlas. Runtime model v1 has bounded
parts, corners, and metadata. The current Maple-UI package loader accepts one static part and one
texture atlas and validates package-to-asset references, hashes, dimensions, and attachment
metadata. It rejects behavior types that need an animation or companion controller.

Animation trees are retained for a future runtime version. V1 does not evaluate keyframes or
animation state mappings. The Website package type currently contains future behavior and
multi-part fields; that type surface does not imply that the current renderer supports them.

## Consumer boundary and current limitation

Minecraft's Java adapter passes package JSON, model bytes, and texture bytes to Maple-UI through
JNI. The Launcher Tauri host now calls the Maple-UI C ABI with those same three inputs and gets
the validated geometry, texture metadata, attachment policy, and preserved hierarchy metadata
back as JSON. Both native boundaries share the `load_runtime_package` parser. The C ABI has an
explicit major version and releases output memory through its paired free function.

The Closet's TypeScript code no longer reads `maple-model-v1` JSON or applies package validation.
It only adapts Maple-UI's parsed body-block corners into the viewport's pixel coordinate space
and creates the cached preview scene. It still rejects motions that the static viewport cannot
draw. Legacy catalog items without a published runtime package keep their existing Blockbench
preview path. The real hat package was passed through the exported C ABI on Windows and its parsed
result is stored as a golden fixture in Maple-Client.

For local Tauri execution, `MAPLE_UI_COSMETICS_LIBRARY` can point to a locally built Maple-UI
native library. Release execution resolves the platform library name from the Tauri resource
directory. Packaging that exact library into the launcher remains blocked on selecting and
publishing an immutable Maple-UI revision; the Tauri resource bundle does not yet include it.

## Deployment decision

The Website uses a statically linked Linux x64 `maple-model-compiler` built from a full immutable
Maple-UI commit. A manual Maple-UI release workflow builds the CLI for musl and the Windows native
FFI library, then publishes both under a release tag containing that exact commit. At Website
build time, the packaging script downloads the fixed CLI release URL, verifies the configured
SHA-256 and the compiler's embedded source revision/runtime version, then copies it to the API
function's included `api/bin` path with executable permissions. Vercel production code uses that
fixed path; request data cannot select an executable. Compilation output stays in the function's
temp directory and is validated before R2 upload.

The current local checkout cannot produce the Linux deploy artifact: its Maple-UI changes are
uncommitted, only Windows MSVC is installed, and the previously recorded Client revision is absent
from the local object database. The release workflow and Website artifact-packaging checks are
implemented, but no immutable release asset exists and no Vercel build or runtime was executed.
The Launcher now has the C ABI host adapter and a local DLL integration test, but its Windows
release build still needs to retrieve and place the pinned DLL beside/in the app's resource
directory. The API bundle test is local only.
