use mt_model::contract::windows::OVERLAY_LABEL_PREFIX;
use std::time::{Duration, Instant};
use tauri::{plugin::TauriPlugin, Wry};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    },
    ProcessFailedEventHandler,
};

const RELOAD_COOLDOWN: Duration = Duration::from_secs(60);

pub fn plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::<Wry>::new("overlay-recovery")
        .on_webview_ready(|view| {
            let label = view.label().to_owned();
            if !label.starts_with(OVERLAY_LABEL_PREFIX) {
                return;
            }

            if let Err(error) = view.with_webview(move |platform| {
                // SAFETY: with_webview supplies a live controller on its UI thread.
                let result = unsafe { platform.controller().CoreWebView2() }.and_then(|core| {
                    let mut last_reload = None;
                    let name = label.clone();
                    let handler =
                        ProcessFailedEventHandler::create(Box::new(move |sender, args| {
                            let (Some(sender), Some(args)) = (sender, args) else {
                                return Ok(());
                            };
                            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                            // SAFETY: the event args are live and kind is writable for this call.
                            unsafe { args.ProcessFailedKind(&mut kind)? };
                            log::warn!("{name}: WebView2 process failure {kind:?}");
                            if should_reload(kind, &mut last_reload, Instant::now()) {
                                // SAFETY: WebView2 passes its live sender on the owning thread.
                                if let Err(error) = unsafe { sender.Reload() } {
                                    log::error!("{name}: overlay reload failed: {error}");
                                }
                            }
                            Ok(())
                        }));
                    // SAFETY: WebView2 retains the handler and writes the token synchronously.
                    unsafe { core.add_ProcessFailed(&handler, &mut 0) }
                });
                if let Err(error) = result {
                    log::error!("{label}: cannot register overlay recovery: {error}");
                }
            }) {
                log::error!("Cannot access overlay WebView2: {error}");
            }
        })
        .build()
}

fn should_reload(
    kind: COREWEBVIEW2_PROCESS_FAILED_KIND,
    last: &mut Option<Instant>,
    now: Instant,
) -> bool {
    if kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
        || last.is_some_and(|previous| now.duration_since(previous) < RELOAD_COOLDOWN)
    {
        return false;
    }
    *last = Some(now);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED;

    #[test]
    fn only_renderer_exits_trigger_recovery_and_crash_loops_are_bounded() {
        let start = Instant::now();
        let mut last = None;
        let exited = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;
        assert!(!should_reload(
            COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
            &mut last,
            start
        ));
        assert!(should_reload(exited, &mut last, start));
        assert!(!should_reload(
            exited,
            &mut last,
            start + Duration::from_secs(1)
        ));
        assert!(should_reload(exited, &mut last, start + RELOAD_COOLDOWN));
    }
}
