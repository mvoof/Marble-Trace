use std::{cell::Cell, rc::Rc, sync::OnceLock};

use gpui::{prelude::*, *};
use mt_design::{theme::*, FluentArgs, Language};

use super::{
    icons::{icon, Icon},
    Section, Shell, SimStatus,
};

const WEBSITE: &str = "https://marbletrace.com/";
const GITHUB: &str = "https://github.com/mvoof/Marble-Trace";
const RELEASES: &str = "https://github.com/mvoof/Marble-Trace/releases";
const DISCORD_RU: &str = "https://discord.gg/GVaRsHbjxV";
const DISCORD_INTL: &str = "https://discord.gg/VXC32kNhRQ";

pub(super) const NARROW_HEADER: Pixels = px(1100.);
const HEADER_HEIGHT: Pixels = px(80.);
const BAND_HEIGHT: Pixels = px(60.);
const NAV_SECTIONS: [(Section, Icon); 5] = [
    (Section::Home, Icon::House),
    (Section::Widgets, Icon::Widgets),
    (Section::Layouts, Icon::Layouts),
    (Section::Crew, Icon::Headset),
    (Section::Analysis, Icon::Activity),
];

pub(super) fn package_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        serde_json::from_str::<serde_json::Value>(include_str!("../../../../package.json"))
            .ok()
            .and_then(|manifest| manifest["version"].as_str().map(str::to_owned))
            .unwrap_or_default()
    })
}

pub(super) fn links(language: Language) -> [&'static str; 4] {
    let discord = if language == Language::Ru {
        DISCORD_RU
    } else {
        DISCORD_INTL
    };
    [WEBSITE, GITHUB, RELEASES, discord]
}

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded_md()
            .px_2()
            .py_1()
            .bg(rgb(ELEVATED))
            .text_sm()
            .text_color(rgb(WHITE))
            .shadow_md()
            .child(self.0.clone())
    }
}

pub(super) fn chrome_button(id: impl Into<ElementId>, title: String) -> Stateful<Div> {
    let title: SharedString = title.into();
    div()
        .id(id)
        .occlude()
        .role(Role::Button)
        .aria_label(title.clone())
        .tooltip(move |_, cx| cx.new(|_| Tooltip(title.clone())).into())
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex_shrink_0()
        .flex()
        .justify_center()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(transparent_black())
        .focus_visible(|style| style.border_color(rgb(WHITE)))
}

fn icon_button(id: &'static str, title: String, image: Div) -> Stateful<Div> {
    chrome_button(id, title)
        .size(px(32.))
        .hover(move |style| style.bg(rgb(if id == "close" { DANGER_SOFT } else { RAISED })))
        .child(image)
}

fn pocket_geometry(path: &mut PathBuilder, items: Bounds<Pixels>) {
    const SHOULDER: Pixels = px(34.);
    const SHOULDER_OVERHANG: Pixels = px(10.);
    const EDGE_GAP: Pixels = px(3.);
    const WALL_INSET: Pixels = px(10.);
    const FLOOR_INSET: Pixels = px(34.);
    const FLOOR_BEND: Pixels = px(18.);
    const TOP_EDGE: Pixels = px(0.5);

    let left = items.left();
    let right = items.right();
    let outer_left = left - SHOULDER;
    let outer_right = right + SHOULDER;
    let shoulder_pull = SHOULDER * 0.6;
    let wall_aim = items.top() - EDGE_GAP + px(2.);
    let floor = items.bottom() + EDGE_GAP;
    let bend_start = floor - FLOOR_BEND;
    path.move_to(point(outer_left - SHOULDER_OVERHANG, TOP_EDGE));
    path.cubic_bezier_to(
        point(left + WALL_INSET, bend_start),
        point(outer_left + shoulder_pull, TOP_EDGE),
        point(left - px(6.), wall_aim),
    );
    path.curve_to(
        point(left + FLOOR_INSET, floor),
        point(left + px(14.), floor),
    );
    path.line_to(point(right - FLOOR_INSET, floor));
    path.curve_to(
        point(right - WALL_INSET, bend_start),
        point(right - px(14.), floor),
    );
    path.cubic_bezier_to(
        point(outer_right + SHOULDER_OVERHANG, TOP_EDGE),
        point(right + px(6.), wall_aim),
        point(outer_right - shoulder_pull, TOP_EDGE),
    );
}

fn pocket(items: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let Some(items) = items.get() else {
                return;
            };
            let mut background = PathBuilder::fill();
            pocket_geometry(&mut background, items);
            background.close();
            if let Ok(path) = background.build() {
                window.paint_path(path, rgb(SUNKEN));
            }

            let mut border = PathBuilder::stroke(px(1.));
            pocket_geometry(&mut border, items);
            if let Ok(path) = border.build() {
                window.paint_path(path, rgba(SUNKEN_EDGE));
            }
        },
    )
    .absolute()
    .inset_0()
}

impl Shell {
    pub(super) fn render_header(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let narrow = window.viewport_size().width <= NARROW_HEADER;
        let holiday = self.settings.header_animation
            && self.header_style() == mt_app::shell::HeaderAnimationMode::Holiday;
        let bounds = Rc::new(Cell::new(None));
        let nav_bounds = bounds.clone();
        let pocket_items =
            div()
                .p(px(5.))
                .gap(px(2.))
                .flex()
                .items_center()
                .justify_center()
                .children(NAV_SECTIONS.into_iter().enumerate().map(
                    |(index, (section, symbol))| {
                        let title = self.catalog.text(section.title());
                        let selected = self.section == section;
                        let color = if selected { WHITE } else { TEXT_DIM };
                        chrome_button(("navigation", index), title.clone())
                            .text_size(px(14.))
                            .text_color(rgb(color))
                            .aria_selected(selected)
                            .rounded_full()
                            .px(px(if narrow { 11. } else { 14. }))
                            .h(px(34.))
                            .when(narrow, |item| item.child(icon(symbol, 16., color, window)))
                            .when(!narrow, |item| item.child(title))
                            .hover(|style| style.text_color(rgb(MUTED)))
                            .on_click(cx.listener(move |shell, _, _, cx| {
                                shell.section = section;
                                cx.notify();
                            }))
                    },
                ));

        div()
            .relative()
            .h(HEADER_HEIGHT)
            .id("header")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| {
                    shell
                        .animation
                        .update(cx, |animation, cx| animation.click(cx));
                }),
            )
            .w_full()
            .flex_shrink_0()
            .when(self.settings.header_animation, |header| {
                header.child(div().absolute().inset_0().child(self.animation.clone()))
            })
            .child(pocket(bounds))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .pl(px(16.))
                    .gap(px(9.))
                    .h(BAND_HEIGHT)
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .size(px(28.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .rounded(px(8.))
                            .bg(rgb(SUNKEN))
                            .border_1()
                            .border_color(rgba(SUNKEN_EDGE))
                            .child(icon(Icon::Brand, 16., WHITE, window)),
                    )
                    .child(
                        chrome_button("website", self.catalog.text("appHeader.websiteTitle"))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Marble Trace")
                            .on_click(|_, _, cx| cx.open_url(WEBSITE)),
                    )
                    .child(
                        chrome_button("releases", self.catalog.text("appHeader.releasesTitle"))
                            .rounded(px(5.))
                            .border_color(rgb(EDGE))
                            .px(px(6.))
                            .text_size(px(11.))
                            .text_color(rgb(TEXT_DIM))
                            .font_family("JetBrains Mono")
                            .font_weight(FontWeight::NORMAL)
                            .child(format!("v{}", package_version()))
                            .on_click(|_, _, cx| cx.open_url(RELEASES)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(BAND_HEIGHT)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(pocket_items)
                    .on_children_prepainted(move |children, _, _| {
                        nav_bounds.set(children.first().copied())
                    }),
            )
            .child(self.header_tools(narrow, holiday, window, cx))
    }

    fn header_tools(
        &self,
        narrow: bool,
        holiday: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let [_, _, _, discord] = links(self.catalog.language());
        let settings_open = self.section == Section::Settings;
        let icon = |symbol, extent, color, window: &Window| {
            div()
                .relative()
                .size(px(extent))
                .when(holiday, |frame| {
                    frame.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(1.))
                            .child(icon(symbol, extent, SUNKEN, window)),
                    )
                })
                .child(icon(symbol, extent, color, window))
        };
        let text = |key| self.catalog.text(key);
        div()
            .absolute()
            .top_0()
            .right(px(10.))
            .h(BAND_HEIGHT)
            .flex()
            .items_center()
            .gap_1()
            .child(self.status_indicator(narrow, holiday))
            .child(
                icon_button(
                    "discord",
                    text("appHeader.discordTitle"),
                    icon(Icon::Messages, 16., MUTED, window),
                )
                .on_click(move |_, _, cx| cx.open_url(discord)),
            )
            .child(
                icon_button(
                    "settings",
                    text("appHeader.sections.settings"),
                    icon(
                        Icon::Settings,
                        16.,
                        if settings_open { WHITE } else { MUTED },
                        window,
                    ),
                )
                .aria_selected(settings_open)
                .on_click(cx.listener(|shell, _, _, cx| {
                    shell.section = Section::Settings;
                    cx.notify();
                })),
            )
            .child(
                div()
                    .flex()
                    .ml(px(6.))
                    .child(
                        icon_button(
                            "minimize",
                            text("appHeader.window.minimise"),
                            icon(Icon::Minus, 16., MUTED, window),
                        )
                        .on_click(|_, window, _| window.minimize_window()),
                    )
                    .child(
                        icon_button(
                            "maximize",
                            text("appHeader.window.maximise"),
                            icon(
                                if window.is_maximized() {
                                    Icon::Copy
                                } else {
                                    Icon::Square
                                },
                                14.,
                                MUTED,
                                window,
                            ),
                        )
                        .on_click(|_, window, _| window.zoom_window()),
                    )
                    .child(
                        icon_button(
                            "close",
                            text("appHeader.window.close"),
                            icon(Icon::Close, 16., MUTED, window),
                        )
                        .on_click(cx.listener(|shell, _, _, cx| shell.request_exit(cx))),
                    ),
            )
    }

    fn status_indicator(&self, narrow: bool, holiday: bool) -> Stateful<Div> {
        let (key, color) = match self.sim_status {
            SimStatus::Idle => ("appStatus.waitingForGame", TEXT_DIM),
            SimStatus::Waiting => ("appStatus.waitingForTelemetry", 0xfbbf24),
            SimStatus::Connected => ("appStatus.connectedTo", 0x4ade80),
        };
        let mut args = FluentArgs::new();
        args.set("sim", "iRacing");
        let title: SharedString = self.catalog.format(key, &args).into();
        div()
            .id("sim-status")
            .aria_label(title.clone())
            .tooltip({
                let title = title.clone();
                move |_, cx| cx.new(|_| Tooltip(title.clone())).into()
            })
            .flex()
            .items_center()
            .gap_2()
            .px(px(10.))
            .child(
                div()
                    .size(px(7.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(rgb(color)),
            )
            .when(!narrow, |status| {
                status.text_size(px(12.)).text_color(rgb(MUTED)).child(
                    div()
                        .relative()
                        .when(holiday, |frame| {
                            frame.child(
                                div()
                                    .absolute()
                                    .top(px(1.))
                                    .left_0()
                                    .text_color(rgb(SUNKEN))
                                    .child(title.clone()),
                            )
                        })
                        .child(div().relative().child(title)),
                )
            })
    }
}
