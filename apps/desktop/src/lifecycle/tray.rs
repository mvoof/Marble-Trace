use super::Event;
use anyhow::Result;
use futures::channel::mpsc::UnboundedSender;
use image::{load_from_memory_with_format, ImageFormat};
use mt_design::Catalog;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub struct Tray {
    icon: Option<TrayIcon>,
    show: MenuItem,
    exit: MenuItem,
    menu: Menu,
}

const SHOW: &str = "marble-trace-show";
const EXIT: &str = "marble-trace-exit";

impl Tray {
    pub fn new(catalog: &Catalog, events: UnboundedSender<Event>) -> Result<Self> {
        let show = MenuItem::with_id(SHOW, catalog.text("shell.trayShow"), true, None);
        let exit = MenuItem::with_id(EXIT, catalog.text("shell.trayExit"), true, None);
        let menu = Menu::with_items(&[&show, &exit])?;

        let clicks = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = clicks.unbounded_send(Event::Show);
            }
        }));
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = match event.id().as_ref() {
                SHOW => Event::Show,
                EXIT => Event::AskExit,
                _ => return,
            };
            let _ = events.unbounded_send(action);
        }));

        Ok(Self {
            icon: None,
            show,
            exit,
            menu,
        })
    }

    pub fn localize(&self, catalog: &Catalog) {
        self.show.set_text(catalog.text("shell.trayShow"));
        self.exit.set_text(catalog.text("shell.trayExit"));
    }

    pub fn show(&mut self) -> Result<()> {
        if self.icon.is_none() {
            let image = load_from_memory_with_format(
                include_bytes!("../../../../src-tauri/icons/32x32.png"),
                ImageFormat::Png,
            )?
            .into_rgba8();
            let (width, height) = image.dimensions();
            let icon = Icon::from_rgba(image.into_raw(), width, height)?;
            self.icon = Some(
                TrayIconBuilder::new()
                    .with_tooltip("Marble Trace")
                    .with_menu(Box::new(self.menu.clone()))
                    .with_menu_on_left_click(false)
                    .with_icon(icon)
                    .build()?,
            );
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        self.icon = None;
    }
}
