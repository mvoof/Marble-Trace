use super::*;
use mt_app::screens::PlacedEditorScreen;

const SEARCH_THRESHOLD: usize = 8;

impl Layouts {
    pub(super) fn widget_list(
        &mut self,
        layout: &Layout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let screens = self.screens.borrow();
        let groups = screens.placed_editor_screens(
            &layout.id,
            self.screen_focus.as_deref(),
            &self.kept_hidden,
        );
        let count = groups.iter().map(|screen| screen.rows.len()).sum::<usize>();
        let mut panel = div()
            .id("layout-placed")
            .w(px(WIDGETS_WIDTH))
            .flex_shrink_0()
            .min_h_0()
            .flex()
            .flex_col()
            .font_family("Inter MT 400");
        let mut query = String::new();
        if count > SEARCH_THRESHOLD {
            let search = self.search.get_or_insert_with(|| {
                let placeholder = self.catalog.text("layoutWidgetPanel.search");
                let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
                cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
                    .detach();
                search
            });
            query = search.read(cx).value().trim().to_lowercase();
            panel = panel.child(
                mt_ui::line()
                    .mx(px(8.))
                    .mt(px(8.))
                    .mb(px(2.))
                    .px(px(8.))
                    .h(px(30.))
                    .gap(px(6.))
                    .flex_shrink_0()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(0x1d1f25))
                    .bg(rgb(SUNKEN))
                    .child(icon(Icon::Search, 12., TEXT_DIM, window))
                    .child(mt_ui::input::compact(search)),
            );
        }
        let mut list = div()
            .id("placed-widget-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(8.))
            .pt(px(6.))
            .pb(px(16.));
        let mut matched = query.is_empty();
        for (
            index,
            PlacedEditorScreen {
                monitor,
                target,
                page,
                rows,
            },
        ) in groups.into_iter().enumerate()
        {
            let collapsed = self.collapsed_screens.contains(&monitor.name);
            let heading = monitor.name.clone();
            let setting = monitor.name.clone();
            let add = monitor.name.clone();
            let count = rows.len();
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .when(index > 0, |group| group.mt(px(10.)))
                    .child(
                        mt_ui::line()
                            .gap(px(4.))
                            .pt(px(8.))
                            .pb(px(5.))
                            .pl(px(6.))
                            .pr(px(2.))
                            .bg(rgb(SIDEBAR))
                            .child(
                                mt_ui::line()
                                    .id(scoped_id("layout-list-screen", &heading))
                                    .role(Role::Button)
                                    .aria_label(heading.clone())
                                    .focusable()
                                    .tab_stop(true)
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(6.))
                                    .cursor_pointer()
                                    .text_size(px(11.))
                                    .text_color(rgb(TEXT_DIM))
                                    .hover(|button| button.text_color(rgb(MUTED)))
                                    .child(icon(
                                        if collapsed {
                                            Icon::ChevronRight
                                        } else {
                                            Icon::ChevronDown
                                        },
                                        12.,
                                        TEXT_DIM,
                                        window,
                                    ))
                                    .child(icon(
                                        if monitor.remote() {
                                            Icon::MonitorSmartphone
                                        } else {
                                            Icon::Monitor
                                        },
                                        12.,
                                        TEXT_DIM,
                                        window,
                                    ))
                                    .child(
                                        div()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(heading.to_uppercase()),
                                    )
                                    .child(
                                        div().font_family("JetBrains Mono").flex_shrink_0().child(
                                            format!(
                                                "{}×{}",
                                                monitor.bounds.width, monitor.bounds.height
                                            ),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .ml_auto()
                                            .font_family("JetBrains Mono")
                                            .child(count.to_string()),
                                    )
                                    .on_click(cx.listener(move |editor, _, _, cx| {
                                        if !editor.collapsed_screens.remove(&heading) {
                                            editor.collapsed_screens.insert(heading.clone());
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                row_action(
                                    scoped_id("layout-screen-add", &add),
                                    self.catalog.text("layoutEditor.addWidgetTooltip"),
                                    Icon::Plus,
                                    MUTED,
                                    window,
                                )
                                .on_click(cx.listener(
                                    move |editor, _, window, cx| {
                                        editor.open_add_menu(Some(add.clone()), window, cx);
                                    },
                                )),
                            )
                            .child(
                                row_action(
                                    scoped_id("layout-screen-settings", &setting),
                                    self.catalog.text("layoutEditor.screenPages.settings"),
                                    Icon::Settings,
                                    TEXT_DIM,
                                    window,
                                )
                                .on_click(cx.listener(
                                    move |editor, _, _, cx| {
                                        editor.target_screen = Some(setting.clone());
                                        editor.inspector_screen = true;
                                        editor.show_right = true;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(self.page_picker_navigation(
                        &target,
                        PagePickerSurface::Sidebar,
                        window,
                        cx,
                    )),
            );
            if !collapsed && count == 0 && query.is_empty() {
                let monitor = monitor.name.clone();
                list = list.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(8.))
                        .p(px(8.))
                        .text_size(px(12.))
                        .text_color(rgb(TEXT_DIM))
                        .child(self.catalog.text("layoutWidgetPanel.empty"))
                        .child(
                            toolbar_button(
                                scoped_id("layout-add-empty", &monitor),
                                self.catalog.text("layoutEditor.addWidgetTooltip"),
                                Some(self.catalog.text("layoutEditor.addWidget")),
                                Icon::Plus,
                                ToolbarStyle::Finish,
                                window,
                            )
                            .on_click(cx.listener(
                                move |editor, _, window, cx| {
                                    editor.open_add_menu(Some(monitor.clone()), window, cx);
                                },
                            )),
                        ),
                );
            }
            for row in rows {
                let widget = row.widget;
                let title = Widgets::title(&widget.r#type);
                if !title.to_lowercase().contains(&query) {
                    continue;
                }
                matched = true;
                if !collapsed {
                    let instance = InstanceId {
                        screen: target.clone(),
                        page: page.to_owned(),
                        widget: widget.id.clone(),
                    };
                    list = list.child(self.placed_row(
                        widget,
                        instance,
                        title,
                        (row.ordinal, row.copies),
                        window,
                        cx,
                    ));
                }
            }
        }
        panel.child(list.when(!matched, |list| {
            list.child(
                div()
                    .p(px(8.))
                    .text_size(px(12.))
                    .text_color(rgb(TEXT_DIM))
                    .child(self.catalog.text("layoutWidgetPanel.noMatch")),
            )
        }))
    }

    fn placed_row(
        &self,
        widget: &Widget,
        instance: InstanceId,
        name: String,
        (ordinal, count): (usize, usize),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let visible = widget.enabled;
        let selected = self.picked.as_ref() == Some(&instance);
        let hotkeys = widget.hotkeys.unwrap_or(ordinal == 1);
        let visibility = panel_target(&instance);
        let hotkey_target = visibility.clone();
        let keep = instance.clone();
        let removed = instance.clone();
        let kind = widget.r#type.clone();
        let hidden = "placed-widget-row";
        let title: AnyElement = if ordinal == 1 {
            div().truncate().child(name.clone()).into_any_element()
        } else {
            mt_ui::line()
                .gap(px(4.))
                .px(px(6.))
                .text_size(px(10.5))
                .font_family("JetBrains Mono")
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(EDGE))
                .bg(rgba(0xffffff0f))
                .child(icon(Icon::Copy, 10., MUTED, window))
                .child(format!("{ordinal}/{count}"))
                .into_any_element()
        };
        mt_ui::line()
            .id(scoped_id("layout-widget-entry", &widget.id))
            .group(hidden)
            .h(px(30.))
            .gap(px(6.))
            .pl(px(if ordinal > 1 { 20. } else { 4. }))
            .pr(px(4.))
            .mb(px(1.))
            .rounded(px(6.))
            .text_color(rgb(if selected { WHITE } else { MUTED }))
            .text_size(px(if ordinal > 1 { 12. } else { 12.5 }))
            .when(selected, |row| row.bg(rgb(RAISED)))
            .hover(|row| row.bg(rgba(0xffffff08)).text_color(rgb(WHITE)))
            .child(
                row_action(
                    scoped_id("layout-widget-visible", &widget.id),
                    self.catalog.text(if visible {
                        "layoutWidgetPanel.hide"
                    } else {
                        "layoutWidgetPanel.show"
                    }),
                    if visible { Icon::Eye } else { Icon::EyeOff },
                    if visible { MUTED } else { TEXT_DIM },
                    window,
                )
                .on_click(cx.listener(move |editor, _, _, cx| {
                    let target = visibility.clone();
                    if editor.perform(
                        Box::new(move |screens| {
                            screens.edit_widget(&target, WidgetEdit::Enabled(!visible))
                        }),
                        cx,
                    ) && visible
                    {
                        editor.kept_hidden.insert(keep.clone());
                    }
                })),
            )
            .child(
                div()
                    .id(scoped_id("layout-widget-row", &widget.id))
                    .role(Role::Button)
                    .focusable()
                    .tab_stop(true)
                    .aria_label(name)
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .when(!visible, |label| label.opacity(0.45))
                    .child(title)
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        if visible {
                            editor.select_instance(Some(instance.clone()), cx);
                            if let Some(focus) = &editor.focus {
                                window.focus(focus, cx);
                            }
                        }
                    })),
            )
            .child(
                row_action(
                    scoped_id("layout-widget-hotkeys", &widget.id),
                    self.catalog.text(if hotkeys {
                        "layoutWidgetPanel.hotkeysOn"
                    } else {
                        "layoutWidgetPanel.hotkeysOff"
                    }),
                    Icon::Keyboard,
                    if hotkeys { 0x4ade80 } else { TEXT_DIM },
                    window,
                )
                .when(!selected, |action| {
                    action
                        .invisible()
                        .group_hover(hidden, |action| action.visible())
                })
                .on_click(cx.listener(move |editor, _, _, cx| {
                    let target = hotkey_target.clone();
                    editor.perform(
                        Box::new(move |screens| {
                            screens.edit_widget(&target, WidgetEdit::Hotkeys(!hotkeys))
                        }),
                        cx,
                    );
                })),
            )
            .child(
                row_action(
                    scoped_id("layout-widget-delete", &widget.id),
                    self.catalog.text(if ordinal > 1 {
                        "layoutWidgetPanel.deleteCopy"
                    } else {
                        "layoutWidgetPanel.removeWidget"
                    }),
                    Icon::Trash,
                    0xff5a5a,
                    window,
                )
                .when(!selected, |action| {
                    action
                        .invisible()
                        .group_hover(hidden, |action| action.visible())
                })
                .on_click(cx.listener(move |editor, _, _, cx| {
                    let (target, kind) = (removed.clone(), kind.clone());
                    let was_selected = editor.picked.as_ref().is_some_and(|picked| {
                        picked.screen == target.screen
                            && picked.page == target.page
                            && (picked.widget == target.widget || ordinal == 1)
                    });
                    if editor.perform(
                        Box::new(move |screens| {
                            if ordinal > 1 {
                                screens.remove_copy(&target.screen, &target.widget)
                            } else {
                                screens
                                    .remove_type(&target.screen, &target.page, &kind)
                                    .map(|_| ())
                            }
                        }),
                        cx,
                    ) {
                        editor.kept_hidden.remove(&removed);
                        if was_selected {
                            editor.select_instance(None, cx);
                        }
                    }
                })),
            )
    }
}

fn row_action(
    id: ElementId,
    title: String,
    symbol: Icon,
    color: u32,
    window: &Window,
) -> Stateful<Div> {
    crate::shell::header::chrome_button(id, title)
        .size(px(20.))
        .rounded(px(4.))
        .hover(|button| button.bg(rgba(0xffffff0f)))
        .child(icon(symbol, 13., color, window))
}
