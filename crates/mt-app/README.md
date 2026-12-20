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
The console reader remains a process-local proof helper. The proof passes unit
state and a no-op save until task 12 supplies the profile.
