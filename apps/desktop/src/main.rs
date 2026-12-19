//! Windows composition prototype. No simulator, settings or profile access.
mod overlay;

use anyhow::{ensure, Context as _, Result};
use gpui::{
    div, prelude::*, px, rgb, rgba, App, Application, Context, Timer, Window,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
};
use std::{env, process::ExitCode, sync::OnceLock, time::Duration};

struct Panel;

impl Render for Panel {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The first hidden Win32 layout can still contain CW_USEDEFAULT.
        let size = window.viewport_size();
        if size.width <= px(0.) || size.height <= px(0.) {
            return div();
        }

        div()
            .size_full()
            .flex()
            .justify_center()
            .items_center()
            .child(
                div()
                    .w(px(360.))
                    .h(px(120.))
                    .bg(rgba(0x10203080))
                    .border_1()
                    .border_color(rgb(0x59efcb))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .items_center()
                    .text_color(rgb(0xffffff))
                    .child("MARBLE TRACE   /   GPUI")
                    .child("50% alpha   -   click through"),
            )
    }
}

fn open(app: &mut App, index: Option<usize>, duration: Duration) -> Result<()> {
    let display = match index {
        Some(index) => app.displays().get(index).cloned(),
        None => app.primary_display(),
    }
    .context("Monitor unavailable")?;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(display.bounds())),
        display_id: Some(display.id()),
        kind: WindowKind::PopUp,
        // Let Win32 calculate the client area. GPUI otherwise reserves resize borders.
        titlebar: Some(Default::default()),
        focus: false,
        show: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let panel = app.open_window(options, |_, app| app.new(|_| Panel))?;
    panel.update(app, |_, window, _| {
        println!("GPU {:?}", window.gpu_specs());
        overlay::show(window, display.id().into())
    })??;
    app.spawn(async move |app| {
        Timer::after(duration).await;
        let _ = app.update(|app| app.quit());
    })
    .detach();
    Ok(())
}

fn main() -> Result<ExitCode> {
    let mut args = env::args().skip(1);
    let monitor = args.next().map(|value| value.parse()).transpose()?;
    let seconds = args
        .next()
        .map(|value| value.parse())
        .transpose()?
        .unwrap_or(15);
    ensure!(
        (1..=600).contains(&seconds) && args.next().is_none(),
        "Usage: mt-desktop [monitor-index [seconds 1..600]]"
    );
    static FAILURE: OnceLock<anyhow::Error> = OnceLock::new();
    Application::new().run(move |app| {
        if let Err(error) = open(app, monitor, Duration::from_secs(seconds)) {
            let _ = FAILURE.set(error);
            app.quit();
        }
    });
    if let Some(error) = FAILURE.get() {
        eprintln!("{error:#}");
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}
