//! Widgets density prototype. Only the Standings fragment is interactive.
use crate::{disc, standings::Panel};
use anyhow::Result;
use gpui::{prelude::*, *};
use std::borrow::Cow;

use mt_design::{theme::*, Catalog, Language};
use mt_ui::{
    color::{Choice, ColorPicker},
    control, digits,
    input::{field, init, number_field, InputEvent, InputState},
    label, line, menu, swatch, switch, table, table_row,
};
const COLUMNS: [&str; 16] = [
    "common.showPosition",
    "standings.showCarNumber",
    "standings.showPosChange",
    "common.showCountryFlag",
    "common.showDriverName",
    "common.showLicBadge",
    "common.showIRating",
    "standings.showIrChange",
    "standings.showLapsCompleted",
    "standings.showGap",
    "standings.showInterval",
    "standings.showLastLap",
    "standings.showLapDelta",
    "standings.showBestLap",
    "standings.showBrand",
    "standings.showTire",
];
const MIN_PERCENT: u16 = 50;
const MAX_PERCENT: u16 = 200;
const SCALES: [u16; 5] = [75, 90, 100, 110, 125];
const SCALE: usize = COLUMNS.len() + 1;
const LANGUAGE: usize = SCALE + 1;
const NAME: usize = LANGUAGE + 1;
const COLOR: usize = NAME + 1;
const PERCENT: usize = COLOR + 1;
struct Settings {
    hud: WindowHandle<Panel>,
    hidden: [bool; 16],
    headers: bool,
    zoom: f32,
    catalog: Catalog,
    name: Entity<InputState>,
    percent: Entity<InputState>,
    color: u32,
    picker: Option<Entity<ColorPicker>>,
    menu: Option<usize>,
    focus: Vec<FocusHandle>,
    scroll: ScrollHandle,
}

pub async fn open(app: &mut AsyncApp, hud: WindowHandle<Panel>, zoom: f32) -> Result<()> {
    app.update(|app| {
        init(app);
        app.text_system().add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/exo2.ttf")),
            Cow::Borrowed(include_bytes!(
                "../../../public/fonts/NotoSansSC-Regular.otf"
            )),
            Cow::Borrowed(include_bytes!("../assets/jetbrains-mono400.ttf")),
        ])
    })?;
    app.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(36.), px(64.)),
                size(px(960.), px(600.)),
            ))),
            window_min_size: Some(size(px(620.), px(360.))),
            ..Default::default()
        },
        move |window, app| {
            window.set_window_title("Marble Trace · Widgets");
            app.new(|context| {
                let mut focus: Vec<_> = (0..=PERCENT).map(|_| context.focus_handle()).collect();
                let name = context.new(|cx| InputState::new(window, cx).default_value("Standings"));
                focus[NAME] = name.focus_handle(context);
                let percent = context.new(|cx| {
                    InputState::new(window, cx)
                        .default_value(format!("{:.0}", zoom * 100.))
                        .min(f64::from(MIN_PERCENT))
                        .max(f64::from(MAX_PERCENT))
                        .step(1.)
                });
                focus[PERCENT] = percent.focus_handle(context);
                context
                    .subscribe_in(
                        &percent,
                        window,
                        |view: &mut Settings, field, event, window, cx| {
                            if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                                return;
                            }
                            if let Ok(value) = field.read(cx).value().parse::<u16>() {
                                let zoom = f32::from(value.clamp(MIN_PERCENT, MAX_PERCENT)) / 100.;
                                if zoom != view.zoom {
                                    view.zoom = zoom;
                                    view.update_hud(cx);
                                }
                            }
                            view.sync_percent(window, cx);
                        },
                    )
                    .detach();
                window.focus(&focus[0], context);
                Settings {
                    hud,
                    hidden: [false; 16],
                    headers: true,
                    zoom,
                    catalog: Catalog::new(Language::En),
                    color: 0x4ade80,
                    picker: None,
                    name,
                    percent,
                    menu: None,
                    focus,
                    scroll: ScrollHandle::new(),
                }
            })
        },
    )
    .await?;
    Ok(())
}

fn icon(svg: &str, size: f32, scale: f32) -> Div {
    div().size(px(size)).children(
        disc::raster(
            svg.into(),
            &Default::default(),
            24.,
            (size * scale).round() as u32,
        )
        .map(|image| img(image).size_full()),
    )
}
impl Settings {
    fn activate(&mut self, index: usize, window: &mut Window, context: &mut Context<Self>) {
        match index {
            LANGUAGE => {
                let index = Language::ALL
                    .iter()
                    .position(|language| *language == self.catalog.language())
                    .unwrap_or_default();
                self.catalog = Catalog::new(Language::ALL[(index + 1) % Language::ALL.len()]);
                println!("locale={}", self.catalog.language().tag());
            }
            COLOR => {
                let picker = context.new(|cx| {
                    ColorPicker::new(
                        self.catalog
                            .text("widgets:settingsPanels.common.playerRowColor"),
                        Catalog::new(self.catalog.language()),
                        self.color,
                        window,
                        cx,
                    )
                });
                context
                    .subscribe_in(&picker, window, |view, _, choice, window, cx| {
                        if let Choice::Save(color) = choice {
                            view.color = *color;
                        }
                        view.picker = None;
                        window.focus(&view.focus[COLOR], cx);
                        cx.notify();
                    })
                    .detach();
                self.picker = Some(picker);
            }

            SCALE => {
                if let Some(selected) = self.menu.take() {
                    self.zoom = SCALES[selected] as f32 / 100.;
                    self.sync_percent(window, context);
                } else {
                    self.menu = Some(
                        SCALES
                            .iter()
                            .position(|value| f32::from(*value) == (self.zoom * 100.).round())
                            .unwrap_or(2),
                    );
                    context.notify();
                    return;
                }
            }
            0 => self.headers = !self.headers,
            NAME | PERCENT => return,
            _ => self.hidden[index - 1] ^= true,
        }
        self.menu = None;
        if index <= SCALE {
            self.update_hud(context);
        }
        context.notify();
    }
    fn sync_percent(&self, window: &mut Window, context: &mut Context<Self>) {
        self.percent.update(context, |state, cx| {
            state.set_value(format!("{:.0}", self.zoom * 100.), window, cx);
        });
    }
    fn update_hud(&self, context: &mut Context<Self>) {
        if let Err(error) = self
            .hud
            .update(context, |panel, _, context| {
                let original = crate::standings::load("default", panel.frame, 1.)?;
                panel.configure(original.0, self.headers, &self.hidden, self.zoom)?;
                context.notify();
                Ok::<_, anyhow::Error>(())
            })
            .and_then(|result| result)
        {
            eprintln!("{error:#}");
        }
        println!(
            "headers={} hidden={:?} zoom={} language={}",
            self.headers,
            self.hidden,
            self.zoom,
            self.catalog.language().tag()
        );
        context.notify();
    }
    fn control(&self, index: usize, row: Div, context: &mut Context<Self>) -> Stateful<Div> {
        control(("setting", index), &self.focus[index], row).on_click(context.listener(
            move |view, event, window, context| {
                // Settings::key handles key-down. GPUI synthesizes another click on key-up.
                if matches!(event, ClickEvent::Keyboard(_)) {
                    return;
                }
                window.focus(&view.focus[index], context);
                view.activate(index, window, context);
            },
        ))
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, context: &mut Context<Self>) {
        if self.picker.is_some() {
            return;
        }
        let Some(current) = self.focus.iter().position(|item| item.is_focused(window)) else {
            return;
        };
        match event.keystroke.key.as_str() {
            "enter" | "space"
                if !matches!(current, NAME | PERCENT) && !event.keystroke.modifiers.modified() =>
            {
                if !event.is_held {
                    self.activate(current, window, context);
                }
                context.stop_propagation();
                return;
            }
            "tab" => {
                context.stop_propagation();
                self.menu = None;
                let step = if event.keystroke.modifiers.shift {
                    PERCENT
                } else {
                    1
                };
                let next = (current + step) % self.focus.len();
                window.focus(&self.focus[next], context);
                if next < SCALE {
                    // The title precedes the focusable rows and may wrap in translation.
                    self.scroll
                        .scroll_to_item(if next == 0 { 0 } else { next + 1 });
                }
            }
            "escape" => self.menu = None,
            "up" | "down" if self.menu.is_some() => {
                let step = if event.keystroke.key == "up" {
                    SCALES.len() - 1
                } else {
                    1
                };
                self.menu = self.menu.map(|selected| (selected + step) % SCALES.len());
            }

            _ => return,
        }
        context.notify();
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, context: &mut Context<Self>) -> impl IntoElement {
        let catalog = &self.catalog;
        let dpi = window.scale_factor();
        let mut header = line()
            .h(px(52.))
            .flex_none()
            .px(px(18.))
            .border_b_1()
            .border_color(rgb(EDGE))
            .child("Marble Trace")
            .gap(px(20.));
        for (svg, title) in [
            (include_str!("../assets/House.svg"), "home"),
            (include_str!("../assets/LayoutGrid.svg"), "widgets"),
            (include_str!("../assets/Layers.svg"), "layouts"),
        ] {
            header = header.child(
                line()
                    .rounded(px(8.))
                    .p(px(8.))
                    .when(title == "widgets", |item| item.bg(rgb(RAISED)))
                    .child(icon(svg, 16., dpi))
                    .child(catalog.text(&format!("appHeader.sections.{title}"))),
            );
        }
        header = header.child(div().flex_1()).child(
            self.control(
                LANGUAGE,
                line()
                    .p(px(6.))
                    .child(catalog.language().tag().to_uppercase()),
                context,
            ),
        );
        let mut list = div()
            .w(px(236.))
            .flex_none()
            .bg(rgb(SIDEBAR))
            .p(px(12.))
            .text_color(rgb(MUTED))
            .id("widgets")
            .overflow_y_scroll();
        let sort = format!(
            "{}    {}",
            catalog.text("widgetsPage.sort.tier"),
            catalog.text("widgetsPage.sort.az")
        );
        let all = catalog.text("widgetsPage.allWidgets");
        for title in [
            &sort[..],
            &all[..],
            "Input Trace",
            "Proximity Radar",
            "Radar Bar",
            "Relative",
            "Standings",
            "ABS",
            "Battery",
            "Close Battle",
            "Coach",
            "Crew Radio",
            "Delta",
            "DRS",
            "Engine Panel",
            "Flat Flags",
            "Fuel",
            "G-Meter",
            "Incident Tracker",
            "Invisible Dash",
            "Lap Log",
            "LED Flags",
            "Pit Line",
            "Pit Service",
            "Race Dash",
            "Radio",
            "Relative Map",
            "RPM Lights",
            "Safe Rejoin",
            "Sector Matrix",
            "Stream Chat",
            "Timer",
            "Track Map",
            "Weather",
            "Wheel to Wheel",
        ] {
            list = list.child(
                line()
                    .h(px(35.))
                    .px(px(10.))
                    .mb(px(2.))
                    .rounded(px(8.))
                    .when(title == "Standings", |item| {
                        item.bg(rgb(RAISED)).text_color(rgb(WHITE))
                    })
                    .child(label(title.to_owned())),
            );
        }
        let title = div()
            .min_w_0()
            .flex_1()
            .child(
                div()
                    .text_size(px(14.))
                    .child(catalog.text("widgets:settingsPanels.standings.showColumnHeaders")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child(catalog.text("widgets:settingsPanels.standings.showColumnHeadersDesc")),
            );
        let mut card = div()
            .bg(rgb(CARD))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(ELEVATED))
            .child(
                line()
                    .h(px(46.))
                    .px(px(16.))
                    .border_b_1()
                    .border_color(rgb(EDGE))
                    .child(catalog.text("widgetSettings.groups.columns")),
            )
            .child(
                self.control(
                    0,
                    line()
                        .mx(px(16.))
                        .px(px(8.))
                        .py(px(14.))
                        .child(title)
                        .child(switch(self.headers, true)),
                    context,
                ),
            );
        let grip = include_str!("../assets/GripVertical.svg");
        for (index, names) in COLUMNS.iter().enumerate() {
            let row = table_row()
                .child(icon(grip, 14., dpi))
                .child(label(
                    catalog.text(&format!("widgets:settingsPanels.{names}")),
                ))
                .child(switch(!self.hidden[index], false));
            card = card.child(self.control(index + 1, row, context));
        }
        let scroll = table("columns", &self.scroll, card.pb(px(14.)));
        let picker = self.control(
            SCALE,
            line()
                .w(px(36.))
                .h(px(32.))
                .rounded(px(6.))
                .px(px(10.))
                .justify_between()
                .bg(rgb(RAISED))
                .child(icon(include_str!("../assets/ChevronDown.svg"), 14., dpi)),
            context,
        );
        let mut content = div()
            .min_w_0()
            .relative()
            .flex_1()
            .flex()
            .flex_col()
            .p(px(16.))
            .gap(px(12.))
            .child(
                line().child(field(&self.name, window, context)).child(
                    self.control(
                        COLOR,
                        line()
                            .rounded(px(5.))
                            .p(px(4.))
                            .child(swatch(self.color))
                            .child(digits(format!("#{:06X}", self.color))),
                        context,
                    ),
                ),
            )
            .child(scroll)
            .child(
                line()
                    .justify_between()
                    .child(catalog.text("widgets:settingsPanels.gMeter.scale"))
                    .child(
                        line()
                            .child(div().w(px(78.)).child(number_field(
                                &self.percent,
                                window,
                                context,
                            )))
                            .child("%")
                            .child(picker),
                    ),
            );
        if let Some(selected) = self.menu {
            let popup = menu(
                "zoom",
                SCALES.iter().map(|value| format!("{value}%")),
                selected,
                context,
                |view, index, window, cx| {
                    view.menu = Some(index);
                    view.activate(SCALE, window, cx);
                },
            )
            .absolute()
            .bottom(px(52.))
            .right(px(16.))
            .w(px(110.));
            content = content.child(popup);
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_family(if catalog.language() == Language::Zh {
                "Noto Sans SC"
            } else {
                "Exo 2"
            })
            .text_size(px(13.))
            .bg(rgb(BACKGROUND))
            .text_color(rgb(WHITE))
            .capture_key_down(context.listener(Self::key))
            .child(header)
            .child(div().flex().flex_1().min_h_0().child(list).child(content))
            .children(self.picker.clone())
    }
}
