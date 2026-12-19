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

fn open(app: &mut App, index: Option<usize>, view: Panel, live: bool) -> Result<()> {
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
    println!("Type q and press Enter in this console to quit.");
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if line
                .trim_start_matches('\u{feff}')
                .trim()
                .eq_ignore_ascii_case("q")
            {
                let _ = sender.send(());
                break;
            }
        }
    });
    app.spawn(async move |app| {
        if receiver.await.is_ok() {
            let _ = app.update(|app| app.quit());
        }
    })
    .detach();
    Ok(())
}

const USAGE: &str = "Usage: mt-desktop [monitor-index [default|minimal-columns|with-all-columns|tauri [live|0..3 [scale 0.5..2]]]]
Type q and press Enter in the console to quit, or press Ctrl+C.";

fn main() -> Result<ExitCode> {
    let mut args = env::args().skip(1);
    let first = args.next();
    if matches!(first.as_deref(), Some("--help" | "-h")) {
        println!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    let monitor = first
        .map(|value| value.parse())
        .transpose()
        .context(USAGE)?;
    let scenario = args.next().unwrap_or_else(|| "default".into());
    let playback = args.next().unwrap_or_else(|| "live".into());
    let scale = args
        .next()
        .map(|value| value.parse::<f32>())
        .transpose()
        .context(USAGE)?
        .unwrap_or(1.);
    let live = playback == "live";
    let frame = if live {
        0
    } else {
        playback.parse::<u8>().context(USAGE)?
    };
    ensure!(
        frame < 4 && (0.5..=2.).contains(&scale) && args.next().is_none(),
        "{USAGE}"
    );
    let view = Panel::load(&scenario, frame, scale)?;
    println!("Standings {scenario} scale={scale} t=0ms frame={frame}");
    static FAILURE: OnceLock<anyhow::Error> = OnceLock::new();
    Application::new().run(move |app| {
        if let Err(error) = open(app, monitor, view, live) {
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
