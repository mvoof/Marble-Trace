mod bindings;
mod placement;
mod tray;

use crate::{
    hud, overlay,
    shell::{catalog_for, BindingsPage, HudMode, Section, Shell, ShellCallbacks, SimStatus},
    standings, widgets,
};
use anyhow::{anyhow, Context as _, Result};
use futures::{channel::mpsc, StreamExt};
use gpui::{
    prelude::*, px, size, AsyncApp, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions,
};
use mt_app::{
    profile::{Profile, Settings},
    screens::Screens,
    shell::ShellPreferences,
    telemetry::{ConnectionStatus, SwitchObservation},
    Core,
};
use placement::Placement;
use std::{
    cell::{Cell, RefCell},
    future::ready,
    io,
    path::PathBuf,
    process::ExitCode,
    rc::Rc,
    sync::OnceLock,
};
use tray::Tray;

enum Event {
    AskExit,
    Bindings(bindings::InputEvent),
    Error(String),
    Exit,
    HideToTray,
    Localize(ShellPreferences),
    ResetMode,
    ScreensChanged,
    Show,
    SimStatus(ConnectionStatus),
    Situation(Option<SwitchObservation>),
}

pub fn run(directory: PathBuf) -> Result<ExitCode> {
    let profile = Profile::open(&directory)?;
    let (preferences, screens, profile_error) = match profile.settings() {
        Ok(settings) => match Screens::load(settings) {
            Ok(screens) => (
                ShellPreferences::read(settings),
                Some(Rc::new(RefCell::new(screens))),
                None,
            ),
            Err(error) => (
                ShellPreferences::read(settings),
                None,
                Some(format!("{error:?}")),
            ),
        },
        Err(error) => (ShellPreferences::default(), None, Some(error.to_string())),
    };
    let core = Rc::new(RefCell::new(ProfileCore::start(profile, Profile::close)?));
    let interrupt = core
        .borrow()
        .spawn("Ctrl+C", async {
            tokio::signal::ctrl_c()
                .await
                .map_err(|error| error.to_string())
        })
        .map_err(|_| anyhow!("Application stopped during startup"))?;

    static FAILURE: OnceLock<anyhow::Error> = OnceLock::new();
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |app| {
            let shutdown = core.clone();
            let hud_task = Rc::new(RefCell::new(None));
            let stop_hud = hud_task.clone();
            app.on_app_quit(move |_| {
                drop(stop_hud.borrow_mut().take());
                if let Err(error) = shutdown.borrow_mut().shutdown() {
                    let _ = FAILURE.set(error.into());
                }
                ready(())
            })
            .detach();
            app.spawn(async move |app| match interrupt.await {
                Ok(mt_app::Event::Finished(_)) => app.update(|app| app.quit()),
                Ok(mt_app::Event::Failed(name, message)) => eprintln!("{name}: {message}"),
                Err(_) => {}
            })
            .detach();
            let console = crate::console_quit();
            app.spawn(async move |app| {
                if console.await.is_ok() {
                    app.update(|app| app.quit());
                }
            })
            .detach();
            app.spawn(async move |app| {
                let (send_hud, receive_hud) = mpsc::unbounded();
                let (events, receiver) = mpsc::unbounded();
                let hud_errors = events.clone();
                let statuses = events.clone();
                let situations = events.clone();
                let hud_screens = screens.clone();
                let hud_mutate = screens.as_ref().map(|screens| {
                    screens_owner(
                        screens.clone(),
                        core.clone(),
                        send_hud.clone(),
                        events.clone(),
                    )
                });
                let editor_events = events.clone();
                *hud_task.borrow_mut() = Some(app.spawn(async move |app| {
                    if let Err(error) = hud::run_shell(
                        app,
                        hud_screens.zip(hud_mutate),
                        &preferences,
                        receive_hud,
                        move || {
                            let _ = editor_events.unbounded_send(Event::ResetMode);
                        },
                        move |status| {
                            let _ = statuses.unbounded_send(Event::SimStatus(status));
                        },
                        move |situation| {
                            let _ = situations.unbounded_send(Event::Situation(situation));
                        },
                    )
                    .await
                    {
                        eprintln!("HUD: {error:#}");
                        let _ = hud_errors.unbounded_send(Event::Error(format!("{error:#}")));
                    }
                }));
                if let Err(error) = open(
                    app,
                    directory,
                    core,
                    ShellStartup {
                        preferences,
                        profile_error,
                        screens,
                    },
                    send_hud,
                    (events, receiver),
                )
                .await
                {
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

type ProfileCore = Core<Profile, fn(Profile) -> io::Result<()>>;
type HudSender = mpsc::UnboundedSender<hud::ShellEvent>;
type WindowEvents = (mpsc::UnboundedSender<Event>, mpsc::UnboundedReceiver<Event>);

struct ShellStartup {
    preferences: ShellPreferences,
    profile_error: Option<String>,
    screens: Option<hud::SharedScreens>,
}

async fn open(
    app: &mut AsyncApp,
    directory: PathBuf,
    core: Rc<RefCell<ProfileCore>>,
    ShellStartup {
        preferences,
        profile_error,
        screens,
    }: ShellStartup,
    hud: HudSender,
    (events, mut receive): WindowEvents,
) -> Result<()> {
    app.update(|app| {
        mt_ui::input::init(app);
        Shell::load_fonts(app)?;
        standings::load_fonts(app)
    })?;
    let mut tray = Tray::new(&catalog_for(&preferences), events.clone())?;
    let mutate = screens
        .as_ref()
        .map(|screens| screens_owner(screens.clone(), core.clone(), hud.clone(), events.clone()));
    let widgets = screens
        .clone()
        .zip(mutate.clone())
        .map(|(screens, mutate)| widget_page(screens, core.clone(), mutate))
        .transpose()?;
    let layouts = widgets
        .as_ref()
        .map(|widgets| widgets.layouts(directory.clone()));
    let current = Cell::new(preferences);
    let callbacks = {
        let saved = core.clone();
        let changes = events.clone();
        let update_hud = hud.clone();
        let mode = hud.clone();
        let exit = events.clone();
        let hide = events.clone();
        ShellCallbacks {
            save: Rc::new(move |settings: ShellPreferences, _| {
                let result = saved
                    .borrow_mut()
                    .command(|profile| settings.persist(profile));
                match result {
                    Ok(Ok(())) => {
                        let previous = current.replace(settings);
                        if previous.hud != settings.hud || previous.language != settings.language {
                            let _ =
                                update_hud.unbounded_send(hud::ShellEvent::Preferences(settings));
                        }
                        if previous.language != settings.language {
                            let _ = changes.unbounded_send(Event::Localize(settings));
                        }
                    }
                    Ok(Err(error)) => {
                        let _ = changes.unbounded_send(Event::Error(error.to_string()));
                    }
                    Err(_) => {}
                }
            }),
            exit: Rc::new(move |_| {
                let _ = exit.unbounded_send(Event::Exit);
            }),
            hide_to_tray: Rc::new(move |_| {
                let _ = hide.unbounded_send(Event::HideToTray);
            }),
            mode: Rc::new(move |value: HudMode, exit, _| {
                let _ = mode.unbounded_send(hud::ShellEvent::Mode(value, exit));
            }),
        }
    };
    let minimized = preferences.start_minimized;
    let close = events.clone();
    let bounds = app.update(|cx| Bounds::centered(None, size(px(1280.), px(800.)), cx));
    let layouts_entity = Rc::new(RefCell::new(None));
    let layout_page = layouts_entity.clone();
    let bindings_page = Rc::new(RefCell::new(None));
    let page_slot = bindings_page.clone();
    let page_events = events.clone();
    let window_screens = screens.clone();
    let model = core
        .borrow_mut()
        .command(|profile| {
            mt_app::bindings::Bindings::new(
                profile.settings().ok(),
                mt_platform_win::keyboard::canonical,
            )
        })
        .map_err(|_| anyhow!("Profile stopped"))?;
    let window = app
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(800.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Marble Trace".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                show: false,
                focus: false,
                ..Default::default()
            },
            move |window, cx| {
                let shell = cx.new(|cx| {
                    let mut shell = Shell::new(preferences, callbacks, window, cx);
                    let page = cx.new(|cx| {
                        BindingsPage::new(
                            Rc::new(RefCell::new(model)),
                            window_screens,
                            catalog_for(&preferences).language(),
                            move |edit| {
                                let _ = page_events.unbounded_send(Event::Bindings(
                                    bindings::InputEvent::Edit(edit),
                                ));
                            },
                            window,
                            cx,
                        )
                    });
                    *page_slot.borrow_mut() = Some(page.clone());
                    shell.attach_bindings(page.clone(), cx);
                    let shell_owner = cx.weak_entity();
                    let summary: mt_widget_settings_ui::BindingSummary =
                        Rc::new(move |kind, window, cx| {
                            let owner = shell_owner.clone();
                            let widget = kind.to_owned();
                            page.update(cx, |page, cx| {
                                page.summary(kind, window, cx, move |window, cx| {
                                    let widget = widget.clone();
                                    let _ = owner.update(cx, |shell, cx| {
                                        shell.show_widget_bindings(widget, window, cx)
                                    });
                                })
                            })
                        });
                    if let Some(widgets) = widgets {
                        let page = cx.new(|_| widgets.with_bindings(summary.clone()));
                        shell.attach_section(
                            Section::Widgets,
                            move |catalog, _, cx| {
                                page.update(cx, |page, cx| page.localize(catalog.language(), cx));
                                page.clone().into_any_element()
                            },
                            cx,
                        );
                    }
                    if let Some(layouts) = layouts {
                        let page =
                            cx.new(|cx| layouts.with_bindings(summary).attach_window(window, cx));
                        *layout_page.borrow_mut() = Some(page.downgrade());
                        let leave = page.clone();
                        shell.on_section_exit(Section::Layouts, move |window, cx| {
                            leave.update(cx, |page, cx| page.leave(window, cx));
                        });
                        shell.attach_section(
                            Section::Layouts,
                            move |catalog, _, cx| {
                                page.update(cx, |page, cx| page.localize(catalog.language(), cx));
                                page.clone().into_any_element()
                            },
                            cx,
                        );
                    }
                    shell.focus(window, cx);
                    if let Some(error) = profile_error {
                        shell.notify_error(error, cx);
                    }
                    shell
                });
                window.on_window_should_close(cx, move |_, _| {
                    let _ = close.unbounded_send(Event::AskExit);
                    false
                });
                shell
            },
        )
        .await?;
    let hwnd = window.update(app, |_, window, _| overlay::handle(window))??;
    placement::watch_minimize(hwnd, events.clone())?;
    let page = bindings_page.borrow_mut().take().context("Bindings page")?;
    let mut bindings = bindings::NativeBindings::new(
        core.clone(),
        screens,
        hud.clone(),
        bindings::TargetWindow { hwnd, window, page },
        events,
        app,
    )?;
    hud::set_host_window(hwnd);
    match Placement::load(&directory).and_then(|state| {
        state
            .map(|saved| saved.restore(hwnd, minimized))
            .transpose()
    }) {
        Ok(Some(true)) => {}
        Ok(_) => placement::show(hwnd, minimized),
        Err(error) => {
            eprintln!("Restore window position: {error:#}");
            placement::show(hwnd, minimized);
        }
    }

    let hidden_position = Rc::new(Cell::new(None::<Placement>));
    let shutdown_position = hidden_position.clone();
    app.update(|app| {
        app.on_app_quit(move |_| {
            let result = match shutdown_position.get() {
                Some(saved) => Ok(saved),
                None => Placement::capture(hwnd),
            }
            .and_then(|saved| saved.save(&directory));
            if let Err(error) = result {
                eprintln!("Save window position: {error:#}");
            }
            ready(())
        })
        .detach();
    });
    while let Some(event) = receive.next().await {
        match event {
            Event::Bindings(event) => bindings.handle(event, app)?,
            Event::AskExit => {
                placement::activate(hwnd);
                hidden_position.set(None);
                tray.hide();
                let _ = hud.unbounded_send(hud::ShellEvent::Mode(HudMode::Normal, None));
                window.update(app, |shell, _, cx| {
                    shell.reset_mode(cx);
                    shell.request_exit(cx);
                })?;
            }
            Event::Error(message) => {
                window.update(app, |shell, _, cx| shell.notify_error(message, cx))?;
            }
            Event::Exit => {
                let flush = core
                    .borrow_mut()
                    .command(|profile| profile.flush())
                    .map_err(|_| anyhow!("Profile stopped"))?;
                if let Err(error) = flush {
                    window.update(app, |shell, _, cx| {
                        shell.notify_error(error.to_string(), cx)
                    })?;
                } else {
                    app.update(|app| app.quit());
                    break;
                }
            }
            Event::HideToTray => {
                let result = Placement::capture(hwnd).and_then(|saved| {
                    tray.show().context("Show tray icon")?;
                    hidden_position.set(Some(saved));
                    placement::hide(hwnd);
                    let _ = hud.unbounded_send(hud::ShellEvent::Mode(HudMode::Normal, None));
                    Ok(())
                });
                match result {
                    Ok(()) => window.update(app, |shell, _, cx| {
                        shell.reset_mode(cx);
                        shell.cancel_binding_capture(cx);
                    })?,
                    Err(error) => {
                        window.update(app, |shell, _, cx| {
                            shell.notify_error(error.to_string(), cx)
                        })?;
                    }
                }
            }
            Event::ResetMode => {
                let _ = hud.unbounded_send(hud::ShellEvent::Mode(HudMode::Normal, None));
                window.update(app, |shell, _, cx| shell.reset_mode(cx))?;
            }
            Event::ScreensChanged => {
                if let Some(page) = layouts_entity.borrow().as_ref() {
                    let _ = page.update(app, |_, cx| cx.notify());
                }
            }
            Event::Localize(settings) => tray.localize(&catalog_for(&settings)),
            Event::Show => {
                placement::activate(hwnd);
                hidden_position.set(None);
                tray.hide();
            }
            Event::Situation(situation) => {
                if let Some(update) = &mutate {
                    let result = update(Box::new(move |screens| {
                        if let Some(observation) = situation {
                            screens.set_live_switch_cars(observation.cars);
                            screens.observe_situation(Some(observation.situation));
                        } else {
                            screens.set_live_switch_cars(Vec::new());
                            screens.observe_situation(None);
                        }
                        Ok(())
                    }));
                    window.update(app, |shell, _, cx| {
                        if let Err(error) = result {
                            shell.notify_error(error, cx);
                        }
                        if let Some(page) = layouts_entity.borrow().as_ref() {
                            let _ = page.update(cx, |_, cx| cx.notify());
                        }
                    })?;
                }
            }
            Event::SimStatus(status) => {
                bindings.set_connection(status, app)?;
                let status = match status {
                    ConnectionStatus::Idle => SimStatus::Idle,
                    ConnectionStatus::Waiting => SimStatus::Waiting,
                    ConnectionStatus::Connected => SimStatus::Connected,
                };
                window.update(app, |shell, _, cx| shell.set_sim_status(status, cx))?;
            }
        }
    }

    Ok(())
}

fn widget_page(
    screens: hud::SharedScreens,
    core: Rc<RefCell<ProfileCore>>,
    mutate: widgets::Mutate,
) -> Result<widgets::Widgets> {
    let preferences = core
        .borrow_mut()
        .command(|profile| {
            profile
                .settings()
                .ok()
                .map_or_else(widgets::ViewPreferences::default, |settings| {
                    let app = &settings.value()["app"];
                    widgets::ViewPreferences {
                        alphabetical: app["widgetMenuSort"] == "az",
                        preview_left: app["widgetPreviewPosition"] == "left",
                    }
                })
        })
        .map_err(|_| anyhow!("Application stopped"))?;
    let save: widgets::Save = Rc::new(move |preferences| {
        update_profile(&core, |current| {
            let mut next = current.value().clone();
            next["app"]["widgetMenuSort"] = if preferences.alphabetical {
                "az"
            } else {
                "tier"
            }
            .into();
            next["app"]["widgetPreviewPosition"] = if preferences.preview_left {
                "left"
            } else {
                "top"
            }
            .into();
            Settings::checked(next)
        })
    });
    widgets::Widgets::new(screens, mutate, save, preferences)
}

fn screens_owner(
    screens: hud::SharedScreens,
    core: Rc<RefCell<ProfileCore>>,
    hud: HudSender,
    events: mpsc::UnboundedSender<Event>,
) -> widgets::Mutate {
    Rc::new(move |action| {
        let mut next = screens.borrow().clone();
        action(&mut next).map_err(|error| format!("{error:?}"))?;
        update_profile(&core, |current| next.settings(current))?;
        *screens.borrow_mut() = next;
        let _ = hud.unbounded_send(hud::ShellEvent::ScreensChanged);
        let _ = events.unbounded_send(Event::Bindings(bindings::InputEvent::Refresh));
        let _ = events.unbounded_send(Event::ScreensChanged);
        Ok(())
    })
}

fn update_profile(
    core: &RefCell<ProfileCore>,
    update: impl FnOnce(&Settings) -> io::Result<Settings>,
) -> Result<(), String> {
    core.borrow_mut()
        .command(|profile| {
            let current = profile.settings().map_err(ToString::to_string)?;
            let next = update(current).map_err(|error| error.to_string())?;
            if next.value() == current.value() {
                return Ok(());
            }
            profile.update(next).map_err(|error| error.to_string())
        })
        .map_err(|_| String::from("Application stopped"))?
}
