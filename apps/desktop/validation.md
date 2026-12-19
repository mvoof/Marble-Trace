# Windows layout verdict, 19 December 2026

**Continue to the Web proof.** All five HUD designs can share a transparent GPUI 0.2.2 window. The settings proof can change the table while it is displayed. The checks found no need to simplify the designs. This decision covers layout feasibility only. The changing HUD still hurt game frame pacing. Keep the Tauri reference and repeat profiling with matched telemetry before deciding on publication policy in 78.

## Reproduce the layout check

Run from the root of feat/gpui-overlay. Marble Trace 0.33.0 on Tauri 2, source e255d6588, native inputs through 3c7b80d13. Use an isolated profile. No screenshots, raw telemetry or user settings are required to build the native view.

```powershell
cargo build --locked --release -p mt-desktop
$desktop = '.\src-tauri\target\release\mt-desktop.exe'
& $desktop 0 scene reference
& $desktop 0 scene live
& $desktop 0 scene 190
& $desktop 0 settings 0
.\apps\desktop\test-scene-memory.ps1
```

Quit each run with q and Enter. Monitor 0 needs at least 1660 × 790 logical pixels for this fixed layout. Live means a repeating four-second fixture. One clock advances 240 G-Meter readings, Input Trace frames 90–209 every second reading, and four one-second states each for Standings, Radar and Track Map. Frame 190 includes the brake spike from Input Trace 185. See [the scene](src/scene.rs) for the placements and [the CLI](src/main.rs) for isolated playback.

Windows 11 build 26300, 3440 × 1440 at 96 DPI, Ryzen 7 9800X3D, RTX 4070 driver 621.47. Run `npm run storybook -- --no-open --port 6019` and `npm run tauri:dev -- --config <config>` with identifier dev.marbletrace.reference09ui. In the maximized main WebView (MCP 9223, 3440 × 1439), temporarily render the five story modules with their own meta decorators, merged args and parameters in a fixed layer. Place the stories at the coordinates below. Use the [Standings anonymization](../../docs/research/standings/capture.mjs) before capture. The first table row starts at (24,81). Match the radar plate from its [manifest](../../src/widgets/proximity-radar/manifest.ts) with a 50% radius and 2 px inset rim. Its isolated story omits this plate, which raised the white-background error to 77.70. Hide the story children, leave the same background in place and capture the native reference after 1.5 s. Compare the same physical rectangles without scaling. Values are mean absolute RGB differences per channel on 0–255, including transparent areas. These are composited comparisons, not raw alpha readings.

| Story and isolated CLI after monitor index                                    | Origin and crop                      | White | Black | Observation                                                                                                    |
| ----------------------------------------------------------------------------- | ------------------------------------ | ----: | ----: | -------------------------------------------------------------------------------------------------------------- |
| [Standings](src/standings.rs) Default · default 0                             | wrapper 22,20 · inner 24,22 1002×496 | 5.004 | 5.698 | 16 rows at 25 px, player #22, matching columns. Text weight, baselines, rounded corners and rule edges differ. |
| [Proximity Radar](src/radar.rs) Surrounded · radar 2                          | 20,580 180×180                       | 2.508 | 2.139 | Same four cars and warnings. Label spacing and antialiasing differ.                                            |
| [G-Meter](src/meter.rs) Idle · g-meter 0 1 Idle                               | 220,550 240×240                      | 1.677 | 1.824 | Center and rings align. Top zero showed a minus sign in this capture. Fixed signed zero formatting afterwards. |
| [Input Trace](src/input_trace.rs) HeavyBraking · input-trace 0 1 HeavyBraking | 490,610 526×120                      | 1.313 | 0.590 | Same brake bar and wheel orientation. Rim shadow differs.                                                      |
| [Track Map](src/track_map.rs) Default · track-map 2                           | 1060,20 600×600                      | 0.584 | 0.473 | Same contour and marker positions. Fine strokes differ.                                                        |

Inter 600–900 and JetBrains Mono from project assets. Earlier separate checks are recorded in [Standings](README.md), [Radar](../../docs/research/radar/README.md) and the input tests in the linked modules. Replayed real G-Meter data separately with `0 g-meter 239 1 samples=<path.json>`. Extract the first 240 frame records at or after 600000 ms from session-1791104931.tape.jsonl.gz as JSON triples [atMs, frame.carDynamics.lat_accel, frame.carDynamics.long_accel]. The span was 600015–604517 ms. The CLI keeps sample intervals. Do not equate this isolated replay with a live sim adapter.

[Settings](src/settings_prototype.rs), 3c7b80d13. Exo 2, 960 × 600 against Tauri Widgets → Standings at 1280 × 800. Same 30 px rows, 28 × 16 and 44 × 22 switches and 236 px menu. Space twice, Tab, Space twice, 16 Tabs, Enter/Down/Enter then Enter/Up/Enter restored the 1002 × 496 HUD exactly. Tab/Enter selected Russian. After moving the settings window 120 → 96 → 120 DPI the header toggle still worked on each display. Focus, scrolling and menu placement require custom controls. See [the Win32 popup](src/overlay.rs) and the click-through test recorded in [03](README.md). Physical display disconnect, sleep and GPU loss remain for window lifecycle work. The native demo does not implement these recovery paths.

## Game impact

[Method](../../docs/perf-methodology.md), PresentMon 2.6.0, iRacingSim64DX11.exe PID 29848, DXGI swap chain 0x24922ED0 only, 100% Hardware Independent Flip. Road Atlanta Full Course, Porsche 718 Cayman GT4, car index 0, cockpit group 9 camera 1. Simulator build number unavailable. Mark paused frame 45297 with `npm run perf:game -- mark --out <dir>`. Use [rewindReplay](../../scripts/perf-game/replay.mjs) at 1× before each run. Allow 20 seconds to start the selected executable and minimize settings, then capture 105 seconds. Check camera, replay speed, end frame and foreground. Discarded one GPUI run with Code in front and one game-only run paused early.

```powershell
& $presentMon --session_name MarbleTrace09 --process_name iRacingSim64DX11.exe --output_file $csv --timed 105 --terminate_after_timed --no_console_stats --v2_metrics
npm run perf:game -- report $csv
```

S = game alone. G = release scene live, synthetic. G1b–G3 precede the atlas fix, G4–G6 include it. T = release Tauri with dev features, same build options as `npm run perf:build` with a separate identifier dev.marbletrace.reference09. Enable only the five widgets on DISPLAY1 using the [scene rectangles](src/scene.rs), disable auto-switching and voice, set MARBLE_TRACE_REPLAY to the above tape and MARBLE_TRACE_REPLAY_FROM to 600. Verified the replay log. Tauri published with a 30 Hz setting. GPUI used the fixture timestamps described above. Actual HUD presentation rates were not captured. The Tauri radar could hide and the map could wait for the start line. The game replay is matched, the two HUD workloads differ. These results cannot isolate the cost of the framework or a 60 vs 30 Hz policy.

Each row covers 90 s after dropping 15 s. Lows use 1000 divided by p99 and p99.9 FrameTime. All runs had zero hitches above 50 ms.

| Run |   FPS | 1% low | 0.1% low | Frame p50/p99 ms | Stutters/min | GPU busy ms | Display latency avg/p99 ms |
| --- | ----: | -----: | -------: | ---------------- | -----------: | ----------: | -------------------------- |
| S1  | 165.5 |  138.4 |      127 | 6.04 / 7.23      |            0 |           4 | 8.6 / 10.1                 |
| G1b |   163 |   83.9 |     79.4 | 6.04 / 11.92     |           52 |        4.26 | 8.9 / 14.5                 |
| T1  | 164.8 |  131.7 |     80.1 | 6.04 / 7.59      |         25.3 |        4.28 | 8.9 / 13.1                 |
| S2  | 165.5 |    138 |    126.2 | 6.03 / 7.25      |            0 |           4 | 8.6 / 10.2                 |
| T2  | 164.8 |  133.3 |     80.2 | 6.04 / 7.50      |           22 |        4.29 | 8.9 / 13.5                 |
| G2  | 163.2 |   84.4 |     79.5 | 6.04 / 11.85     |         47.4 |        4.26 | 8.9 / 14.5                 |
| S3  | 165.5 |    138 |    127.1 | 6.04 / 7.24      |            0 |           4 | 8.6 / 10.1                 |
| G3  | 163.1 |   84.5 |     77.7 | 6.04 / 11.84     |         40.7 |        4.26 | 8.9 / 14.6                 |
| T3  |   165 |  133.9 |     80.1 | 6.04 / 7.47      |         16.7 |        4.29 | 8.9 / 12.9                 |
| G4  | 163.3 |   84.7 |     78.2 | 6.04 / 11.81     |         45.3 |        4.26 | 8.9 / 14.5                 |
| S4  | 165.5 |    138 |    126.4 | 6.04 / 7.25      |            0 |           4 | 8.5 / 10.1                 |
| G5  | 163.1 |   84.1 |     79.6 | 6.04 / 11.89     |         46.7 |        4.26 | 8.9 / 14.5                 |
| G6  | 163.3 |   85.2 |     78.9 | 6.04 / 11.74     |         33.3 |        4.27 | 8.9 / 14.4                 |

The game stayed near 165 FPS in typical frames. In G2, 207 of 14,683 game frames took at least 10 ms, compared with 0 in S2 and 63 in T2. After the memory fix G4–G6 had 84.1–85.2 FPS at the 1% threshold. Removing retained textures did not resolve the slow frames. For 78, compare the same recording and visible layers, count actual presents and separate rasterization from composition.

## Process costs and image lifetime

Separate 12-s samples after 20 s startup using the [process probe](../../scripts/perf-game/probes.mjs) with the app process selected by name. CPU is percent of a single core, private memory is an end sample, GPU is the sum of 3D engine utilization. WebView children included, DWM excluded. Single observations, not estimates of a stable CPU or GPU delta.

| Scenario                     | CPU % | Private MiB | GPU 3D % |
| ---------------------------- | ----: | ----------: | -------: |
| GPUI held frame 0 before fix |   1.5 |       189.8 |     0.00 |
| GPUI moving before fix       |  65.6 |      1325.9 |     0.67 |
| GPUI moving after fix        |  51.2 |       211.3 |     0.66 |
| Tauri moving                 |  70.6 |       682.6 |     2.05 |

[Layer](src/disc.rs) now retires replaced RenderImage tiles through Window::drop_image on the next render. Dropping the Rust Arc left the DirectX atlas entry resident. Before the fix private MiB at 4 and 24 s were 314.1 → 997.0 for the scene and 219.6 → 521.4 for G-Meter alone. After the fix the same spans gave 212.0 → 212.5 and 174.8 → 175.2. A 31-cycle check ranged from 210.4 to 213.4 MiB. The [smoke test](test-scene-memory.ps1) catches a recurrence of that growth. It is not a general memory budget.
