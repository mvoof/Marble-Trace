# Marble Trace desktop for Windows

From the repository root, run `cargo run --locked -p mt-desktop` or `npm run gpui:dev`. Launching the executable without arguments or with `--shell` opens the main window and starts the HUD for the active layout. The application uses an isolated test profile by default. See [profile selection](../../crates/mt-app/README.md#settings).

Minimize sends the window to the taskbar. The startup setting also uses the taskbar. Close opens the exit dialog, where you can cancel, hide the window in the system tray, or exit. Click the tray icon to reopen the window, or use its context menu to reopen or request exit. HUD visibility settings apply as you change them. The application flushes the profile on exit and restores the main window position from `window-gpui.json` in the profile directory.

The status in the header follows the native iRacing feed even when the active layout has no visible widgets. It shows iRacing as idle when its telemetry feed is unavailable, waiting when the feed opens or pauses for three seconds, and connected when frames arrive or resume.

## Standings prototype

The transparent proof passes clicks through. The executable contains the demo data, fonts and icons and runs the proof without a simulator, Node, WebView or a server.

```powershell
cargo build --locked -p mt-desktop
.\src-tauri\target\debug\mt-desktop.exe 0 default live
npm run gpui:dev -- 0 minimal-columns 0
npm run gpui:dev -- 0 with-all-columns 0
npm run gpui:dev -- 0 tauri 0
npm run gpui:dev -- 0 default 1 1.2
```

Arguments in order are the Win32 monitor index, capture name, playback and zoom (0.5–2). Run `mt-desktop.exe --help` for usage.

The proof stays open until you quit. In its console type `q` and press Enter for a clean exit. Ctrl+C also stops the process. The proof registers no global shortcuts. After building, run `.\apps\desktop\test-lifetime.ps1` to check that the Standings proof stays open for 18 seconds and exits within five seconds of receiving `q` on stdin. Closing stdin alone leaves the proof running.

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

## Native controls and localization

Run `cargo run --locked -p mt-desktop -- 0 settings 0` with the test profile.
Quit with `q` and Enter in the terminal. The settings scene uses in-memory examples.
The column switches and scale control update the Standings HUD. The text field and
colour sample demonstrate editing without changing a profile.

- Press Space twice on Column Headers. The focus outline has 8 px of padding on each side.
- Tab through 16 rows and once more to open the scale menu with Enter. Down and Enter select 110%.
- Tab to the language button. Enter cycles through RU, ZH, DE, ES, FR, PT-BR and EN.
- Tab to the text field. Select all with Ctrl+A, type a long name and select characters with Shift+Left.
  Change display scaling with the field focused. Check the selection, caret and value.
- Tab and Enter open the colour dialog. Enter a six-digit hex value and press Enter to save.
  Reopen it and press Escape to cancel. Tab to the percentage field, type 125 and press Enter.

The example in `src/settings_prototype.rs` uses the dark palette in `mt_design::theme`.
Initialize GPUI Kit Base once with `mt_ui::input::init`. Keep each `InputState` in the
owning view and reuse its focus handle. The workspace patch resolves GPUI Kit Base's
crates.io GPUI to the same git revision as the desktop and web apps. The styled
gpui-component 1.1.0 uses a private FontFeatures constructor on that revision.

`mt_design::Catalog` reads embedded Fluent files in `crates/mt-design/locales`.
Use `catalog.text("appHeader.sections.home")`, `catalog.count("widgetsPage.widgetsCount", 22)`
or `catalog.format(key, &args)` with `mt_design::FluentArgs`. Prefix widget keys with
`widgets:`. Missing messages fall back to English, then the key. Run
`cargo test --locked -p mt-design` to compare all seven languages against the
Tauri JSON reference during migration.
