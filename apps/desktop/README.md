# Native Standings prototype for Windows

From the repository root run `cargo run -p mt-desktop` or `npm run gpui:dev` on the primary monitor. The transparent window passes clicks through and uses an isolated test profile by default. See [profile selection](../../crates/mt-app/README.md#settings). The executable contains the demo data, fonts and icons. It runs without a simulator, Node, WebView or a server.

```powershell
cargo build --locked -p mt-desktop
.\src-tauri\target\debug\mt-desktop.exe 0 default live
npm run gpui:dev -- 0 minimal-columns 0
npm run gpui:dev -- 0 with-all-columns 0
npm run gpui:dev -- 0 tauri 0
npm run gpui:dev -- 0 default 1 1.2
```

Arguments in order are the Win32 monitor index, capture name, playback and zoom (0.5–2). Run `mt-desktop.exe --help` for usage.

Double-click the built exe for the same primary-monitor demo. The HUD stays open until you quit. In its console type `q` and press Enter for a clean exit. Ctrl+C also stops the process. The HUD registers no global shortcuts. After building, run `.\apps\desktop\test-lifetime.ps1` to check that the default HUD stays open for 18 seconds and exits within five seconds of receiving `q` on stdin. Closing stdin alone leaves the HUD running.

Zoom scales the entire widget including type independently of DPI. Choose a size that fits the monitor. Numeric playback holds a single frame for the whole run. Use `live` for a repeating four-second loop.

## Windows comparison

[Reference data and reproduction instructions](../../docs/research/standings/README.md) at cac834ec5. The table shows desktop captures at frame 0, on white for Storybook and an 8 px checkerboard for the Tauri preview. Open the images at full size to compare the type. The executable embeds the four [Standings fixtures](assets/standings/) at build time.

| Scenario         | Native GPUI                                     |
| ---------------- | ----------------------------------------------- |
| Default          | ![GPUI default](comparison/default.png)         |
| MinimalColumns   | ![GPUI minimal](comparison/minimal-columns.png) |
| WithAllColumns   | ![GPUI all](comparison/with-all-columns.png)    |
| Settings preview | ![GPUI preview](comparison/tauri.png)           |

Windows 11 Pro 10.0.26300, RTX 4070, driver 621.47, 96 DPI. The popup covered 3440×1440 at (0, 0) and 1280×720 at (-1280, 720). A white test window kept focus and received a click through the middle of the table. White outside the HUD stayed white. The first row and player fills at x=300 matched the default reference at y=70 and 445. Rows are 25 px high at 100%. The narrow footer wraps and the same three class bests are highlighted in overall order.

DirectWrite differs in antialiasing, label spacing and baselines. Thin rules, rounded edges and the player edge tint differ slightly. The 459 px narrow layout has a fractional origin. The 69.2% preview has the most visible rounding differences, including checkerboard alignment and small glyphs. No live game or mixed DPI test. These four views use the visible field from the captures. Grouped mode, arbitrary settings and live telemetry belong to the full migration.

## Replay evidence

The [input changes](src/standings.rs) affect the second driver and countdown. The grid stays fixed. Actual clock times from one run were 0, 1016, 2005, 3010 and 4001 ms.

| Frame | Gap     | Last     | Other changes                                |
| ----- | ------- | -------- | -------------------------------------------- |
| 0     | 1.8     | 1:32.490 | Default capture                              |
| 1     | 9.9     | 1:29.999 | Long name with ellipsis                      |
| 2     | 10.0    | 1:30.000 | Original name                                |
| 3     | missing | missing  | Interval and best missing                    |
| 0     | 1.8     | 1:32.490 | Pixel-identical to the first desktop capture |

![Second row across five successive ticks](comparison/cycle.png)

[Frame 1 at 120%](comparison/zoom.png)

## Rendering notes for subsequent prototypes

- In GPUI 0.2.2 the Windows DirectX quad blend state adds alpha. A 10% black row over the 80% plate produced #28292C on white instead of #3D3E41. [Standings](src/standings.rs) combines each band into one translucent fill. Check overlapping transparent graphics on dark and light backgrounds before sharing this approach.
- GPUI's SVG image path passed RGBA to a BGRA consumer on this machine. Canada appeared blue. The ten flag-icons 4x3 assets and microphone use PNG via resvg at four times display size. Check red and blue before using SVG images for other widgets.
- The Latin TTFs are static fontTools instances of the project WOFF2 files in public/fonts, with distinct private family names for DirectWrite. Inter 800 renders 13 px names. JetBrains Mono 600, 700 and 800 render readings and 12 px car numbers. License files are under assets.
- Recheck with `cargo fmt --check`, `cargo test --locked -p mt-desktop` and `cargo clippy --locked -p mt-desktop --all-targets -- -D warnings`. Preserve the hidden window setup and deferred resize in [overlay.rs](src/overlay.rs). The [original composition test](composition.png) documents the previous placeholder.

## Proximity Radar

Run `npm run gpui:dev -- 0 radar live` for the repeating 14-frame proof. Use `npm run gpui:dev -- 0 radar 13 0.5` for the 90 px minimum. See [frames, DPI checks and Tauri comparison](../../docs/research/radar/README.md).

## Track Map

Run `npm run gpui:dev -- 0 track-map live 1`. Replace `live` with a frame number to pause. The final argument scales the 600 px panel from 0.5 to 2. Press q and Enter to exit.

Frames 0 and 1 wait for the line and record 45% of a lap. Frames 2–4 show Default, WithSectors and WithPaceCar. Frames 5–6 sample the outlined incident zones 550 ms apart. Frame 7 turns the oval clockwise by 90°. Frames 8–10 isolate car 23 at 99%, 100% and 101% before the next track clears the panel. The prototype uses the preview oval and the September 7 snapshot in Storybook paint order.
