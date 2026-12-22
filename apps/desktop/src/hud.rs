use crate::{
    overlay, popup,
    standings::{self, Panel},
};
use anyhow::{ensure, Result};
use futures::{channel::mpsc, StreamExt};
use gpui::{prelude::*, AsyncApp, WindowHandle};
use mt_app::screens::{ScreenId, Screens};
use std::{cell::RefCell, collections::HashMap, time::Duration};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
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
    Quit,
}
thread_local! {
    static EVENTS: RefCell<Option<mpsc::UnboundedSender<Event>>> = const {RefCell::new(None)};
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

struct Hud {
    panels: Vec<Item>,
}
struct Item {
    view: gpui::Entity<Panel>,
    frame: Option<[f32; 4]>,
}
fn frames(screens: Option<&Screens>, name: &str) -> Vec<Option<[f32; 4]>> {
    let Some((screens, layout)) =
        screens.and_then(|screens| screens.active().map(|layout| (screens, layout)))
    else {
        return vec![None];
    };
    let id = ScreenId::new(&layout.id, name);
    if !screens.screen(&id).is_some_and(|monitor| !monitor.remote()) {
        return Vec::new();
    }
    screens
        .projection(&id, std::time::Instant::now())
        .unwrap_or_default()
        .into_iter()
        .filter(|widget| widget.r#type == "standings")
        .map(|widget| {
            let frame = &widget.frame;
            Some([
                frame.x as f32,
                frame.y as f32,
                frame.width as f32,
                frame.height as f32,
            ])
        })
        .collect()
}
impl Hud {
    fn new(app: &mut gpui::App, screens: Option<&Screens>, name: &str) -> Result<Self> {
        let mut panels = Vec::new();
        for frame in frames(screens, name) {
            let view = Panel::load("default", 0, 1.)?;
            panels.push(Item {
                view: app.new(|_| view),
                frame,
            });
        }
        Ok(Self { panels })
    }
}
impl Render for Hud {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        use gpui::{div, px};
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .children(self.panels.iter().map(|item| {
                let container = match item.frame {
                    Some([left, top, width, height]) => div()
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(width))
                        .h(px(height))
                        .overflow_hidden(),
                    None => div().size_full(),
                };
                container.child(item.view.clone())
            }))
    }
}

type Panels = HashMap<String, WindowHandle<Hud>>;
async fn restore(app: &mut AsyncApp, screens: Option<&Screens>, panels: &mut Panels) -> Result<()> {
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
            let view = app.update(|app| Hud::new(app, screens, &target.name))?;
            app.open_window(popup(display.as_ref()), move |_, app| app.new(|_| view))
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
pub async fn run(app: &mut AsyncApp, screens: Option<Screens>) -> Result<()> {
    app.update(|app| standings::load_fonts(app))?;
    let (sender, mut receiver) = mpsc::unbounded();
    EVENTS.with_borrow_mut(|events| *events = Some(sender.clone()));
    let mut panels = Panels::new();
    restore(app, screens.as_ref(), &mut panels).await?;
    println!("HUD commands: passive, interact, move, restore, q");
    let console = sender.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let event = match line.trim() {
                "q" => Event::Quit,
                "restore" => Event::Restore,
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
    let mut retry_task = None;
    let mut generation = 0;
    while let Some(event) = receiver.next().await {
        let mode = match event {
            Event::Quit => {
                app.update(|app| app.quit());
                break;
            }
            Event::Timeout(epoch) if epoch != generation => continue,
            Event::Timeout(_) => Mode::Passive,
            Event::Input(mode) => mode,
            Event::Restore => Mode::Passive,
        };
        generation += 1;
        let mut missing = Vec::new();
        for (name, panel) in &panels {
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
                match restore(app, screens.as_ref(), &mut panels).await {
                    Ok(()) => break,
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
        if mode != Mode::Passive {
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

#[test]
fn reconnect_uses_local_frames_of_the_active_physical_page() -> Result<()> {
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
    let screens = Screens::load(&settings).map_err(|error| anyhow::anyhow!("{error:?}"))?;
    let expected = vec![Some([24., 12., 500., 300.])];
    assert_eq!(frames(Some(&screens), "DISPLAY2"), expected);
    assert!(frames(Some(&screens), "DISPLAY1").is_empty());
    assert!(frames(Some(&screens), "DISPLAY3").is_empty());
    assert_eq!(frames(Some(&screens), "DISPLAY2"), expected);
    Ok(())
}
