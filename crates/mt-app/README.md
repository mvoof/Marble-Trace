# Native application ownership

- mt-desktop → mt-app → tokio
- mt-desktop → gpui, gpui_platform, windows, tokio (console signal)
- mt-web-proof (wasm32) → gpui, gpui_platform, gpui_platform_web
- marble-trace → Tauri and the existing src-tauri domain crates, including mt-model

These are the relevant boundaries. Run cargo test -p mt-app to check the resolved
native and WASM dependency trees. Both proofs use GPUI b3503fc with image.
The desktop proof still loads JSON fixtures and exports Web frames separately.

The synchronous desktop owner keeps Core on the GPUI thread. Commands borrow
domain state exclusively and return typed results directly. Keep window handles,
focus, gestures and playback controls in GPUI. Each asynchronous job gets one
completion receiver. Listen for Event::Failed separately from cancellation.
Use frames only for complete snapshots. Copy or clone the snapshot and release
the watch borrow before rendering or awaiting. Ordered samples need a separate
path in task 17.

On GPUI quit, shutdown closes command admission, drops the shared Tokio runtime
to cancel yielding tasks and release their resources, then consumes the final
save callback once, even if saving fails. Never block a worker or put a blocking
simulator connection on this runtime. Its dedicated thread belongs to task 16.
The console reader remains a process-local proof helper. Desktop owns Profile
through Core. The proof scenes still render their fixture data.

## Settings

MARBLE_TRACE_GPUI_PROFILE defaults to `test`. Test and `measurement` use
separate subdirectories of the OS temporary directory under marble-trace-gpui.
Only `working` opens %APPDATA%/com.voof.marble-trace. Never test there.

When settings-gpui.json is missing, a valid settings.json from Tauri v9
is copied byte for byte to settings.before-gpui.json and checked before
import. Tauri files remain read-only. GPUI stores schemaVersion 1 and a
profile object containing the original fields without the Tauri version.
Unknown profile fields survive. Edit a clone of Settings::value and pass it
through Settings::checked before Profile::update. ProfileData checks the
shared structure. Widget-specific settings remain opaque until their ports.

The worker replaces the file after 500 ms of inactivity. Profile::flush and
close report errors. Profile::restore validates settings-gpui.last-good.json
before recovering corrupt data. Explicit reset writes an empty native profile
so Tauri settings are not reimported. Both preserve the previous native file
in a unique .bak. For rollback, close GPUI and launch Tauri with its original
file. Changes made in GPUI do not flow back to Tauri.
