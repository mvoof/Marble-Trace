//! Widgets density prototype. Only the Standings fragment is interactive.
use crate::{disc, standings::Panel};
use anyhow::Result;
use gpui::{prelude::*, *};
use std::borrow::Cow;

const COLUMNS: [[&str; 2]; 16] = [
    ["Position", "Позиция"],
    ["Car Number", "Номер машины"],
    ["Position Change (+/-)", "Изменение позиции (+/-)"],
    ["Country Flag", "Флаг страны"],
    ["Driver", "Пилот"],
    ["License Badge", "Значок лицензии"],
    ["iRating", "iRating"],
    ["±iR", "±iR"],
    ["Laps Completed", "Пройдено кругов"],
    ["Gap", "Отрыв"],
    ["Interval", "Интервал"],
    ["Last Lap", "Последний круг"],
    ["Lap Delta", "Дельта круга"],
    ["Best Lap", "Лучший круг"],
    ["Vehicle Brand Logo", "Логотип марки автомобиля"],
    ["Tire Compound", "Тип шин"],
];
const SCALES: [u16; 5] = [75, 90, 100, 110, 125];
const SCALE: usize = COLUMNS.len() + 1;
const LANGUAGE: usize = SCALE + 1;
const EDGE: u32 = 0x2a2c32;
const MUTED: u32 = 0x8b8e98;
const WHITE: u32 = 0xe0e0e0;
const RAISED: u32 = 0x1c1d22;

struct Settings {
    hud: WindowHandle<Panel>,
    hidden: [bool; 16],
    headers: bool,
    zoom: f32,
    language: usize,
    menu: Option<usize>,
    focus: Vec<FocusHandle>,
    scroll: ScrollHandle,
}

pub async fn open(app: &mut AsyncApp, hud: WindowHandle<Panel>, zoom: f32) -> Result<()> {
    app.update(|app| {
        app.text_system()
            .add_fonts(vec![Cow::Borrowed(include_bytes!("../assets/exo2.ttf"))])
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
                let focus: Vec<_> = (0..=LANGUAGE).map(|_| context.focus_handle()).collect();
                window.focus(&focus[0], context);
                Settings {
                    hud,
                    hidden: [false; 16],
                    headers: true,
                    zoom,
                    language: 0,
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

fn line() -> Div {
    div().flex().items_center().gap(px(10.))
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
fn switch(on: bool, large: bool) -> Div {
    let height = if large { 22. } else { 16. };
    line()
        .w(px(if large { 44. } else { 28. }))
        .h(px(height))
        .px(px(2.))
        .rounded_full()
        .bg(rgb(if on { WHITE } else { 0x414349 }))
        .when(on, |row| row.justify_end())
        .child(div().size(px(height - 4.)).rounded_full().bg(rgb(0xffffff)))
}

impl Settings {
    fn activate(&mut self, index: usize, context: &mut Context<Self>) {
        match index {
            LANGUAGE => self.language ^= 1,
            SCALE => {
                if let Some(selected) = self.menu.take() {
                    self.zoom = SCALES[selected] as f32 / 100.;
                } else {
                    self.menu = Some(
                        SCALES
                            .iter()
                            .position(|value| *value as f32 == self.zoom * 100.)
                            .unwrap_or(2),
                    );
                    context.notify();
                    return;
                }
            }
            0 => self.headers = !self.headers,
            _ => self.hidden[index - 1] ^= true,
        }
        self.menu = None;
        if let Err(error) = self
            .hud
            .update(context, |panel, _, context| {
                panel.configure(self.headers, &self.hidden, self.zoom)?;
                context.notify();
                Ok::<_, anyhow::Error>(())
            })
            .and_then(|result| result)
        {
            eprintln!("{error:#}");
        }
        println!(
            "headers={} hidden={:?} zoom={} language={}",
            self.headers, self.hidden, self.zoom, self.language
        );
        context.notify();
    }
    fn control(&self, index: usize, row: Div, context: &mut Context<Self>) -> Stateful<Div> {
        row.id(("setting", index))
            .track_focus(&self.focus[index])
            .cursor_pointer()
            .border_1()
            .border_color(transparent_black())
            .focus(|style| style.border_color(rgb(WHITE)))
            .hover(|style| style.bg(rgb(RAISED)))
            .on_click(context.listener(move |view, _, window, context| {
                window.focus(&view.focus[index], context);
                view.activate(index, context);
            }))
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, context: &mut Context<Self>) {
        let Some(current) = self.focus.iter().position(|item| item.is_focused(window)) else {
            return;
        };
        match event.keystroke.key.as_str() {
            "tab" => {
                self.menu = None;
                let step = if event.keystroke.modifiers.shift {
                    LANGUAGE
                } else {
                    1
                };
                let next = (current + step) % self.focus.len();
                window.focus(&self.focus[next], context);
                if next < SCALE {
                    let top = if next == 0 {
                        px(0.)
                    } else {
                        px(118. + (next - 1) as f32 * 32.)
                    };
                    let bottom = top + px(if next == 0 { 118. } else { 32. });
                    let offset = self.scroll.offset();
                    let height = self.scroll.bounds().size.height;
                    self.scroll
                        .set_offset(point(px(0.), offset.y.min(height - bottom).max(-top)));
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
        let lang = self.language;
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
            (include_str!("../assets/House.svg"), ["Home", "Главная"]),
            (
                include_str!("../assets/LayoutGrid.svg"),
                ["Widgets", "Виджеты"],
            ),
            (
                include_str!("../assets/Layers.svg"),
                ["Layouts", "Раскладки"],
            ),
        ] {
            header = header.child(
                line()
                    .rounded(px(8.))
                    .p(px(8.))
                    .when(title[0] == "Widgets", |item| item.bg(rgb(RAISED)))
                    .child(icon(svg, 16., dpi))
                    .child(title[lang]),
            );
        }
        header = header.child(div().flex_1()).child(self.control(
            LANGUAGE,
            line().p(px(6.)).child(["RU", "EN"][lang]),
            context,
        ));
        let mut list = div()
            .w(px(236.))
            .flex_none()
            .bg(rgb(0x111216))
            .p(px(12.))
            .text_color(rgb(MUTED))
            .id("widgets")
            .overflow_y_scroll();
        for title in [
            ["Importance     A–Z", "По важности     А–Я"][lang],
            ["All widgets", "Все виджеты"][lang],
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
                    .child(title),
            );
        }
        let title = div()
            .flex_1()
            .child(
                div()
                    .text_size(px(14.))
                    .child(["Column Headers", "Заголовки колонок"][lang]),
            )
            .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(
                [
                    "Show labels above each data column.",
                    "Показывать подписи над каждой колонкой данных.",
                ][lang],
            ));
        let mut card = div()
            .bg(rgb(0x15161a))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(0x1d1f25))
            .child(
                line()
                    .h(px(46.))
                    .px(px(16.))
                    .border_b_1()
                    .border_color(rgb(EDGE))
                    .child(["Columns", "Колонки"][lang]),
            )
            .child(
                self.control(
                    0,
                    line()
                        .mx(px(16.))
                        .py(px(14.))
                        .child(title)
                        .child(switch(self.headers, true)),
                    context,
                ),
            );
        let grip = include_str!("../assets/GripVertical.svg");
        for (index, names) in COLUMNS.iter().enumerate() {
            let row = line()
                .mx(px(16.))
                .h(px(30.))
                .mb(px(2.))
                .rounded(px(5.))
                .px(px(8.))
                .bg(rgb(RAISED))
                .child(icon(grip, 14., dpi))
                .child(div().flex_1().child(names[lang]))
                .child(switch(!self.hidden[index], false));
            card = card.child(self.control(index + 1, row, context));
        }
        let scroll = div()
            .flex_1()
            .min_h_0()
            .id("columns")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .child(card.pb(px(14.)));
        let picker = self.control(
            SCALE,
            line()
                .w(px(110.))
                .h(px(32.))
                .rounded(px(6.))
                .px(px(10.))
                .justify_between()
                .bg(rgb(RAISED))
                .child(format!("{:.0}%", self.zoom * 100.))
                .child(icon(include_str!("../assets/ChevronDown.svg"), 14., dpi)),
            context,
        );
        let mut content = div()
            .relative()
            .flex_1()
            .flex()
            .flex_col()
            .p(px(16.))
            .gap(px(12.))
            .child(div().text_size(px(24.)).child("Standings"))
            .child(scroll)
            .child(
                line()
                    .justify_between()
                    .child(["Scale", "Масштаб"][lang])
                    .child(picker),
            );
        if let Some(selected) = self.menu {
            let mut popup = div()
                .absolute()
                .bottom(px(52.))
                .right(px(16.))
                .w(px(110.))
                .rounded(px(8.))
                .p(px(4.))
                .bg(rgb(RAISED))
                .shadow_lg()
                .occlude();
            for (index, value) in SCALES.iter().enumerate() {
                popup = popup.child(
                    line()
                        .id(("zoom", index))
                        .cursor_pointer()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(4.))
                        .when(index == selected, |item| item.bg(rgb(0x414349)))
                        .hover(|style| style.bg(rgb(EDGE)))
                        .child(format!("{value}%"))
                        .on_click(context.listener(move |view, _, _, context| {
                            view.menu = Some(index);
                            view.activate(SCALE, context);
                        })),
                );
            }
            content = content.child(popup);
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_family("Exo 2")
            .text_size(px(13.))
            .bg(rgb(0x0d0e12))
            .text_color(rgb(WHITE))
            .on_key_down(context.listener(Self::key))
            .child(header)
            .child(div().flex().flex_1().min_h_0().child(list).child(content))
    }
}
