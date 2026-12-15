use mt_model::contract::windows::OVERLAY_LABEL_PREFIX;
use std::time::{Duration, Instant};
use tauri::{plugin::TauriPlugin, Wry};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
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
                let mut last_reload = None;
                let name = label.clone();
                let result = adapter::WebView::on_process_failed(&platform, move |sender, kind| {
                    log::warn!("{name}: WebView2 process failure {kind:?}");
                    if should_reload(kind, &mut last_reload, Instant::now()) {
                        if let Err(error) = sender.reload() {
                            log::error!("{name}: overlay reload failed: {error}");
                        }
                    }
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

mod adapter {
    use tauri::webview::PlatformWebview;
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{ICoreWebView2, COREWEBVIEW2_PROCESS_FAILED_KIND},
        ProcessFailedEventHandler,
    };
    use windows::core::Result;

    pub(super) struct WebView(ICoreWebView2);

    impl WebView {
        pub(super) fn on_process_failed(
            platform: &PlatformWebview,
            mut callback: impl FnMut(&Self, COREWEBVIEW2_PROCESS_FAILED_KIND) + 'static,
        ) -> Result<()> {
            // SAFETY: with_webview supplies a live controller on its UI thread.
            let core = unsafe { platform.controller().CoreWebView2()? };
            let handler = ProcessFailedEventHandler::create(Box::new(move |sender, args| {
                if let (Some(sender), Some(args)) = (sender, args) {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    // SAFETY: the event args are live and kind is writable for this call.
                    unsafe { args.ProcessFailedKind(&mut kind)? };
                    callback(&Self(sender), kind);
                }
                Ok(())
            }));
            // SAFETY: WebView2 retains the handler and writes the token synchronously.
            unsafe { core.add_ProcessFailed(&handler, &mut 0) }
        }

        pub(super) fn reload(&self) -> Result<()> {
            // SAFETY: the callback borrows the live sender on its owning UI thread.
            unsafe { self.0.Reload() }
        }
    }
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
