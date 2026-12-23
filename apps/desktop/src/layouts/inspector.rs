use super::*;
use mt_app::screens::{Direction, Error};

impl Layouts {
    pub(super) fn inspector(
        &mut self,
        layout: &Layout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let trigger = |id, key, selected| {
            let label = self.catalog.text(key);
            div()
                .id(id)
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .aria_selected(selected)
                .focusable()
                .tab_stop(true)
                .flex_1()
                .h(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_family("Inter MT 400")
                .rounded(px(3.))
                .cursor_pointer()
                .text_color(rgb(if selected { WHITE } else { MUTED }))
                .when(selected, |segment| {
                    segment.bg(rgb(RAISED)).font_weight(FontWeight::SEMIBOLD)
                })
                .hover(|segment| segment.text_color(rgb(WHITE)))
                .child(label)
        };
        let mut inspector = div()
            .id("layout-inspector-panel")
            .w(px(PANEL_WIDTH))
            .flex_shrink_0()
            .overflow_y_scroll()
            .p(px(2.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                mt_ui::line()
                    .gap(px(2.))
                    .p(px(1.))
                    .bg(rgb(TRACK_SUNKEN))
                    .rounded(px(4.))
                    .child(
                        trigger(
                            "layout-inspector-widget",
                            "layoutEditor.inspectorTitle",
                            !self.inspector_screen,
                        )
                        .on_click(cx.listener(|editor, _, _, cx| {
                            editor.inspector_screen = false;
                            cx.notify();
                        })),
                    )
                    .child(
                        trigger(
                            "layout-inspector-screen",
                            "layoutEditor.inspectorScreen",
                            self.inspector_screen,
                        )
                        .on_click(cx.listener(|editor, _, _, cx| {
                            editor.inspector_screen = true;
                            cx.notify();
                        })),
                    ),
            );
        if self.inspector_screen {
            if let Some(target) = self.target(layout) {
                inspector = inspector.child(self.screen_controls(&target, window, cx));
            }
        } else if let Some(target) = self.picked.clone() {
            inspector = inspector.child(self.widget_controls(&target, layout, window, cx));
            if let Some(panel) = &self.panel {
                panel.update(cx, |panel, cx| {
                    panel.configure(self.catalog.language(), px(PANEL_WIDTH - 16.), None, cx)
                });
                inspector = inspector.child(panel.clone());
            }
        } else {
            inspector = inspector.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .justify_center()
                    .items_center()
                    .text_xs()
                    .font_family("Inter MT 400")
                    .text_color(rgb(TEXT_DIM))
                    .child(self.catalog.text("widgetSettings.selectToConfigure")),
            );
        }
        inspector
    }

    fn widget_controls(
        &self,
        target: &InstanceId,
        layout: &Layout,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let screens = self.screens.borrow();
        let Some(widget) = screens.editor_instance(target) else {
            return div();
        };
        let ordinal = screens
            .ordinal(&target.screen, &target.widget)
            .unwrap_or((1, 1));
        let header = mt_ui::line()
            .pb(px(6.))
            .gap(px(6.))
            .border_b_1()
            .border_color(rgba(0xffffff0f))
            .text_size(px(13.))
            .font_family("Inter MT 400")
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                div()
                    .truncate()
                    .flex_1()
                    .child(Widgets::title(&widget.r#type)),
            )
            .when(ordinal.1 > 1, |header| {
                header.child(
                    div()
                        .px(px(4.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(rgb(EDGE))
                        .text_size(px(10.))
                        .font_family("JetBrains Mono")
                        .child(format!("{}/{}", ordinal.0, ordinal.1)),
                )
            });
        let toggle = crate::shell::header::chrome_button(
            "layout-editor-actions",
            self.catalog.text("layoutEditor.inspectorActions"),
        )
        .justify_start()
        .gap(px(6.))
        .h(px(23.))
        .text_size(px(11.))
        .text_color(rgb(MUTED))
        .child(icon(
            if self.actions_open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            },
            10.,
            MUTED,
            window,
        ))
        .child(
            self.catalog
                .text("layoutEditor.inspectorActions")
                .to_uppercase(),
        )
        .on_click(cx.listener(|editor, _, _, cx| {
            editor.actions_open = !editor.actions_open;
            cx.notify();
        }));
        let panel = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(header)
            .child(toggle);
        if !self.actions_open {
            return panel;
        }
        let row = |title: String, control: AnyElement| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(8.))
                .mt(px(24.))
                .pt(px(24.))
                .border_t_1()
                .border_color(rgba(0xffffff0f))
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .mb(px(4.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(control)
        };
        let lock_title = self.catalog.text("layoutEditor.lockAspectRatio");
        let lock = div()
            .id("layout-widget-lock-ratio")
            .role(Role::Switch)
            .aria_label(lock_title.clone())
            .aria_selected(self.aspect_lock)
            .tab_stop(true)
            .cursor_pointer()
            .child(mt_ui::switch(self.aspect_lock, false))
            .on_click(cx.listener(|editor, _, _, cx| {
                editor.aspect_lock = !editor.aspect_lock;
                cx.notify();
            }));
        let mut actions = div()
            .flex()
            .flex_col()
            .p(px(20.))
            .rounded(px(6.))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(EDGE))
            .child(
                row(lock_title, lock.into_any_element())
                    .mt_0()
                    .pt_0()
                    .border_t(px(0.)),
            );
        if layout.monitors.len() > 1 {
            let placeholder = self.catalog.text("layoutEditor.moveToMonitorPlaceholder");
            let options = self
                .inspector_choice(
                    "layout-move-select",
                    placeholder,
                    self.move_targets_open,
                    window,
                )
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.move_targets_open = !editor.move_targets_open;
                    editor.copy_sources_open = false;
                    cx.notify();
                }));
            let options = div()
                .w_full()
                .child(options)
                .when(self.move_targets_open, |popover| {
                    popover.child(
                        div().rounded(px(4.)).bg(rgb(RAISED)).p(px(4.)).children(
                            layout
                                .monitors
                                .iter()
                                .filter(|screen| screen.name != target.screen.name)
                                .map(|screen| {
                                    let target = target.clone();
                                    let destination = ScreenId::new(&layout.id, &screen.name);
                                    self.inspector_choice(
                                        scoped_id("layout-move-target", &screen.name),
                                        screen.name.clone(),
                                        false,
                                        window,
                                    )
                                    .on_click(cx.listener(
                                        move |editor, _, _, cx| {
                                            editor.abort_gesture();
                                            let target = target.clone();
                                            let destination = destination.clone();
                                            let selected = Rc::new(RefCell::new(None));
                                            let result = selected.clone();
                                            if editor.perform(
                                                Box::new(move |screens| {
                                                    screens
                                                        .editor_instance(&target)
                                                        .ok_or(Error::Missing)?;
                                                    let page = screens
                                                        .editor_page(&destination)
                                                        .ok_or(Error::Missing)?
                                                        .to_owned();
                                                    screens.transfer(
                                                        &target.screen,
                                                        &target.widget,
                                                        &destination,
                                                        &page,
                                                    )?;
                                                    *result.borrow_mut() = Some(InstanceId {
                                                        screen: destination,
                                                        page,
                                                        widget: target.widget,
                                                    });
                                                    Ok(())
                                                }),
                                                cx,
                                            ) {
                                                let moved = selected.borrow_mut().take();
                                                if editor.screen_focus.is_some() {
                                                    editor.screen_focus = moved
                                                        .as_ref()
                                                        .map(|target| target.screen.name.clone());
                                                }
                                                editor.select_instance(moved, cx);
                                            }
                                        },
                                    ))
                                }),
                        ),
                    )
                });
            actions = actions.child(row(
                self.catalog.text("layoutEditor.moveToMonitor"),
                options.into_any_element(),
            ));
        }
        let sources = layout
            .monitors
            .iter()
            .flat_map(|screen| screen.widgets.iter().map(move |widget| (screen, widget)))
            .filter(|(_, other)| other.id != widget.id && other.r#type == widget.r#type)
            .collect::<Vec<_>>();
        if !sources.is_empty() {
            let placeholder = self
                .catalog
                .text("layoutEditor.copySettingsFromPlaceholder");
            let picker = self
                .inspector_choice(
                    "layout-copy-select",
                    placeholder,
                    self.copy_sources_open,
                    window,
                )
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.copy_sources_open = !editor.copy_sources_open;
                    editor.move_targets_open = false;
                    cx.notify();
                }));
            let picker = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(self.catalog.text("layoutEditor.copySettingsFromDesc")),
                )
                .child(picker)
                .when(self.copy_sources_open, |popover| {
                    popover.child(div().rounded(px(4.)).bg(rgb(RAISED)).p(px(4.)).children(
                        sources.into_iter().map(|(screen, widget)| {
                            let source_screen = ScreenId::new(&layout.id, &screen.name);
                            let (number, count) = screens
                                .ordinal(&source_screen, &widget.id)
                                .unwrap_or((1, 1));
                            let title = format!("{} · {number}/{count}", screen.name);
                            let source = widget.id.clone();
                            let target = target.clone();
                            self.inspector_choice(
                                scoped_id("layout-copy-source", &source),
                                title,
                                false,
                                window,
                            )
                            .on_click(cx.listener(
                                move |editor, _, _, cx| {
                                    let (target, source) = (target.clone(), source.clone());
                                    editor.copy_sources_open = false;
                                    editor.perform(
                                        Box::new(move |screens| {
                                            screens
                                                .editor_instance(&target)
                                                .ok_or(Error::Missing)?;
                                            screens.copy_settings(
                                                &target.screen,
                                                &target.widget,
                                                &source,
                                            )
                                        }),
                                        cx,
                                    );
                                },
                            ))
                        }),
                    ))
                });
            actions = actions.child(row(
                self.catalog.text("layoutEditor.copySettingsFrom"),
                picker.into_any_element(),
            ));
        }
        let reset_target = target.clone();
        let reset = self
            .inspector_button(
                "layout-widget-reset",
                "layoutEditor.reset",
                Icon::RotateCcw,
                true,
                window,
            )
            .on_click(cx.listener(move |editor, _, _, cx| {
                let target = reset_target.clone();
                editor.confirmation = Some(Confirmation {
                    title: editor.catalog.text("layoutEditor.resetSettingsConfirm"),
                    action: "layoutEditor.resetSettingsOk",
                    edit: Box::new(move |screens| {
                        screens.editor_instance(&target).ok_or(Error::Missing)?;
                        screens.reset_settings(&target.screen, &target.widget)
                    }),
                });
                cx.notify();
            }));
        actions = actions.child(row(
            self.catalog.text("layoutEditor.resetSettings"),
            reset.into_any_element(),
        ));
        let order = mt_ui::line().gap(px(4.)).children(
            [
                (
                    true,
                    "layout-widget-front",
                    "layoutEditor.bringToFront",
                    Icon::BringToFront,
                ),
                (
                    false,
                    "layout-widget-back",
                    "layoutEditor.sendToBack",
                    Icon::SendToBack,
                ),
            ]
            .into_iter()
            .map(|(front, id, key, symbol)| {
                let target = target.clone();
                self.inspector_button(id, key, symbol, false, window)
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let target = target.clone();
                        editor
                            .perform(Box::new(move |screens| screens.restack(&target, front)), cx);
                    }))
            }),
        );
        actions = actions.child(row(
            self.catalog.text("layoutEditor.layerOrder"),
            order.into_any_element(),
        ));
        let duplicate = target.clone();
        let copy = self
            .inspector_button(
                "layout-widget-duplicate",
                "layoutEditor.duplicate",
                Icon::Copy,
                true,
                window,
            )
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.abort_gesture();
                let source = duplicate.clone();
                let selected = Rc::new(RefCell::new(None));
                let result = selected.clone();
                if editor.perform(
                    Box::new(move |screens| {
                        screens.editor_instance(&source).ok_or(Error::Missing)?;
                        let widget = screens.duplicate(&source.screen, &source.widget)?;
                        *result.borrow_mut() = Some(InstanceId { widget, ..source });
                        Ok(())
                    }),
                    cx,
                ) {
                    editor.select_instance(selected.borrow_mut().take(), cx);
                    if let Some(focus) = &editor.focus {
                        window.focus(focus, cx);
                    }
                }
            }));
        actions = actions.child(row(
            self.catalog.text("layoutEditor.duplicateWidget"),
            copy.into_any_element(),
        ));
        let anchors = [Anchor::Start, Anchor::Center, Anchor::End];
        let buttons = [
            [
                ("topLeft", Icon::ArrowUpLeft),
                ("topCenter", Icon::ArrowUp),
                ("topRight", Icon::ArrowUpRight),
            ],
            [
                ("middleLeft", Icon::ArrowLeft),
                ("center", Icon::Maximize),
                ("middleRight", Icon::ArrowRight),
            ],
            [
                ("bottomLeft", Icon::ArrowDownLeft),
                ("bottomCenter", Icon::ArrowDown),
                ("bottomRight", Icon::ArrowDownRight),
            ],
        ];
        let placement = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child(self.catalog.text("layoutEditor.quickPlacementDesc")),
            )
            .children(buttons.into_iter().enumerate().map(|(row, buttons)| {
                mt_ui::line()
                    .gap(px(4.))
                    .children(buttons.into_iter().enumerate().map(|(col, (key, symbol))| {
                        let target = target.clone();
                        let horizontal = anchors[col];
                        let vertical = anchors[row];
                        let label = self.catalog.text(&format!("overlayPlacement.{key}"));
                        crate::shell::header::chrome_button(key, label)
                            .w(px(28.))
                            .h(px(24.))
                            .border_color(rgb(EDGE))
                            .rounded(px(4.))
                            .hover(|style| style.bg(rgb(RAISED)))
                            .child(icon(symbol, 14., WHITE, window))
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                let target = target.clone();
                                editor.perform(
                                    Box::new(move |screens| {
                                        let widget = screens
                                            .editor_instance(&target)
                                            .ok_or(Error::Missing)?;
                                        let stored = Geometry::from(&widget.frame);
                                        let screen =
                                            screens.screen(&target.screen).ok_or(Error::Missing)?;
                                        let area = Geometry {
                                            origin: Position::default(),
                                            ..Geometry::from(&screen.bounds)
                                        };
                                        let origin = stored.aligned(area, horizontal, vertical);
                                        screens
                                            .place_instance(&target, Geometry { origin, ..stored })
                                    }),
                                    cx,
                                );
                            }))
                    }))
            }));
        panel.child(actions.child(row(
            self.catalog.text("layoutEditor.quickPlacement"),
            placement.into_any_element(),
        )))
    }

    fn inspector_choice(
        &self,
        id: impl Into<ElementId>,
        title: String,
        expanded: bool,
        window: &Window,
    ) -> Stateful<Div> {
        crate::shell::header::chrome_button(id, title.clone())
            .w_full()
            .h(px(24.))
            .px(px(6.))
            .aria_expanded(expanded)
            .gap(px(4.))
            .rounded(px(4.))
            .border_color(rgb(EDGE))
            .text_size(px(12.))
            .text_color(rgb(MUTED))
            .bg(rgb(BACKGROUND))
            .hover(|style| style.text_color(rgb(WHITE)))
            .child(div().flex_1().min_w_0().truncate().child(title))
            .child(icon(
                if expanded {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                },
                12.,
                MUTED,
                window,
            ))
    }

    fn inspector_button(
        &self,
        id: &'static str,
        key: &'static str,
        symbol: Icon,
        label: bool,
        window: &Window,
    ) -> Stateful<Div> {
        let title = self.catalog.text(key);
        crate::shell::header::chrome_button(id, title.clone())
            .h(px(24.))
            .px(px(6.))
            .gap(px(5.))
            .rounded(px(4.))
            .border_color(rgb(EDGE))
            .text_size(px(12.))
            .hover(|style| style.bg(rgb(RAISED)))
            .child(icon(symbol, 14., WHITE, window))
            .when(label, |button| button.child(title))
    }

    fn screen_controls(
        &mut self,
        target: &ScreenId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (screen, page) = {
            let screens = self.screens.borrow();
            let Some(screen) = screens.screen(target).cloned() else {
                return div();
            };
            (
                screen,
                screens.editor_page(target).unwrap_or_default().to_owned(),
            )
        };
        let pages = screen.pages.as_deref().unwrap_or_default();
        let index = pages
            .iter()
            .position(|entry| entry.id == page)
            .unwrap_or_default();
        let remove_screen = target.clone();
        let previous_screen = target.clone();
        let next_screen = target.clone();
        let new_screen = target.clone();
        let delete_page = target.clone();
        let delete_key = page.to_owned();
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(screen.name.clone()),
            )
            .child(
                div()
                    .text_color(rgb(MUTED))
                    .child(format!("{}×{}", screen.bounds.width, screen.bounds.height)),
            )
            .child(
                mt_ui::line()
                    .flex_wrap()
                    .when(pages.len() > 1, |row| {
                        row.child(
                            self.button(
                                "layout-page-previous",
                                "layoutEditor.screenPages.previous",
                                false,
                            )
                            .on_click(cx.listener(
                                move |editor, _, _, cx| {
                                    editor.abort_gesture();
                                    let target = previous_screen.clone();
                                    editor.perform(
                                        Box::new(move |screens| {
                                            screens.cycle(
                                                &target,
                                                Direction::Previous,
                                                std::time::Instant::now(),
                                            )
                                        }),
                                        cx,
                                    );
                                },
                            )),
                        )
                        .child(
                            self.button("layout-page-next", "layoutEditor.screenPages.next", false)
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    editor.abort_gesture();
                                    let target = next_screen.clone();
                                    editor.perform(
                                        Box::new(move |screens| {
                                            screens.cycle(
                                                &target,
                                                Direction::Next,
                                                std::time::Instant::now(),
                                            )
                                        }),
                                        cx,
                                    );
                                })),
                        )
                    })
                    .child(
                        self.button("layout-page-add", "layoutEditor.screenPages.add", false)
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                let target = new_screen.clone();
                                editor.abort_gesture();
                                editor.perform(
                                    Box::new(move |screens| {
                                        let screen =
                                            screens.screen(&target).ok_or(Error::Missing)?;
                                        let key = (2..)
                                            .map(|index| format!("page-{index}"))
                                            .find(|key| {
                                                screen
                                                    .pages
                                                    .iter()
                                                    .flatten()
                                                    .all(|page| &page.id != key)
                                            })
                                            .ok_or(Error::Duplicate)?;
                                        screens.add_page(&target, &key)
                                    }),
                                    cx,
                                );
                            })),
                    ),
            );
        if let Some(current) = pages.get(index) {
            panel = panel.child(self.page_name_field(target, current, window, cx));
            let target = target.clone();
            let key = page.to_owned();
            let hold = current.hold_to_show.unwrap_or(false);
            panel = panel.child(
                self.button(
                    "layout-page-hold",
                    "layoutEditor.screenPages.holdMode",
                    hold,
                )
                .on_click(cx.listener(move |editor, _, _, cx| {
                    let (target, key) = (target.clone(), key.clone());
                    editor.perform(
                        Box::new(move |screens| screens.set_page_hold(&target, &key, !hold)),
                        cx,
                    );
                })),
            );
        }
        if pages.len() > 1 {
            panel = panel
                .child(
                    mt_ui::line().flex_wrap().children(
                        [
                            (
                                index.checked_sub(1),
                                "layout-page-up",
                                "layoutEditor.screenPages.moveEarlier",
                            ),
                            (
                                (index + 1 < pages.len()).then_some(index + 1),
                                "layout-page-down",
                                "layoutEditor.screenPages.moveLater",
                            ),
                        ]
                        .into_iter()
                        .filter_map(|(to, id, text)| {
                            let to = to?;
                            let screen = target.clone();
                            let page = page.to_owned();
                            Some(self.button(id, text, false).on_click(cx.listener(
                                move |editor, _, _, cx| {
                                    let (screen, page) = (screen.clone(), page.clone());
                                    editor.perform(
                                        Box::new(move |screens| {
                                            screens.move_page(&screen, &page, to)
                                        }),
                                        cx,
                                    );
                                },
                            )))
                        }),
                    ),
                )
                .child(
                    self.button(
                        "layout-page-delete",
                        "layoutEditor.screenPages.delete",
                        false,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let (screen, page) = (delete_page.clone(), delete_key.clone());
                        let edit: Edit =
                            Box::new(move |screens| screens.delete_page(&screen, &page));
                        if editor
                            .screens
                            .borrow()
                            .screen(&delete_page)
                            .is_some_and(|monitor| {
                                monitor
                                    .widgets
                                    .iter()
                                    .any(|widget| widget.page_id.as_deref() == Some(&delete_key))
                            })
                        {
                            editor.confirmation = Some(Confirmation {
                                title: editor
                                    .catalog
                                    .text("layoutEditor.screenPages.deleteConfirm"),
                                action: "layoutEditor.delete",
                                edit,
                            });
                            cx.notify();
                        } else {
                            editor.perform(edit, cx);
                        }
                    })),
                );
        }
        let count = screen.widgets.len() as u32;
        panel.child(
            self.button("layout-screen-remove", "layoutEditor.removeMonitor", false)
                .on_click(cx.listener(move |editor, _, _, cx| {
                    let screen = remove_screen.clone();
                    let edit: Edit = Box::new(move |screens| screens.remove_screen(&screen));
                    if count > 0 {
                        editor.confirmation = Some(Confirmation {
                            title: editor
                                .catalog
                                .count("layoutList.removeMonitorWithWidgets", count),
                            action: "layoutEditor.delete",
                            edit,
                        });
                        cx.notify();
                    } else {
                        editor.perform(edit, cx);
                    }
                })),
        )
    }

    fn page_name_field(
        &mut self,
        screen: &ScreenId,
        page: &mt_app::profile::schema::Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let label = self.catalog.text("layoutEditor.screenPages.name");
        if self
            .page_name
            .as_ref()
            .is_none_or(|(target, id, _)| target != screen || id != &page.id)
        {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(page.name.clone())
                    .placeholder(label.clone())
            });
            let target = screen.clone();
            let key = page.id.clone();
            cx.subscribe_in(&input, window, move |editor, input, event, _, cx| {
                if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur)
                    || !editor
                        .page_name
                        .as_ref()
                        .is_some_and(|(_, _, field)| field == input)
                {
                    return;
                }
                let name = input.read(cx).value().trim().to_owned();
                let (screen, key) = (target.clone(), key.clone());
                editor.perform(
                    Box::new(move |screens| screens.rename_page(&screen, &key, &name)),
                    cx,
                );
            })
            .detach();
            self.page_name = Some((screen.clone(), page.id.clone(), input));
        }
        div()
            .child(div().text_xs().text_color(rgb(MUTED)).child(label))
            .children(
                self.page_name
                    .as_ref()
                    .map(|(_, _, input)| mt_ui::input::field(input, window, cx)),
            )
    }
}
