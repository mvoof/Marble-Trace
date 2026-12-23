//! Native Windows desktop and the isolated composition proofs.
mod disc;
mod editor_chrome;
mod hud;
mod input_trace;
mod layout_storage;
mod layouts;
mod lifecycle;
mod meter;
mod overlay;
mod proof_frame;
mod radar;
mod scene;
mod settings_prototype;
mod shell;
mod standings;
mod track_map;
mod widgets;
use standings::Panel;

use anyhow::{ensure, Context as _, Result};
use gpui::{
    prelude::*, AsyncApp, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
};
use std::{env, process::ExitCode, sync::OnceLock, time::Duration};

trait Playback: Render {
    const FRAMES: u8;
    fn set_frame(&mut self, frame: u8);
    fn advance(&mut self, frame: u8, _: &mut gpui::Context<Self>) {
        self.set_frame(frame);
    }
    fn timestamps(&self) -> Vec<Duration> {
        (1..=Self::FRAMES)
            .map(|index| Duration::from_secs(index.into()))
            .collect()
    }
}

impl Playback for Panel {
    const FRAMES: u8 = 4;
    fn set_frame(&mut self, frame: u8) {
        self.frame = frame;
    }
}

fn popup(display: &dyn gpui::PlatformDisplay) -> WindowOptions {
    WindowOptions {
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
    }
}

async fn open<T: Playback>(
    app: &mut AsyncApp,
    index: Option<usize>,
    view: T,
    live: bool,
) -> Result<gpui::WindowHandle<T>> {
    let display = app
        .update(|app| match index {
            Some(index) => app.displays().get(index).cloned(),
            None => app.primary_display(),
        })
        .context("Monitor unavailable")?;
    let options = popup(display.as_ref());
    app.update(|app| standings::load_fonts(app))?;
    let timestamps = view.timestamps();
    let panel = app
        .open_window(options, move |_, app| app.new(|_| view))
        .await?;
    panel.update(app, |_, window, _| {
        println!("GPU {:?}", window.gpu_specs());
        overlay::show(window, display.id().into())
    })??;
    if live {
        app.spawn(async move |app| {
            let start = std::time::Instant::now();
            let mut cycle = Duration::ZERO;
            for (index, offset) in timestamps.iter().enumerate().cycle() {
                let timestamp = cycle + *offset;
                let frame = ((index + 1) % timestamps.len()) as u8;
                if frame == 0 {
                    cycle = timestamp;
                }
                app.background_executor()
                    .timer(timestamp.saturating_sub(start.elapsed()))
                    .await;
                if panel
                    .update(app, |view, _, context| {
                        view.advance(frame, context);
                        println!("t={}ms frame={}", start.elapsed().as_millis(), frame);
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
    let receiver = console_quit();
    app.spawn(async move |app| {
        if receiver.await.is_ok() {
            app.update(|app| app.quit());
        }
    })
    .detach();
    Ok(panel)
}

fn console_quit() -> futures::channel::oneshot::Receiver<()> {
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
    receiver
}

const USAGE: &str = "Usage: mt-desktop [--shell] or mt-desktop --hud [--demo] (all displays) or mt-desktop monitor-index [scene|settings|default|minimal-columns|with-all-columns|tauri|radar|track-map|input-trace|g-meter [live|frame [scale 0.5..2]]]
track-map [live|frame 0..10] [scale] (waiting, recording, default, sectors, pace car, outlined zones, dim, rotated, crossing x3)
input-trace [live|frame] [scale] [sequence|Showcase|HeavyBraking|TrailBraking|OnlyGraphic|NoTrace|SteeringLeft|SteeringRight] [chart-width 80..1200]
sequence frames 0..209, stills frame 0.
scene [reference|live|frame 0..239] at scale 1, minimum 1660x790 logical pixels.
Standings frames 0..3. Radar frames 0..13.
g-meter [live|frame] [scale 0.33333334..2] [Idle|HighSpeedCorner|HeavyBraking|HardAcceleration|TrailMono|PeakSimple|FadingAdvanced|trail|peak|fading]
samples=path.json accepts 1..240 [milliseconds, lat_accel, long_accel] readings.
Lowercase modes replay the corner (0..239). Append -decimated to the mode for the alternate recording (0..119).
Type q and press Enter in the console to quit, or press Ctrl+C.";

fn profile_directory() -> Result<std::path::PathBuf> {
    let mode = env::var_os("MARBLE_TRACE_GPUI_PROFILE").unwrap_or_else(|| "test".into());
    match mode.to_str() {
        Some("working") => Ok(std::path::PathBuf::from(
            env::var_os("APPDATA").context("Missing APPDATA")?,
        )
        .join("com.voof.marble-trace")),
        Some("test" | "measurement") => Ok(env::temp_dir().join("marble-trace-gpui").join(mode)),
        _ => anyhow::bail!("Expected test, measurement or working profile"),
    }
}

fn main() -> Result<ExitCode> {
    let mut args = env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--web-frame") {
        let destination = args.next().context("Expected frame JSON path")?;
        let frame = scene::web_frame()?;
        std::fs::write(destination, serde_json::to_vec(&frame)?)?;
        return Ok(ExitCode::SUCCESS);
    }
    if matches!(first.as_deref(), Some("--help" | "-h")) {
        println!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    if matches!(first.as_deref(), None | Some("--shell")) {
        ensure!(args.next().is_none(), "{USAGE}");
        return lifecycle::run(profile_directory()?);
    }
    let all = first.as_deref() == Some("--hud");
    let monitor = first
        .filter(|_| !all)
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
    let hud_demo = all && scenario == "--demo";
    let live = playback == "live";
    let reference = scenario == "scene" && playback == "reference";
    let frame = if live || reference {
        0
    } else {
        playback.parse::<u8>().context(USAGE)?
    };
    let scene = scenario == "scene";
    if scene {
        ensure!(scale == 1., "{USAGE}");
    }
    let trace = if scenario == "input-trace" {
        let name = args.next().unwrap_or_else(|| "sequence".into());
        let width = args
            .next()
            .map(|value| value.parse::<u16>())
            .transpose()
            .context(USAGE)?;
        ensure!(
            (0.5..=2.).contains(&scale) && args.next().is_none(),
            "{USAGE}"
        );
        Some(input_trace::Trace::new(&name, frame, scale, width).context(USAGE)?)
    } else {
        None
    };
    let map = if scenario == "track-map" {
        ensure!(
            (0.5..=2.).contains(&scale) && frame < track_map::Map::FRAMES && args.next().is_none(),
            "{USAGE}"
        );
        Some(track_map::Map::new(frame, scale))
    } else {
        None
    };
    let meter = if map.is_some() || trace.is_some() {
        None
    } else if scenario == "g-meter" {
        let name = args.next().unwrap_or_else(|| "fading".into());
        ensure!(
            (1. / 3. ..=2.).contains(&scale) && args.next().is_none(),
            "{USAGE}"
        );
        Some(if let Some(path) = name.strip_prefix("samples=") {
            let samples = serde_json::from_slice(&std::fs::read(path)?)?;
            meter::Meter::recorded(samples, frame, scale).context("Invalid meter samples")?
        } else {
            meter::Meter::new(&name, frame, scale).context(USAGE)?
        })
    } else {
        ensure!(
            (0.5..=2.).contains(&scale) && args.next().is_none(),
            "{USAGE}"
        );
        let limit = if scene {
            scene::Scene::FRAMES
        } else if scenario == "radar" {
            radar::Radar::FRAMES
        } else {
            Panel::FRAMES
        };
        ensure!(frame < limit, "{USAGE}");
        None
    };
    let radar = scenario == "radar";
    let panel = if all || scene || map.is_some() || radar || meter.is_some() || trace.is_some() {
        None
    } else {
        Some(crate::standings::load(
            if scenario == "settings" {
                "default"
            } else {
                &scenario
            },
            frame,
            scale,
        )?)
    };
    println!("{scenario} scale={scale} t=0ms frame={frame}");
    static FAILURE: OnceLock<anyhow::Error> = OnceLock::new();
    let profile = mt_app::profile::Profile::open(&profile_directory()?)?;
    if let Err(error) = profile.settings() {
        eprintln!("Settings locked: {error}");
    }
    let screens = all.then(|| {
        profile
            .settings()
            .ok()
            .and_then(|settings| mt_app::screens::Screens::load(settings).ok())
    });
    let mut core = mt_app::Core::start(profile, mt_app::profile::Profile::close)?;
    let interrupt = core
        .spawn("Ctrl+C", async {
            tokio::signal::ctrl_c()
                .await
                .map_err(|error| error.to_string())
        })
        .map_err(|_| anyhow::anyhow!("Application stopped during startup"))?;
    gpui_platform::application().run(move |app| {
        app.on_app_quit(move |_| {
            if let Err(error) = core.shutdown() {
                eprintln!("Shutdown failed: {error}");
                let _ = FAILURE.set(error.into());
            }
            std::future::ready(())
        })
        .detach();
        app.spawn(async move |app| match interrupt.await {
            Ok(mt_app::Event::Finished(_)) => app.update(|app| app.quit()),
            Ok(mt_app::Event::Failed(name, message)) => eprintln!("{name}: {message}"),
            Err(_) => {} // Runtime shutdown cancels the listener.
        })
        .detach();
        app.spawn(async move |app| {
            let launch = async {
                if let Some(screens) = screens {
                    hud::run(app, screens, hud_demo).await
                } else if scene {
                    let view = app.update(|app| scene::Scene::new(app, frame, reference))?;
                    open(app, monitor, view, live).await.map(drop)
                } else if let Some(view) = map {
                    open(app, monitor, view, live).await.map(drop)
                } else if let Some(view) = trace {
                    let play = live && view.is_sequence();
                    open(app, monitor, view, play).await.map(drop)
                } else if let Some(view) = meter {
                    open(app, monitor, view, live).await.map(drop)
                } else {
                    match panel {
                        Some(view) if scenario == "settings" => {
                            let hud = open(app, monitor, view, live).await?;
                            settings_prototype::open(app, hud, scale).await
                        }
                        Some(view) => open(app, monitor, view, live).await.map(drop),
                        None => open(app, monitor, radar::Radar::new(frame, scale), live)
                            .await
                            .map(drop),
                    }
                }
            };
            if let Err(error) = launch.await {
                let _ = FAILURE.set(error);
                app.update(|app| app.quit());
            }
        })
        .detach();
    });
    if let Some(error) = FAILURE.get() {
        eprintln!("{error:#}");
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}
