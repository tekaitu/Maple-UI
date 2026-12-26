# Maple-UI microbenchmarks

Run the Criterion suite with:

```powershell
cargo bench -p maple-ui-components --bench ui_hot_paths --locked
```

The suite measures dirty and cached layout, redundant same-theme application versus a real theme change, routed mouse capture, keyboard toggle updates, UI draw-command generation and the encoded command stream. Setup for layout and theme cases is outside the timed iteration. The paired theme cases use the same 48-control tree; applying its current theme should leave layout clean, while switching to Forest invalidates and re-arranges it.

## Windows development host result

Recorded from one Windows x86_64 run of Criterion 0.5.1, optimized build, 100 samples per case:

| Workload | Work performed | Observed interval |
| --- | --- | ---: |
| `layout/dirty_12_rows_x_4_controls` | Re-measure and arrange 48 buttons across nested rows | 14.164–15.192 µs |
| `layout/cached_12_rows_x_4_controls` | Call `layout()` on the same clean tree | 2.511–2.548 ns |
| `theme/same_theme_noop_48_controls` | Reapply Maple Graphite and call `layout()` | 19.310–19.512 ns |
| `theme/theme_change_relayout_48_controls` | Switch palette and arrange the tree | 8.393–8.493 µs |
| `input/pointer_capture_64_controls` | Pointer down/up over a 64-button grid | 1.822–1.855 µs |
| `input/switch_keyboard_state_update` | Route Space through a focused switch | 35.250–35.493 ns |
| `render/command_generation_32_hud_rows` | Generate painter commands for 32 HUD rows | 8.907–8.991 µs |
| `render/jni_stream_encode_32_hud_rows` | Encode those commands to the JNI byte stream | 2.624–2.644 µs |

These are microbenchmarks on one host, not an in-game GPU or end-to-end JNI measurement. The cached layout result measures the early return only. In the paired same-build theme benchmark, the no-op path is about 435× faster than a real palette switch plus layout for the same 48-control tree; this measures avoided work when the host re-applies an unchanged theme, not a historical before/after change. Linux and macOS runs have not been recorded.

## Shadow command transport measurement

A supplementary run on the same Windows x86_64 host used 20 Criterion samples and a one-second target measurement time per case. It measured 32 shadow commands with 112×56 logical rectangles, radius 8, spread 6, and the Graphite shadow tint:

| Workload | Result | Scope |
| --- | ---: | --- |
| `render/shadow_command_generation_32_surfaces` | 485.26–486.11 ns | Rust command creation and vector append for 32 shadows |
| `render/jni_stream_encode_32_shadows` | 324.18–325.47 ns | Little-endian encoding of the 32 shadow commands (932-byte frame) |

This is a transport/CPU cost measurement. Minecraft expands each shadow into five rounded layers, so these numbers do not measure host draw calls, GPU time, frame rate, or the impact of rendering many elevated surfaces. The short supplementary run is not directly compared to the earlier 100-sample table.
