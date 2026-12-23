use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui::{prelude::*, *};
use mt_app::screens::{
    Anchor, EditorGrid, EditorWidgetGeometry, Error, GeometryGesture, GestureSource, Handle,
    InstanceId, PanelTarget, WidgetDrag, WidgetEdit,
};
use mt_design::{theme::*, Catalog, FluentArgs};
const ACCENT: u32 = editor_chrome::ACCENT;
use mt_ui::{
    input::{self, InputEvent, InputState},
    popover::{self, Placement, PopoverAnchor},
    toolbar::{self, MenuItem, PanelStyle},
    ElementExt,
};
use mt_widget_settings_ui::{Change, Panel, Read, Surface};

use super::{
    Composition, Geometry, Hud, Instant, Mode, Position, ScreenId, Screens, SharedScreens,
};
use crate::{
    editor_chrome::{self, toolbar_button, toolbar_separator, ResizeChrome, ToolbarStyle},
    shell::icons::{icon, Icon},
    widgets::{Mutate, Widgets},
};

#[derive(Clone, PartialEq)]
struct WidgetFrame {
    target: InstanceId,
    kind: String,
    geometry: EditorWidgetGeometry,
}

#[derive(Clone, PartialEq)]
struct Screen {
    active: Option<String>,
    layouts: Vec<(String, String)>,
    target: Option<(ScreenId, String)>,
    grid_origin: Option<Position>,
    grid: EditorGrid,
    widgets: Vec<WidgetFrame>,
    templates: Vec<(String, bool)>,
}

struct Gesture {
    token: GeometryGesture,
    target: InstanceId,
    press: Position,
    drag: WidgetDrag,
    changed: bool,
}

#[derive(Default)]
pub(super) struct Editor {
    screen: Option<Screen>,
    catalog: Option<Catalog>,
    shared: Option<SharedScreens>,
    mutate: Option<Mutate>,
    finish: Option<Rc<dyn Fn()>>,
    pub(super) focus: Option<FocusHandle>,
    popover: Option<Popover>,
    popover_anchors: RefCell<HashMap<Popover, PopoverAnchor>>,
    toolbar_bounds: Rc<Cell<Bounds<Pixels>>>,
    search: Option<Entity<InputState>>,
    panel: Option<Entity<Panel>>,
    gesture: Option<Gesture>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Popover {
    Layouts,
    Grid,
    Catalog,
    Align(InstanceId),
    Settings(InstanceId),
}

impl Editor {
    pub(super) fn update(
        &mut self,
        name: &str,
        composition: &Composition,
        now: Instant,
        cx: &mut Context<Hud>,
    ) -> bool {
        let next = if composition.mode == Mode::Move {
            composition.screens.as_ref().map(|shared| {
                let screens = shared.borrow();
                let own = screens.overlay_editor_screen(name, now);
                let target = own
                    .as_ref()
                    .map(|screen| (screen.id.clone(), screen.page.to_owned()));
                let grid_origin = own.as_ref().map(|screen| screen.bounds.origin);
                let widgets = own.map_or_else(Vec::new, |screen| {
                    screen
                        .widgets
                        .into_iter()
                        .map(|widget| WidgetFrame {
                            target: InstanceId {
                                screen: screen.id.clone(),
                                page: screen.page.to_owned(),
                                widget: widget.id.clone(),
                            },
                            kind: widget.r#type.clone(),
                            geometry: EditorWidgetGeometry::from(widget),
                        })
                        .collect()
                });
                let mut templates = screens
                    .widget_types()
                    .map(|kind| {
                        let available = composition
                            .registry
                            .manifests()
                            .any(|manifest| manifest.kind == kind);
                        (kind.to_owned(), available)
                    })
                    .collect::<Vec<_>>();
                templates.sort_by_cached_key(|(kind, _)| Widgets::title(kind).to_lowercase());
                Screen {
                    active: screens.active().map(|layout| layout.id.clone()),
                    layouts: screens
                        .layouts()
                        .iter()
                        .map(|layout| (layout.id.clone(), layout.name.clone()))
                        .collect(),
                    target,
                    grid_origin,
                    widgets,
                    templates,
                    grid: screens.editor_grid(),
                }
            })
        } else {
            None
        };
        let language = composition.catalog.language();
        let localized = self.catalog.as_ref().map(Catalog::language) != Some(language);
        if next == self.screen && !localized {
            return false;
        }
        let context = |screen: &Option<Screen>| {
            screen
                .as_ref()
                .map(|screen| (screen.active.clone(), screen.target.clone()))
        };
        if context(&next) != context(&self.screen) {
            self.close();
            self.popover_anchors.get_mut().clear();
            self.abort();
        }
        let present = |target: &InstanceId| {
            next.as_ref()
                .is_some_and(|screen| screen.widgets.iter().any(|widget| widget.target == *target))
        };
        if matches!(&self.popover, Some(Popover::Align(target) | Popover::Settings(target)) if !present(target))
        {
            self.close();
        }
        if self
            .gesture
            .as_ref()
            .is_some_and(|gesture| !present(&gesture.target))
        {
            self.abort();
        }
        self.screen = next;
        self.shared.clone_from(&composition.screens);
        self.mutate.clone_from(&composition.mutate);
        self.finish.clone_from(&composition.finish);
        if self.screen.is_some() {
            self.focus.get_or_insert_with(|| cx.focus_handle());
        }
        if localized {
            self.catalog = Some(Catalog::new(language));
        }
        true
    }

    pub(super) fn abort(&mut self) {
        if let Some((gesture, shared)) = self.gesture.take().zip(self.shared.as_ref()) {
            shared.borrow_mut().end_geometry(gesture.token);
        }
    }

    pub(super) fn dismiss(&mut self, cx: &mut Context<Hud>) {
        self.close();
        cx.notify();
    }

    fn anchor(&self, popover: Popover, cx: &App) -> PopoverAnchor {
        self.popover_anchors
            .borrow_mut()
            .entry(popover)
            .or_insert_with(|| PopoverAnchor::new(cx))
            .clone()
    }

    fn trigger(
        &self,
        trigger: Stateful<Div>,
        popover: Popover,
        enabled: bool,
        cx: &Context<Hud>,
    ) -> Stateful<Div> {
        let open = self.popover.as_ref() == Some(&popover);
        self.anchor(popover.clone(), cx)
            .track(trigger, open, cx)
            .when(!enabled, |button| {
                button
                    .opacity(0.35)
                    .aria_disabled(true)
                    .tab_stop(false)
                    .cursor_default()
            })
            .on_click(cx.listener(move |hud, _, window, cx| {
                if enabled {
                    hud.editor.open(popover.clone(), window, cx);
                }
            }))
    }

    fn close(&mut self) {
        self.popover = None;
        self.search = None;
        self.panel = None;
    }

    fn perform(&self, action: impl FnOnce(&mut Screens) -> Result<(), Error> + 'static) -> bool {
        self.mutate
            .as_ref()
            .is_some_and(|mutate| match mutate(Box::new(action)) {
                Ok(()) => true,
                Err(error) => {
                    eprintln!("Overlay editor: {error}");
                    false
                }
            })
    }

    fn open(&mut self, popover: Popover, window: &mut Window, cx: &mut Context<Hud>) {
        let was_open = self.popover.as_ref() == Some(&popover);
        self.close();
        if was_open {
            cx.notify();
            return;
        }
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        if popover == Popover::Catalog {
            let placeholder = catalog.text("overlayWidgetPicker.search");
            let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
            window.focus(&search.focus_handle(cx), cx);
            self.search = Some(search);
        }
        if let Popover::Settings(target) = &popover {
            if let Some((shared, mutate)) = self.shared.clone().zip(self.mutate.clone()) {
                let panel_target = panel_target(target);
                let instance = target.clone();
                let read_instance = instance.clone();
                let read: Read = Rc::new(move |_| {
                    shared
                        .borrow()
                        .overlay_instance(&read_instance, Instant::now())
                        .cloned()
                });
                let change: Change = Rc::new(move |_, edit, _| {
                    let instance = instance.clone();
                    mutate(Box::new(move |screens| {
                        screens.edit_overlay_widget(&instance, edit, Instant::now())
                    }))
                });
                self.panel = Some(cx.new(|_| {
                    Panel::new(
                        panel_target,
                        read,
                        change,
                        Surface::Overlay,
                        catalog.language(),
                    )
                }));
            }
        }
        self.popover = Some(popover);
        cx.notify();
    }

    fn grab(
        &mut self,
        widget: WidgetFrame,
        drawn: Geometry,
        handle: Option<Handle>,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Hud>,
    ) {
        self.abort();
        let Some((shared, screen)) = self.shared.as_ref().zip(self.screen.as_ref()) else {
            return;
        };
        let result = shared
            .borrow_mut()
            .begin_geometry(GestureSource::Overlay, widget.target.clone());
        if let Ok(token) = result {
            self.gesture = Some(Gesture {
                token,
                target: widget.target,
                press: position(event.position),
                drag: widget.geometry.drag(drawn, handle, screen.grid.pitch()),
                changed: false,
            });
            if let Some(focus) = &self.focus {
                window.focus(focus, cx);
            }
        }
        cx.stop_propagation();
    }

    fn pointer_move(&mut self, event: &MouseMoveEvent) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.abort();
            return;
        }
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        let cursor = position(event.position);
        let travel = Position {
            x: cursor.x - gesture.press.x,
            y: cursor.y - gesture.press.y,
        };
        if !gesture.changed && travel.x.abs() < 0.5 && travel.y.abs() < 0.5 {
            return;
        }
        gesture.changed = true;
        let (token, drag) = (gesture.token, gesture.drag);
        let keep_ratio = event.modifiers.shift;
        if !self.perform(move |screens| {
            screens.drag_geometry(token, drag, travel, keep_ratio, Instant::now())
        }) {
            self.abort();
        }
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        self.abort();
    }
}

fn panel_target(target: &InstanceId) -> PanelTarget {
    PanelTarget::Instance {
        layout: target.screen.layout.clone(),
        widget: target.widget.clone(),
    }
}

fn position(point: Point<Pixels>) -> Position {
    Position {
        x: f64::from(f32::from(point.x)),
        y: f64::from(f32::from(point.y)),
    }
}

fn left_top(frame: Geometry) -> Div {
    div()
        .absolute()
        .left(px(frame.origin.x as f32))
        .top(px(frame.origin.y as f32))
}

fn button(
    id: impl Into<ElementId>,
    title: String,
    symbol: Icon,
    label: bool,
    active: bool,
    window: &Window,
) -> Stateful<Div> {
    let color = if active { ACCENT } else { WHITE };
    crate::shell::header::chrome_button(id, title.clone())
        .h(px(26.))
        .px(px(6.))
        .flex_shrink_0()
        .flex()
        .gap(px(5.))
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_size(px(12.))
        .text_color(rgb(color))
        .hover(|style| style.bg(rgb(RAISED)))
        .child(icon(symbol, 14., color, window))
        .when(label, |button| button.child(title))
}

impl Hud {
    pub(super) fn render_surface(
        &mut self,
        surface: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let content = surface;
        let mut surface = div().relative().size_full().overflow_hidden().when_some(
            self.banner.clone(),
            |surface, banner| {
                surface.child(
                    div()
                        .absolute()
                        .top(px(40.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px(px(12.))
                                .py(px(6.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(rgba(0xffbf408c))
                                .bg(rgba(0x15161ad9))
                                .text_color(rgb(WHITE))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(icon(Icon::Pointer, 14., 0xffbf40, window))
                                .child(banner.to_uppercase()),
                        ),
                )
            },
        );
        let (Some(screen), Some(catalog), Some(focus)) = (
            self.editor.screen.clone(),
            self.editor.catalog.as_ref(),
            self.editor.focus.clone(),
        ) else {
            return surface.child(content.absolute().size_full());
        };
        surface = surface.bg(rgba(0x0066ff1a));
        let pane = window.viewport_size();
        if let Some(origin) = screen.grid_origin.filter(|_| screen.grid.shown) {
            let pitch = f64::from(screen.grid.step);
            surface = surface.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let mut x = px(-origin.x.rem_euclid(pitch) as f32);
                        let color = rgba(0xffffff2e);
                        while x < bounds.size.width {
                            window.paint_quad(fill(
                                Bounds::new(point(x, px(0.)), size(px(1.), bounds.size.height)),
                                color,
                            ));
                            x += px(pitch as f32);
                        }
                        let mut y = px(-origin.y.rem_euclid(pitch) as f32);
                        while y < bounds.size.height {
                            window.paint_quad(fill(
                                Bounds::new(point(px(0.), y), size(bounds.size.width, px(1.))),
                                color,
                            ));
                            y += px(pitch as f32);
                        }
                    },
                )
                .absolute()
                .size_full(),
            );
        }
        let backdrop = div().absolute().size_full().on_mouse_down(
            MouseButton::Left,
            cx.listener(|hud, _, window, cx| {
                if let Some(focus) = &hud.editor.focus {
                    window.focus(focus, cx);
                }
            }),
        );
        surface = surface
            .child(content.absolute().size_full())
            .child(backdrop)
            .track_focus(&focus)
            .on_key_down(cx.listener(|hud, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" || event.is_held {
                    return;
                }
                if let Some(popover) = hud.editor.popover.take() {
                    hud.editor.anchor(popover, cx).restore(window, cx);
                    hud.editor.close();
                    cx.notify();
                } else if let Some(finish) = &hud.editor.finish {
                    finish();
                }
                cx.stop_propagation();
            }))
            .on_mouse_move(cx.listener(|hud, event, _, _| hud.editor.pointer_move(event)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|hud, _, _, cx| {
                    hud.editor.abort();
                    cx.notify();
                }),
            );
        for widget in &screen.widgets {
            surface = surface.child(self.widget_frame(widget, catalog, window, cx));
        }
        let active = screen
            .layouts
            .iter()
            .find(|(id, _)| Some(id) == screen.active.as_ref());
        let compact = pane.width <= px(1280.);
        let layout_label = active.map(|(_, name)| name.clone());
        let layout_title = catalog.text("overlayCanvas.switchLayout");
        let layout_title = layout_label.as_ref().map_or_else(
            || layout_title.clone(),
            |name| format!("{layout_title} — {name}"),
        );
        let add_title = catalog.text("overlayWidgetPicker.addWidget");
        let grid_title = catalog.text("layoutEditor.grid");
        let finish_title = catalog.text("overlayCanvas.finishEditing");
        let bounds = self.editor.toolbar_bounds.clone();
        let owner = cx.weak_entity();
        let open = self.editor.popover.is_some();
        let toolbar = toolbar::bar(toolbar::BarStyle::Floating)
            .id("overlay-editor-toolbar")
            .on_prepaint(move |area, window, cx| {
                if bounds.replace(area) != area && open {
                    let owner = owner.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = owner.update(cx, |_, cx| cx.notify());
                    });
                }
            })
            .child(self.editor.trigger(
                toolbar_button(
                    "layouts",
                    layout_title,
                    layout_label,
                    Icon::Layouts,
                    ToolbarStyle::Select(self.editor.popover == Some(Popover::Layouts)),
                    window,
                ),
                Popover::Layouts,
                screen.active.is_some(),
                cx,
            ))
            .child(toolbar_separator())
            .when(screen.target.is_some(), |bar| {
                bar.child(self.editor.trigger(
                    toolbar_button(
                        "add",
                        add_title.clone(),
                        (!compact).then_some(add_title),
                        Icon::Plus,
                        ToolbarStyle::Plain,
                        window,
                    ),
                    Popover::Catalog,
                    true,
                    cx,
                ))
            })
            .child(self.editor.trigger(
                toolbar_button(
                    "grid",
                    grid_title.clone(),
                    Some(grid_title),
                    Icon::Grid,
                    ToolbarStyle::Select(self.editor.popover == Some(Popover::Grid)),
                    window,
                ),
                Popover::Grid,
                screen.active.is_some(),
                cx,
            ))
            .child(toolbar_separator())
            .child(
                toolbar_button(
                    "done",
                    finish_title.clone(),
                    (!compact).then_some(finish_title),
                    Icon::Check,
                    ToolbarStyle::Finish,
                    window,
                )
                .on_click(cx.listener(|hud, _, _, _| {
                    if let Some(done) = &hud.editor.finish {
                        done();
                    }
                })),
            );
        surface = surface.child(
            div()
                .absolute()
                .top(px(12.))
                .w_full()
                .flex()
                .justify_center()
                .child(toolbar),
        );
        if let Some(popover) = self.editor.popover.clone() {
            surface = surface.child(self.popover(popover, &screen, window, cx));
        }
        surface
    }

    fn widget_frame(
        &self,
        widget: &WidgetFrame,
        catalog: &Catalog,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let item = self
            .items
            .iter()
            .find(|item| item.id == widget.target.widget);
        let drawn = item.map_or(widget.geometry.frame, |item| {
            widget.geometry.rule.outline(
                widget.geometry.frame,
                Geometry {
                    width: f64::from(item.frame.width),
                    height: f64::from(item.frame.height),
                    ..widget.geometry.frame
                },
            )
        });
        let target = &widget.target;
        let move_widget = widget.clone();
        let grabbing = self.editor.gesture.as_ref().is_some_and(|gesture| {
            &gesture.target == target && matches!(gesture.drag, WidgetDrag::Move { .. })
        });
        let move_area = div()
            .absolute()
            .size_full()
            .cursor(if grabbing {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |hud, event, window, cx| {
                    hud.editor
                        .grab(move_widget.clone(), drawn, None, event, window, cx);
                    cx.notify();
                }),
            );
        let title = Widgets::title(&widget.kind);
        let mut frame = left_top(drawn)
            .id(SharedString::from(format!(
                "overlay-frame-{}",
                target.widget
            )))
            .w(px(drawn.width as f32))
            .h(px(drawn.height as f32))
            .when(item.is_none(), |frame| {
                frame
                    .bg(rgba(0x0d0e12a6))
                    .text_color(rgb(WHITE))
                    .text_size(px(12.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(title)
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .child(catalog.text("layoutCanvas.move")),
                    )
            })
            .child(editor_chrome::selection(
                widget.geometry.outline,
                drawn,
                widget.geometry.design,
                1.,
            ))
            .child(move_area);
        for handle in widget.geometry.rule.handles() {
            let widget = widget.clone();
            frame = frame.child(ResizeChrome::OVERLAY.element(drawn, handle).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |hud, event, window, cx| {
                    hud.editor
                        .grab(widget.clone(), drawn, Some(handle), event, window, cx);
                }),
            ));
        }
        let hide = target.clone();
        let align = target.clone();
        let settings = target.clone();
        let masked =
            matches!(&self.editor.popover, Some(Popover::Align(active)) if active == target);
        let configuring =
            matches!(&self.editor.popover, Some(Popover::Settings(active)) if active == target);
        frame.child(
            div()
                .absolute()
                .top(px(4.))
                .right(px(4.))
                .flex()
                .items_center()
                .gap(px(4.))
                .occlude()
                .child(
                    div()
                        .h(px(18.))
                        .px(px(5.))
                        .rounded(px(3.))
                        .flex()
                        .items_center()
                        .text_size(px(9.))
                        .font_family("JetBrains Mono")
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0))
                        .bg(rgb(ACCENT))
                        .child(catalog.text("overlayPlacement.dragLabel")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(2.))
                        .child(
                            widget_button(
                                "hide",
                                catalog.text("layoutWidgetPanel.hide"),
                                Icon::EyeOff,
                                false,
                                window,
                            )
                            .on_click(cx.listener(
                                move |hud, _, _, cx| {
                                    let hide = hide.clone();
                                    if hud.editor.perform(move |screens| {
                                        screens.edit_overlay_widget(
                                            &hide,
                                            WidgetEdit::Enabled(false),
                                            Instant::now(),
                                        )
                                    }) {
                                        hud.editor.close();
                                        cx.notify();
                                    }
                                },
                            )),
                        )
                        .child(self.editor.trigger(
                            widget_button(
                                "align",
                                catalog.text("overlayPlacement.title"),
                                Icon::Widgets,
                                masked,
                                window,
                            ),
                            Popover::Align(align),
                            true,
                            cx,
                        ))
                        .child(self.editor.trigger(
                            widget_button(
                                "settings",
                                catalog.text("appHeader.sections.settings"),
                                Icon::Settings2,
                                configuring,
                                window,
                            ),
                            Popover::Settings(settings),
                            true,
                            cx,
                        )),
                ),
        )
    }
}
impl Hud {
    fn popover(
        &self,
        popover: Popover,
        screen: &Screen,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(catalog) = self.editor.catalog.as_ref() else {
            return div().into_any_element();
        };
        let pane = window.viewport_size();
        let anchor = self.editor.anchor(popover.clone(), cx);
        let placement = Placement::BelowCenter(self.editor.toolbar_bounds.get());
        let ordinary = (pane.width - px(24.)).max(px(0.)).min(toolbar::MIN_WIDTH);
        let width = (pane.width - px(24.)).max(px(0.)).min(px(420.));
        let close = |hud: &mut Self, cx: &mut Context<Self>| {
            hud.editor.close();
            cx.notify();
        };
        let wrap = |panel, placement, gap, cx: &Context<Self>| {
            anchor
                .popup(
                    panel,
                    popover::Position {
                        placement,
                        gap,
                        priority: 2,
                    },
                    cx,
                    move |hud, _, _, cx| close(hud, cx),
                )
                .into_any_element()
        };
        let menu = |name, width| toolbar::panel(name, width, PanelStyle::Widget);

        match popover {
            Popover::Layouts => wrap(
                toolbar::panel("overlay-layouts-menu", ordinary, PanelStyle::Menu)
                    .overflow_y_scroll()
                    .children(screen.layouts.iter().map(|(id, name)| {
                        let id = id.clone();
                        toolbar::item(
                            SharedString::from(id.clone()),
                            MenuItem {
                                label: name.clone(),
                                note: None,
                                checked: Some(screen.active.as_ref() == Some(&id)),
                                wrap: true,
                            },
                            None,
                            || icon(Icon::Check, 14., WHITE, window),
                        )
                        .on_click(cx.listener(move |hud, _, _, cx| {
                            let id = id.clone();
                            hud.editor.perform(move |screens| screens.activate(&id));
                            close(hud, cx);
                        }))
                    })),
                placement,
                toolbar::GAP,
                cx,
            ),
            Popover::Grid => {
                let item = |name, label: &str, symbol, checked| {
                    toolbar::item(
                        name,
                        MenuItem {
                            label: catalog.text(label),
                            note: None,
                            checked: Some(checked),
                            wrap: false,
                        },
                        Some(icon(symbol, 14., TEXT_DIM, window)),
                        || icon(Icon::Check, 14., WHITE, window),
                    )
                };
                wrap(
                    toolbar::panel("overlay-grid-menu", ordinary, PanelStyle::Menu)
                        .child(
                            item(
                                "show-grid",
                                "layoutEditor.toggleGridTooltip",
                                Icon::Grid,
                                screen.grid.shown,
                            )
                            .on_click(cx.listener(|hud, _, _, _| {
                                hud.editor.perform(|screens| {
                                    let mut grid = screens.editor_grid();
                                    grid.shown = !grid.shown;
                                    screens.set_editor_grid(grid)
                                });
                            })),
                        )
                        .child(
                            item(
                                "snap-grid",
                                "layoutEditor.snapToGridTooltip",
                                Icon::Magnet,
                                screen.grid.snap,
                            )
                            .on_click(cx.listener(|hud, _, _, _| {
                                hud.editor.perform(|screens| {
                                    let mut grid = screens.editor_grid();
                                    grid.snap = !grid.snap;
                                    screens.set_editor_grid(grid)
                                });
                            })),
                        ),
                    placement,
                    toolbar::GAP,
                    cx,
                )
            }
            Popover::Catalog => {
                let Some((id, page)) = screen.target.as_ref() else {
                    return div().into_any_element();
                };
                let Some(search) = self.editor.search.as_ref() else {
                    return div().into_any_element();
                };
                let query = search.read(cx).value().trim().to_lowercase();
                let candidates = screen
                    .templates
                    .iter()
                    .filter_map(|(kind, available)| {
                        let title = Widgets::title(kind);
                        title
                            .to_lowercase()
                            .contains(&query)
                            .then_some((kind, title, *available))
                    })
                    .collect::<Vec<_>>();
                let panel = toolbar::panel("overlay-widget-picker", width, PanelStyle::Catalog)
                    .max_h(pane.height - px(60.))
                    .child(
                        mt_ui::line()
                            .px(px(12.))
                            .py(px(8.))
                            .gap(px(6.))
                            .border_b_1()
                            .border_color(rgba(0xffffff14))
                            .child(icon(Icon::Search, 14., TEXT_DIM, window))
                            .child(input::compact(search)),
                    )
                    .child(
                        div()
                            .id("overlay-widget-list")
                            .max_h(px(420.))
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .p(px(4.))
                            .when(candidates.is_empty(), |list| {
                                list.child(
                                    div()
                                        .p(px(12.))
                                        .text_center()
                                        .text_color(rgba(0xffffff73))
                                        .text_size(px(12.))
                                        .child(catalog.text("overlayWidgetPicker.empty")),
                                )
                            })
                            .children(candidates.into_iter().map(|(kind, title, available)| {
                                let count = screen
                                    .widgets
                                    .iter()
                                    .filter(|widget| &widget.kind == kind)
                                    .count();
                                let label = if count > 0 {
                                    let mut args = FluentArgs::new();
                                    args.set("name", title);
                                    args.set("count", count as u32);
                                    catalog.format("overlayWidgetPicker.copy", &args)
                                } else {
                                    title
                                };
                                let description = if available {
                                    catalog.text(&format!("widgets:catalog.{kind}.description"))
                                } else {
                                    catalog.text("overlayWidgetPicker.rendererUnavailable")
                                };
                                let row = toolbar::catalog_row(
                                    SharedString::from(kind.clone()),
                                    label,
                                    description,
                                    available,
                                );
                                if !available {
                                    return row;
                                }
                                let (id, page, kind) = (id.clone(), page.clone(), kind.clone());
                                row.on_click(cx.listener(move |hud, _, _, cx| {
                                    let (id, page, kind) = (id.clone(), page.clone(), kind.clone());
                                    if hud.editor.perform(move |screens| {
                                        screens
                                            .add_overlay_widget(&id, &page, &kind, Instant::now())
                                            .map(|_| ())
                                    }) {
                                        close(hud, cx);
                                    }
                                }))
                            })),
                    );
                wrap(panel, placement, px(8.), cx)
            }
            Popover::Align(target) => {
                let Some(widget) = screen.widgets.iter().find(|widget| widget.target == target)
                else {
                    return div().into_any_element();
                };
                let width = 112.;
                let left = (widget.geometry.frame.origin.x + widget.geometry.frame.width
                    - f64::from(width))
                .clamp(0., f64::from((f32::from(pane.width) - width).max(0.)));
                let top = (widget.geometry.frame.origin.y + 32.)
                    .min(f64::from((f32::from(pane.height) - 108.).max(0.)));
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
                let panel = menu("overlay-align-menu", px(width)).children(
                    buttons.into_iter().enumerate().map(|(row, buttons)| {
                        div().flex().justify_between().children(
                            buttons
                                .into_iter()
                                .enumerate()
                                .map(|(column, (name, symbol))| {
                                    let target = target.clone();
                                    let drawn = self
                                        .items
                                        .iter()
                                        .find(|item| item.id == target.widget)
                                        .map_or(widget.geometry.frame, |item| {
                                            widget.geometry.rule.outline(
                                                widget.geometry.frame,
                                                Geometry {
                                                    width: f64::from(item.frame.width),
                                                    height: f64::from(item.frame.height),
                                                    ..widget.geometry.frame
                                                },
                                            )
                                        });
                                    let horizontal = anchors[column];
                                    let vertical = anchors[row];
                                    button(
                                        name,
                                        catalog.text(&format!("overlayPlacement.{name}")),
                                        symbol,
                                        false,
                                        false,
                                        window,
                                    )
                                    .on_click(cx.listener(
                                        move |hud, _, _, cx| {
                                            let target = target.clone();
                                            hud.editor.perform(move |screens| {
                                                screens.align_overlay_widget(
                                                    &target,
                                                    drawn,
                                                    horizontal,
                                                    vertical,
                                                    Instant::now(),
                                                )
                                            });
                                            close(hud, cx);
                                        },
                                    ))
                                }),
                        )
                    }),
                );
                wrap(
                    panel,
                    Placement::At(point(px(left as f32), px(top as f32))),
                    px(0.),
                    cx,
                )
            }
            Popover::Settings(target) => {
                let (Some(widget), Some(panel)) = (
                    screen.widgets.iter().find(|widget| widget.target == target),
                    self.editor.panel.as_ref(),
                ) else {
                    return div().into_any_element();
                };
                let width = f32::from(pane.width).min(516.) - 16.;
                let height = f32::from(pane.height).min(666.) - 16.;
                let after = widget.geometry.frame.origin.x + widget.geometry.frame.width + 8.;
                let before = widget.geometry.frame.origin.x - f64::from(width) - 8.;
                let max_left = f64::from((f32::from(pane.width) - width - 8.).max(8.));
                let left = if after <= max_left {
                    after
                } else {
                    before.clamp(8., max_left)
                };
                let top = widget.geometry.frame.origin.y.clamp(
                    8.,
                    f64::from((f32::from(pane.height) - height - 8.).max(8.)),
                );
                let popup = menu("overlay-settings-popup", px(width)).max_h(px(height));
                panel.update(cx, |panel, cx| {
                    panel.configure(catalog.language(), px(width - 18.), None, cx)
                });
                let mut args = FluentArgs::new();
                args.set("label", Widgets::title(&widget.kind));
                let title = catalog.format("widgetSettingsPopup.ariaLabel", &args);
                let panel = popup
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(title)
                            .child(
                                button(
                                    "close",
                                    catalog.text("widgetSettingsPopup.close"),
                                    Icon::Close,
                                    false,
                                    false,
                                    window,
                                )
                                .on_click(cx.listener(move |hud, _, _, cx| close(hud, cx))),
                            ),
                    )
                    .child(
                        div()
                            .id("overlay-settings-content")
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(panel.clone()),
                    );
                wrap(
                    panel,
                    Placement::At(point(px(left as f32), px(top as f32))),
                    px(0.),
                    cx,
                )
            }
        }
    }
}

fn widget_button(
    id: &'static str,
    title: String,
    symbol: Icon,
    active: bool,
    window: &Window,
) -> Stateful<Div> {
    let group = "overlay-widget-tool";
    crate::shell::header::chrome_button(id, title)
        .group(group)
        .size(px(22.))
        .rounded(px(4.))
        .border_color(rgba(if active { 0 } else { 0xffffff33 }))
        .bg(if active {
            rgba(0x10b981ff)
        } else {
            rgba(0x000000cc)
        })
        .hover(|button| {
            button
                .bg(rgba(0x10b981d9))
                .border_color(transparent_black())
        })
        .child(
            icon(symbol, 13., if active { 0 } else { 0xbfbfbf }, window).when(!active, |icon| {
                icon.group_hover(group, |style| style.invisible())
            }),
        )
        .when(!active, |button| {
            button.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .invisible()
                    .group_hover(group, |style| style.visible())
                    .child(icon(symbol, 13., 0, window)),
            )
        })
}
