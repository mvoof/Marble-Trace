use crate::{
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
use mt_widget_settings_ui::{Change, Panel, Read, Surface};
use mt_widgets::Registry;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
};

mod auto_switch;
mod backgrounds;
mod create;
mod files;
mod inspector;
mod stage;

use backgrounds::Backgrounds;
use stage::Gesture;

const PANEL_WIDTH: f32 = 310.;
const WIDGETS_WIDTH: f32 = 260.;
const ACCENT: u32 = 0x1677ff;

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
    screen_focus: Option<String>,
    target_screen: Option<String>,
    attached: Vec<(String, Geometry)>,
    inspector_screen: bool,
    show_left: bool,
    show_right: bool,
    show_arrangement: bool,
    aspect_lock: bool,
    actions_open: bool,
    kept_hidden: HashSet<InstanceId>,
    search: Option<Entity<InputState>>,
    page_name: Option<(ScreenId, String, Entity<InputState>)>,
    add_menu: bool,
    grid_menu: bool,
    monitor_menu: bool,
    stage_bounds: Option<Bounds<Pixels>>,
    gesture: Option<Gesture>,
    error: Option<String>,
    success: Option<String>,
    file_busy: bool,
    switch_cars: Vec<mt_app::screens::SwitchCar>,
    rule_draft: Option<auto_switch::RuleDraft>,
    directory: PathBuf,
    confirmation: Option<Confirmation>,
    new_layout_name: Option<Entity<InputState>>,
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
            screen_focus: None,
            target_screen: None,
            attached: Vec::new(),
            inspector_screen: false,
            show_left: true,
            show_right: true,
            show_arrangement: false,
            aspect_lock: false,
            actions_open: false,
            kept_hidden: HashSet::new(),
            search: None,
            page_name: None,
            add_menu: false,
            grid_menu: false,
            monitor_menu: false,
            stage_bounds: None,
            gesture: None,
            error: None,
            success: None,
            file_busy: false,
            switch_cars: auto_switch::available_cars(),
            rule_draft: None,
            directory: directory.clone(),
            confirmation: None,
            new_layout_name: None,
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
        self.actions_open = false;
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
        self.confirmation = None;
        self.rule_draft = None;
        self.new_layout_name = None;
        self.inspector_screen = false;
        self.kept_hidden.clear();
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
        div()
            .id(id)
            .role(Role::Button)
            .focusable()
            .tab_stop(true)
            .aria_label(self.catalog.text(key))
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .cursor_pointer()
            .when(active, |button| button.bg(rgb(TRACK)))
            .hover(|button| button.bg(rgb(EDGE)))
            .child(icon(
                symbol,
                14.,
                if active { WHITE } else { MUTED },
                window,
            ))
    }

    fn target(&self, layout: &Layout) -> Option<ScreenId> {
        self.screen_focus
            .as_ref()
            .or(self.target_screen.as_ref())
            .and_then(|name| layout.monitors.iter().find(|monitor| &monitor.name == name))
            .or_else(|| layout.monitors.first())
            .map(|monitor| ScreenId::new(&layout.id, &monitor.name))
    }

    fn layout_cards(&mut self, width: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (layouts, live) = {
            let screens = self.screens.borrow();
            (
                screens.layouts().to_vec(),
                screens.active().map(|layout| layout.id.clone()),
            )
        };
        let card_width = ((width - 72.) / 3.).clamp(222., 340.);
        let mut cards = div().flex().flex_wrap().gap(px(16.));
        for layout in &layouts {
            let is_live = live.as_deref() == Some(&layout.id);
            let edit_id = layout.id.clone();
            let live_id = layout.id.clone();
            let export_id = layout.id.clone();
            let copy_id = layout.id.clone();
            let delete_id = layout.id.clone();
            cards = cards.child(
                div()
                    .w(px(card_width))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(if is_live { ACCENT } else { EDGE }))
                    .bg(rgb(CARD))
                    .overflow_hidden()
                    .child(self.thumbnail(layout, card_width - 2., 138., window, cx))
                    .child(
                        div()
                            .p(px(12.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                mt_ui::line()
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .flex_1()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(layout.name.clone()),
                                    )
                                    .when(is_live, |row| {
                                        row.child(
                                            div()
                                                .text_color(rgb(ACCENT))
                                                .child(self.catalog.text("layoutList.onScreen")),
                                        )
                                    }),
                            )
                            .child(div().text_color(rgb(MUTED)).child(
                                self.catalog.count(
                                    "layoutList.monitorsCount",
                                    layout.monitors.len() as u32,
                                ),
                            ))
                            .child(self.rules_on_card(layout, cx))
                            .child(
                                mt_ui::line()
                                    .flex_wrap()
                                    .child(
                                        self.button(
                                            scoped_id("open-layout", layout.id.clone()),
                                            "layoutList.open",
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(move |editor, _, _, cx| {
                                                editor.open(Some(edit_id.clone()), cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        self.button(
                                            scoped_id("export-layout", layout.id.clone()),
                                            "layoutList.export",
                                            false,
                                        )
                                        .aria_disabled(self.file_busy)
                                        .on_click(
                                            cx.listener(move |editor, _, _, cx| {
                                                editor.export_file(&export_id, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        self.icon_button(
                                            scoped_id("copy-layout", &layout.id),
                                            "layoutList.duplicate",
                                            Icon::Copy,
                                            false,
                                            window,
                                        )
                                        .aria_disabled(self.file_busy)
                                        .on_click(
                                            cx.listener(move |editor, _, _, cx| {
                                                editor.copy_layout(&copy_id, cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        self.icon_button(
                                            scoped_id("delete-layout", &layout.id),
                                            "layoutList.delete",
                                            Icon::Close,
                                            false,
                                            window,
                                        )
                                        .aria_disabled(self.file_busy)
                                        .on_click(
                                            cx.listener(move |editor, _, _, cx| {
                                                editor.confirm_delete_layout(delete_id.clone(), cx)
                                            }),
                                        ),
                                    )
                                    .when(!is_live, |row| {
                                        row.child(
                                            self.button(
                                                scoped_id("activate-layout", layout.id.clone()),
                                                "layoutList.putOnScreen",
                                                false,
                                            )
                                            .on_click(
                                                cx.listener(move |editor, _, _, cx| {
                                                    let id = live_id.clone();
                                                    editor.perform(
                                                        Box::new(move |screens| {
                                                            screens.activate(&id)
                                                        }),
                                                        cx,
                                                    );
                                                }),
                                            ),
                                        )
                                    }),
                            ),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .p(px(20.))
            .gap(px(16.))
            .child(self.list_heading(layouts.len() as u32, window, cx))
            .children(self.switch_now())
            .child(
                div()
                    .id("layout-cards")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(cards.when(layouts.is_empty(), |cards| {
                        cards.child(
                            div()
                                .text_color(rgb(MUTED))
                                .child(self.catalog.text("layoutList.emptyLayout")),
                        )
                    })),
            )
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
        let mut row = mt_ui::line()
            .gap(px(4.))
            .px(px(6.))
            .py(px(4.))
            .bg(rgb(SIDEBAR))
            .when(floating, |row| {
                row.rounded(px(9.))
                    .border_1()
                    .border_color(rgb(EDGE))
                    .shadow_lg()
            })
            .child(
                self.icon_button(
                    "layouts-back",
                    "layoutEditor.backToLayouts",
                    Icon::ArrowLeft,
                    false,
                    window,
                )
                .on_click(cx.listener(|editor, _, window, cx| editor.leave(window, cx))),
            )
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
                div()
                    .max_w(px(160.))
                    .truncate()
                    .px(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(layout.name.clone()),
            )
            .when(active, |row| {
                row.child(
                    div()
                        .px(px(5.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(rgb(0x295a3b))
                        .bg(rgb(0x15251b))
                        .text_xs()
                        .text_color(rgb(0x66cc85))
                        .child(self.catalog.text("layoutEditor.active")),
                )
            })
            .when(!active, |row| {
                row.child(
                    self.icon_button(
                        "layout-make-active",
                        "layoutEditor.makeActive",
                        Icon::Play,
                        false,
                        window,
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let id = activate.clone();
                        editor.perform(Box::new(move |screens| screens.activate(&id)), cx);
                    })),
                )
            })
            .child(div().w(px(1.)).h(px(20.)).bg(rgb(EDGE)).mx(px(3.)))
            .child(
                mt_ui::button(
                    "layout-monitor-menu",
                    focused
                        .map(str::to_owned)
                        .unwrap_or_else(|| self.catalog.text("layoutEditor.allMonitors")),
                    self.monitor_menu,
                )
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.monitor_menu = !editor.monitor_menu;
                    if editor.monitor_menu {
                        editor.abort_gesture();
                        editor.refresh_displays(cx);
                    }
                    editor.grid_menu = false;
                    editor.add_menu = false;
                    cx.notify();
                })),
            )
            .child(
                self.icon_button(
                    "layout-add-widget",
                    "layoutEditor.addWidgetTooltip",
                    Icon::Plus,
                    self.add_menu,
                    window,
                )
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.add_menu = !editor.add_menu;
                    editor.monitor_menu = false;
                    editor.grid_menu = false;
                    cx.notify();
                })),
            )
            .when(!floating, |row| row.child(div().flex_1()))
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
                .on_click(cx.listener(move |editor, _, window, cx| {
                    if let Some(target) = &full_size {
                        if window.is_fullscreen() {
                            window.toggle_fullscreen();
                        }
                        editor.focus_screen(Some(target.name.clone()), cx);
                    }
                })),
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
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.grid_menu = !editor.grid_menu;
                    editor.monitor_menu = false;
                    editor.add_menu = false;
                    cx.notify();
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
        if floating {
            if let Some(target) = self.target(layout) {
                row = row.child(self.page_controls(layout, &target, cx));
            }
        }
        row
    }

    fn page_controls(&self, layout: &Layout, target: &ScreenId, cx: &mut Context<Self>) -> Div {
        let current = self.screens.borrow().editor_page(target).map(str::to_owned);
        let screen = layout
            .monitors
            .iter()
            .find(|screen| screen.name == target.name);
        mt_ui::line().gap(px(3.)).children(
            screen
                .and_then(|screen| screen.pages.as_ref())
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(index, page)| {
                    let screen = target.clone();
                    let key = page.id.clone();
                    let mut args = mt_design::FluentArgs::new();
                    args.set("number", index + 1);
                    let label = if page.name.is_empty() {
                        self.catalog
                            .format("layoutEditor.screenPages.number", &args)
                    } else {
                        page.name.clone()
                    };
                    mt_ui::button(
                        scoped_id("layout-select-page", format!("{}-{}", screen.name, page.id)),
                        label,
                        current.as_ref() == Some(&page.id),
                    )
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        editor.abort_gesture();
                        let (screen, key) = (screen.clone(), key.clone());
                        if editor
                            .perform(Box::new(move |screens| screens.select(&screen, &key)), cx)
                        {
                            editor.select_instance(None, cx);
                        }
                    }))
                }),
        )
    }

    fn monitor_controls(&self, layout: &Layout, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(3.))
            .child(
                self.button(
                    "monitor-select-overview",
                    "layoutEditor.allMonitors",
                    self.screen_focus.is_none(),
                )
                .on_click(cx.listener(|editor, _, _, cx| editor.focus_screen(None, cx))),
            )
            .children(layout.monitors.iter().map(|monitor| {
                let name = monitor.name.clone();
                mt_ui::button(
                    scoped_id("layout-focus", &name),
                    name.clone(),
                    self.screen_focus.as_ref() == Some(&name),
                )
                .on_click(
                    cx.listener(move |editor, _, _, cx| {
                        editor.focus_screen(Some(name.clone()), cx)
                    }),
                )
            }))
            .children(
                self.attached
                    .iter()
                    .filter(|(name, _)| !layout.monitors.iter().any(|screen| screen.name == *name))
                    .map(|(name, bounds)| {
                        let target = ScreenId::new(&layout.id, name);
                        let bounds = *bounds;
                        mt_ui::button(
                            scoped_id("layout-add-display", name),
                            format!(
                                "{} · {}",
                                name,
                                self.catalog.text("layoutEditor.monitorAdd")
                            ),
                            false,
                        )
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            let screen = target.clone();
                            if editor.perform(
                                Box::new(move |screens| {
                                    screens.add_physical_screen(&screen, bounds)
                                }),
                                cx,
                            ) {
                                editor.focus_screen(Some(target.name.clone()), cx);
                            }
                        }))
                    }),
            )
    }

    fn add_controls(&self, layout: &Layout, cx: &mut Context<Self>) -> Div {
        let Some(target) = self.target(layout) else {
            return div();
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.))
            .child(div().text_color(rgb(MUTED)).child(format!(
                "{} {}",
                self.catalog.text("layoutEditor.addWidgetTarget"),
                target.name
            )))
            .children(self.registry.manifests().map(move |manifest| {
                let kind = manifest.kind;
                let screen = target.clone();
                mt_ui::button(
                    scoped_id("layout-add-kind", kind),
                    Widgets::title(kind),
                    false,
                )
                .on_click(cx.listener(move |editor, _, window, cx| {
                    let screen = screen.clone();
                    let new = Rc::new(std::cell::RefCell::new(None));
                    let result = new.clone();
                    if editor.perform(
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
                        editor.add_menu = false;
                        editor.select_instance(new.borrow_mut().take(), cx);
                        if let Some(focus) = &editor.focus {
                            window.focus(focus, cx);
                        }
                    }
                }))
            }))
    }
    fn grid_controls(&self, layout: &Layout, cx: &mut Context<Self>) -> Div {
        let grid = self.screens.borrow().editor_grid();
        let options = [
            (
                "layout-grid-shown",
                "layoutEditor.toggleGridTooltip",
                grid.shown,
                EditorGrid {
                    shown: !grid.shown,
                    ..grid
                },
            ),
            (
                "layout-grid-snap",
                "layoutEditor.snapToGridTooltip",
                grid.snap,
                EditorGrid {
                    snap: !grid.snap,
                    ..grid
                },
            ),
        ];
        mt_ui::line()
            .flex_wrap()
            .children(options.into_iter().map(|(id, key, active, next)| {
                self.button(id, key, active)
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        editor.perform(Box::new(move |screens| screens.set_editor_grid(next)), cx);
                    }))
            }))
            .children(GRID_STEPS.into_iter().map(|step| {
                mt_ui::button(
                    ("layout-grid-step", step as usize),
                    step.to_string(),
                    step == grid.step,
                )
                .on_click(cx.listener(move |editor, _, _, cx| {
                    editor.perform(
                        Box::new(move |screens| {
                            screens.set_editor_grid(EditorGrid { step, ..grid })
                        }),
                        cx,
                    );
                }))
            }))
            .children(self.target(layout).map(|target| {
                let clear = self.screens.borrow().background(&target).is_some();
                let replace_target = target.clone();
                mt_ui::line()
                    .flex_wrap()
                    .child(
                        self.button(
                            "set-layout-image",
                            "layoutEditor.setBackgroundTooltip",
                            false,
                        )
                        .aria_disabled(self.file_busy)
                        .on_click(cx.listener(
                            move |editor, _, window, cx| {
                                editor.grid_menu = false;
                                editor.set_image(replace_target.clone(), window, cx);
                            },
                        )),
                    )
                    .when(clear, |row| {
                        row.child(
                            self.button(
                                "clear-layout-image",
                                "layoutEditor.clearBackgroundTooltip",
                                false,
                            )
                            .aria_disabled(self.file_busy)
                            .on_click(cx.listener(
                                move |editor, _, window, cx| {
                                    if !editor.file_busy {
                                        editor.grid_menu = false;
                                        editor.commit_image(target.clone(), None, window, cx);
                                    }
                                },
                            )),
                        )
                    })
            }))
    }

    fn widget_list(
        &mut self,
        layout: &Layout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let screens = self.screens.borrow();
        let mut panel = div()
            .id("layout-placed")
            .w(px(WIDGETS_WIDTH))
            .flex_shrink_0()
            .overflow_y_scroll()
            .bg(rgb(BACKGROUND))
            .px(px(4.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.));
        let search = self.search.get_or_insert_with(|| {
            let placeholder = self.catalog.text("layoutWidgetPanel.search");
            let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
            search
        });
        let query = search.read(cx).value().trim().to_lowercase();
        panel = panel.child(mt_ui::input::field(search, window, cx).flex_none());
        for monitor in layout.monitors.iter().filter(|screen| {
            self.screen_focus
                .as_ref()
                .is_none_or(|name| name == &screen.name)
        }) {
            let target = ScreenId::new(&layout.id, &monitor.name);
            let heading = monitor.name.clone();
            let settings = monitor.name.clone();
            panel = panel
                .child(
                    mt_ui::line()
                        .mt(px(8.))
                        .gap(px(5.))
                        .child(icon(
                            if monitor.remote() {
                                Icon::MonitorSmartphone
                            } else {
                                Icon::Monitor
                            },
                            12.,
                            MUTED,
                            window,
                        ))
                        .child(
                            mt_ui::button(
                                scoped_id("layout-list-screen", &heading),
                                heading.clone(),
                                false,
                            )
                            .flex_1()
                            .min_w_0()
                            .on_click(cx.listener(
                                move |editor, _, _, cx| {
                                    editor.focus_screen(Some(heading.clone()), cx)
                                },
                            )),
                        )
                        .child(div().text_xs().text_color(rgb(TEXT_DIM)).child(format!(
                            "{}×{}",
                            monitor.bounds.width, monitor.bounds.height
                        )))
                        .child(
                            mt_ui::button(
                                scoped_id("layout-screen-settings", &settings),
                                "⚙",
                                false,
                            )
                            .aria_label(self.catalog.text("layoutEditor.screenPages.settings"))
                            .on_click(cx.listener(
                                move |editor, _, _, cx| {
                                    editor.target_screen = Some(settings.clone());
                                    editor.inspector_screen = true;
                                    editor.show_right = true;
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .child(self.page_controls(layout, &target, cx));
            let page = screens.editor_page(&target).unwrap_or_default();
            let mut rows: Vec<_> = monitor
                .widgets
                .iter()
                .filter(|widget| widget.page_id.as_deref() == Some(page))
                .collect();
            rows.sort_by(|left, right| left.r#type.cmp(&right.r#type));
            for widget in rows {
                let instance = InstanceId {
                    screen: target.clone(),
                    page: page.into(),
                    widget: widget.id.clone(),
                };
                let selected = self.picked.as_ref() == Some(&instance);
                let visible = widget.enabled;
                let select = instance.clone();
                let keep = instance.clone();
                let toggle = panel_target(&instance);
                let label = widget_title(widget, &screens, &instance);
                if (!visible && !self.kept_hidden.contains(&instance))
                    || !label.to_lowercase().contains(&query)
                {
                    continue;
                }
                panel = panel.child(
                    mt_ui::line()
                        .gap(px(2.))
                        .rounded(px(5.))
                        .when(selected, |row| row.bg(rgb(RAISED)))
                        .child(
                            div()
                                .id(scoped_id("layout-widget-visible", &widget.id))
                                .role(Role::Button)
                                .focusable()
                                .tab_stop(true)
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(27.))
                                .rounded(px(5.))
                                .cursor_pointer()
                                .aria_label(self.catalog.text(if visible {
                                    "layoutWidgetPanel.hide"
                                } else {
                                    "layoutWidgetPanel.show"
                                }))
                                .child(icon(
                                    if visible { Icon::Eye } else { Icon::EyeOff },
                                    13.,
                                    MUTED,
                                    window,
                                ))
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    let target = toggle.clone();
                                    if editor.perform(
                                        Box::new(move |screens| {
                                            screens
                                                .edit_widget(&target, WidgetEdit::Enabled(!visible))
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
                                .flex()
                                .items_center()
                                .h(px(28.))
                                .flex_1()
                                .min_w_0()
                                .px(px(3.))
                                .rounded(px(5.))
                                .text_sm()
                                .text_color(rgb(if visible { WHITE } else { MUTED }))
                                .cursor_pointer()
                                .hover(|row| row.bg(rgb(RAISED)))
                                .child(div().truncate().child(label))
                                .on_click(cx.listener(move |editor, _, window, cx| {
                                    if visible {
                                        editor.select_instance(Some(select.clone()), cx);
                                        if let Some(focus) = &editor.focus {
                                            window.focus(focus, cx);
                                        }
                                    }
                                })),
                        ),
                );
            }
        }
        panel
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
        let popup = if self.monitor_menu {
            Some(self.monitor_controls(layout, cx))
        } else if self.add_menu {
            Some(self.add_controls(layout, cx))
        } else if self.grid_menu {
            Some(self.grid_controls(layout, cx))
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
                    .top(px(8.))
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
                .py(px(16.))
                .child(self.widget_list(layout, window, cx))
                .child(self.stage(layout, window, cx))
                .child(self.inspector(layout, window, cx));
        }
        editor.child(workspace).when_some(popup, |editor, popup| {
            let popup = div()
                .absolute()
                .top(px(44.))
                .rounded(px(7.))
                .shadow_lg()
                .border_1()
                .border_color(rgb(EDGE))
                .bg(rgb(ELEVATED))
                .p(px(8.))
                .occlude()
                .child(popup);
            editor.child(if floating {
                popup.left(relative(0.35))
            } else {
                popup.left(px(160.))
            })
        })
    }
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
                self.abort_gesture();
                self.screen_focus = None;
            }
        }
        let mut root = div().id("layouts").relative().size_full().min_h_0();
        if let Some(layout) = layout {
            root = root.child(self.editor(&layout, window, cx));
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
        if let Some(confirmation) = &self.confirmation {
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
                                if let Some(confirmation) = editor.confirmation.take() {
                                    if editor.perform(confirmation.edit, cx) {
                                        editor.backgrounds.retain_used(
                                            &editor.screens.borrow(),
                                            window,
                                            cx,
                                        );
                                    }
                                }
                            })),
                    ),
            ));
        }
        if self.new_layout_name.is_some() {
            root = root.children(self.create_dialog(window, cx));
        }
        if self.rule_draft.is_some() {
            root = root.children(self.rule_dialog(window, cx));
        }
        root
    }
}
