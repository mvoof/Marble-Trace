use std::{cell::RefCell, rc::Rc, sync::Arc, time::Instant};

use futures::channel::mpsc;
use gpui::{AsyncApp, Entity, WindowHandle};
use mt_app::{
    bindings::{imported_widget_types, Bindings, Command},
    screens::{Screens, HOLD_DELAY},
    telemetry::ConnectionStatus,
};
use mt_hotkeys::assignments::ActionEdge;
use mt_input::{InputHost, InputRuntime, INPUT_DEVICES_EVENT};
use mt_model::{
    app::{
        hotkeys::{Binding, HotkeyEffect},
        input::InputButtonEvent,
    },
    contract::event_sink::EventSink,
};
use mt_platform_win::keyboard::{self, Keyboard};
use windows::Win32::Foundation::HWND;

use super::{update_profile, Event, HudSender, ProfileCore};
use crate::{
    hud::{SharedScreens, ShellEvent},
    shell::{BindingsPage, Shell},
};

pub enum InputEvent {
    Keyboard(keyboard::Event),
    Device(InputButtonEvent),
    Baseline(InputButtonEvent),
    Disconnect(String),
    DevicesChanged,
    Refresh,
    Edit(crate::shell::BindingEdit),
}

struct DeviceEvents(mpsc::UnboundedSender<Event>);

impl EventSink for DeviceEvents {
    fn emit_json(&self, event: &str, _: String) -> Result<(), String> {
        if event == INPUT_DEVICES_EVENT {
            let _ = self
                .0
                .unbounded_send(Event::Bindings(InputEvent::DevicesChanged));
        }
        Ok(())
    }

    fn emit_json_to(&self, _: &str, event: &str, payload: String) -> Result<(), String> {
        self.emit_json(event, payload)
    }
}

pub struct NativeBindings {
    model: Rc<RefCell<Bindings>>,
    page: Entity<BindingsPage>,
    core: Rc<RefCell<ProfileCore>>,
    screens: Option<SharedScreens>,
    hud: HudSender,
    events: mpsc::UnboundedSender<Event>,
    window: WindowHandle<Shell>,
    keyboard: Option<Keyboard>,
    input: InputRuntime,
    widget_types: Vec<String>,
    connected: bool,
}

pub struct TargetWindow {
    pub hwnd: HWND,
    pub window: WindowHandle<Shell>,
    pub page: Entity<BindingsPage>,
}

impl NativeBindings {
    pub fn new(
        core: Rc<RefCell<ProfileCore>>,
        screens: Option<SharedScreens>,
        hud: HudSender,
        TargetWindow { hwnd, window, page }: TargetWindow,
        events: mpsc::UnboundedSender<Event>,
        app: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        let model = app.update(|cx| page.read(cx).model.clone());
        let keys = events.clone();
        let keyboard = match Keyboard::attach(hwnd, move |event| {
            let _ = keys.unbounded_send(Event::Bindings(InputEvent::Keyboard(event)));
        }) {
            Ok(keys) => Some(keys),
            Err(error) => {
                let _ = events.unbounded_send(Event::Error(error.to_string()));
                None
            }
        };
        let buttons = events.clone();
        let disconnect = events.clone();
        let baseline = events.clone();
        let address = hwnd.0 as usize;
        let input = InputRuntime::start_observed(
            InputHost {
                sink: Arc::new(DeviceEvents(events.clone())),
                window: Box::new(move || Some(address as _)),
                on_edge: Box::new(move |edge| {
                    let _ =
                        buttons.unbounded_send(Event::Bindings(InputEvent::Device(edge.clone())));
                }),
                on_disconnect: Box::new(move |id| {
                    let _ = disconnect
                        .unbounded_send(Event::Bindings(InputEvent::Disconnect(id.into())));
                }),
            },
            Box::new(move |edge| {
                let _ =
                    baseline.unbounded_send(Event::Bindings(InputEvent::Baseline(edge.clone())));
            }),
        );

        let registry =
            mt_widgets::Registry::built_in().map_err(|error| anyhow::anyhow!("{error:?}"))?;
        let mut widget_types = registry
            .manifests()
            .map(|manifest| manifest.kind.to_string())
            .collect::<Vec<_>>();
        let imported = imported_widget_types()?;
        for kind in imported {
            if !widget_types.contains(&kind) {
                widget_types.push(kind);
            }
        }

        let mut runtime = Self {
            model,
            page,
            core,
            screens,
            hud,
            events,
            window,
            keyboard,
            input,
            widget_types,
            connected: false,
        };
        runtime.handle(InputEvent::Refresh, app)?;
        Ok(runtime)
    }

    pub fn set_connection(
        &mut self,
        status: ConnectionStatus,
        app: &mut AsyncApp,
    ) -> anyhow::Result<()> {
        let connected = status == ConnectionStatus::Connected;
        if self.connected && !connected {
            let released = self.model.borrow_mut().lost_connection();
            self.run(released, None, app)?;
        }
        self.connected = connected;
        Ok(())
    }

    pub fn handle(&mut self, event: InputEvent, app: &mut AsyncApp) -> anyhow::Result<()> {
        use crate::shell::BindingEdit as Edit;

        let mut save = false;
        let mut configure = false;
        let actions = match event {
            InputEvent::Refresh => {
                let screens = self.screens.as_ref().map(|screens| screens.borrow());
                configure = true;
                self.model.borrow_mut().refresh(
                    screens.as_deref().map_or(&[], Screens::layouts),
                    &self.widget_types,
                )
            }
            InputEvent::DevicesChanged => {
                save = true;
                configure = true;
                self.model
                    .borrow_mut()
                    .observe_devices(self.input.identities())
            }
            InputEvent::Device(edge) => return self.edge(device_binding(&edge), edge.pressed, app),
            InputEvent::Baseline(edge) => {
                self.model.borrow_mut().seed_down(device_binding(&edge));
                return Ok(());
            }
            InputEvent::Disconnect(id) => self.model.borrow_mut().disconnect(&id),
            InputEvent::Keyboard(keyboard::Event::Edge(accelerator, pressed)) => {
                return self.edge(Binding::Keyboard { accelerator }, pressed, app);
            }
            InputEvent::Keyboard(keyboard::Event::RegistrationErrors(errors)) => {
                self.page
                    .update(app, |page, cx| page.registration_errors(errors, cx));
                return Ok(());
            }
            InputEvent::Keyboard(keyboard::Event::Cancel) => {
                self.page.update(app, |page, cx| page.cancel(cx));
                return Ok(());
            }
            InputEvent::Edit(Edit::Capture(capture)) => {
                configure = true;
                if let Some(keys) = &self.keyboard {
                    keys.capture(capture);
                }
                self.model.borrow_mut().set_capture(capture)
            }
            InputEvent::Edit(Edit::Add(id, binding)) => {
                configure = true;
                save = true;
                self.model.borrow_mut().add(&id, binding)
            }
            InputEvent::Edit(Edit::Remove(id, binding)) => {
                configure = true;
                save = true;
                self.model.borrow_mut().remove(&id, &binding)
            }
            InputEvent::Edit(Edit::Reset) => {
                configure = true;
                save = true;
                self.model.borrow_mut().reset()
            }
        };
        if configure {
            let model = self.model.borrow();
            if let Some(keys) = self.keyboard.as_ref() {
                keys.configure(model.keyboards());
            }
        }
        self.update_device_polling();
        if save {
            let model = self.model.borrow();
            if let Err(error) = update_profile(&self.core, |current| model.persist(current)) {
                self.window
                    .update(app, |shell, _, cx| shell.notify_error(error, cx))?;
            }
        }
        self.page.update(app, |_, cx| cx.notify());
        self.run(actions, None, app)
    }

    fn update_device_polling(&self) {
        self.input
            .set_polling_enabled(self.model.borrow().device_polling_required());
    }

    fn edge(&mut self, binding: Binding, pressed: bool, app: &mut AsyncApp) -> anyhow::Result<()> {
        let result = {
            let screens = self.screens.as_ref().map(|screens| screens.borrow());
            self.model.borrow_mut().edge(
                binding.clone(),
                pressed,
                screens.as_deref(),
                self.connected,
                Instant::now(),
            )
        };
        self.update_device_polling();
        if let Some(binding) = result.captured {
            let page = self.page.clone();
            self.window.update(app, |shell, window, cx| {
                page.update(cx, |page, cx| {
                    page.captured(binding, shell.shows_bindings(), window, cx)
                });
            })?;
        }
        self.run(result.actions, Some(&binding), app)
    }

    fn run(
        &mut self,
        actions: Vec<ActionEdge>,
        source: Option<&Binding>,
        app: &mut AsyncApp,
    ) -> anyhow::Result<()> {
        for edge in actions {
            let now = Instant::now();
            let mut next = self
                .screens
                .as_ref()
                .map(|screens| screens.borrow().clone());
            let command = self.model.borrow().apply(&edge, next.as_mut(), now);
            match command {
                Some(Command::HideAll) => self
                    .window
                    .update(app, |shell, _, cx| shell.hotkey_hide(cx))?,
                Some(Command::ScreensChanged | Command::HeldPage) => {
                    let Some((screens, next)) = self.screens.as_ref().zip(next) else {
                        continue;
                    };
                    if matches!(command, Some(Command::ScreensChanged)) {
                        if let Err(error) =
                            update_profile(&self.core, |current| next.settings(current))
                        {
                            self.window
                                .update(app, |shell, _, cx| shell.notify_error(error, cx))?;
                            continue;
                        }
                    }
                    *screens.borrow_mut() = next;
                    let _ = self.hud.unbounded_send(ShellEvent::ScreensChanged);
                    let _ = self.events.unbounded_send(Event::ScreensChanged);
                    if matches!(command, Some(Command::HeldPage)) {
                        let hud = self.hud.clone();
                        app.spawn(async move |app| {
                            app.background_executor()
                                .timer(HOLD_DELAY.saturating_sub(now.elapsed()))
                                .await;
                            let _ = hud.unbounded_send(ShellEvent::ScreensChanged);
                        })
                        .detach();
                    }
                }
                Some(Command::NoPagingTarget) => self
                    .window
                    .update(app, |shell, _, cx| shell.hotkey_no_pages(cx))?,
                Some(Command::Dispatch(HotkeyEffect::ToggleDragMode, true)) => {
                    self.window
                        .update(app, |shell, _, cx| shell.hotkey_drag(cx))?;
                }
                Some(Command::Dispatch(HotkeyEffect::InteractMode, pressed)) => {
                    self.window.update(app, |shell, _, cx| {
                        shell.hotkey_interact(pressed, source, cx)
                    })?;
                }
                Some(Command::Unsupported(id)) => self
                    .window
                    .update(app, |shell, _, cx| shell.hotkey_unsupported(&id, cx))?,
                Some(Command::Dispatch(..)) | None => {}
            }
        }
        let held = self.model.borrow().interaction_hold_source().cloned();
        if let Some(held) = held {
            self.window
                .update(app, |shell, _, cx| shell.sync_interaction_hold(&held, cx))?;
        }

        Ok(())
    }
}

fn device_binding(edge: &InputButtonEvent) -> Binding {
    Binding::Device {
        device_id: edge.device_id.clone(),
        button: edge.button,
    }
}
