# Native widget runtime

`mt-widgets` owns the native manifest and presentation logic for each type. It takes the existing settings record and a native telemetry snapshot with computed results. `mt-presentation` carries serializable, ready-to-paint data, geometry and appearance. `mt-screen` composes that data in GPUI for native windows or WASM.

## Add a built-in type

1. Add a module in `mt-widgets/src`, with typed settings that read the existing saved field names and apply shipped defaults when an override is absent or invalid. Keep sibling types independent.
2. Submit the module's `Manifest` through `inventory::submit!`. It supplies the stable type key, shipped template, reset and copy measurement, telemetry demand, and preparation functions. The registry checks type keys and gives each resolver to `mt_app::screens::Screens`. The layout supplies instance IDs, placement, page membership and z-order.
3. Add the type's ready-to-paint data to `mt_presentation::Content` and render it in `mt-screen`. Apply settings, format text and measure on the PC. Pass the prepared variant to the screen compositor with a logical frame. Keep GPUI widgets and settings panels out of the presentation crate. Settings panels belong to the native application.
4. Use `Registry::project` for the current page or `Registry::preview` for one preview frame. Feed the same preparation function with live or preview data. The desktop adapter supplies Standings' captured preview. Returning `None` skips the draw when inputs are unavailable or the widget's visibility condition closes.

The outer visibility gate runs before telemetry demand and preparation. A disabled, off-page or globally hidden widget issues no demand and creates no GPUI elements. Source history belongs to the telemetry owner and continues across subscriptions. The HUD waits for a new snapshot when reopening a subscription and refreshes a window only when its prepared items change.

## Run and test

- `cargo run -p mt-desktop -- --hud` opens the configured physical HUDs. Without an active layout it shows the centered reference scene. Use `--hud --demo` to feed configured instances the reference capture without a simulator.
- Enter `next` or `previous` to switch the page on attached screens, `hide` to toggle all HUD widgets, and `q` to quit. These prototype commands apply to the running HUD.
- `cargo test -p mt-widgets -p mt-presentation -p mt-screen -p mt-desktop -p mt-app -p mt-telemetry`
- `cargo clippy -p mt-widgets -p mt-presentation -p mt-screen -p mt-desktop -p mt-app -p mt-telemetry --all-targets`
- `cargo check -p mt-web-proof --target wasm32-unknown-unknown`

Standings exercises frame placement, headers, columns, name width, font scale, opacity and preview. Its full settings and data parity are part of the Standings migration. The existing per-scenario desktop builds and capture serialization remain available.
