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

## Native telemetry

Start one telemetry::Telemetry for the selected iRacing source. Its dedicated
thread opens, reads and drops Native. A replay environment disables live
acquisition. The proof scenes continue to use their fixtures until widget
integration. Call shutdown before dropping the shared runtime.

subscribe, configure and order use a bounded FIFO with an explicit admission
error and a dedicated oneshot for each accepted request. Await replies outside
the SDK thread. Shutdown stops admission and cancels outstanding work. Treat
a closed oneshot (RecvError) as cancellation, never as confirmation of an order.
Use the target from the current view for orders. Never retry a rejected order
against a fresh target automatically. Replace a subscription when demand
changes and drop it when the screen closes.

mt-telemetry::native::Clock consumes the merged Live state and corresponding
SourceFrame at every source tick. Without an explicit configuration it follows
the source. Validated telemetry settings retain the existing publication
divisor. Every window has one Screen. Await next or poll take, then render the
owned batch. On reset discard old history. On a nonzero missed count mark a
gap before appending that stream's retained tail. The snapshot is complete
for the requested fields. A shift carries the new gear. Samples and shifts
are ordered independently. The 30 item history covers half a second at 60 Hz.

Run cargo test -p mt-telemetry --test native -- --nocapture for the two-screen
stall, storage and wake measurements. Storage counts allocated queue elements,
excluding snapshots, channel overhead and the renderer's copy.
