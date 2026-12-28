# Third-party notices

Maple UI does not vendor third-party source code. Rust dependencies are resolved through Cargo and pinned in `Cargo.lock`.

| Dependency | Use | License |
| --- | --- | --- |
| `jni` 0.21.x | Isolated JNI entry points in `maple-ui-ffi` | MIT OR Apache-2.0 |
| `arboard` 3.7.x | Pictures on the clipboard, Windows and Linux only | MIT OR Apache-2.0 |
| `image` 0.25.x | Reads the PNG file to copy, Windows and Linux only | MIT OR Apache-2.0 |
| Transitive crates of `arboard` and `image` | Clipboard access of each system and PNG decoding | See each crate's Cargo metadata and license files in the Cargo registry |
| Transitive crates of `jni` | JNI type conversion and error support | See each crate's Cargo metadata and license files in the Cargo registry |

The JNI dependency is not used by `maple-ui-core`, `maple-ui-render`, or `maple-ui-components`. No Polyfrost/OneConfig/PolyCompose/WalksyLib implementation is reused or redistributed here.
