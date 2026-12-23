use crate::{
    editor_chrome::{toolbar_button, toolbar_separator, ToolbarStyle},
    hud::SharedScreens,
    shell::icons::{icon, Icon},
    widgets::{Mutate, Widgets},
};
use gpui::{prelude::*, *};
use mt_app::{
    profile::schema::{Layout, Monitor, Widget},
    screens::{
        Anchor, EditorGrid, Geometry, InstanceId, PanelTarget, Position, ScreenId, Screens,
        WidgetEdit, GRID_STEPS,
    },
};
use mt_design::{theme::*, Catalog, Language};
use mt_presentation::Content;
use mt_ui::input::{InputEvent, InputState};
use mt_widget_settings_ui::{BindingSummary, Change, Panel, Read, Surface};
use mt_widgets::Registry;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
};

mod auto_switch;
mod backgrounds;
mod cards;
mod create;
mod files;
mod inspector;
mod menus;
mod more;
mod placed;
mod stage;

use backgrounds::Backgrounds;
use menus::{PagePickerKey, PagePickerSurface, PickerAnchor};
use stage::Gesture;

const PANEL_WIDTH: f32 = 320.;
const WIDGETS_WIDTH: f32 = 260.;

type Edit = Box<dyn FnOnce(&mut Screens) -> Result<(), mt_app::screens::Error>>;

struct Confirmation {
    title: String,
    action: &'static str,
    edit: Edit,
}

pub struct Layouts {
    screens: SharedScreens,
    mutate: Mutate,
    registry: Rc<Registry>,
    previews: Rc<HashMap<&'static str, Content>>,
    catalog: Catalog,
    focus: Option<FocusHandle>,
    _activation: Option<Subscription>,
    picked: Option<InstanceId>,
    panel: Option<Entity<Panel>>,
    bindings: Option<BindingSummary>,
    screen_focus: Option<String>,
    target_screen: Option<String>,
    attached: Vec<(String, Geometry)>,
    inspector_screen: bool,
    show_left: bool,
    show_right: bool,
    show_arrangement: bool,
    aspect_lock: bool,
    actions_open: bool,
    move_targets_open: bool,
    copy_sources_open: bool,
    kept_hidden: HashSet<InstanceId>,
    collapsed_screens: HashSet<String>,
    page_menu: Option<PagePickerKey>,
    monitor_anchor: RefCell<Option<PickerAnchor>>,
    page_anchors: RefCell<HashMap<PagePickerKey, PickerAnchor>>,
    add_target: Option<String>,
    add_fixed_target: bool,
    add_search: Option<Entity<InputState>>,
    search: Option<Entity<InputState>>,
    page_name: Option<(ScreenId, String, Entity<InputState>)>,
    add_menu: bool,
    grid_menu: bool,
    grid_anchor: Point<Pixels>,
    more_target: Option<String>,
    more_select_open: bool,
    monitor_menu: bool,
    stage_bounds: Option<Bounds<Pixels>>,
    gesture: Option<Gesture>,
    error: Option<String>,
    success: Option<String>,
    file_busy: bool,
    file_notice: Option<(String, bool)>,
    notice_sequence: u64,
    switch_cars: Vec<mt_app::screens::SwitchCar>,
    rule_draft: Option<auto_switch::RuleDraft>,
    directory: PathBuf,
    confirmation: Option<Confirmation>,
    monitor_confirmation: Option<PickerAnchor>,
    page_highlight: Option<String>,
    new_layout_name: Option<Entity<InputState>>,
    rename_layout_id: Option<String>,
    delete_layout: Option<(String, Point<Pixels>)>,
    backgrounds: Backgrounds,
}

impl Layouts {
    pub fn new(
        screens: SharedScreens,
        mutate: Mutate,
        registry: Rc<Registry>,
        previews: Rc<HashMap<&'static str, Content>>,
        directory: PathBuf,
    ) -> Self {
        Self {
            screens,
            mutate,
            registry,
            previews,
            catalog: Catalog::new(Language::En),
            focus: None,
            _activation: None,
            picked: None,
            panel: None,
            bindings: None,
            screen_focus: None,
            target_screen: None,
            attached: Vec::new(),
            inspector_screen: false,
            show_left: true,
            show_right: true,
            show_arrangement: false,
            aspect_lock: false,
            actions_open: true,
            move_targets_open: false,
            copy_sources_open: false,
            kept_hidden: HashSet::new(),
            collapsed_screens: HashSet::new(),
            page_menu: None,
            monitor_anchor: RefCell::new(None),
            page_anchors: RefCell::new(HashMap::new()),
            add_target: None,
            add_fixed_target: false,
            add_search: None,
            search: None,
            page_name: None,
            add_menu: false,
            grid_menu: false,
            grid_anchor: point(px(0.), px(0.)),
            more_target: None,
            more_select_open: false,
            monitor_menu: false,
            stage_bounds: None,
            gesture: None,
            error: None,
            success: None,
            file_busy: false,
            file_notice: None,
            notice_sequence: 0,
            switch_cars: auto_switch::available_cars(),
            rule_draft: None,
            directory: directory.clone(),
            confirmation: None,
            monitor_confirmation: None,
            page_highlight: None,
            new_layout_name: None,
            rename_layout_id: None,
            delete_layout: None,
            backgrounds: Backgrounds::new(directory),
        }
    }

    pub fn attach_window(mut self, window: &mut Window, cx: &mut Context<Self>) -> Self {
        self.focus = Some(cx.focus_handle());
        self._activation = Some(cx.observe_window_activation(window, |editor, window, cx| {
            if !window.is_window_active() && editor.gesture.is_some() {
                editor.abort_gesture();
                cx.notify();
            }
        }));
        self
    }

    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_fullscreen() {
            window.toggle_fullscreen();
        }
        self.open(None, cx);
    }

    pub fn with_bindings(mut self, bindings: BindingSummary) -> Self {
        self.bindings = Some(bindings);
        self
    }

    pub fn localize(&mut self, language: Language, cx: &mut Context<Self>) {
        if self.catalog.language() != language {
            self.catalog = Catalog::new(language);
            cx.notify();
        }
    }

    fn perform(&mut self, edit: Edit, cx: &mut Context<Self>) -> bool {
        self.success = None;
        self.error = (self.mutate)(edit).err();
        cx.notify();
        self.error.is_none()
    }

    fn select_instance(&mut self, target: Option<InstanceId>, cx: &mut Context<Self>) {
        if self.picked == target {
            return;
        }
        self.aspect_lock = false;
        self.move_targets_open = false;
        self.copy_sources_open = false;
        self.panel = target.as_ref().map(|target| {
            let panel_target = panel_target(target);
            let screens = self.screens.clone();
            let read: Read = Rc::new(move |target| screens.borrow().panel_widget(target));
            let original = target.clone();
            let mutate = self.mutate.clone();
            let owner = cx.weak_entity();
            let change: Change = Rc::new(move |target, edit, cx| {
                let target = target.clone();
                let original = original.clone();
                mutate(Box::new(move |screens| {
                    screens
                        .editor_instance(&original)
                        .ok_or(mt_app::screens::Error::Missing)?;
                    screens.edit_widget(&target, edit)
                }))?;
                let _ = owner.update(cx, |_, cx| cx.notify());
                Ok(())
            });
            cx.new(|_| {
                Panel::new(
                    panel_target,
                    read,
                    change,
                    Surface::Layouts,
                    self.catalog.language(),
                )
                .with_bindings(self.bindings.clone())
            })
        });
        if let Some(target) = &target {
            self.target_screen = Some(target.screen.name.clone());
            self.inspector_screen = false;
        }
        self.picked = target;
        cx.notify();
    }

    fn open(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.abort_gesture();
        self.select_instance(None, cx);
        self.screen_focus = None;
        self.target_screen = None;
        self.add_menu = false;
        self.grid_menu = false;
        self.monitor_menu = false;
        self.actions_open = true;
        self.confirmation = None;
        self.monitor_confirmation = None;
        self.page_highlight = None;
        self.rule_draft = None;
        self.new_layout_name = None;
        self.rename_layout_id = None;
        self.delete_layout = None;
        self.inspector_screen = false;
        self.kept_hidden.clear();
        self.collapsed_screens.clear();
        self.page_menu = None;
        self.page_anchors.get_mut().clear();
        self.search = None;
        self.page_name = None;
        if let Some(id) = id {
            self.refresh_displays(cx);
            self.error = self
                .screens
                .borrow_mut()
                .edit(&id)
                .err()
                .map(|error| format!("{error:?}"));
        } else {
            self.screens.borrow_mut().close_editor();
        }
        cx.notify();
    }

    fn refresh_displays(&mut self, cx: &mut Context<Self>) {
        let attached = crate::hud::layout_displays(cx);
        if attached != self.attached {
            self.attached = attached.clone();
            self.perform(
                Box::new(move |screens| {
                    screens.align_physical_screens(&attached);
                    Ok(())
                }),
                cx,
            );
        }
    }

    fn apply_confirmation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(confirmation) = self.confirmation.take() {
            if self.perform(confirmation.edit, cx) {
                self.backgrounds
                    .retain_used(&self.screens.borrow(), window, cx);
            }
        }
    }

    fn focus_screen(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.abort_gesture();
        if name.as_ref().is_some_and(|name| {
            self.picked
                .as_ref()
                .is_some_and(|target| &target.screen.name != name)
        }) {
            self.select_instance(None, cx);
        }
        if name.is_some() {
            self.target_screen = name.clone();
        }
        if self.screen_focus.is_none() != name.is_none() {
            self.show_left = name.is_none();
            self.show_right = name.is_none();
        }
        self.screen_focus = name;
        self.monitor_menu = false;
        self.page_menu = None;
        cx.notify();
    }

    fn button(&self, id: impl Into<ElementId>, key: &str, active: bool) -> Stateful<Div> {
        mt_ui::button(id, self.catalog.text(key), active)
    }

    fn icon_button(
        &self,
        id: impl Into<ElementId>,
        key: &str,
        symbol: Icon,
        active: bool,
        window: &Window,
    ) -> Stateful<Div> {
        toolbar_button(
            id,
            self.catalog.text(key),
            None,
            symbol,
            if active {
                ToolbarStyle::Active
            } else {
                ToolbarStyle::Plain
            },
            window,
        )
    }

    fn target(&self, layout: &Layout) -> Option<ScreenId> {
        self.screen_focus
            .as_ref()
            .or(self.target_screen.as_ref())
            .and_then(|name| layout.monitors.iter().find(|monitor| &monitor.name == name))
            .or_else(|| layout.monitors.first())
            .map(|monitor| ScreenId::new(&layout.id, &monitor.name))
    }

    fn toolbar(&self, layout: &Layout, window: &Window, cx: &mut Context<Self>) -> Div {
        let focused = self.screen_focus.as_deref();
        let full = window.is_fullscreen();
        let floating = full || focused.is_some();
        let active = self
            .screens
            .borrow()
            .active()
            .is_some_and(|active| active.id == layout.id);
        let activate = layout.id.clone();
        let full_size = self.target(layout);
        let compact = floating || window.viewport_size().width <= px(1280.);
        let name_limit = if window.viewport_size().width <= px(1000.) {
            110.
        } else {
            200.
        };
        let row = mt_ui::line()
            .flex_wrap()
            .gap(px(6.))
            .px(px(12.))
            .py(px(6.))
            .font_family("Inter MT 400")
            .bg(rgb(SIDEBAR))
            .when(floating, |row| {
                row.gap(px(5.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(11.))
                    .border_1()
                    .border_color(rgba(0xffffff1c))
                    .bg(rgba(0x0d0e12e0))
                    .shadow_lg()
            })
            .when(!floating, |row| {
                row.child(
                    toolbar_button(
                        "layouts-back",
                        self.catalog.text("layoutEditor.backToLayouts"),
                        (!compact).then(|| self.catalog.text("layoutEditor.layouts")),
                        Icon::ArrowLeft,
                        ToolbarStyle::Plain,
                        window,
                    )
                    .on_click(cx.listener(|editor, _, window, cx| editor.leave(window, cx))),
                )
            })
            .when(floating, |row| {
                row.child(
                    self.icon_button(
                        "layout-widget-list",
                        "layoutEditor.toggleWidgetPanel",
                        Icon::PanelLeft,
                        self.show_left,
                        window,
                    )
                    .on_click(cx.listener(|editor, _, _, cx| {
                        editor.show_left = !editor.show_left;
                        cx.notify();
                    })),
                )
            })
            .child(
                toolbar_cluster()
                    .child(
                        div()
                            .max_w(px(name_limit))
                            .truncate()
                            .px(px(6.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(WHITE))
                            .child(layout.name.clone()),
                    )
                    .when(active, |row| {
                        row.child(
                            div()
                                .flex()
                                .gap(px(5.))
                                .items_center()
                                .mx(px(2.))
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(rgba(0x4ade8052))
                                .bg(rgba(0x4ade801f))
                                .text_size(px(11.))
                                .text_color(rgb(0x4ade80))
                                .child(div().size(px(5.)).rounded_full().bg(rgb(0x4ade80)))
                                .child(self.catalog.text("layoutEditor.active")),
                        )
                    })
                    .when(!active, |row| {
                        row.child(
                            toolbar_button(
                                "layout-make-active",
                                self.catalog.text("layoutEditor.applyLayoutTooltip"),
                                (!compact).then(|| self.catalog.text("layoutEditor.makeActive")),
                                Icon::Play,
                                ToolbarStyle::Plain,
                                window,
                            )
                            .on_click(cx.listener(
                                move |editor, _, _, cx| {
                                    let id = activate.clone();
                                    editor.perform(
                                        Box::new(move |screens| screens.activate(&id)),
                                        cx,
                                    );
                                },
                            )),
                        )
                    }),
            )
            .child(toolbar_separator().h(px(18.)).mx(px(2.)).opacity(0.65))
            .child(
                toolbar_cluster()
                    .child(self.monitor_picker(window, cx))
                    .when_some(focused, |group, name| {
                        let target = ScreenId::new(&layout.id, name);
                        group.child(self.page_picker_navigation(
                            &target,
                            PagePickerSurface::Toolbar,
                            window,
                            cx,
                        ))
                    }),
            )
            .child(
                toolbar_button(
                    "layout-add-widget",
                    self.catalog.text("layoutEditor.addWidgetTooltip"),
                    (!compact).then(|| self.catalog.text("layoutEditor.addWidget")),
                    Icon::Plus,
                    ToolbarStyle::Finish,
                    window,
                )
                .on_click(
                    cx.listener(|editor, _, window, cx| editor.open_add_menu(None, window, cx)),
                ),
            )
            .when(!floating, |row| row.child(div().flex_1()))
            .child(
                toolbar_cluster()
                    .child(
                        self.icon_button(
                            "layout-overview",
                            "layoutEditor.viewOverview",
                            Icon::Overview,
                            !floating,
                            window,
                        )
                        .on_click(cx.listener(|editor, _, window, cx| {
                            if window.is_fullscreen() {
                                window.toggle_fullscreen();
                            }
                            editor.focus_screen(None, cx);
                        })),
                    )
                    .child(
                        self.icon_button(
                            "layout-full-size",
                            "layoutEditor.viewFullSize",
                            Icon::Maximize,
                            focused.is_some() && !full,
                            window,
                        )
                        .on_click(cx.listener(
                            move |editor, _, window, cx| {
                                if let Some(target) = &full_size {
                                    if window.is_fullscreen() {
                                        window.toggle_fullscreen();
                                    }
                                    editor.focus_screen(Some(target.name.clone()), cx);
                                }
                            },
                        )),
                    )
                    .child(
                        self.icon_button(
                            "layout-fullscreen",
                            "layoutEditor.viewFullscreen",
                            Icon::Monitor,
                            full,
                            window,
                        )
                        .on_click(cx.listener(|editor, _, window, cx| {
                            editor.abort_gesture();
                            if editor.screen_focus.is_none() {
                                editor.show_left = window.is_fullscreen();
                                editor.show_right = window.is_fullscreen();
                            }
                            window.toggle_fullscreen();
                            if let Some(focus) = &editor.focus {
                                window.focus(focus, cx);
                            }
                            cx.notify();
                        })),
                    ),
            )
            .when(!floating, |row| {
                row.child(
                    self.icon_button(
                        "layout-arrangement",
                        "layoutEditor.monitorArrangement",
                        Icon::MonitorSmartphone,
                        self.show_arrangement,
                        window,
                    )
                    .on_click(cx.listener(|editor, _, _, cx| {
                        editor.show_arrangement = !editor.show_arrangement;
                        cx.notify();
                    })),
                )
            })
            .child(
                self.icon_button(
                    "layout-grid",
                    "layoutEditor.moreTools",
                    Icon::More,
                    self.grid_menu,
                    window,
                )
                .on_click(cx.listener(|editor, event: &ClickEvent, _, cx| {
                    editor.toggle_more(event.position(), cx)
                })),
            )
            .when(floating, |row| {
                row.child(
                    self.icon_button(
                        "layout-inspector",
                        "layoutEditor.toggleInspector",
                        Icon::PanelRight,
                        self.show_right,
                        window,
                    )
                    .on_click(cx.listener(|editor, _, _, cx| {
                        editor.show_right = !editor.show_right;
                        cx.notify();
                    })),
                )
            });
        row
    }

    fn open_add_menu(
        &mut self,
        fixed: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.add_menu && self.add_target == fixed {
            self.add_menu = false;
            self.add_search = None;
            cx.notify();
            return;
        }

        self.add_menu = true;
        self.monitor_menu = false;
        self.page_menu = None;
        self.grid_menu = false;
        self.add_fixed_target = fixed.is_some() || self.screen_focus.is_some();
        self.add_target = fixed.or_else(|| self.screen_focus.clone()).or_else(|| {
            self.picked
                .as_ref()
                .map(|picked| picked.screen.name.clone())
        });
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(self.catalog.text("layoutEditor.addWidgetSearch"))
        });
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        window.focus(&search.focus_handle(cx), cx);
        self.add_search = Some(search);
        cx.notify();
    }

    fn add_from_menu(
        &mut self,
        screen: ScreenId,
        kind: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let added = Rc::new(RefCell::new(None));
        let result = added.clone();
        if self.perform(
            Box::new(move |screens| {
                let page = screens
                    .editor_page(&screen)
                    .ok_or(mt_app::screens::Error::Missing)?
                    .to_owned();
                let widget = screens.add_widget(&screen, &page, kind)?;
                *result.borrow_mut() = Some(InstanceId {
                    screen,
                    page,
                    widget,
                });
                Ok(())
            }),
            cx,
        ) {
            self.add_menu = false;
            self.add_search = None;
            self.select_instance(added.borrow_mut().take(), cx);
            if let Some(focus) = &self.focus {
                window.focus(focus, cx);
            }
        }
    }

    fn add_controls(&self, layout: &Layout, window: &Window, cx: &mut Context<Self>) -> Div {
        let (Some(search), Some(monitor)) = (
            self.add_search.as_ref(),
            self.add_target
                .as_ref()
                .and_then(|name| layout.monitors.iter().find(|monitor| &monitor.name == name))
                .or_else(|| layout.monitors.first()),
        ) else {
            return div();
        };
        let screen = ScreenId::new(&layout.id, &monitor.name);
        let query = search.read(cx).value().trim().to_lowercase();
        let candidates = self
            .registry
            .manifests()
            .filter_map(|manifest| {
                let label = Widgets::title(manifest.kind);
                label
                    .to_lowercase()
                    .contains(&query)
                    .then_some((manifest.kind, label))
            })
            .collect::<Vec<_>>();
        let first = candidates.first().map(|(kind, _)| *kind);
        let when_enter = screen.clone();
        let page = self
            .screens
            .borrow()
            .editor_page(&screen)
            .map(str::to_owned);
        div()
            .w(px(300.))
            .h(px(360.))
            .flex()
            .flex_col()
            .font_family("Inter MT 400")
            .on_key_down(
                cx.listener(move |editor, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" && !event.is_held {
                        if let Some(kind) = first {
                            editor.add_from_menu(when_enter.clone(), kind, window, cx);
                            cx.stop_propagation();
                        }
                    }
                }),
            )
            .child(
                mt_ui::line()
                    .px(px(12.))
                    .py(px(10.))
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(rgb(0x1d1f25))
                    .child(icon(Icon::Search, 14., TEXT_DIM, window))
                    .child(mt_ui::input::compact(search)),
            )
            .when(
                !self.add_fixed_target && layout.monitors.len() > 1,
                |panel| {
                    panel.child(
                        mt_ui::line()
                            .flex_wrap()
                            .gap(px(4.))
                            .px(px(12.))
                            .py(px(8.))
                            .border_b_1()
                            .border_color(rgb(0x1d1f25))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(TEXT_DIM))
                                    .child(self.catalog.text("layoutEditor.addWidgetTarget")),
                            )
                            .children(layout.monitors.iter().map(|target| {
                                let name = target.name.clone();
                                let selected = name == monitor.name;
                                div()
                                    .id(scoped_id("layout-add-target", &name))
                                    .role(Role::Button)
                                    .aria_label(name.clone())
                                    .focusable()
                                    .tab_stop(true)
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(2.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(rgb(EDGE))
                                    .text_size(px(11.))
                                    .bg(rgb(if selected { WHITE } else { RAISED }))
                                    .text_color(rgb(if selected { BACKGROUND } else { MUTED }))
                                    .child(name.clone())
                                    .on_click(cx.listener(move |editor, _, window, cx| {
                                        editor.add_target = Some(name.clone());
                                        if let Some(search) = &editor.add_search {
                                            window.focus(&search.focus_handle(cx), cx);
                                        }
                                        cx.notify();
                                    }))
                            })),
                    )
                },
            )
            .child(
                div()
                    .id("layout-add-candidates")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .p(px(4.))
                    .overflow_y_scroll()
                    .when(first.is_none(), |list| {
                        list.child(
                            div()
                                .py(px(16.))
                                .text_center()
                                .text_size(px(12.))
                                .text_color(rgb(TEXT_DIM))
                                .child(self.catalog.text("layoutEditor.addWidgetEmpty")),
                        )
                    })
                    .when(first.is_some(), |list| {
                        list.child(
                            div()
                                .px(px(8.))
                                .pt(px(6.))
                                .pb(px(2.))
                                .text_size(px(10.5))
                                .text_color(rgb(TEXT_DIM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(
                                    self.catalog
                                        .text("layoutEditor.addWidgetCore")
                                        .to_uppercase(),
                                ),
                        )
                    })
                    .children(candidates.into_iter().map(|(kind, label)| {
                        let screen = screen.clone();
                        let on_screen = monitor.widgets.iter().any(|widget| {
                            widget.enabled && widget.r#type == kind && widget.page_id == page
                        });
                        mt_ui::line()
                            .id(scoped_id("layout-add-kind", kind))
                            .role(Role::Button)
                            .aria_label(label.clone())
                            .focusable()
                            .tab_stop(true)
                            .h(px(28.))
                            .px(px(8.))
                            .gap(px(8.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .when(first == Some(kind) && !query.is_empty(), |row| {
                                row.bg(rgba(0xffffff0d)).text_color(rgb(WHITE))
                            })
                            .hover(|row| row.bg(rgba(0xffffff0d)).text_color(rgb(WHITE)))
                            .child(div().flex_1().min_w_0().truncate().child(label))
                            .when(on_screen, |row| {
                                row.child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(5.))
                                        .border_1()
                                        .border_color(rgba(0x4ade8052))
                                        .bg(rgba(0x4ade801f))
                                        .text_color(rgb(0x4ade80))
                                        .text_size(px(10.))
                                        .child(self.catalog.text("layoutEditor.addWidgetOnScreen")),
                                )
                            })
                            .on_click(cx.listener(move |editor, _, window, cx| {
                                editor.add_from_menu(screen.clone(), kind, window, cx)
                            }))
                    })),
            )
    }

    fn arrange(&mut self, layout: &Layout, cx: &mut Context<Self>) -> Div {
        let mut row = mt_ui::line().gap(px(4.)).flex_wrap();
        for screen in &layout.monitors {
            let name = screen.name.clone();
            row =
                row.child(
                    mt_ui::button(
                        scoped_id("arrange-screen", name.clone()),
                        format!(
                            "{} · {}×{}",
                            name, screen.bounds.width, screen.bounds.height
                        ),
                        self.screen_focus.as_ref() == Some(&name),
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        editor.focus_screen(Some(name.clone()), cx)
                    })),
                );
        }
        row
    }

    fn editor(&mut self, layout: &Layout, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let floating = window.is_fullscreen() || self.screen_focus.is_some();
        let toolbar = self.toolbar(layout, window, cx);
        let popup = if self.add_menu {
            Some(self.add_controls(layout, window, cx))
        } else {
            None
        };
        let mut editor = div().relative().size_full().flex().flex_col().min_h_0();
        let mut workspace = div().relative().flex().flex_1().min_h_0();
        if floating {
            workspace = workspace.child(self.stage(layout, window, cx));
            if self.show_left {
                workspace = workspace.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .top(px(50.))
                        .bottom(px(8.))
                        .flex()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(EDGE))
                        .shadow_lg()
                        .occlude()
                        .child(self.widget_list(layout, window, cx)),
                );
            }
            if self.show_right {
                workspace = workspace.child(
                    div()
                        .absolute()
                        .right(px(8.))
                        .top(px(50.))
                        .bottom(px(8.))
                        .flex()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(EDGE))
                        .shadow_lg()
                        .occlude()
                        .child(self.inspector(layout, window, cx)),
                );
            }
            workspace = workspace.child(
                div()
                    .absolute()
                    .top(px(12.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(div().occlude().child(toolbar)),
            );
        } else {
            editor = editor.child(div().border_b_1().border_color(rgb(EDGE)).child(toolbar));
            if self.show_arrangement {
                editor = editor.child(
                    div()
                        .px(px(24.))
                        .pt(px(12.))
                        .child(self.arrange(layout, cx)),
                );
            }
            workspace = workspace
                .gap(px(12.))
                .px(px(24.))
                .pt(px(16.))
                .pb(px(24.))
                .child(self.widget_list(layout, window, cx))
                .child(self.stage(layout, window, cx))
                .child(self.inspector(layout, window, cx));
        }
        editor.child(workspace).when_some(popup, |editor, popup| {
            let popup = div()
                .absolute()
                .top(px(44.))
                .rounded(px(10.))
                .shadow_lg()
                .border_1()
                .border_color(rgb(EDGE))
                .bg(rgba(0x111216f7))
                .when(!self.add_menu, |popup| popup.p(px(4.)).min_w(px(220.)))
                .occlude()
                .on_mouse_down_out(cx.listener(|editor, _, _, cx| {
                    editor.add_menu = false;
                    editor.monitor_menu = false;
                    cx.notify();
                }))
                .child(popup);
            editor.child(if floating {
                popup.left(relative(0.35))
            } else {
                popup.left(px(160.))
            })
        })
    }
}

fn toolbar_cluster() -> Div {
    mt_ui::line()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(0x1d1f25))
        .bg(rgb(SUNKEN))
}

fn panel_target(target: &InstanceId) -> PanelTarget {
    PanelTarget::Instance {
        layout: target.screen.layout.clone(),
        widget: target.widget.clone(),
    }
}

fn scoped_id(scope: &str, key: impl AsRef<str>) -> ElementId {
    format!("{scope}-{}", key.as_ref()).into()
}

fn widget_title(widget: &Widget, screens: &Screens, target: &InstanceId) -> String {
    let title = Widgets::title(&widget.r#type);
    match screens.ordinal(&target.screen, &target.widget) {
        Some((index, count)) if count > 1 => format!("{title} #{index}"),
        _ => title,
    }
}

impl Render for Layouts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.backgrounds.begin_frame();
        let layout = {
            let screens = self.screens.borrow();
            screens.editor().and_then(|id| screens.layout(id)).cloned()
        };
        let valid = self
            .picked
            .as_ref()
            .is_none_or(|target| self.screens.borrow().editor_instance(target).is_some());
        if !valid {
            self.abort_gesture();
            self.picked = None;
            self.panel = None;
        }
        if let Some(layout) = &layout {
            if self
                .screen_focus
                .as_ref()
                .is_some_and(|name| !layout.monitors.iter().any(|monitor| &monitor.name == name))
            {
                self.focus_screen(None, cx);
                self.target_screen = None;
            }
        }
        let mut root = div().id("layouts").relative().size_full().min_h_0();
        if let Some(layout) = layout {
            root = root.child(self.editor(&layout, window, cx));
            root = root.children(self.more_popover(&layout, window, cx));
            root = root.children(self.monitor_picker_popup(window, cx));
            root = root.children(self.page_picker_popup(window, cx));
        } else {
            root =
                root.child(self.layout_cards(f32::from(window.viewport_size().width), window, cx));
        }
        if let Some(message) = self
            .error
            .as_ref()
            .or(self.success.as_ref())
            .filter(|_| self.rule_draft.is_none())
        {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(8.))
                    .left(px(8.))
                    .p_2()
                    .rounded(px(4.))
                    .bg(rgb(if self.error.is_some() {
                        DANGER_SOFT
                    } else {
                        ELEVATED
                    }))
                    .child(message.clone())
                    .child(
                        self.button("layout-notice-dismiss", "layoutEditor.cancel", false)
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.error = None;
                                editor.success = None;
                                cx.notify();
                            })),
                    ),
            );
        }
        if self.monitor_confirmation.is_some() {
            root = root.children(self.monitor_removal(window, cx));
        } else if let Some(confirmation) = &self.confirmation {
            root = root.child(mt_ui::dialog(
                confirmation.title.clone(),
                div(),
                mt_ui::line()
                    .child(
                        self.button("layout-confirm-cancel", "layoutEditor.cancel", false)
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.confirmation = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        self.button("layout-confirm-ok", confirmation.action, true)
                            .on_click(cx.listener(|editor, _, window, cx| {
                                editor.apply_confirmation(window, cx);
                            })),
                    ),
            ));
        }
        if self.new_layout_name.is_some() {
            root = root.children(self.create_dialog(window, cx));
        }
        if self.rule_draft.is_some() {
            root = root.children(self.rule_picker(window, cx));
        }
        root = root.children(self.delete_popover(window, cx));
        root = root.children(self.file_toast(window));
        root
    }
}

struct TextTooltip(String);

impl Render for TextTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(360.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(5.))
            .bg(rgb(TRACK_SUNKEN))
            .text_color(rgb(WHITE))
            .text_size(px(12.))
            .shadow_md()
            .child(self.0.clone())
    }
}
