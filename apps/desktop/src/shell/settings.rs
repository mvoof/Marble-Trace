use std::rc::Rc;

use super::{
    header::{chrome_button, links, package_version},
    icons::{icon, Icon},
    HudMode, Shell, ShellSettings,
};
use gpui::{prelude::*, *};
use mt_app::shell::{HeaderAnimationMode, HolidayLightMode, LanguagePreference, UnitSystem};
use mt_design::theme::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    #[default]
    General,
    Hud,
    Interaction,
    Hotkeys,
    BrowserScreens,
    StreamChat,
    OtherApps,
    Tracks,
    WidgetSettings,
    TelemetryFiles,
    Updates,
    Maintenance,
    About,
    TelemetryInspector,
}

#[derive(Clone, Copy)]
pub(super) struct OpenSelect {
    key: &'static str,
    highlighted: usize,
}

const TABS: &[(Tab, &str, Icon)] = &[
    (
        Tab::General,
        "settingsPage.nav.sections.general",
        Icon::General,
    ),
    (Tab::Hud, "settingsPage.nav.sections.overlay", Icon::Layouts),
    (
        Tab::Interaction,
        "settingsPage.nav.sections.interaction",
        Icon::Pointer,
    ),
    (
        Tab::Hotkeys,
        "settingsPage.nav.sections.hotkeys",
        Icon::Keyboard,
    ),
    (
        Tab::BrowserScreens,
        "settingsPage.nav.sections.browserScreens",
        Icon::MonitorSmartphone,
    ),
    (
        Tab::StreamChat,
        "settingsPage.nav.sections.streamChat",
        Icon::MessageSquare,
    ),
    (
        Tab::OtherApps,
        "settingsPage.nav.sections.otherApps",
        Icon::AppWindow,
    ),
    (Tab::Tracks, "settingsPage.nav.sections.tracks", Icon::Route),
    (
        Tab::WidgetSettings,
        "settingsPage.nav.sections.widgetSettings",
        Icon::Settings2,
    ),
    (
        Tab::TelemetryFiles,
        "settingsPage.nav.sections.telemetryFiles",
        Icon::FileStack,
    ),
    (
        Tab::Updates,
        "settingsPage.nav.sections.updates",
        Icon::RefreshCw,
    ),
    (
        Tab::Maintenance,
        "settingsPage.nav.sections.maintenance",
        Icon::Wrench,
    ),
    (Tab::About, "settingsPage.nav.sections.about", Icon::Info),
    (
        Tab::TelemetryInspector,
        "settingsPage.nav.sections.telemetryInspector",
        Icon::Activity,
    ),
];

const NARROW_SETTINGS: Pixels = px(900.);
const CARD_MIN_WIDTH: Pixels = px(460.);

fn card(title: String, content: impl IntoElement, wide: bool) -> Div {
    div()
        .min_w_0()
        .flex_grow(1.)
        .map(|card| {
            if wide {
                card.flex_basis(relative(1.))
            } else {
                card.flex_basis(CARD_MIN_WIDTH)
            }
        })
        .flex()
        .flex_col()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(ELEVATED))
        .bg(rgba(0x15161acc))
        .child(
            div()
                .flex()
                .items_center()
                .min_h(px(46.))
                .px(px(16.))
                .py(px(12.))
                .border_b_1()
                .border_color(rgb(ELEVATED))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().px(px(16.)).py(px(14.)).child(content))
}

fn hint(text: String) -> Div {
    div().text_size(px(12.)).text_color(rgb(MUTED)).child(text)
}

fn field_label(text: String) -> Div {
    div()
        .text_size(px(11.))
        .text_color(rgb(TEXT_DIM))
        .child(text.to_uppercase())
}

fn row_separator() -> Div {
    div().h(px(1.)).bg(rgb(ELEVATED))
}

impl Shell {
    pub(super) fn render_settings(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let narrow = window.viewport_size().width <= NARROW_SETTINGS;
        let mut menu = div()
            .id("settings-menu")
            .track_scroll(&self.settings_nav_scroll)
            .overflow_y_scroll()
            .flex_shrink_0()
            .w(px(if narrow { 58. } else { 236. }))
            .pt(px(8.))
            .pb(px(16.))
            .pl(px(if narrow { 8. } else { 14. }))
            .pr(px(if narrow { 8. } else { 10. }))
            .flex()
            .flex_col()
            .gap(px(2.));
        let mut title = String::new();
        for (index, (tab, key, symbol)) in TABS.iter().copied().enumerate() {
            if tab == Tab::TelemetryInspector && !cfg!(debug_assertions) {
                continue;
            }

            let selected = self.settings_tab == tab;
            let text = self.catalog.text(key);
            if selected {
                title = text.clone();
            }

            if matches!(
                tab,
                Tab::BrowserScreens | Tab::Tracks | Tab::Updates | Tab::TelemetryInspector
            ) {
                menu = menu.child(row_separator().mx(px(if narrow { 4. } else { 10. })).my_2());
            }

            let control = chrome_button(("settings-tab", index), text.clone())
                .w_full()
                .aria_selected(selected)
                .gap(px(10.))
                .h(px(35.))
                .px(px(if narrow { 0. } else { 10. }))
                .text_size(px(13.))
                .when(!narrow, |item| item.justify_start())
                .when(selected, |item| item.bg(rgb(RAISED)).shadow_sm())
                .hover(|style| style.text_color(rgb(WHITE)))
                .text_color(rgb(if selected { WHITE } else { MUTED }))
                .child(icon(
                    symbol,
                    16.,
                    if selected { WHITE } else { MUTED },
                    window,
                ))
                .when(!narrow, |item| item.child(div().truncate().child(text)))
                .on_click(cx.listener(move |shell, _, _, cx| {
                    shell.clear_binding_widget_filter(cx);
                    if shell.settings_tab != tab {
                        shell.cancel_binding_capture(cx);
                        shell.settings_tab = tab;
                        shell.open_select = None;
                        shell.settings_scroll.set_offset(point(px(0.), px(0.)));
                        cx.notify();
                    }
                }));
            menu = menu.child(self.reveal_control(
                ("settings-tab", index),
                control,
                &self.settings_nav_scroll,
                cx,
            ));
        }

        div().size_full().flex().child(menu).child(
            div()
                .id("settings-scroll")
                .track_scroll(&self.settings_scroll)
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .pt(px(8.))
                .pb(px(28.))
                .pl(px(if narrow { 18. } else { 24. }))
                .pr(px(if narrow { 22. } else { 28. }))
                .child(
                    div()
                        .mt(px(6.))
                        .mb(px(16.))
                        .flex()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .children(
                            self.bindings
                                .as_ref()
                                .filter(|_| self.settings_tab == Tab::Hotkeys)
                                .map(|page| page.update(cx, |page, cx| page.search(window, cx))),
                        ),
                )
                .child(
                    if let Some(view) = self.settings_views.get(&self.settings_tab) {
                        view(&self.catalog, window, cx)
                    } else {
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap_x(px(14.))
                            .gap_y(px(28.))
                            .children(match self.settings_tab {
                                Tab::General => self.general(window, cx),
                                Tab::Hud => vec![self.hud_settings(cx)],
                                Tab::Interaction => vec![self.interaction_settings(cx)],
                                Tab::About => vec![self.about(window, cx)],
                                _ => Vec::new(),
                            })
                            .into_any_element()
                    },
                ),
        )
    }

    fn scrollable_control(
        &self,
        id: impl Into<ElementId>,
        control: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        self.reveal_control(id, control, &self.settings_scroll, cx)
    }

    fn reveal_control(
        &self,
        id: impl Into<ElementId>,
        control: Stateful<Div>,
        scroll: &ScrollHandle,
        cx: &mut Context<Self>,
    ) -> Div {
        let handle = self
            .settings_focus
            .borrow_mut()
            .entry(id.into())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        let scroll = scroll.clone();
        let reveal_focus = self.reveal_focus.clone();
        div()
            .flex_shrink_0()
            .child(control.track_focus(&handle))
            .on_children_prepainted(move |children, window, cx| {
                if reveal_focus.borrow().as_ref() != Some(&handle) {
                    return;
                }

                reveal_focus.borrow_mut().take();
                let Some(control) = children.first() else {
                    return;
                };

                let viewport = scroll.bounds();
                let delta = if control.top() < viewport.top() {
                    viewport.top() - control.top()
                } else if control.bottom() > viewport.bottom() {
                    viewport.bottom() - control.bottom()
                } else {
                    return;
                };
                let scroll = scroll.clone();
                window.defer(cx, move |window, _| {
                    scroll.set_offset(scroll.offset() + point(px(0.), delta));
                    window.refresh();
                });
            })
    }

    fn preference_toggle(
        &self,
        key: &'static str,
        description: Option<&str>,
        value: bool,
        cx: &mut Context<Self>,
        change: impl Fn(&mut ShellSettings, bool) + 'static,
    ) -> Div {
        self.toggle(key, description, value, cx, move |shell, cx| {
            shell.change(|settings| change(settings, !value), cx);
        })
    }

    fn toggle(
        &self,
        key: &'static str,
        description: Option<&str>,
        value: bool,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Div {
        let control = div()
            .id(key)
            .role(Role::Switch)
            .accessibility_id(key)
            .aria_label(self.catalog.text(key))
            .aria_toggled(if value { Toggled::True } else { Toggled::False })
            .when_some(description, |control, key| {
                control.aria_description(self.catalog.text(key))
            })
            .tab_stop(true)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_3()
            .rounded_md()
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|style| style.border_color(rgb(WHITE)))
            .hover(|style| style.bg(rgb(RAISED)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.catalog.text(key)),
                    )
                    .children(description.map(|key| hint(self.catalog.text(key)))),
            )
            .child(mt_ui::switch(value, true).flex_shrink_0())
            .on_click(cx.listener(move |shell, _, _, cx| change(shell, cx)));
        self.scrollable_control(key, control, cx)
    }

    fn segmented<T: Copy + PartialEq + 'static>(
        &self,
        key: &'static str,
        selected: T,
        options: impl IntoIterator<Item = (T, String)>,
        stretch: bool,
        cx: &mut Context<Self>,
        change: fn(&mut ShellSettings, T),
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when(stretch, |row| {
                row.child(field_label(self.catalog.text(key)))
            })
            .when(!stretch, |row| {
                row.items_start().child(self.catalog.text(key))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .p(px(3.))
                    .rounded(px(8.))
                    .bg(rgb(TRACK_SUNKEN))
                    .children(
                        options
                            .into_iter()
                            .enumerate()
                            .map(|(index, (value, label))| {
                                let control = div()
                                    .id((key, index))
                                    .role(Role::RadioButton)
                                    .aria_label(label.clone())
                                    .aria_toggled(if selected == value {
                                        Toggled::True
                                    } else {
                                        Toggled::False
                                    })
                                    .tab_stop(true)
                                    .cursor_pointer()
                                    .text_center()
                                    .text_size(px(14.))
                                    .text_color(rgb(if selected == value { WHITE } else { MUTED }))
                                    .rounded(px(6.))
                                    .px(px(10.))
                                    .h(px(26.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .border_1()
                                    .border_color(transparent_black())
                                    .focus_visible(|style| style.border_color(rgb(WHITE)))
                                    .hover(|style| style.text_color(rgb(WHITE)))
                                    .when(selected == value, |control| control.bg(rgb(RAISED)))
                                    .child(label)
                                    .on_click(cx.listener(move |shell, _, _, cx| {
                                        if selected != value {
                                            shell.change(|settings| change(settings, value), cx);
                                        }
                                    }));
                                let row = self.scrollable_control((key, index), control, cx);
                                if stretch {
                                    row.flex_1()
                                } else {
                                    row
                                }
                            }),
                    ),
            )
    }

    fn select<T: Copy + PartialEq + 'static>(
        &self,
        key: &'static str,
        selected: T,
        options: impl IntoIterator<Item = (T, String)>,
        window: &Window,
        cx: &mut Context<Self>,
        change: fn(&mut ShellSettings, T),
    ) -> Div {
        let options: Rc<[(T, String)]> = options.into_iter().collect();
        let initial = options
            .iter()
            .position(|(value, _)| *value == selected)
            .unwrap_or_default();
        let menu = self.open_select.filter(|menu| menu.key == key);
        let label = options
            .get(initial)
            .map(|(_, label)| label.clone())
            .unwrap_or_default();
        let trigger_bounds = self
            .select_bounds
            .borrow_mut()
            .entry(key)
            .or_default()
            .clone();
        let choose = move |shell: &mut Self, choice, cx: &mut Context<Self>| {
            shell.open_select = None;
            if choice != selected {
                shell.change(|settings| change(settings, choice), cx);
            } else {
                cx.notify();
            }
        };
        let trigger = div()
            .id(key)
            .role(Role::ComboBox)
            .aria_label(self.catalog.text(key))
            .aria_expanded(menu.is_some())
            .aria_value(label.clone())
            .tab_stop(true)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .w(px(140.))
            .h(px(32.))
            .px(px(11.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(TRACK))
            .bg(rgb(CARD))
            .focus_visible(|style| style.border_color(rgb(WHITE)))
            .hover(|style| style.border_color(rgb(MUTED)))
            .child(div().min_w_0().truncate().child(label))
            .child(icon(Icon::ChevronDown, 12., MUTED, window))
            .on_click(cx.listener({
                let options = options.clone();
                move |shell, _, _, cx| {
                    if let Some(menu) = shell.open_select.filter(|menu| menu.key == key) {
                        if let Some((value, _)) = options.get(menu.highlighted) {
                            choose(shell, *value, cx);
                        }
                    } else {
                        shell.open_select = Some(OpenSelect {
                            key,
                            highlighted: initial,
                        });
                        cx.notify();
                    }
                }
            }))
            .on_key_down(cx.listener({
                let length = options.len();
                move |shell, event: &KeyDownEvent, _, cx| {
                    let highlight = shell
                        .open_select
                        .filter(|menu| menu.key == key)
                        .map_or(initial, |menu| menu.highlighted);
                    let next = match event.keystroke.key.as_str() {
                        "down" => (highlight + 1).min(length.saturating_sub(1)),
                        "up" => highlight.saturating_sub(1),
                        "home" if menu.is_some() => 0,
                        "end" if menu.is_some() => length.saturating_sub(1),
                        "escape" if menu.is_some() => {
                            shell.open_select = None;
                            cx.notify();
                            cx.stop_propagation();
                            return;
                        }
                        _ => return,
                    };
                    shell.open_select = Some(OpenSelect {
                        key,
                        highlighted: next,
                    });
                    cx.notify();
                    cx.stop_propagation();
                }
            }));

        let dropdown = menu.and_then(|menu| {
            trigger_bounds.get().map(|target| {
                deferred(
                    anchored()
                        .attach(target, Anchor::BottomLeft)
                        .offset(point(px(0.), px(4.)))
                        .child(
                            div()
                                .id((ElementId::from("select-menu"), key))
                                .role(Role::ListBox)
                                .occlude()
                                .bg(rgb(ELEVATED))
                                .shadow_lg()
                                .rounded(px(8.))
                                .p_1()
                                .min_w(px(140.))
                                .on_mouse_down_out(cx.listener(
                                    move |shell, event: &MouseDownEvent, _, cx| {
                                        if !target.contains(&event.position) {
                                            shell.open_select = None;
                                            cx.notify();
                                        }
                                    },
                                ))
                                .children(options.iter().enumerate().map(
                                    |(index, (value, label))| {
                                        let value = *value;
                                        div()
                                            .id(("select-option", index))
                                            .role(Role::ListBoxOption)
                                            .aria_selected(selected == value)
                                            .when(menu.highlighted == index, |option| {
                                                option.aria_active_descendant().bg(rgb(RAISED))
                                            })
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded(px(4.))
                                            .hover(|style| style.bg(rgb(RAISED)))
                                            .child(label.clone())
                                            .on_click(cx.listener(move |shell, _, _, cx| {
                                                choose(shell, value, cx)
                                            }))
                                    },
                                )),
                        ),
                )
            })
        });
        let record_bounds = trigger_bounds.clone();
        let trigger = div()
            .child(self.scrollable_control(key, trigger, cx))
            .on_children_prepainted(move |children, _, _| {
                record_bounds.set(children.first().copied())
            });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .when(key == "settingsPage.language.fieldLabel", |field| {
                field.child(field_label(self.catalog.text(key)))
            })
            .when(key != "settingsPage.language.fieldLabel", |field| {
                field.child(self.catalog.text(key))
            })
            .child(trigger)
            .children(dropdown)
    }

    fn general(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Div> {
        let text = |key| self.catalog.text(key);
        let languages = LanguagePreference::ALL.into_iter().map(|language| {
            let label = match language {
                LanguagePreference::System => text("settingsPage.language.system"),
                LanguagePreference::En => "English".into(),
                LanguagePreference::Es => "Español".into(),
                LanguagePreference::Ru => "Русский".into(),
                LanguagePreference::Zh => "中文".into(),
                LanguagePreference::De => "Deutsch".into(),
                LanguagePreference::Fr => "Français".into(),
                LanguagePreference::PtBr => "Português (Brasil)".into(),
            };
            (language, label)
        });
        let units = [
            (UnitSystem::Metric, text("settingsPage.systemUnits.metric")),
            (
                UnitSystem::Imperial,
                text("settingsPage.systemUnits.imperial"),
            ),
        ];
        vec![
            card(
                text("settingsPage.language.title"),
                self.select(
                    "settingsPage.language.fieldLabel",
                    self.settings.language,
                    languages,
                    window,
                    cx,
                    |settings, value| settings.language = value,
                ),
                false,
            ),
            card(
                text("settingsPage.systemUnits.title"),
                self.segmented(
                    "settingsPage.systemUnits.fieldLabel",
                    self.settings.units,
                    units,
                    true,
                    cx,
                    |settings, value| settings.units = value,
                ),
                false,
            ),
            card(
                text("settingsPage.startupBehavior.title"),
                self.preference_toggle(
                    "settingsPage.startupBehavior.launchMinimizedTitle",
                    Some("settingsPage.startupBehavior.launchMinimizedDesc"),
                    self.settings.start_minimized,
                    cx,
                    |settings, value| settings.start_minimized = value,
                ),
                false,
            ),
            self.appearance(window, cx),
        ]
    }

    fn appearance(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let text = |key| self.catalog.text(key);
        let mode = self.settings.header_animation_mode;
        let content = div()
            .flex()
            .flex_col()
            .gap_5()
            .child(self.preference_toggle(
                "settingsPage.appearance.headerAnimationTitle",
                None,
                self.settings.header_animation,
                cx,
                |settings, value| settings.header_animation = value,
            ))
            .when(self.settings.header_animation, |content| {
                let control = self
                    .segmented(
                        "settingsPage.appearance.modeTitle",
                        mode,
                        [
                            (
                                HeaderAnimationMode::Auto,
                                text("settingsPage.appearance.modes.auto"),
                            ),
                            (
                                HeaderAnimationMode::Wave,
                                text("settingsPage.appearance.modes.wave"),
                            ),
                            (
                                HeaderAnimationMode::Holiday,
                                text("settingsPage.appearance.modes.holiday"),
                            ),
                        ],
                        false,
                        cx,
                        |settings, value| settings.header_animation_mode = value,
                    )
                    .when(mode == HeaderAnimationMode::Auto, |content| {
                        content.child(hint(text("settingsPage.appearance.autoDescription")))
                    });
                content.child(control).when(
                    self.header_style() == HeaderAnimationMode::Holiday,
                    |content| content.child(self.holiday(window, cx)),
                )
            });
        card(text("settingsPage.appearance.title"), content, true)
    }

    fn holiday(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let text = |key| self.catalog.text(key);
        let options = self.settings.holiday_options;
        let group = |key| {
            div()
                .min_w_0()
                .flex_grow(1.)
                .flex_basis(px(230.))
                .flex()
                .flex_col()
                .gap_4()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(ELEVATED))
                .p(px(14.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(MUTED))
                        .child(text(key)),
                )
        };
        div()
            .border_t_1()
            .border_color(rgb(ELEVATED))
            .pt_5()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_4()
            .child(
                group("settingsPage.holiday.designTitle")
                    .child(self.segmented(
                        "settingsPage.holiday.decorations",
                        options.ornaments,
                        [
                            (true, text("settingsPage.holiday.ornaments")),
                            (false, text("settingsPage.holiday.lights")),
                        ],
                        false,
                        cx,
                        |settings, value| settings.holiday_options.ornaments = value,
                    ))
                    .child(self.segmented(
                        "settingsPage.holiday.placement",
                        options.edges_only,
                        [
                            (false, text("settingsPage.holiday.fullWidth")),
                            (true, text("settingsPage.holiday.edges")),
                        ],
                        false,
                        cx,
                        |settings, value| settings.holiday_options.edges_only = value,
                    )),
            )
            .child(
                group("settingsPage.holiday.lightsTitle")
                    .child(self.select(
                        "settingsPage.holiday.lightMode",
                        options.light_mode,
                        [
                            (
                                HolidayLightMode::Wave,
                                text("settingsPage.holiday.modes.wave"),
                            ),
                            (
                                HolidayLightMode::Alternate,
                                text("settingsPage.holiday.modes.alternate"),
                            ),
                            (
                                HolidayLightMode::Twinkle,
                                text("settingsPage.holiday.modes.twinkle"),
                            ),
                            (
                                HolidayLightMode::Breathe,
                                text("settingsPage.holiday.modes.breathe"),
                            ),
                        ],
                        window,
                        cx,
                        |settings, value| settings.holiday_options.light_mode = value,
                    ))
                    .child(self.preference_toggle(
                        "settingsPage.holiday.coloredLights",
                        None,
                        options.colored_lights,
                        cx,
                        |settings, value| settings.holiday_options.colored_lights = value,
                    )),
            )
            .child(
                group("settingsPage.holiday.effectsTitle")
                    .child(self.preference_toggle(
                        "settingsPage.holiday.snow",
                        None,
                        options.snow,
                        cx,
                        |settings, value| settings.holiday_options.snow = value,
                    ))
                    .child(self.preference_toggle(
                        "settingsPage.holiday.cursorTrail",
                        None,
                        options.cursor_trail,
                        cx,
                        |settings, value| settings.holiday_options.cursor_trail = value,
                    )),
            )
    }

    fn hud_settings(&self, cx: &mut Context<Self>) -> Div {
        card(
            self.catalog
                .text("settingsPage.widgetDisplayOverride.title"),
            div()
                .flex()
                .flex_col()
                .gap_6()
                .child(self.preference_toggle(
                    "settingsPage.widgetDisplayOverride.hideAllTitle",
                    Some("settingsPage.widgetDisplayOverride.hideAllDesc"),
                    self.settings.hud.hide_all_widgets,
                    cx,
                    |settings, value| settings.hud.hide_all_widgets = value,
                ))
                .child(row_separator())
                .child(self.preference_toggle(
                    "settingsPage.gameIntegration.autoHideTitle",
                    Some("settingsPage.gameIntegration.autoHideDesc"),
                    self.settings.hud.hide_widgets_when_game_closed,
                    cx,
                    |settings, value| settings.hud.hide_widgets_when_game_closed = value,
                )),
            false,
        )
    }

    fn interaction_settings(&self, cx: &mut Context<Self>) -> Div {
        use mt_model::app::hotkeys::InteractHotkeyMode;
        let mode = self.settings.interact_behavior;
        card(
            self.catalog.text("settingsPage.interactionMode.title"),
            div()
                .flex()
                .flex_col()
                .gap_6()
                .child(self.toggle(
                    "settingsPage.interactionMode.dragModeTitle",
                    Some("settingsPage.interactionMode.dragModeDesc"),
                    self.interaction.mode() == HudMode::Drag,
                    cx,
                    |shell, cx| shell.set_mode(HudMode::Drag, cx),
                ))
                .child(row_separator())
                .child(self.toggle(
                    "settingsPage.interactionMode.interactModeTitle",
                    Some("settingsPage.interactionMode.interactModeDesc"),
                    self.interaction.mode() == HudMode::Interact,
                    cx,
                    |shell, cx| shell.set_mode(HudMode::Interact, cx),
                ))
                .child(row_separator())
                .child(
                    self.segmented(
                        "settingsPage.interactionMode.interactHotkeyModeTitle",
                        mode,
                        [
                            (
                                InteractHotkeyMode::Toggle,
                                self.catalog
                                    .text("settingsPage.interactionMode.interactToggle"),
                            ),
                            (
                                InteractHotkeyMode::Hold,
                                self.catalog
                                    .text("settingsPage.interactionMode.interactHold"),
                            ),
                        ],
                        false,
                        cx,
                        |settings, value| settings.interact_behavior = value,
                    ),
                )
                .when(mode == InteractHotkeyMode::Toggle, |fields| {
                    fields.child(row_separator()).child(self.segmented(
                        "settingsPage.interactionMode.interactAutoOffTitle",
                        self.settings.interact_seconds,
                        [0, 10, 15, 30, 60].map(|seconds| {
                            let label = if seconds == 0 {
                                self.catalog
                                    .text("settingsPage.interactionMode.interactAutoOffNever")
                            } else {
                                format!("{seconds}s")
                            };
                            (seconds, label)
                        }),
                        false,
                        cx,
                        |settings, value| settings.interact_seconds = value,
                    ))
                }),
            false,
        )
    }

    fn about(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let text = |key| self.catalog.text(key);
        let urls = links(self.catalog.language());
        let link_names = [
            (text("settingsPage.about.website"), Icon::Globe),
            ("GitHub".into(), Icon::GitHub),
            (text("releaseNotes.whatsNew"), Icon::Activity),
            ("Discord".into(), Icon::Discord),
        ];
        let buttons =
            div().flex().flex_wrap().gap(px(6.)).children(
                link_names.into_iter().zip(urls).enumerate().map(
                    |(index, ((label, symbol), url))| {
                        let control = chrome_button(("app-link", index), label.clone())
                            .h(px(32.))
                            .px(px(12.))
                            .gap_2()
                            .border_color(rgb(EDGE))
                            .rounded(px(4.))
                            .hover(|style| style.bg(rgb(RAISED)))
                            .child(icon(symbol, 14., WHITE, window))
                            .child(label)
                            .on_click(move |_, _, cx| cx.open_url(url));
                        self.scrollable_control(("app-link", index), control, cx)
                    },
                ),
            );

        card(
            text("settingsPage.about.title"),
            div()
                .flex()
                .flex_col()
                .gap_6()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child("Marble Trace")
                                .child(hint(format!("v{}", package_version()))),
                        )
                        .child(hint(text("settingsPage.about.tagline"))),
                )
                .child(row_separator())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(text("settingsPage.about.links"))
                        .child(buttons),
                )
                .child(row_separator())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(hint(text("settingsPage.about.independence")))
                        .child(hint(text("settingsPage.about.trademarks"))),
                ),
            false,
        )
    }
}
