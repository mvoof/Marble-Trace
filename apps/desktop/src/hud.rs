use crate::{
    overlay, popup,
    shell::{catalog_for, HudMode},
    standings,
};
#[cfg(test)]
use anyhow::Context as _;
use anyhow::{ensure, Result};
use futures::{channel::mpsc, FutureExt, StreamExt};
use gpui::{prelude::*, App, AsyncApp, WindowHandle};
use mt_app::{
    screens::{Direction, Geometry, Position, ScreenId, Screens},
    shell::{LanguagePreference, ShellPreferences},
    telemetry::{ConnectionStatus, SwitchObservation, Telemetry},
};
use mt_design::{Catalog, Language};
use mt_presentation::{Content, Frame, Item};
use mt_telemetry::native::{Batch, Demand, Screen, View};
use mt_widgets::{Input, Registry};
use std::{
    cell::{Cell, Ref, RefCell},
    collections::HashMap,
    ptr::null_mut,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::watch;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFOEXW},
    System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    },
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

struct Display {
    name: String,
    handle: u64,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    dpi: u32,
}
fn device_name(name: &str) -> &str {
    name.strip_prefix(r"\\.\").unwrap_or(name)
}
impl Display {
    fn read(handle: u64) -> Result<Self> {
        let monitor = HMONITOR(handle as _);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let mut dpi = 0;
        let mut vertical = 0;
        // SAFETY: GPUI supplied the monitor, and both output buffers are local.
        unsafe {
            ensure!(
                GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool(),
                "Monitor disconnected"
            );
        }
        // SAFETY: both DPI outputs are writable for the duration of this call.
        unsafe {
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut vertical)?;
        }
        let name = String::from_utf16(
            &info.szDevice[..info
                .szDevice
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(info.szDevice.len())],
        )?;
        let bounds = info.monitorInfo.rcMonitor;
        Ok(Self {
            name: device_name(&name).into(),
            handle,
            left: bounds.left,
            top: bounds.top,
            width: bounds.right - bounds.left,
            height: bounds.bottom - bounds.top,
            dpi,
        })
    }
    fn local(&self, x: i32, y: i32) -> (f64, f64) {
        let scale = 96. / f64::from(self.dpi);
        (
            f64::from(x - self.left) * scale,
            f64::from(y - self.top) * scale,
        )
    }
    fn logical_size(&self) -> (i32, i32) {
        let (width, height) = self.local(self.left + self.width, self.top + self.height);
        (width.round() as i32, height.round() as i32)
    }
}

pub(crate) fn layout_displays(app: &App) -> Vec<(String, Geometry)> {
    let primary = app.primary_display().map(|display| display.id());
    let mut displays = app.displays();
    displays.sort_by_key(|display| Some(display.id()) != primary);
    displays
        .into_iter()
        .filter_map(|display| Display::read(display.id().into()).ok())
        .map(|display| {
            let scale = 96. / f64::from(display.dpi);
            let (width, height) = display.logical_size();
            let bounds = Geometry {
                origin: Position {
                    x: (f64::from(display.left) * scale).round(),
                    y: (f64::from(display.top) * scale).round(),
                },
                width: f64::from(width),
                height: f64::from(height),
            };
            (display.name, bounds)
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Passive,
    Interact,
    Move,
}
enum Event {
    Restore,
    Input(Mode),
    Timeout(u64),
    Page(Direction),
    Hide,
    Quit,
    Shell(ShellEvent),
}

pub enum ShellEvent {
    Preferences(ShellPreferences),
    Mode(HudMode),
    ScreensChanged,
}
pub type SharedScreens = Rc<RefCell<Screens>>;
thread_local! {
    static EVENTS: RefCell<Option<mpsc::UnboundedSender<Event>>> = const {RefCell::new(None)};
    static HOST_WINDOW: Cell<HWND> = const { Cell::new(HWND(null_mut())) };
}

pub fn set_host_window(hwnd: HWND) {
    HOST_WINDOW.set(hwnd);
}

fn over_active_host(mouse: LPARAM) -> bool {
    let host = HOST_WINDOW.get();
    // SAFETY: this call reads the current foreground window without dereferencing any pointer.
    if host.is_invalid() || unsafe { GetForegroundWindow() } != host {
        return false;
    }
    let mut bounds = RECT::default();
    // SAFETY: bounds is a writable rectangle and GetWindowRect rejects destroyed handles.
    if unsafe { GetWindowRect(host, &mut bounds) }.is_err() {
        return false;
    }
    let horizontal = mouse.0 as i16 as i32;
    let vertical = (mouse.0 >> 16) as i16 as i32;
    (bounds.left..bounds.right).contains(&horizontal)
        && (bounds.top..bounds.bottom).contains(&vertical)
}

unsafe extern "system" fn messages(
    hwnd: HWND,
    message: u32,
    param: WPARAM,
    data: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match message {
        // The foreground shell must be able to turn off HUD input capture.
        WM_NCHITTEST if over_active_host(data) => return LRESULT(HTTRANSPARENT as isize),
        WM_NCDESTROY => {
            // SAFETY: this is the final callback on our registered window.
            unsafe {
                let _ = WTSUnRegisterSessionNotification(hwnd);
            }
            // SAFETY: unregister this exact callback before destruction.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(messages), id);
            }
        }
        _ if message == WM_CLOSE
            || message == WM_DISPLAYCHANGE
            || message == WM_DPICHANGED
            || (message == WM_POWERBROADCAST
                && matches!(
                    param.0 as u32,
                    PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND
                ))
            || (message == WM_WTSSESSION_CHANGE && param.0 as u32 == WTS_SESSION_UNLOCK) =>
        {
            EVENTS.with_borrow(|sender| {
                if let Some(sender) = sender {
                    let _ = sender.unbounded_send(Event::Restore);
                }
            });
        }
        _ => {}
    }
    // SAFETY: forward the untouched message, including GPUI device recovery.
    unsafe { DefSubclassProc(hwnd, message, param, data) }
}
fn watch(hwnd: HWND) -> Result<()> {
    // SAFETY: the live GPUI window is owned by this UI thread. No borrowed callback data.
    unsafe {
        ensure!(
            SetWindowSubclass(hwnd, Some(messages), 1, 0).as_bool(),
            "Cannot watch HUD"
        );
    }
    // SAFETY: the subclass unregisters session events on WM_NCDESTROY.
    unsafe {
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION)?;
    }
    Ok(())
}
fn input(hwnd: HWND, mode: Mode) -> Result<()> {
    // SAFETY: caller borrows the GPUI window throughout. Never remove NOACTIVATE.
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
    let mask = WS_EX_TRANSPARENT.0 as i32;
    let next = if mode == Mode::Passive {
        style | mask
    } else {
        style & !mask
    };
    // SAFETY: only the click-through flag of our own popup changes.
    unsafe {
        SetWindowLongW(hwnd, GWL_EXSTYLE, next);
    }
    // SAFETY: apply the style without activating or moving this popup.
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        )?;
    }
    // SAFETY: read back the style on the same live popup.
    unsafe {
        ensure!(
            GetWindowLongW(hwnd, GWL_EXSTYLE) & mask == next & mask,
            "HUD input transition failed"
        );
    }
    Ok(())
}

#[derive(Default)]
struct Hud(Vec<Item>);

impl Render for Hud {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        context: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        mt_screen::compose(&self.0, context)
    }
}

struct Composition {
    screens: Option<SharedScreens>,
    registry: Registry,
    hidden: bool,
    catalog: Catalog,
    language: Option<LanguagePreference>,
    preview: Content,
    demo: bool,
    fallback_preview: bool,
    hide_offline: bool,
    connected: bool,
    mode: Mode,
}

impl Composition {
    fn new(screens: Option<Screens>, demo: bool) -> Result<Self> {
        Self::with_screens(screens.map(|screens| Rc::new(RefCell::new(screens))), demo)
    }

    fn with_screens(screens: Option<SharedScreens>, demo: bool) -> Result<Self> {
        let registry = Registry::built_in().map_err(|error| anyhow::anyhow!("{error:?}"))?;
        let hidden = screens
            .as_ref()
            .is_some_and(|screens| screens.borrow().hide_all_widgets());
        let settings = screens.as_ref().map(|screens| screens.borrow());
        let language = settings.as_ref().and_then(|screens| screens.language());
        let catalog = Catalog::new(
            Language::ALL
                .iter()
                .copied()
                .find(|candidate| Some(candidate.tag()) == language)
                .unwrap_or(Language::En),
        );
        drop(settings);
        if let Some(screens) = &screens {
            registry.register(&mut screens.borrow_mut());
        }
        let preview = Content::Standings(Arc::new(standings::load("default", 0, 1.)?.0));
        let demo = demo
            || screens
                .as_ref()
                .is_none_or(|screens| screens.borrow().active().is_none());
        Ok(Self {
            screens,
            registry,
            hidden,
            catalog,
            language: None,
            preview,
            demo,
            fallback_preview: true,
            hide_offline: false,
            connected: false,
            mode: Mode::Passive,
        })
    }

    fn apply_preferences(&mut self, settings: &ShellPreferences) {
        self.hidden = settings.hud.hide_all_widgets;
        self.hide_offline = settings.hud.hide_widgets_when_game_closed;
        if self.language != Some(settings.language) {
            self.language = Some(settings.language);
            self.catalog = catalog_for(settings);
        }
    }

    fn screen(&self, name: &str) -> Option<(Ref<'_, Screens>, ScreenId)> {
        let screens = self.screens.as_ref()?.borrow();
        let id = ScreenId::new(&screens.active()?.id, name);
        screens.screen(&id).filter(|screen| !screen.remote())?;
        Some((screens, id))
    }

    fn items(
        &self,
        name: &str,
        now: Instant,
        view: Option<&View>,
        viewport: gpui::Size<gpui::Pixels>,
    ) -> Vec<Item> {
        let offline = self.hide_offline && !self.connected && self.mode != Mode::Move && !self.demo;
        let garage = self.mode != Mode::Move
            && self
                .screens
                .as_ref()
                .is_some_and(|screens| screens.borrow().hide_in_garage());
        if self.hidden || offline || garage {
            return Vec::new();
        }

        if let Some((screens, id)) = self.screen(name) {
            let offline_drag = !self.fallback_preview && !self.connected && self.mode == Mode::Move;
            let input = if self.demo || offline_drag {
                Input::Preview(&self.preview)
            } else if let Some(view) = view {
                Input::Live(view)
            } else {
                return Vec::new();
            };
            return self
                .registry
                .project(&screens, &id, now, false)
                .prepare(input, &self.catalog);
        }
        if !self.fallback_preview
            || self
                .screens
                .as_ref()
                .is_some_and(|screens| screens.borrow().active().is_some())
        {
            return Vec::new();
        }
        let Content::Standings(data) = &self.preview;
        let width = data.data.panel[2].min(f32::from(viewport.width));
        let height = data.data.panel[3].min(f32::from(viewport.height));
        let frame = Frame {
            left: (f32::from(viewport.width) - width) / 2.,
            top: (f32::from(viewport.height) - height) / 2.,
            width,
            height,
        };
        let mut settings = mt_app::profile::schema::Fields::new();
        settings.insert("showCountryFlag".into(), true.into());
        self.registry
            .preview("standings", &settings, frame, &self.preview, &self.catalog)
            .into_iter()
            .collect()
    }

    fn demand(&self, names: impl Iterator<Item = impl AsRef<str>>, now: Instant) -> Demand {
        names.filter_map(|name| self.screen(name.as_ref())).fold(
            Demand::default(),
            |union, (screens, id)| {
                union.union(
                    self.registry
                        .project(&screens, &id, now, self.hidden)
                        .demand(),
                )
            },
        )
    }

    fn cycle(
        &mut self,
        names: impl Iterator<Item = impl AsRef<str>>,
        direction: Direction,
        now: Instant,
    ) {
        let ids: Vec<_> = names
            .filter_map(|name| self.screen(name.as_ref()).map(|(_, id)| id))
            .collect();
        if let Some(screens) = &self.screens {
            let mut screens = screens.borrow_mut();
            for id in ids {
                let _ = screens.cycle(&id, direction, now);
            }
        }
    }
}

type Panels = HashMap<String, WindowHandle<Hud>>;
async fn restore(app: &mut AsyncApp, panels: &mut Panels) -> Result<()> {
    let displays = app.update(|app| app.displays());
    ensure!(!displays.is_empty(), "No displays available");
    let mut attached = Vec::new();
    for display in displays {
        let target = Display::read(display.id().into())?;
        println!("{} {:?} logical", target.name, target.logical_size());
        let existing = panels.get(&target.name).copied();
        let panel = if let Some(panel) = existing {
            panel
        } else {
            app.open_window(popup(display.as_ref()), |_, app| {
                app.new(|_| Hud::default())
            })
            .await?
        };
        let result = panel
            .update(app, |_, window, _| {
                overlay::show(window, target.handle)?;
                if existing.is_none() {
                    watch(overlay::handle(window)?)?;
                }
                window.refresh();
                Ok::<_, anyhow::Error>(())
            })
            .and_then(|result| result);
        if let Err(error) = result {
            let _ = panel.update(app, |_, window, _| window.remove_window());
            panels.remove(&target.name);
            return Err(error);
        }
        attached.push(target.name.clone());
        panels.insert(target.name, panel);
    }
    panels.retain(|name, panel| {
        if attached.contains(name) {
            return true;
        }
        let _ = panel.update(app, |_, window, _| window.remove_window());
        false
    });
    Ok(())
}
pub async fn run(app: &mut AsyncApp, screens: Option<Screens>, demo: bool) -> Result<()> {
    run_loop(app, Composition::new(screens, demo)?, None).await
}

pub async fn run_shell(
    app: &mut AsyncApp,
    screens: Option<SharedScreens>,
    settings: &ShellPreferences,
    events: mpsc::UnboundedReceiver<ShellEvent>,
    status_changed: impl Fn(ConnectionStatus) + 'static,
    situation_changed: impl Fn(Option<SwitchObservation>) + 'static,
) -> Result<()> {
    let mut composition = Composition::with_screens(screens, false)?;
    composition.demo = false;
    composition.fallback_preview = false;
    composition.apply_preferences(settings);
    run_loop(
        app,
        composition,
        Some(ShellHost {
            events,
            status_changed: Box::new(status_changed),
            situation_changed: Box::new(situation_changed),
        }),
    )
    .await
}

struct ShellHost {
    events: mpsc::UnboundedReceiver<ShellEvent>,
    status_changed: Box<dyn Fn(ConnectionStatus)>,
    situation_changed: Box<dyn Fn(Option<SwitchObservation>)>,
}

async fn run_loop(
    app: &mut AsyncApp,
    mut composition: Composition,
    mut shell: Option<ShellHost>,
) -> Result<()> {
    app.update(|app| standings::load_fonts(app))?;
    let mut panels = Panels::new();
    let result = drive(app, &mut panels, &mut composition, &mut shell).await;
    for panel in panels.values() {
        let _ = panel.update(app, |_, window, _| window.remove_window());
    }
    EVENTS.replace(None);
    result
}

async fn drive(
    app: &mut AsyncApp,
    panels: &mut Panels,
    composition: &mut Composition,
    shell: &mut Option<ShellHost>,
) -> Result<()> {
    let (sender, mut receiver) = mpsc::unbounded();
    EVENTS.with_borrow_mut(|events| *events = Some(sender.clone()));
    let telemetry = (!composition.demo).then(Telemetry::start).transpose()?;
    let mut status = shell
        .as_ref()
        .and(telemetry.as_ref())
        .map(Telemetry::status);
    let mut situation = shell
        .as_ref()
        .and(telemetry.as_ref())
        .map(Telemetry::situation);
    if let Some((status, shell)) = status.as_mut().zip(shell.as_ref()) {
        let initial = *status.borrow_and_update();
        composition.connected = initial == ConnectionStatus::Connected;
        (shell.status_changed)(initial);
    }
    let mut subscription = None;
    let mut demand = Demand::default();
    let mut view = None;
    restore(app, panels).await?;
    if shell.is_none() {
        console(sender.clone());
    }
    let mut retry_task = None;
    let mut generation = 0;
    loop {
        let now = Instant::now();
        let requested = composition.demand(panels.keys(), now);
        if demand != requested {
            demand = requested;
            view = None;
            subscription = if let Some(telemetry) =
                telemetry.as_ref().filter(|_| demand != Demand::default())
            {
                let reply = telemetry
                    .subscribe(demand)
                    .map_err(|error| anyhow::anyhow!("{error:?}"))?;
                Some(reply.await?)
            } else {
                None
            };
        }
        for (name, panel) in panels.iter() {
            let _ = panel.update(app, |hud, window, context| {
                let items = composition.items(name, now, view.as_deref(), window.viewport_size());
                if items != hud.0 {
                    hud.0 = items;
                    window.refresh();
                    context.notify();
                }
            });
        }
        let event = futures::select! {
            event = receiver.next().fuse() => {
                let Some(event) = event else { break };
                event
            },
            event = next_shell_event(shell).fuse() => {
                let Some(event) = event else { break };
                Event::Shell(event)
            },
            connection = next_status(&mut status).fuse() => {
                let connection = connection?;
                composition.connected = connection == ConnectionStatus::Connected;
                if let Some(shell) = shell.as_ref() {
                    (shell.status_changed)(connection);
                }
                continue;
            },
            current = next_situation(&mut situation).fuse() => {
                if let Some(shell) = shell.as_ref() {
                    (shell.situation_changed)(current?);
                }
                continue;
            },
            batch = next_batch(&mut subscription).fuse() => {
                if let Some(batch) = batch {
                    view = Some(batch.view);
                } else {
                    subscription = None;
                    view = None;
                }
                continue;
            },
        };
        let mode = match event {
            Event::Quit => {
                app.update(|app| app.quit());
                break;
            }
            Event::Timeout(epoch) if epoch != generation => continue,
            Event::Timeout(_) => Mode::Passive,
            Event::Input(mode) => mode,
            Event::Restore if shell.is_some() => composition.mode,
            Event::Restore => Mode::Passive,
            Event::Page(direction) => {
                composition.cycle(panels.keys(), direction, Instant::now());
                continue;
            }
            Event::Hide => {
                composition.hidden = !composition.hidden;
                continue;
            }
            Event::Shell(ShellEvent::Preferences(settings)) => {
                composition.apply_preferences(&settings);
                continue;
            }
            Event::Shell(ShellEvent::ScreensChanged) => continue,
            Event::Shell(ShellEvent::Mode(mode)) => match mode {
                HudMode::Normal => Mode::Passive,
                HudMode::Drag => Mode::Move,
                HudMode::Interact => Mode::Interact,
            },
        };
        composition.mode = mode;
        generation += 1;
        let mut missing = Vec::new();
        for (name, panel) in panels.iter() {
            match panel.update(app, |_, window, _| input(overlay::handle(window)?, mode)) {
                Ok(result) => result?,
                Err(_) => missing.push(name.clone()),
            }
        }
        let recover = matches!(event, Event::Restore) || !missing.is_empty();
        for name in missing {
            panels.remove(&name);
        }
        println!("HUD {mode:?}");
        if recover {
            drop(retry_task.take());
            for attempt in 0..3 {
                app.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                match restore(app, panels).await {
                    Ok(()) => {
                        for panel in panels.values() {
                            panel.update(app, |_, window, _| {
                                input(overlay::handle(window)?, mode)
                            })??;
                        }
                        break;
                    }
                    Err(error) if attempt < 2 => eprintln!("Retrying HUD restore: {error}"),
                    Err(error) => {
                        eprintln!("HUD recovery deferred: {error}");
                        let retry = sender.clone();
                        retry_task = Some(app.spawn(async move |app| {
                            app.background_executor()
                                .timer(Duration::from_secs(2))
                                .await;
                            let _ = retry.unbounded_send(Event::Restore);
                        }));
                    }
                }
            }
        }
        if shell.is_none() && mode != Mode::Passive {
            let timeout = sender.clone();
            app.spawn(async move |app| {
                app.background_executor()
                    .timer(Duration::from_secs(5))
                    .await;
                let _ = timeout.unbounded_send(Event::Timeout(generation));
            })
            .detach();
        }
    }
    Ok(())
}

fn console(console: mpsc::UnboundedSender<Event>) {
    println!("HUD commands: passive, interact, move, restore, next, previous, hide, q");
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let event = match line.trim().trim_start_matches('\u{feff}') {
                "q" => Event::Quit,
                "restore" => Event::Restore,
                "next" => Event::Page(Direction::Next),
                "previous" => Event::Page(Direction::Previous),
                "hide" => Event::Hide,
                "passive" => Event::Input(Mode::Passive),
                "interact" => Event::Input(Mode::Interact),
                "move" => Event::Input(Mode::Move),
                _ => continue,
            };
            if console.unbounded_send(event).is_err() {
                break;
            }
        }
    });
}

async fn next_shell_event(shell: &mut Option<ShellHost>) -> Option<ShellEvent> {
    match shell {
        Some(shell) => shell.events.next().await,
        None => std::future::pending().await,
    }
}

async fn next_status(
    status: &mut Option<watch::Receiver<ConnectionStatus>>,
) -> Result<ConnectionStatus> {
    match status {
        Some(status) => {
            status.changed().await?;
            Ok(*status.borrow_and_update())
        }
        None => std::future::pending().await,
    }
}
async fn next_situation(
    situation: &mut Option<watch::Receiver<Option<SwitchObservation>>>,
) -> Result<Option<SwitchObservation>> {
    match situation {
        Some(situation) => {
            situation.changed().await?;
            Ok(situation.borrow_and_update().clone())
        }
        None => std::future::pending().await,
    }
}

async fn next_batch(subscription: &mut Option<Screen>) -> Option<Batch> {
    match subscription {
        Some(screen) => screen.next().await,
        None => std::future::pending().await,
    }
}

#[test]
fn negative_origin_is_physical_and_only_local_offsets_scale() {
    let display = Display {
        name: "DISPLAY2".into(),
        handle: 2,
        left: -1600,
        top: 100,
        width: 1600,
        height: 900,
        dpi: 120,
    };
    assert_eq!(display.logical_size(), (1280, 720));
    assert_eq!(display.local(-1475, 225), (100., 100.));
    assert_eq!(device_name(r"\\.\DISPLAY2"), "DISPLAY2");
}

#[cfg(test)]
fn test_screens() -> Result<Screens> {
    let settings = mt_app::profile::Settings::checked(serde_json::json!({
        "app":{}, "units":{"system":"metric"},"widgetTemplates":{},"activeLayoutId":"race",
        "layouts":[{"id":"race","name":"Race","createdAt":1,"monitors":[
            {"name":"DISPLAY2","bounds":{"x":-1280,"y":720,"width":1280,"height":720},
             "pages":[{"id":"first","name":""},{"id":"second","name":"B"}],"lastPageId":"second",
             "widgets":[{"id":"one","type":"standings","enabled":true,"pageId":"second",
                "frame":{"x":24,"y":12,"width":500,"height":300},"settings":{}}]},
            {"name":"DISPLAY3","kind":"remote","slug":"dash","bounds":{"x":0,"y":0,"width":800,"height":600},"widgets":[]}
        ]}]
    }))?;
    Screens::load(&settings).map_err(|error| anyhow::anyhow!("{error:?}"))
}

#[test]
fn reconnect_uses_local_frames_of_the_active_physical_page() -> Result<()> {
    let composition = Composition::new(Some(test_screens()?), false)?;
    let now = Instant::now();
    let viewport = gpui::size(gpui::px(1280.), gpui::px(720.));
    let (active, id) = composition.screen("DISPLAY2").context("Missing screen")?;
    let items = composition
        .registry
        .project(&active, &id, now, false)
        .prepare(Input::Preview(&composition.preview), &composition.catalog);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, "one");
    assert_eq!((items[0].frame.left, items[0].frame.top), (24., 12.));
    assert!((items[0].frame.width - 500.).abs() < 0.001);
    assert!(composition
        .items("DISPLAY1", now, None, viewport)
        .is_empty());
    assert!(composition
        .items("DISPLAY3", now, None, viewport)
        .is_empty());
    assert!(composition
        .items("DISPLAY2", now, None, viewport)
        .is_empty());
    Ok(())
}

#[test]
fn shell_hud_preferences_apply_to_live_and_offline_frames() -> Result<()> {
    use mt_telemetry::native::{Results, Row, Snapshot, Table};

    let mut composition = Composition::new(Some(test_screens()?), false)?;
    composition.fallback_preview = false;
    composition.connected = true;
    let now = Instant::now();
    let viewport = gpui::size(gpui::px(1280.), gpui::px(720.));
    let row = Row {
        entry: None,
        car: Arc::default(),
        live: serde_json::from_value(serde_json::json!({
            "carIdx": 8, "tireCompound": "Dry", "position": 3, "classPosition": 3,
            "livePosition": 2, "liveClassPosition": 2, "lap": 5, "startPosOverall": 4,
            "lastLapTime": 75.123, "bestLapTime": 74.982, "f2Time": 0.0, "estTime": 0.0,
            "trackSurface": "OnTrack", "isPlayer": true, "onPitRoad": false,
            "estimatedIrDeltaLive": 12, "estimatedIrDeltaOfficial": -8,
            "classEstLapTime": 75.0, "rawFlags": 0,
            "isRetired": false, "isFinished": false, "isTowed": false, "pitState": "none"
        }))?,
    };
    let mut view = View {
        computed: Some(Snapshot(Arc::new(Results {
            field: Some(Arc::new(Table {
                rows: vec![row],
                ..Table::default()
            })),
            ..Results::default()
        }))),
        ..View::default()
    };
    let mut preferences = ShellPreferences::default();
    let items = |composition: &Composition, view: &View| {
        composition.items("DISPLAY2", now, Some(view), viewport)
    };
    assert_eq!(items(&composition, &view).len(), 1);
    composition.connected = false;
    assert_eq!(items(&composition, &view).len(), 1);
    preferences.hud.hide_widgets_when_game_closed = true;
    composition.apply_preferences(&preferences);
    assert!(items(&composition, &view).is_empty());
    composition.mode = Mode::Interact;
    assert!(items(&composition, &view).is_empty());

    composition.connected = true;
    assert_eq!(items(&composition, &view).len(), 1);
    preferences.hud.hide_all_widgets = true;
    composition.apply_preferences(&preferences);
    assert!(items(&composition, &view).is_empty());
    assert_eq!(
        composition.demand(["DISPLAY2"].into_iter(), now),
        Demand::default()
    );

    view = View::default();
    composition.connected = false;
    composition.mode = Mode::Move;
    assert!(items(&composition, &view).is_empty());
    preferences.hud.hide_all_widgets = false;
    composition.apply_preferences(&preferences);
    assert_eq!(items(&composition, &view).len(), 1);
    composition.mode = Mode::Passive;
    assert!(items(&composition, &view).is_empty());
    Ok(())
}
