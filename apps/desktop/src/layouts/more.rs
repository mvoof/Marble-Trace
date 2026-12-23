use super::*;

const MIN_MORE_WIDTH: f32 = 282.;

impl Layouts {
    pub(super) fn toggle_more(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.grid_menu = !self.grid_menu;
        self.monitor_menu = false;
        self.add_menu = false;
        self.grid_anchor = position;
        self.more_select_open = false;
        self.more_pages_open = false;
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
        let mut menu = div()
            .id("layout-more-popover")
            .w(width)
            .p(px(5.))
            .flex()
            .flex_col()
            .rounded(px(7.))
            .shadow_lg()
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(BACKGROUND))
            .occlude()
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
            })
            .on_mouse_down_out(cx.listener(|editor, _, _, cx| {
                editor.grid_menu = false;
                cx.notify();
            }));
        let set = target_id.clone();
        let unavailable = self.file_busy || set.is_none();
        menu = menu.child(
            self.more_item(
                "set-layout-image",
                "layoutEditor.setBackgroundTooltip",
                Icon::Image,
                unavailable,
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
            menu = menu.child(self.more_pages(screen, id, window, cx)).child(
                self.more_item(
                    "layout-more-screen-settings",
                    "layoutEditor.screenPages.settings",
                    Icon::Settings,
                    false,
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
        Some(deferred(
            anchored()
                .position(self.grid_anchor + point(-width + px(10.), px(20.)))
                .snap_to_window()
                .child(menu),
        ))
    }

    fn more_grid(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let grid = self.screens.borrow().editor_grid();
        let shown = self
            .more_item(
                "layout-grid-shown",
                "layoutEditor.toggleGridTooltip",
                Icon::Grid,
                false,
                window,
            )
            .aria_selected(grid.shown)
            .when(grid.shown, |row| {
                row.child(div().flex_1())
                    .child(icon(Icon::Check, 12., WHITE, window))
            })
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
                window,
            )
            .aria_selected(grid.snap)
            .when(grid.snap, |row| {
                row.child(div().flex_1())
                    .child(icon(Icon::Check, 12., WHITE, window))
            })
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

    fn more_pages(
        &self,
        screen: &Monitor,
        id: ScreenId,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let current = self.screens.borrow().editor_page(&id).map(str::to_owned);
        let pages = screen.pages.as_deref().unwrap_or_default();
        let Some(index) = pages
            .iter()
            .position(|page| Some(page.id.as_str()) == current.as_deref())
        else {
            return div();
        };
        let label = |index: usize| {
            let mut args = mt_design::FluentArgs::new();
            args.set("number", index + 1);
            let page = &pages[index];
            if page.name.is_empty() {
                self.catalog
                    .format("layoutEditor.screenPages.number", &args)
            } else {
                page.name.clone()
            }
        };
        let previous = index.checked_sub(1);
        let next = (index + 1 < pages.len()).then_some(index + 1);
        let arrow = |step: Option<usize>, left: bool, cx: &mut Context<Self>| {
            let page = step.map(|step| pages[step].id.clone());
            let target = id.clone();
            let text = if left { "‹" } else { "›" };
            div()
                .id(if left {
                    "layout-more-page-previous"
                } else {
                    "layout-more-page-next"
                })
                .role(Role::Button)
                .aria_disabled(page.is_none())
                .focusable()
                .tab_stop(true)
                .text_size(px(14.))
                .size(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(if page.is_some() { WHITE } else { TEXT_DIM }))
                .child(text)
                .on_click(cx.listener(move |editor, _, _, cx| {
                    if let Some(page) = &page {
                        let target = target.clone();
                        let page = page.clone();
                        editor.perform(Box::new(move |screens| screens.select(&target, &page)), cx);
                    }
                }))
        };
        let page_label = label(index);
        div()
            .child(
                mt_ui::line()
                    .gap(px(3.))
                    .mx(px(3.))
                    .mr(px(28.))
                    .child(arrow(previous, true, cx))
                    .child(
                        mt_ui::line()
                            .id("layout-more-page-select")
                            .role(Role::Button)
                            .aria_label(page_label.clone())
                            .focusable()
                            .tab_stop(true)
                            .h(px(24.))
                            .flex_1()
                            .px(px(6.))
                            .border_1()
                            .border_color(rgb(EDGE))
                            .rounded(px(4.))
                            .text_size(px(12.))
                            .cursor_pointer()
                            .child(div().flex_1().truncate().child(page_label))
                            .child(icon(Icon::ChevronDown, 12., MUTED, window))
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.more_pages_open = !editor.more_pages_open;
                                cx.notify();
                            })),
                    )
                    .child(arrow(next, false, cx)),
            )
            .when(self.more_pages_open, |element| {
                element.children(pages.iter().enumerate().map(|(index, page)| {
                    let target = id.clone();
                    let page = page.id.clone();
                    let label = label(index);
                    mt_ui::line()
                        .id(scoped_id("layout-more-page-option", &page))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .h(px(24.))
                        .mx(px(22.))
                        .px(px(6.))
                        .text_size(px(12.))
                        .rounded(px(4.))
                        .hover(|style| style.bg(rgb(EDGE)))
                        .child(label)
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            let target = target.clone();
                            let page = page.clone();
                            editor.more_pages_open = false;
                            editor.perform(
                                Box::new(move |screens| screens.select(&target, &page)),
                                cx,
                            );
                        }))
                }))
            })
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
        window: &Window,
    ) -> Stateful<Div> {
        let label = self.catalog.text(key);
        mt_ui::line()
            .id(id.to_owned())
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_disabled(disabled)
            .h(px(28.))
            .px(px(8.))
            .gap(px(8.))
            .rounded(px(6.))
            .text_size(px(12.))
            .text_color(rgb(MUTED))
            .when(disabled, |row| row.opacity(0.35))
            .when(!disabled, |row| {
                row.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(EDGE)).text_color(rgb(WHITE)))
            })
            .child(icon(glyph, 14., TEXT_DIM, window))
            .child(div().min_w_0().flex_1().truncate().child(label))
    }
}
