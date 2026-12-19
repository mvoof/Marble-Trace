//! Windows composition prototype. No simulator, settings or profile access.
mod overlay;
mod standings;
use standings::Panel;

use anyhow::{ensure, Context as _, Result};
use gpui::{
    prelude::*, App, Application, Timer, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions,
};
use std::{env, process::ExitCode, sync::OnceLock, time::Duration};

fn open(
    app: &mut App,
    index: Option<usize>,
    duration: Duration,
    view: Panel,
    live: bool,
) -> Result<()> {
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
    standings::load_fonts(app)?;
    let panel = app.open_window(options, |_, app| app.new(|_| view))?;
    panel.update(app, |_, window, _| {
        println!("GPU {:?}", window.gpu_specs());
        overlay::show(window, display.id().into())
    })??;
    if live {
        app.spawn(async move |app| {
            let start = std::time::Instant::now();
            for tick in 1.. {
                let timestamp = Duration::from_secs(tick);
                Timer::after(timestamp.saturating_sub(start.elapsed())).await;
                if panel
                    .update(app, |view, _, context| {
                        view.frame = (tick % 4) as u8;
                        println!("t={}ms frame={}", start.elapsed().as_millis(), view.frame);
                        context.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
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
    let scenario = args.next().unwrap_or_else(|| "default".into());
    let playback = args.next().unwrap_or_else(|| "live".into());
    let scale = args
        .next()
        .map(|value| value.parse::<f32>())
        .transpose()?
        .unwrap_or(1.);
    let live = playback == "live";
    let frame = if live { 0 } else { playback.parse::<u8>()? };
    ensure!(
        (1..=600).contains(&seconds) && frame < 4 && (0.5..=2.).contains(&scale) && args.next().is_none(),
        "Usage: mt-desktop [monitor-index [seconds 1..600 [default|minimal-columns|with-all-columns|tauri [live|0..3 [scale 0.5..2]]]]]"
    );
    let view = Panel::load(&scenario, frame, scale)?;
    println!("Standings {scenario} scale={scale} t=0ms frame={frame}");
    static FAILURE: OnceLock<anyhow::Error> = OnceLock::new();
    Application::new().run(move |app| {
        if let Err(error) = open(app, monitor, Duration::from_secs(seconds), view, live) {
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
