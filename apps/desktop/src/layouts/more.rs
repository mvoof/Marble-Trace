use super::*;
use mt_ui::{
    popover::{self, Dismiss, Placement},
    toolbar::{self, MenuItem, PanelStyle},
};

const MIN_MORE_WIDTH: f32 = 282.;

impl Layouts {
    pub(super) fn more_trigger(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let anchor = self
            .more_anchor
            .borrow_mut()
            .get_or_insert_with(|| PickerAnchor::new(cx))
            .clone();
        anchor
            .track(
                self.icon_button(
                    "layout-grid",
                    "layoutEditor.moreTools",
                    Icon::More,
                    self.grid_menu,
                    window,
                ),
                self.grid_menu,
                cx,
            )
            .on_click(cx.listener(|editor, _, _, cx| editor.toggle_more(cx)))
            .on_key_down(cx.listener(|editor, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && editor.grid_menu {
                    editor.grid_menu = false;
                    editor.page_menu = None;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
    }

    fn toggle_more(&mut self, cx: &mut Context<Self>) {
        self.grid_menu = !self.grid_menu;
        self.monitor_menu = false;
        self.add_menu = false;
        self.more_select_open = false;
        self.page_menu = None;
        if self.grid_menu {
            let screens = self.screens.borrow();
            self.more_target = self.screen_focus.clone().or_else(|| {
                let layout = screens.layout(screens.editor()?)?;
                (layout.monitors.len() == 1).then(|| layout.monitors[0].name.clone())
            });
        }
        cx.notify();
    }

    pub(super) fn more_popover(
        &self,
        layout: &Layout,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.grid_menu {
            return None;
        }
        let label = self.catalog.text("layoutEditor.setBackgroundTooltip");
        let run = window.text_style().to_run(label.len());
        let label_width = window
            .text_system()
            .shape_line(label.into(), px(12.), &[run], None)
            .width();
        let width = (label_width + px(56.))
            .max(px(MIN_MORE_WIDTH))
            .min(window.viewport_size().width - px(16.));
        let target = self
            .more_target
            .as_ref()
            .and_then(|name| layout.monitors.iter().find(|monitor| &monitor.name == name));
        let placeholder = self.catalog.text("layoutEditor.monitorPlaceholder");
        let value = target.map_or_else(|| placeholder.clone(), |screen| screen.name.clone());
        let target_id = target.map(|screen| ScreenId::new(&layout.id, &screen.name));
        let anchor = self.more_anchor.borrow().as_ref()?.clone();
        let mut menu = toolbar::panel("layout-more-popover", width, PanelStyle::Menu)
            .child(self.menu_heading("layoutEditor.grid"))
            .child(self.more_grid(window, cx))
            .child(
                div()
                    .mt(px(4.))
                    .border_t_1()
                    .border_color(rgb(EDGE))
                    .child(self.menu_heading("layoutEditor.screens")),
            )
            .child(
                mt_ui::line()
                    .id("background-monitor-select")
                    .role(Role::Button)
                    .aria_label(placeholder)
                    .h(px(28.))
                    .mx(px(4.))
                    .px(px(8.))
                    .border_1()
                    .border_color(rgb(EDGE))
                    .rounded(px(5.))
                    .text_size(px(12.))
                    .bg(rgb(RAISED))
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .aria_disabled(layout.monitors.is_empty())
                    .child(div().flex_1().truncate().child(value))
                    .child(icon(Icon::ChevronDown, 12., MUTED, window))
                    .on_click(cx.listener(|editor, _, _, cx| {
                        editor.more_select_open = !editor.more_select_open;
                        cx.notify();
                    })),
            )
            .when(self.more_select_open, |popover| {
                popover.child(
                    div()
                        .id("background-monitors")
                        .max_h(px(144.))
                        .overflow_y_scroll()
                        .children(layout.monitors.iter().map(|screen| {
                            let name = screen.name.clone();
                            mt_ui::line()
                                .id(scoped_id("select-background-screen", &name))
                                .role(Role::Button)
                                .aria_label(name.clone())
                                .focusable()
                                .tab_stop(true)
                                .cursor_pointer()
                                .h(px(26.))
                                .px(px(8.))
                                .rounded(px(5.))
                                .hover(|style| style.bg(rgb(EDGE)))
                                .text_size(px(12.))
                                .child(name.clone())
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    editor.more_target = Some(name.clone());
                                    editor.more_select_open = false;
                                    cx.notify();
                                }))
                        })),
                )
            });
        let set = target_id.clone();
        let unavailable = self.file_busy || set.is_none();
        menu = menu.child(
            self.more_item(
                "set-layout-image",
                "layoutEditor.setBackgroundTooltip",
                Icon::Image,
                unavailable,
                None,
                window,
            )
            .on_click(cx.listener(move |editor, _, window, cx| {
                if !unavailable {
                    if let Some(target) = &set {
                        editor.grid_menu = false;
                        editor.set_image(target.clone(), window, cx);
                    }
                }
            })),
        );
        if let Some(target) = target_id {
            if self.screens.borrow().background(&target).is_some() {
                menu = menu.child(
                    self.more_item(
                        "clear-layout-image",
                        "layoutEditor.clearBackgroundTooltip",
                        Icon::ImageOff,
                        self.file_busy,
                        None,
                        window,
                    )
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        if !editor.file_busy {
                            editor.grid_menu = false;
                            editor.commit_image(target.clone(), None, window, cx);
                        }
                    })),
                );
            }
        }
        if let Some(screen) = target {
            let id = ScreenId::new(&layout.id, &screen.name);
            let settings_name = screen.name.clone();
            menu = menu
                .child(self.page_picker_navigation(&id, PagePickerSurface::More, window, cx))
                .child(
                    self.more_item(
                        "layout-more-screen-settings",
                        "layoutEditor.screenPages.settings",
                        Icon::Settings,
                        false,
                        None,
                        window,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        editor.grid_menu = false;
                        editor.target_screen = Some(settings_name.clone());
                        editor.inspector_screen = true;
                        editor.show_right = true;
                        cx.notify();
                    })),
                );
        }
        Some(anchor.popup(menu, popover::Position {
            placement: Placement::BelowTriggerEnd, gap: toolbar::GAP, priority: 2,
        }, cx, |editor, dismiss, _, cx| {
            if matches!(dismiss, Dismiss::Outside(position) if editor.inside_more_pages(position)) {
                return;
            }
            editor.grid_menu = false;
            editor.page_menu = None;
            cx.notify();
        }))
    }

    fn more_grid(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let grid = self.screens.borrow().editor_grid();
        let shown = self
            .more_item(
                "layout-grid-shown",
                "layoutEditor.toggleGridTooltip",
                Icon::Grid,
                false,
                Some(grid.shown),
                window,
            )
            .on_click(cx.listener(move |editor, _, _, cx| {
                editor.perform(
                    Box::new(move |screens| {
                        screens.set_editor_grid(EditorGrid {
                            shown: !grid.shown,
                            ..grid
                        })
                    }),
                    cx,
                );
            }));
        let snap = self
            .more_item(
                "layout-grid-snap",
                "layoutEditor.snapToGridTooltip",
                Icon::Magnet,
                false,
                Some(grid.snap),
                window,
            )
            .on_click(cx.listener(move |editor, _, _, cx| {
                editor.perform(
                    Box::new(move |screens| {
                        screens.set_editor_grid(EditorGrid {
                            snap: !grid.snap,
                            ..grid
                        })
                    }),
                    cx,
                );
            }));
        div()
            .child(shown)
            .child(
                mt_ui::line()
                    .ml(px(30.))
                    .mr(px(6.))
                    .h(px(26.))
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(7.))
                    .bg(rgb(TRACK_SUNKEN))
                    .children(GRID_STEPS.into_iter().map(|step| {
                        let text = step.to_string();
                        div()
                            .id(("layout-grid-step", step as usize))
                            .role(Role::Button)
                            .aria_label(text.clone())
                            .aria_selected(step == grid.step)
                            .focusable()
                            .tab_stop(true)
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .font_family("JetBrains Mono")
                            .rounded(px(5.))
                            .cursor_pointer()
                            .text_color(rgb(if step == grid.step { WHITE } else { MUTED }))
                            .when(step == grid.step, |segment| segment.bg(rgb(RAISED)))
                            .child(text)
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                editor.perform(
                                    Box::new(move |screens| {
                                        screens.set_editor_grid(EditorGrid { step, ..grid })
                                    }),
                                    cx,
                                );
                            }))
                    })),
            )
            .child(snap)
    }

    fn menu_heading(&self, key: &str) -> Div {
        div()
            .px(px(8.))
            .pt(px(4.))
            .pb(px(2.))
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT_DIM))
            .child(self.catalog.text(key).to_uppercase())
    }

    fn more_item(
        &self,
        id: &str,
        key: &str,
        glyph: Icon,
        disabled: bool,
        checked: Option<bool>,
        window: &Window,
    ) -> Stateful<Div> {
        toolbar::item(
            id.to_owned(),
            MenuItem {
                label: self.catalog.text(key),
                note: None,
                checked,
                wrap: false,
            },
            Some(icon(glyph, 14., TEXT_DIM, window)),
            || icon(Icon::Check, 14., WHITE, window),
        )
        .when(disabled, |row| {
            row.aria_disabled(true)
                .opacity(0.35)
                .tab_stop(false)
                .cursor_default()
        })
    }
}
