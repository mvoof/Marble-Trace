# Windows composition prototype

Run `npm run gpui:dev` from the repository root. This runs
`cargo run --locked -p mt-desktop --` with GPUI 0.2.2. The popup covers the
primary monitor for 15 seconds and quits automatically. No game, web server,
settings or user profile is needed. The executable is
`src-tauri/target/debug/mt-desktop.exe`.

Use `npm run gpui:dev -- 1 5` for the second monitor for five seconds.
Indices follow Win32 enumeration from zero. The optional duration is 1?600
seconds. The console reports the selected index, physical bounds, DPI and GPU.
The panel in `src/main.rs` is temporary. Keep the hidden window setup and
`src/overlay.rs` when replacing the panel with Standings.

## Recheck on Windows

Use stable Rust MSVC with Visual Studio C++ build tools and Windows SDK.
Run `cargo build --locked -p marble-trace` and
`cargo build --locked -p mt-desktop` separately. Use the root for workspace
checks. Running Cargo inside `src-tauri` selects the Tauri package.

Place a foreground window with a black and white background across the
monitor center. Launch the prototype without moving focus to it. Check that
the background stays unchanged outside the panel and that both halves are
visible through the panel. Click through the text and the clear area. Check
that the underlying window receives the input, the logged rectangle matches
the full monitor including the taskbar, and the process exits by itself.

## Windows smoke test

Rust 1.100.1, x86_64-pc-windows-msvc, NVIDIA GeForce RTX 4070, driver
621.47. Both screens reported 96 DPI. The popup and client area matched
3440x1440 at (0, 0) and 1280x720 at (-1280, 720). A topmost WinForms
window kept focus and received a click through the panel on each display.
The black and white background remained unchanged outside the panel and
measured #081018 and #878F97 beneath its 50% fill. The timed launch exited
with code 0. Mixed DPI and live game coverage remain untested.

![Center crop of the GPUI panel over a split background](composition.png)
