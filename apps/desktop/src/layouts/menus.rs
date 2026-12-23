use super::*;
use gpui::Anchor as PopupCorner;
use mt_app::screens::{Direction, EditorMonitorChoice, EditorMonitorKind, EditorPageChoice};
use mt_ui::ElementExt;
use std::cell::Cell;

const MENU_WIDTH: f32 = 220.;
const MENU_GAP: f32 = 6.;
const MENU_ROW: f32 = 28.;

#[derive(Clone)]
pub(super) struct PickerAnchor {
    bounds: Rc<Cell<Bounds<Pixels>>>,
    panel: Rc<Cell<Bounds<Pixels>>>,
    trigger: FocusHandle,
    first_item: FocusHandle,
}

impl PickerAnchor {
    fn new(cx: &App) -> Self {
        Self {
            bounds: Default::default(),
            panel: Default::default(),
            trigger: cx.focus_handle(),
            first_item: cx.focus_handle(),
        }
    }

    fn track(&self, trigger: Stateful<Div>, open: bool, cx: &Context<Layouts>) -> Stateful<Div> {
        let bounds = self.bounds.clone();
        let owner = cx.weak_entity();
        trigger
            .track_focus(&self.trigger)
            .on_prepaint(move |area, window, cx| {
                if bounds.replace(area) != area && open {
                    let owner = owner.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = owner.update(cx, |_, cx| cx.notify());
                    });
                }
            })
    }

    fn restore(&self, window: &mut Window, cx: &mut Context<Layouts>) {
        window.focus(&self.trigger, cx);
    }

    fn popup(&self, content: Stateful<Div>, priority: usize, gap: f32) -> impl IntoElement {
        let panel = self.panel.clone();
        deferred(
            anchored()
                .attach(self.bounds.get(), PopupCorner::BottomLeft)
                .offset(point(px(0.), px(gap)))
                .snap_to_window_with_margin(px(MENU_GAP))
                .child(content.on_prepaint(move |area, _, _| panel.set(area))),
        )
        .with_priority(priority)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum PagePickerSurface {
    Sidebar,
    Toolbar,
    More,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct PagePickerKey {
    target: ScreenId,
    surface: PagePickerSurface,
}

impl Layouts {
    pub(super) fn monitor_picker(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let focus = self
            .monitor_anchor
            .borrow_mut()
            .get_or_insert_with(|| PickerAnchor::new(cx))
            .clone();
        let label = self
            .screen_focus
            .clone()
            .unwrap_or_else(|| self.catalog.text("layoutEditor.allMonitors"));
        focus
            .track(
                toolbar_button(
                    "layout-monitor-menu",
                    self.catalog.text("layoutEditor.monitorTooltip"),
                    Some(label),
                    Icon::Monitor,
                    ToolbarStyle::Select(self.monitor_menu),
                    window,
                ),
                self.monitor_menu,
                cx,
            )
            .aria_expanded(self.monitor_menu)
            .on_key_down(cx.listener(|editor, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && editor.monitor_menu {
                    editor.monitor_menu = false;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |editor, event: &ClickEvent, window, cx| {
                editor.monitor_menu = !editor.monitor_menu;
                if editor.monitor_menu {
                    editor.abort_gesture();
                    editor.refresh_displays(cx);
                }
                editor.grid_menu = false;
                editor.add_menu = false;
                editor.page_menu = None;
                if editor.monitor_menu && event.is_keyboard() {
                    window.focus(&focus.first_item, cx);
                }
                cx.notify();
            }))
    }

    pub(super) fn monitor_picker_popup(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.monitor_menu {
            return None;
        }
        let anchor = self.monitor_anchor.borrow().as_ref()?.clone();
        let bounds = anchor.bounds.clone();
        let escape = anchor.clone();
        let overview_focus = anchor.clone();
        let rows = self.screens.borrow().editor_monitor_choices(&self.attached);
        let popup = picker_card("layout-monitor-popup", px(MENU_WIDTH))
            .on_mouse_down_out(cx.listener(move |editor, event: &MouseDownEvent, _, cx| {
                if !bounds.get().contains(&event.position) {
                    editor.monitor_menu = false;
                    cx.notify();
                }
            }))
            .on_key_down(
                cx.listener(move |editor, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        editor.monitor_menu = false;
                        escape.restore(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .child(
                picker_list("layout-monitor-options", false, window)
                    .child(
                        picker_row(
                            "monitor-select-overview",
                            self.catalog.text("layoutEditor.allMonitors"),
                            Icon::Overview,
                            None,
                            Some(self.screen_focus.is_none()),
                            window,
                        )
                        .track_focus(&anchor.first_item)
                        .on_click(cx.listener(
                            move |editor, _, window, cx| {
                                editor.focus_screen(None, cx);
                                overview_focus.restore(window, cx);
                            },
                        )),
                    )
                    .children(
                        rows.into_iter()
                            .map(|choice| self.monitor_option(choice, &anchor, window, cx)),
                    ),
            );
        Some(anchor.popup(popup, 2, MENU_GAP))
    }

    fn monitor_option(
        &self,
        choice: EditorMonitorChoice,
        anchor: &PickerAnchor,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (symbol, note, removable) = match choice.kind {
            EditorMonitorKind::Attached => (
                Icon::Monitor,
                self.catalog.text("layoutEditor.monitorAdd"),
                None,
            ),
            EditorMonitorKind::Physical { widget_count } => {
                (Icon::Monitor, dimensions(choice.bounds), Some(widget_count))
            }
            EditorMonitorKind::Remote { widget_count } => {
                (Icon::Tablet, dimensions(choice.bounds), Some(widget_count))
            }
        };
        let confirmation = choice.id.clone();
        let restore = anchor.clone();
        let remove_restore = anchor.clone();
        let label = choice.id.name.clone();
        let checked = self.screen_focus.as_ref() == Some(&label);
        mt_ui::line()
            .gap_0()
            .rounded(px(6.))
            .hover(|row| row.bg(rgba(0xffffff0d)))
            .child(
                picker_row(
                    scoped_id("layout-focus", &label),
                    label.clone(),
                    symbol,
                    Some(note),
                    Some(checked),
                    window,
                )
                .on_click(cx.listener(move |editor, _, window, cx| {
                    let choice = choice.clone();
                    let name = choice.id.name.clone();
                    if editor.perform(
                        Box::new(move |screens| screens.choose_editor_monitor(&choice)),
                        cx,
                    ) {
                        editor.focus_screen(Some(name), cx);
                        restore.restore(window, cx);
                    }
                })),
            )
            .when_some(removable, |row, count| {
                let title = self.catalog.text("layoutEditor.removeMonitor");
                row.child(
                    crate::shell::header::chrome_button(
                        scoped_id("layout-remove-monitor", &label),
                        title,
                    )
                    .size(px(24.))
                    .mr(px(2.))
                    .rounded(px(5.))
                    .group("monitor-remove")
                    .child(
                        icon(Icon::Close, 12., TEXT_DIM, window)
                            .group_hover("monitor-remove", |style| style.invisible()),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .invisible()
                            .group_hover("monitor-remove", |style| style.visible())
                            .child(icon(Icon::Close, 12., 0xff5a5a, window)),
                    )
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        let id = confirmation.clone();
                        editor.monitor_menu = false;
                        editor.confirmation = Some(Confirmation {
                            title: editor
                                .catalog
                                .count("layoutList.removeMonitorWithWidgets", count as u32),
                            action: "layoutEditor.delete",
                            edit: Box::new(move |screens| screens.remove_editor_monitor(&id)),
                        });
                        editor.monitor_confirmation = Some(remove_restore.clone());
                        window.focus(&remove_restore.first_item, cx);
                        cx.notify();
                    })),
                )
            })
    }

    pub(super) fn monitor_removal(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let anchor = self.monitor_confirmation.as_ref()?;
        let title = self.confirmation.as_ref()?.title.clone();
        let size = window.viewport_size();
        let popup = div()
            .id("layout-monitor-removal")
            .role(Role::AlertDialog)
            .aria_label(title.clone())
            .w(size.width)
            .h(size.height)
            .pt(px(100.))
            .flex()
            .justify_center()
            .items_start()
            .bg(rgba(0x00000073))
            .occlude()
            .on_key_down(cx.listener(|editor, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    editor.dismiss_monitor_removal(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .w(px(416.))
                    .max_w(size.width - px(16.))
                    .px(px(24.))
                    .py(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .rounded(px(6.))
                    .shadow_lg()
                    .bg(rgb(ELEVATED))
                    .font_family("Inter MT 400")
                    .child(
                        mt_ui::line()
                            .items_start()
                            .gap(px(12.))
                            .child(
                                div()
                                    .size(px(22.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(rgb(0xf59e0b))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(15.))
                                    .text_color(rgb(BACKGROUND))
                                    .child("!"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(16.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(WHITE))
                                    .child(title),
                            ),
                    )
                    .child(
                        mt_ui::line()
                            .gap(px(8.))
                            .justify_end()
                            .child(
                                crate::shell::header::chrome_button(
                                    "layout-monitor-cancel",
                                    self.catalog.text("layoutEditor.cancel"),
                                )
                                .h(px(32.))
                                .px(px(14.))
                                .rounded(px(4.))
                                .border_color(rgb(EDGE))
                                .text_size(px(14.))
                                .child(self.catalog.text("layoutEditor.cancel"))
                                .on_click(cx.listener(
                                    |editor, _, window, cx| {
                                        editor.dismiss_monitor_removal(window, cx)
                                    },
                                )),
                            )
                            .child(
                                crate::shell::header::chrome_button(
                                    "layout-monitor-delete",
                                    self.catalog.text("layoutEditor.delete"),
                                )
                                .track_focus(&anchor.first_item)
                                .h(px(32.))
                                .px(px(14.))
                                .rounded(px(4.))
                                .bg(rgb(0xc73538))
                                .text_size(px(14.))
                                .text_color(rgb(WHITE))
                                .hover(|button| button.bg(rgb(0xde4547)))
                                .child(self.catalog.text("layoutEditor.delete"))
                                .on_click(cx.listener(
                                    |editor, _, window, cx| {
                                        let anchor = editor.monitor_confirmation.take();
                                        editor.apply_confirmation(window, cx);
                                        if let Some(anchor) = anchor {
                                            anchor.restore(window, cx);
                                        }
                                    },
                                )),
                            ),
                    ),
            );
        Some(deferred(anchored().position(point(px(0.), px(0.))).child(popup)).with_priority(4))
    }

    fn dismiss_monitor_removal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirmation = None;
        if let Some(anchor) = self.monitor_confirmation.take() {
            anchor.restore(window, cx);
        }
        cx.notify();
    }

    pub(super) fn page_picker_navigation(
        &self,
        target: &ScreenId,
        surface: PagePickerSurface,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let screens = self.screens.borrow();
        let Some(picker) = screens.editor_page_picker(target) else {
            return div();
        };
        let key = PagePickerKey {
            target: target.clone(),
            surface,
        };
        let open = self.page_menu.as_ref() == Some(&key);
        let focus = self
            .page_anchors
            .borrow_mut()
            .entry(key.clone())
            .or_insert_with(|| PickerAnchor::new(cx))
            .clone();
        let page_title = self.catalog.text("layoutEditor.screenPages.active");
        let label = picker
            .pages
            .iter()
            .find(|page| page.id == picker.selected)
            .map_or_else(|| page_title.clone(), |page| self.page_choice_label(page));
        let trigger = if surface == PagePickerSurface::Toolbar {
            toolbar_button(
                scoped_id("toolbar-page-select", &target.name),
                page_title,
                Some(label),
                Icon::Files,
                ToolbarStyle::Select(open),
                window,
            )
        } else {
            let sidebar = surface == PagePickerSurface::Sidebar;
            let name = format!("{} · {page_title} · {label}", target.name);
            crate::shell::header::chrome_button(
                scoped_id(
                    if sidebar {
                        "layout-list-page"
                    } else {
                        "layout-more-page-select"
                    },
                    &target.name,
                ),
                name,
            )
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .h(px(if sidebar { 22. } else { 24. }))
            .px(px(8.))
            .rounded(px(4.))
            .border_color(rgb(0x1d1f25))
            .bg(rgb(SUNKEN))
            .text_size(px(if sidebar { 11. } else { 12. }))
            .text_color(rgb(if open { WHITE } else { MUTED }))
            .hover(|button| button.text_color(rgb(WHITE)))
            .when(!sidebar, |button| button.min_w(px(72.)).max_w(px(180.)))
            .child(div().flex_1().truncate().child(label))
            .child(icon(Icon::ChevronDown, 12., TEXT_DIM, window))
        };
        let first = focus.first_item.clone();
        let trigger_focus = focus.trigger.clone();
        let keyboard_target = target.clone();
        let selected = picker.selected.to_owned();
        let trigger = focus
            .track(trigger, open, cx)
            .aria_expanded(open)
            .when(surface == PagePickerSurface::More, |trigger| {
                trigger.role(Role::ComboBox)
            })
            .on_key_down(cx.listener(move |editor, event: &KeyDownEvent, _, cx| {
                if let Some(current) = &editor.page_menu {
                    if event.keystroke.key == "escape" {
                        editor.page_menu = None;
                        cx.stop_propagation();
                        cx.notify();
                    } else if current.surface == PagePickerSurface::More
                        && current.target == keyboard_target
                        && editor.navigate_page_select(&keyboard_target, event, cx)
                    {
                        cx.stop_propagation();
                    }
                }
            }))
            .on_click(cx.listener(move |editor, event: &ClickEvent, window, cx| {
                if editor.page_menu.as_ref() == Some(&key) {
                    editor.page_menu = None;
                } else {
                    editor.page_menu = Some(key.clone());
                    editor.page_highlight = Some(selected.clone());
                    editor.monitor_menu = false;
                    editor.add_menu = false;
                    if key.surface != PagePickerSurface::More {
                        editor.grid_menu = false;
                    }
                    if key.surface == PagePickerSurface::More {
                        window.focus(&trigger_focus, cx);
                    } else if key.surface == PagePickerSurface::Sidebar || event.is_keyboard() {
                        window.focus(&first, cx);
                    }
                }
                cx.notify();
            }));
        let step = |direction, symbol, label| {
            let screen = target.clone();
            let can_cycle = picker.can_cycle();
            let side = surface == PagePickerSurface::Sidebar;
            toolbar_button(
                scoped_id(label, &screen.name),
                self.catalog.text(label),
                None,
                symbol,
                ToolbarStyle::Plain,
                window,
            )
            .when(side, |button| button.size(px(20.)))
            .when(!can_cycle, |button| {
                button
                    .aria_disabled(true)
                    .opacity(0.35)
                    .tab_stop(false)
                    .cursor_default()
            })
            .on_click(cx.listener(move |editor, _, _, cx| {
                if can_cycle {
                    let screen = screen.clone();
                    editor.switch_page(&screen, PageChange::Step(direction), cx);
                }
            }))
        };
        mt_ui::line()
            .gap(px(4.))
            .when(surface == PagePickerSurface::Sidebar, |row| {
                row.px(px(6.)).pb(px(5.))
            })
            .child(step(
                Direction::Previous,
                Icon::ChevronLeft,
                "layoutEditor.screenPages.previous",
            ))
            .child(trigger)
            .child(step(
                Direction::Next,
                Icon::ChevronRight,
                "layoutEditor.screenPages.next",
            ))
    }

    fn navigate_page_select(
        &mut self,
        id: &ScreenId,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let offset = match event.keystroke.key.as_str() {
            "up" => -1,
            "down" => 1,
            "enter" if !event.is_held => {
                if let Some(page) = self.page_highlight.clone() {
                    self.switch_page(id, PageChange::Select(page), cx);
                    return true;
                }
                return false;
            }
            _ => return false,
        };
        let screens = self.screens.borrow();
        let Some(picker) = screens.editor_page_picker(id) else {
            return false;
        };
        if let Some(index) = picker
            .pages
            .iter()
            .position(|page| Some(page.id) == self.page_highlight.as_deref())
        {
            let next = (index as isize + offset).rem_euclid(picker.pages.len() as isize) as usize;
            self.page_highlight = Some(picker.pages[next].id.to_owned());
            cx.notify();
        }
        true
    }

    pub(super) fn page_picker_popup(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let key = self.page_menu.as_ref()?.clone();
        let anchor = self.page_anchors.borrow().get(&key)?.clone();
        let bounds = anchor.bounds.clone();
        let screens = self.screens.borrow();
        let picker = screens.editor_page_picker(&key.target)?;
        let add_target = key.target.clone();
        let add_focus = anchor.clone();
        let escape = anchor.clone();
        let more = key.surface == PagePickerSurface::More;
        let width = if more {
            anchor.bounds.get().size.width.max(px(142.))
        } else {
            px(MENU_WIDTH)
        };
        let add_label = self.catalog.text("layoutEditor.screenPages.add");
        let add = if more {
            picker_row("layout-page-add", add_label, Icon::Plus, None, None, window)
                .role(Role::Button)
                .h(px(24.))
                .min_h(px(24.))
                .text_color(rgb(WHITE))
        } else {
            picker_row("layout-page-add", add_label, Icon::Plus, None, None, window)
                .track_focus(&anchor.first_item)
        };
        let add = add.on_click(cx.listener(move |editor, _, window, cx| {
            editor.switch_page(&add_target, PageChange::Add, cx);
            add_focus.restore(window, cx);
        }));
        let list = if more {
            picker_list("layout-page-options", true, window)
                .role(Role::ListBox)
                .max_h(px(224.))
        } else {
            picker_list("layout-page-options", true, window)
        };
        let popup = picker_card("layout-page-popup", width)
            .when(more, |menu| {
                menu.rounded(px(4.)).border_0().bg(rgb(0x1d1f25))
            })
            .on_mouse_down_out(cx.listener(move |editor, event: &MouseDownEvent, _, cx| {
                if !bounds.get().contains(&event.position) {
                    editor.page_menu = None;
                    cx.notify();
                }
            }))
            .on_key_down(
                cx.listener(move |editor, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        editor.page_menu = None;
                        escape.restore(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .child(add)
            .child(list.children(picker.pages.iter().map(|page| {
                let target = key.target.clone();
                let page_id = page.id.to_owned();
                let restore = anchor.clone();
                let label = self.page_choice_label(page);
                let is_current = picker.selected == page.id;
                let option = if more {
                    mt_ui::line()
                        .id(scoped_id("layout-page-choice", page.id))
                        .role(Role::ListBoxOption)
                        .aria_label(label.clone())
                        .aria_selected(is_current)
                        .focusable()
                        .tab_stop(true)
                        .h(px(32.))
                        .flex_shrink_0()
                        .px(px(12.))
                        .rounded(px(4.))
                        .text_size(px(14.))
                        .text_color(rgba(0xe0e0e0d9))
                        .cursor_pointer()
                        .when(is_current, |row| {
                            row.bg(rgb(0x707070)).font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(
                            !is_current && self.page_highlight.as_deref() == Some(page.id),
                            |row| row.bg(rgba(0xffffff12)),
                        )
                        .hover(|row| row.bg(rgba(0xffffff16)))
                        .child(label)
                } else {
                    picker_row(
                        scoped_id("layout-page-choice", page.id),
                        label,
                        Icon::Files,
                        None,
                        Some(is_current),
                        window,
                    )
                };
                option.on_click(cx.listener(move |editor, _, window, cx| {
                    editor.switch_page(&target, PageChange::Select(page_id.clone()), cx);
                    restore.restore(window, cx);
                }))
            })));
        Some(anchor.popup(popup, 3, if more { 4. } else { MENU_GAP }))
    }

    pub(super) fn inside_more_pages(&self, cursor: Point<Pixels>) -> bool {
        self.page_menu
            .as_ref()
            .filter(|key| key.surface == PagePickerSurface::More)
            .and_then(|key| self.page_anchors.borrow().get(key).cloned())
            .is_some_and(|anchor| anchor.panel.get().contains(&cursor))
    }

    fn page_choice_label(&self, page: &EditorPageChoice<'_>) -> String {
        if page.name.is_empty() {
            let mut args = mt_design::FluentArgs::new();
            args.set("number", page.number);
            self.catalog
                .format("layoutEditor.screenPages.number", &args)
        } else {
            page.name.to_owned()
        }
    }

    fn switch_page(&mut self, target: &ScreenId, change: PageChange, cx: &mut Context<Self>) {
        self.abort_gesture();
        self.page_menu = None;
        let target = target.clone();
        if self.perform(
            Box::new(move |screens| match change {
                PageChange::Select(page) => screens.select_editor_page(&target, &page),
                PageChange::Step(direction) => screens.cycle_editor_page(&target, direction),
                PageChange::Add => {
                    screens.add_editor_page(&target, &uuid::Uuid::new_v4().to_string())
                }
            }),
            cx,
        ) && self
            .picked
            .as_ref()
            .is_some_and(|picked| self.screens.borrow().editor_instance(picked).is_none())
        {
            self.select_instance(None, cx);
        }
    }
}

enum PageChange {
    Select(String),
    Step(Direction),
    Add,
}

fn dimensions(bounds: Geometry) -> String {
    format!("{}\u{00d7}{}", bounds.width, bounds.height)
}

fn picker_card(id: &'static str, width: Pixels) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Menu)
        .w(width)
        .max_h(px(420.))
        .flex()
        .flex_col()
        .p(px(4.))
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(EDGE))
        .bg(rgba(0x111216f7))
        .font_family("Inter MT 400")
        .occlude()
        .shadow_lg()
}

fn picker_list(id: &'static str, separator: bool, window: &Window) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .min_h_0()
        .overflow_y_scroll()
        .max_h(px(240.).min(window.viewport_size().height * 0.44))
        .when(separator, |list| {
            list.mt(px(4.))
                .pt(px(4.))
                .border_t_1()
                .border_color(rgb(0x1d1f25))
        })
}

fn picker_row(
    id: impl Into<ElementId>,
    label: String,
    symbol: Icon,
    note: Option<String>,
    checked: Option<bool>,
    window: &Window,
) -> Stateful<Div> {
    let accessible = note
        .as_ref()
        .map_or_else(|| label.clone(), |note| format!("{label} {note}"));
    let checked_item = checked.unwrap_or_default();
    let role = if checked.is_some() {
        Role::MenuItemCheckBox
    } else {
        Role::MenuItem
    };
    mt_ui::line()
        .id(id)
        .role(role)
        .aria_label(accessible)
        .focusable()
        .tab_stop(true)
        .when_some(checked, |row, checked| {
            row.aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            })
        })
        .flex_1()
        .flex_shrink_0()
        .min_w_0()
        .h(px(MENU_ROW))
        .min_h(px(MENU_ROW))
        .px(px(8.))
        .gap(px(8.))
        .cursor_pointer()
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(rgb(if checked_item { WHITE } else { MUTED }))
        .hover(|row| row.bg(rgba(0xffffff0d)).text_color(rgb(WHITE)))
        .focus_visible(|row| row.bg(rgb(RAISED)).text_color(rgb(WHITE)))
        .child(icon(symbol, 14., TEXT_DIM, window))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .when_some(note, |row, note| {
            row.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(rgb(TEXT_DIM))
                    .child(note),
            )
        })
        .when(checked_item, |row| {
            row.child(icon(Icon::Check, 14., WHITE, window))
        })
}
