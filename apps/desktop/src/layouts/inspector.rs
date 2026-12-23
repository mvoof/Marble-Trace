use super::*;
use mt_app::screens::{Direction, Error};

impl Layouts {
    pub(super) fn inspector(
        &mut self,
        layout: &Layout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let mut inspector = div()
            .id("layout-inspector-panel")
            .w(px(PANEL_WIDTH))
            .flex_shrink_0()
            .overflow_y_scroll()
            .bg(rgb(SIDEBAR))
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                mt_ui::line()
                    .gap(px(2.))
                    .p(px(2.))
                    .bg(rgb(BACKGROUND))
                    .child(
                        self.button(
                            "layout-inspector-widget",
                            "layoutEditor.inspectorTitle",
                            !self.inspector_screen,
                        )
                        .flex_1()
                        .on_click(cx.listener(|editor, _, _, cx| {
                            editor.inspector_screen = false;
                            cx.notify();
                        })),
                    )
                    .child(
                        self.button(
                            "layout-inspector-screen",
                            "layoutEditor.inspectorScreen",
                            self.inspector_screen,
                        )
                        .flex_1()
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
            inspector = inspector.child(self.widget_controls(&target, layout, cx));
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
                    .text_color(rgb(MUTED))
                    .child(self.catalog.text("widgetSettings.selectToConfigure")),
            );
        }
        inspector
    }

    fn widget_controls(&self, target: &InstanceId, layout: &Layout, cx: &mut Context<Self>) -> Div {
        let screens = self.screens.borrow();
        let Some(widget) = screens.editor_instance(target) else {
            return div();
        };
        let header = div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(widget_title(widget, &screens, target)),
            )
            .child(
                self.button(
                    "layout-editor-actions",
                    "layoutEditor.inspectorActions",
                    self.actions_open,
                )
                .justify_start()
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.actions_open = !editor.actions_open;
                    cx.notify();
                })),
            );
        if !self.actions_open {
            return header;
        }
        let duplicate = target.clone();
        let mut actions = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(header)
            .child(
                mt_ui::line()
                    .flex_wrap()
                    .child(
                        self.button("layout-widget-duplicate", "layoutEditor.duplicate", false)
                            .on_click(cx.listener(move |editor, _, window, cx| {
                                editor.abort_gesture();
                                let source = duplicate.clone();
                                let picked = Rc::new(std::cell::RefCell::new(None));
                                let result = picked.clone();
                                if editor.perform(
                                    Box::new(move |screens| {
                                        screens.editor_instance(&source).ok_or(Error::Missing)?;
                                        let widget =
                                            screens.duplicate(&source.screen, &source.widget)?;
                                        *result.borrow_mut() =
                                            Some(InstanceId { widget, ..source });
                                        Ok(())
                                    }),
                                    cx,
                                ) {
                                    editor.select_instance(picked.borrow_mut().take(), cx);
                                    if let Some(focus) = &editor.focus {
                                        window.focus(focus, cx);
                                    }
                                }
                            })),
                    )
                    .child(
                        self.button(
                            "layout-widget-lock-ratio",
                            "layoutEditor.lockAspectRatio",
                            self.aspect_lock,
                        )
                        .on_click(cx.listener(|editor, _, _, cx| {
                            editor.aspect_lock = !editor.aspect_lock;
                            cx.notify();
                        })),
                    ),
            )
            .child(
                mt_ui::line().flex_wrap().children(
                    [
                        (true, "layout-widget-front", "layoutEditor.bringToFront"),
                        (false, "layout-widget-back", "layoutEditor.sendToBack"),
                    ]
                    .into_iter()
                    .map(|(front, id, key)| {
                        let target = target.clone();
                        self.button(id, key, false).on_click(cx.listener(
                            move |editor, _, _, cx| {
                                let target = target.clone();
                                editor.perform(
                                    Box::new(move |screens| screens.restack(&target, front)),
                                    cx,
                                );
                            },
                        ))
                    }),
                ),
            );
        if screens
            .ordinal(&target.screen, &target.widget)
            .is_some_and(|(ordinal, _)| ordinal > 1)
        {
            let target = target.clone();
            actions = actions.child(
                self.button(
                    "layout-widget-delete-copy",
                    "layoutEditor.deleteWidgetCopy",
                    false,
                )
                .on_click(cx.listener(move |editor, _, _, cx| {
                    let target = target.clone();
                    editor.confirmation = Some(Confirmation {
                        title: editor.catalog.text("layoutEditor.deleteWidgetCopy"),
                        action: "layoutEditor.delete",
                        edit: Box::new(move |screens| {
                            screens.editor_instance(&target).ok_or(Error::Missing)?;
                            screens.remove_copy(&target.screen, &target.widget)
                        }),
                    });
                    cx.notify();
                })),
            );
        }
        let anchors = [
            (Anchor::Start, ["↖", "↑", "↗"]),
            (Anchor::Center, ["←", "•", "→"]),
            (Anchor::End, ["↙", "↓", "↘"]),
        ];
        actions = actions.child(
            div()
                .text_color(rgb(MUTED))
                .child(self.catalog.text("layoutEditor.quickPlacement")),
        );
        for (row, (vertical, arrows)) in anchors.into_iter().enumerate() {
            let buttons = [Anchor::Start, Anchor::Center, Anchor::End]
                .into_iter()
                .zip(arrows)
                .enumerate()
                .map(|(col, (horizontal, arrow))| {
                    let target = target.clone();
                    mt_ui::button(("layout-align", row * 3 + col), arrow, false)
                        .w(px(32.))
                        .aria_label(format!(
                            "{} {arrow}",
                            self.catalog.text("layoutEditor.quickPlacement")
                        ))
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            let target = target.clone();
                            editor.perform(
                                Box::new(move |screens| {
                                    let widget =
                                        screens.editor_instance(&target).ok_or(Error::Missing)?;
                                    let stored = Geometry::from(&widget.frame);
                                    let screen =
                                        screens.screen(&target.screen).ok_or(Error::Missing)?;
                                    let area = Geometry {
                                        origin: Position::default(),
                                        ..Geometry::from(&screen.bounds)
                                    };
                                    let origin = stored.aligned(area, horizontal, vertical);
                                    screens.place_instance(&target, Geometry { origin, ..stored })
                                }),
                                cx,
                            );
                        }))
                });
            actions = actions.child(mt_ui::line().gap(px(4.)).children(buttons));
        }
        if layout.monitors.len() > 1 {
            actions = actions.child(
                div()
                    .text_color(rgb(MUTED))
                    .child(self.catalog.text("layoutEditor.moveToMonitor")),
            );
            for screen in layout
                .monitors
                .iter()
                .filter(|screen| screen.name != target.screen.name)
            {
                let target = target.clone();
                let destination = ScreenId::new(&layout.id, &screen.name);
                actions = actions.child(
                    mt_ui::button(
                        scoped_id("layout-move-target", screen.name.clone()),
                        screen.name.clone(),
                        false,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        editor.abort_gesture();
                        let target = target.clone();
                        let destination = destination.clone();
                        let picked = Rc::new(std::cell::RefCell::new(None));
                        let result = picked.clone();
                        if editor.perform(
                            Box::new(move |screens| {
                                screens.editor_instance(&target).ok_or(Error::Missing)?;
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
                            if editor.screen_focus.is_some() {
                                let moved = picked.borrow();
                                editor.screen_focus =
                                    moved.as_ref().map(|target| target.screen.name.clone());
                            }
                            editor.select_instance(picked.borrow_mut().take(), cx);
                        }
                    })),
                );
            }
        }
        let sources = layout
            .monitors
            .iter()
            .flat_map(|screen| screen.widgets.iter().map(move |widget| (screen, widget)))
            .filter(|(_, other)| other.id != widget.id && other.r#type == widget.r#type);
        let mut sources = sources.peekable();
        if sources.peek().is_some() {
            actions = actions.child(
                div()
                    .text_color(rgb(MUTED))
                    .child(self.catalog.text("layoutEditor.copySettingsFrom")),
            );
            for (screen, widget) in sources {
                let source_screen = ScreenId::new(&layout.id, &screen.name);
                let source_target = InstanceId {
                    screen: source_screen,
                    page: widget.page_id.clone().unwrap_or_default(),
                    widget: widget.id.clone(),
                };
                let (number, page_name) = screen
                    .pages
                    .iter()
                    .flatten()
                    .enumerate()
                    .find(|(_, page)| page.id == source_target.page)
                    .map_or((1, ""), |(index, page)| (index + 1, page.name.as_str()));
                let mut args = mt_design::FluentArgs::new();
                args.set("number", number);
                let page = if page_name.is_empty() {
                    self.catalog
                        .format("layoutEditor.screenPages.number", &args)
                } else {
                    page_name.into()
                };
                let title = format!(
                    "{} · {page} · {}",
                    screen.name,
                    widget_title(widget, &screens, &source_target)
                );
                let source = widget.id.clone();
                let target = target.clone();
                actions = actions.child(
                    mt_ui::button(
                        scoped_id("layout-copy-source", source.clone()),
                        title,
                        false,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let target = target.clone();
                        let source = source.clone();
                        editor.confirmation = Some(Confirmation {
                            title: editor.catalog.text("layoutEditor.copySettingsFromDesc"),
                            action: "layoutEditor.copySettingsFrom",
                            edit: Box::new(move |screens| {
                                screens.editor_instance(&target).ok_or(Error::Missing)?;
                                screens.copy_settings(&target.screen, &target.widget, &source)
                            }),
                        });
                        cx.notify();
                    })),
                );
            }
        }
        actions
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
