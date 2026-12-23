use super::*;
use crate::editor_chrome::{self, ResizeChrome};
use backgrounds::ImageSize;
use mt_app::screens::{
    EditorWidgetGeometry, GeometryGesture, GestureSource, ResizeRule, ScreenMove, Viewport,
    WidgetDrag,
};
use mt_presentation::{Frame, Item};
use std::time::Instant;

struct WidgetHit {
    screen: Geometry,
    frame: Geometry,
    view: Viewport,
    target: InstanceId,
    geometry: EditorWidgetGeometry,
    drawn: Geometry,
    selected: bool,
    pitch: Option<f64>,
}

impl WidgetHit {
    fn gesture(&self, cursor: Position) -> Option<WidgetDrag> {
        if !self.screen.contains(cursor) {
            return None;
        }
        let chrome = ResizeChrome::layouts(self.view.scale);
        let handle = self
            .selected
            .then(|| {
                self.geometry
                    .rule
                    .handles()
                    .find(|&handle| chrome.bounds(self.frame, handle).contains(cursor))
            })
            .flatten();
        (handle.is_some() || self.frame.contains(cursor))
            .then(|| self.geometry.drag(self.drawn, handle, self.pitch))
    }
}

pub(super) enum Gesture {
    Widget {
        token: GeometryGesture,
        viewport: Viewport,
        press: Position,
        mode: WidgetDrag,
        changed: bool,
    },
    Screen {
        target: ScreenId,
        token: ScreenMove,
        viewport: Viewport,
        press: Position,
        start: Geometry,
        current: Geometry,
    },
}

impl Gesture {
    fn viewport(&self) -> Viewport {
        match self {
            Self::Widget { viewport, .. } | Self::Screen { viewport, .. } => *viewport,
        }
    }
}

impl Layouts {
    pub(super) fn abort_gesture(&mut self) {
        match self.gesture.take() {
            Some(Gesture::Widget { token, .. }) => self.screens.borrow_mut().end_geometry(token),
            Some(Gesture::Screen { token, .. }) => {
                let _ = self.screens.borrow_mut().finish_screen_move(token, None);
            }
            None => {}
        }
    }

    fn grab_widget(
        &mut self,
        target: InstanceId,
        viewport: Viewport,
        mode: WidgetDrag,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.abort_gesture();
        self.select_instance(Some(target.clone()), cx);
        if let Some(focus) = &self.focus {
            window.focus(focus, cx);
        }
        let token = self
            .screens
            .borrow_mut()
            .begin_geometry(GestureSource::Layouts, target.clone());
        if let Ok(token) = token {
            self.gesture = Some(Gesture::Widget {
                token,
                viewport,
                press: viewport.world(position(event.position)),
                mode,
                changed: false,
            });
            cx.notify();
        }
        cx.stop_propagation();
    }

    fn grab_screen(
        &mut self,
        target: ScreenId,
        viewport: Viewport,
        start: Geometry,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.abort_gesture();
        self.select_instance(None, cx);
        self.target_screen = Some(target.name.clone());
        let Ok(token) = self.screens.borrow_mut().begin_screen_move(target.clone()) else {
            return;
        };
        if let Some(focus) = &self.focus {
            window.focus(focus, cx);
        }
        self.gesture = Some(Gesture::Screen {
            target,
            token,
            viewport,
            start,
            current: start,
            press: viewport.world(position(event.position)),
        });
        cx.stop_propagation();
        cx.notify();
    }

    fn pointer_move(&mut self, location: Point<Pixels>, shift: bool, cx: &mut Context<Self>) {
        let grid = self.screens.borrow().editor_grid();
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        let where_now = gesture.viewport().world(position(location));
        match gesture {
            Gesture::Screen {
                press,
                start,
                current,
                ..
            } => {
                let travel = delta(where_now, *press);
                if *current != *start || travel.x.abs() >= 0.5 || travel.y.abs() >= 0.5 {
                    *current = start.move_by(travel, grid.pitch(), None);
                    cx.notify();
                }
            }
            Gesture::Widget {
                token,
                press,
                mode,
                changed,
                ..
            } => {
                let travel = delta(where_now, *press);
                if !*changed && travel.x.abs() < 0.5 && travel.y.abs() < 0.5 {
                    return;
                }
                let (token, mode) = (*token, *mode);
                let keep_ratio = shift || self.aspect_lock;
                *changed = true;
                if !self.perform(
                    Box::new(move |screens| {
                        screens.drag_geometry(token, mode, travel, keep_ratio, Instant::now())
                    }),
                    cx,
                ) {
                    self.abort_gesture();
                }
            }
        }
    }

    fn pointer_release(&mut self, cx: &mut Context<Self>) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        match gesture {
            Gesture::Screen {
                token,
                start,
                current,
                ..
            } => {
                if start != current {
                    self.perform(
                        Box::new(move |screens| screens.finish_screen_move(token, Some(current))),
                        cx,
                    );
                }
                let _ = self.screens.borrow_mut().finish_screen_move(token, None);
            }
            Gesture::Widget { token, .. } => self.screens.borrow_mut().end_geometry(token),
        }
        cx.notify();
    }

    fn keyboard(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.control || key.modifiers.alt || key.modifiers.platform {
            return;
        }
        if key.key == "escape" {
            if self.gesture.is_some() {
                self.abort_gesture();
            } else if self.monitor_menu || self.add_menu || self.grid_menu {
                self.monitor_menu = false;
                self.add_menu = false;
                self.grid_menu = false;
            } else if window.is_fullscreen() {
                window.toggle_fullscreen();
                if self.screen_focus.is_none() {
                    self.show_left = true;
                    self.show_right = true;
                }
                self.select_instance(None, cx);
            } else if self.picked.is_some() {
                self.select_instance(None, cx);
            } else {
                return;
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some(target) = self.picked.clone() else {
            return;
        };
        if matches!(key.key.as_str(), "delete" | "backspace") {
            self.abort_gesture();
            let target = panel_target(&target);
            if self.perform(
                Box::new(move |screens| screens.edit_widget(&target, WidgetEdit::Enabled(false))),
                cx,
            ) {
                self.select_instance(None, cx);
            }
            cx.stop_propagation();
            return;
        }
        let direction = match key.key.as_str() {
            "up" => Position { x: 0., y: -1. },
            "down" => Position { x: 0., y: 1. },
            "left" => Position { x: -1., y: 0. },
            "right" => Position { x: 1., y: 0. },
            _ => return,
        };
        let next = {
            let screens = self.screens.borrow();
            screens
                .editor_instance(&target)
                .map(|widget| {
                    Geometry::from(&widget.frame).nudge(
                        direction,
                        key.modifiers.shift,
                        screens.editor_grid(),
                    )
                })
                .and_then(|frame| {
                    let area = Geometry::from(&screens.screen(&target.screen)?.bounds);
                    let rule = ResizeRule::for_widget(&screens.editor_instance(&target)?.r#type);
                    Some(frame.clamped(area, rule))
                })
        };
        if let Some(frame) = next {
            self.perform(
                Box::new(move |screens| screens.place_instance(&target, frame)),
                cx,
            );
            cx.stop_propagation();
        }
    }

    fn preview(&self, widget: &Widget, scale: f64) -> Option<Item> {
        self.registry.preview(
            &widget.r#type,
            &widget.settings,
            Frame {
                left: 0.,
                top: 0.,
                width: (widget.frame.width * scale) as f32,
                height: (widget.frame.height * scale) as f32,
            },
            self.previews.get(widget.r#type.as_str())?,
            &self.catalog,
        )
    }

    pub(super) fn thumbnail(
        &mut self,
        layout: &Layout,
        width: f32,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut tile = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .bg(rgb(SUNKEN));
        let world = layout
            .monitors
            .iter()
            .map(|screen| Geometry::from(&screen.bounds))
            .filter(|bounds| bounds.valid())
            .reduce(Geometry::union);
        const PREVIEW_ASPECT: f64 = 16. / 9.;
        if let Some(world) = world {
            let aspect = world.width / world.height;
            let fit_width = (aspect / PREVIEW_ASPECT).min(1.) * f64::from(width);
            let fit_height = (PREVIEW_ASPECT / aspect).min(1.) * f64::from(height);
            let scale_x = fit_width / world.width;
            let scale_y = fit_height / world.height;
            let left = (f64::from(width) - fit_width) / 2.;
            let top = (f64::from(height) - fit_height) / 2.;
            for screen in &layout.monitors {
                let bounds = Geometry::from(&screen.bounds);
                if !bounds.valid() {
                    continue;
                }
                let image =
                    self.backgrounds
                        .image(layout, screen, ImageSize::Thumbnail, window, cx);
                let mut plate = screen_plate(
                    Geometry {
                        origin: Position {
                            x: left + (bounds.origin.x - world.origin.x) * scale_x,
                            y: top + (bounds.origin.y - world.origin.y) * scale_y,
                        },
                        width: bounds.width * scale_x,
                        height: bounds.height * scale_y,
                    },
                    image,
                )
                .bg(rgb(BACKGROUND))
                .border_color(rgb(0x3a3d45));
                for widget in screen.widgets.iter().filter(|widget| widget.enabled) {
                    let geometry = Geometry::from(&widget.frame);
                    if !geometry.valid() {
                        continue;
                    }
                    plate = plate.child(
                        slot(Geometry {
                            origin: Position {
                                x: geometry.origin.x * scale_x,
                                y: geometry.origin.y * scale_y,
                            },
                            width: geometry.width * scale_x,
                            height: geometry.height * scale_y,
                        })
                        .rounded(px(1.))
                        .border_1()
                        .border_color(rgba(0xe0e0e059))
                        .bg(rgba(0xe0e0e02e)),
                    );
                }
                tile = tile.child(plate);
            }
        }
        let empty = layout
            .monitors
            .iter()
            .all(|screen| screen.widgets.iter().all(|widget| !widget.enabled));
        if empty {
            tile = tile.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .font_family("JetBrains Mono")
                    .text_color(rgb(TEXT_DIM))
                    .child(self.catalog.text("layoutList.emptyLayout").to_uppercase()),
            );
        }
        tile
    }

    pub(super) fn stage(
        &mut self,
        layout: &Layout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let bounds = self.stage_bounds;
        let editor = cx.weak_entity();
        let listener = canvas(
            |bounds, _, _| bounds,
            move |_, actual, window, cx| {
                if bounds != Some(actual) {
                    let editor = editor.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = editor.update(cx, |editor, cx| {
                            if editor.stage_bounds != Some(actual) {
                                editor.stage_bounds = Some(actual);
                                cx.notify();
                            }
                        });
                    });
                }
                let moving = editor.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let _ = moving.update(cx, |editor, cx| {
                        if event.pressed_button == Some(MouseButton::Left)
                            && window.is_window_active()
                        {
                            editor.pointer_move(event.position, event.modifiers.shift, cx);
                        } else if editor.gesture.is_some() {
                            editor.abort_gesture();
                            cx.notify();
                        }
                    });
                });
                let release = editor.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let _ = release.update(cx, |editor, cx| editor.pointer_release(cx));
                    }
                });
            },
        )
        .absolute()
        .inset_0();
        let mut stage = div()
            .id("layout-stage")
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(5.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(CARD))
            .when_some(self.focus.as_ref(), |stage, focus| stage.track_focus(focus))
            .on_key_down(cx.listener(Self::keyboard))
            .child(listener);
        let Some(bounds) = bounds else { return stage };
        let pane = Geometry {
            origin: Position {
                x: f64::from(f32::from(bounds.origin.x)),
                y: f64::from(f32::from(bounds.origin.y)),
            },
            width: f64::from(f32::from(bounds.size.width)),
            height: f64::from(f32::from(bounds.size.height)),
        };
        let margin = 1.;
        let available = Geometry {
            origin: Position {
                x: pane.origin.x + margin,
                y: pane.origin.y + margin,
            },
            width: pane.width - margin * 2.,
            height: pane.height - margin * 2.,
        };
        let monitors: Vec<_> = layout
            .monitors
            .iter()
            .filter(|screen| {
                Geometry::from(&screen.bounds).valid()
                    && self
                        .screen_focus
                        .as_ref()
                        .is_none_or(|name| name == &screen.name)
            })
            .collect();
        let view = monitors
            .iter()
            .map(|screen| Geometry::from(&screen.bounds))
            .reduce(Geometry::union);
        let viewport = self
            .gesture
            .as_ref()
            .map(Gesture::viewport)
            .or_else(|| view.and_then(|world| Viewport::fit(world, available)));
        let Some(viewport) = viewport else {
            return stage.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(MUTED))
                    .child(self.catalog.text("layoutList.noMonitors")),
            );
        };
        let local = |mut geometry: Geometry| {
            geometry.origin = delta(geometry.origin, pane.origin);
            geometry
        };
        let grid = self.screens.borrow().editor_grid();
        let mut screens_to_paint = Vec::new();
        let mut screen_handles = Vec::new();
        let mut remote_hits = Vec::new();
        for screen in monitors {
            let id = ScreenId::new(&layout.id, &screen.name);
            let start = Geometry::from(&screen.bounds);
            let current = match &self.gesture {
                Some(Gesture::Screen {
                    target, current, ..
                }) if *target == id => *current,
                _ => start,
            };
            let rect = local(viewport.project(current));
            let image = self
                .backgrounds
                .image(layout, screen, ImageSize::Editor, window, cx);
            let mut plate = screen_plate(rect, image);
            if grid.shown {
                plate = plate.child(grid_lines(grid.step, viewport.scale));
            }
            let name = screen.name.clone();
            let screen_clicked = id.clone();
            stage = stage.child(plate.id(scoped_id("layout-screen", name.clone())).on_click(
                cx.listener(move |editor, event: &ClickEvent, _, cx| {
                    editor.target_screen = Some(screen_clicked.name.clone());
                    if event.click_count() == 2 {
                        editor.focus_screen(Some(screen_clicked.name.clone()), cx);
                    }
                    cx.notify();
                }),
            ));
            if screen.remote() && self.screen_focus.is_none() {
                let bar = Geometry {
                    origin: rect.origin,
                    width: rect.width.min(108.),
                    height: 22.,
                };
                remote_hits.push((
                    Geometry {
                        origin: Position {
                            x: pane.origin.x + bar.origin.x,
                            y: pane.origin.y + bar.origin.y,
                        },
                        ..bar
                    },
                    id.clone(),
                    start,
                ));
                screen_handles.push(
                    slot(bar)
                        .id(scoped_id("layout-remote-handle", name.clone()))
                        .truncate()
                        .text_xs()
                        .px(px(6.))
                        .text_color(rgb(WHITE))
                        .bg(rgba(0x121319cc))
                        .cursor_move()
                        .child(format!("⠿  {name}")),
                );
            }
            let screens = self.screens.borrow();
            let page = screens.editor_page(&id).unwrap_or_default();
            let mut placed = Vec::new();
            for widget in screens.editor_widgets(&id) {
                let geometry = EditorWidgetGeometry::from(widget);
                let start = geometry.frame;
                if !start.valid() {
                    continue;
                }
                let target = InstanceId {
                    screen: id.clone(),
                    page: page.into(),
                    widget: widget.id.clone(),
                };
                let title = widget_title(widget, &screens, &target);
                let world = Geometry {
                    origin: Position {
                        x: current.origin.x + start.origin.x,
                        y: current.origin.y + start.origin.y,
                    },
                    ..start
                };
                let item = self.preview(widget, viewport.scale);
                let drawn = item.as_ref().map_or(start, |item| {
                    geometry.rule.outline(
                        start,
                        Geometry {
                            width: f64::from(item.frame.width) / viewport.scale,
                            height: f64::from(item.frame.height) / viewport.scale,
                            ..start
                        },
                    )
                });
                let mut actual = local(viewport.project(Geometry {
                    origin: world.origin,
                    ..drawn
                }));
                actual.origin = delta(actual.origin, rect.origin);
                placed.push((target, title, geometry, drawn, actual, item));
            }
            screens_to_paint.push((rect, placed));
        }
        let mut hits = Vec::new();
        for (screen, placed) in screens_to_paint {
            let mut layer = slot(screen).overflow_hidden();
            for (target, title, geometry, drawn, actual, item) in placed {
                let selected = self.picked.as_ref() == Some(&target);
                let screen_window = Geometry {
                    origin: Position {
                        x: pane.origin.x + screen.origin.x,
                        y: pane.origin.y + screen.origin.y,
                    },
                    ..screen
                };
                hits.push(WidgetHit {
                    screen: screen_window,
                    frame: Geometry {
                        origin: Position {
                            x: screen_window.origin.x + actual.origin.x,
                            y: screen_window.origin.y + actual.origin.y,
                        },
                        ..actual
                    },
                    view: viewport,
                    target: target.clone(),
                    geometry,
                    drawn,
                    selected,
                    pitch: grid.pitch(),
                });
                let mut widget = div()
                    .relative()
                    .size_full()
                    .id(scoped_id("layout-widget", target.widget.clone()))
                    .cursor(CursorStyle::OpenHand);
                let scale = viewport.scale as f32;
                let radius = px(6. * scale);
                if let Some(item) = item {
                    widget = widget.child(mt_screen::compose(&[item], cx));
                } else {
                    widget = widget.child(
                        div()
                            .size_full()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(4. * scale))
                            .rounded(radius)
                            .text_color(rgb(0xc7cad2))
                            .bg(rgba(0x0f101399))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14. * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11. * scale))
                                    .text_color(rgb(MUTED))
                                    .child(self.catalog.text("layoutCanvas.nothingToShow")),
                            )
                            .child(editor_chrome::placeholder_outline(viewport.scale)),
                    );
                }
                let mut shell = slot(actual).child(widget);
                if selected {
                    let scaled_design = Geometry {
                        width: geometry.design.width * viewport.scale,
                        height: geometry.design.height * viewport.scale,
                        ..geometry.design
                    };
                    shell = shell.child(editor_chrome::selection(
                        geometry.outline,
                        actual,
                        scaled_design,
                        viewport.scale,
                    ));
                    let chrome = ResizeChrome::layouts(viewport.scale);
                    for handle in geometry.rule.handles() {
                        shell = shell.child(chrome.element(actual, handle));
                    }
                }
                layer = layer.child(shell);
            }
            stage = stage.child(layer);
        }
        stage
            .children(screen_handles)
            .when(self.picked.is_some(), |stage| {
                stage.child(self.keyboard_hint(grid, window))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, event: &MouseDownEvent, window, cx| {
                    editor.monitor_menu = false;
                    editor.add_menu = false;
                    editor.grid_menu = false;
                    let cursor = position(event.position);
                    if let Some((_, target, start)) = remote_hits
                        .iter()
                        .rev()
                        .find(|(bar, _, _)| bar.contains(cursor))
                    {
                        editor.grab_screen(target.clone(), viewport, *start, event, window, cx);
                        return;
                    }
                    for hit in hits.iter().rev() {
                        if let Some(gesture) = hit.gesture(cursor) {
                            editor.grab_widget(
                                hit.target.clone(),
                                hit.view,
                                gesture,
                                event,
                                window,
                                cx,
                            );
                            return;
                        }
                    }
                    editor.select_instance(None, cx);
                    if let Some(focus) = &editor.focus {
                        window.focus(focus, cx);
                    }
                    cx.notify();
                }),
            )
    }
    fn keyboard_hint(&self, grid: EditorGrid, window: &Window) -> Div {
        let color = 0x999999;
        let arrows = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(1.))
            .child(icon(Icon::SquareArrowUp, 16., color, window))
            .child(
                mt_ui::line().gap(px(1.)).children(
                    [
                        Icon::SquareArrowLeft,
                        Icon::SquareArrowDown,
                        Icon::SquareArrowRight,
                    ]
                    .into_iter()
                    .map(|symbol| icon(symbol, 16., color, window)),
                ),
            );
        let badge = |name| {
            div()
                .px(px(5.))
                .py(px(1.))
                .rounded(px(3.))
                .border_1()
                .bg(rgba(0xffffff12))
                .border_color(rgba(0xffffff40))
                .text_color(rgb(color))
                .text_size(px(10.))
                .child(name)
        };
        let separator = || div().mx(px(3.)).opacity(0.25).child("·");
        let mut args = mt_design::FluentArgs::new();
        args.set(
            "size",
            grid.large_step().map_or_else(
                || self.catalog.text("layoutCanvas.large"),
                |step| format!("{step}px"),
            ),
        );
        div()
            .absolute()
            .bottom(px(6.))
            .w_full()
            .flex()
            .justify_center()
            .child(
                mt_ui::line()
                    .gap(px(4.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgba(0xffffff14))
                    .bg(rgba(0x0b0c10cc))
                    .font_family("Inter MT 400")
                    .text_size(px(11.))
                    .text_color(rgb(0x666666))
                    .child(arrows)
                    .child(self.catalog.text("layoutCanvas.move"))
                    .child(separator())
                    .child(badge("Shift"))
                    .child(self.catalog.format("layoutCanvas.stepSize", &args))
                    .child(separator())
                    .child(badge("Del"))
                    .child(self.catalog.text("layoutCanvas.remove")),
            )
    }
}

fn position(point: Point<Pixels>) -> Position {
    Position {
        x: f64::from(f32::from(point.x)),
        y: f64::from(f32::from(point.y)),
    }
}

fn delta(point: Position, origin: Position) -> Position {
    Position {
        x: point.x - origin.x,
        y: point.y - origin.y,
    }
}

fn slot(bounds: Geometry) -> Div {
    div()
        .absolute()
        .left(px(bounds.origin.x as f32))
        .top(px(bounds.origin.y as f32))
        .w(px(bounds.width as f32))
        .h(px(bounds.height as f32))
}

fn screen_plate(bounds: Geometry, image: Option<std::sync::Arc<RenderImage>>) -> Div {
    slot(bounds)
        .bg(rgb(RAISED))
        .border_1()
        .border_color(rgb(TRACK))
        .overflow_hidden()
        .when_some(image, |plate, image| {
            let cover = ObjectFit::Cover.get_bounds(
                Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(bounds.width as f32), px(bounds.height as f32)),
                ),
                image.size(0),
            );
            plate.child(
                img(image)
                    .absolute()
                    .left(cover.origin.x)
                    .top(cover.origin.y)
                    .w(cover.size.width)
                    .h(cover.size.height)
                    .object_fit(ObjectFit::Fill),
            )
        })
}

fn grid_lines(step: u32, scale: f64) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let pitch = (f64::from(step) * scale).max(1.) as f32;
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            for col in 1..(width / pitch).ceil() as usize {
                let origin = bounds.origin + point(px(col as f32 * pitch), px(0.));
                window.paint_quad(fill(
                    Bounds::new(origin, size(px(1.), bounds.size.height)),
                    rgba(0x0066ff1a),
                ));
            }
            for row in 1..(height / pitch).ceil() as usize {
                let origin = bounds.origin + point(px(0.), px(row as f32 * pitch));
                window.paint_quad(fill(
                    Bounds::new(origin, size(bounds.size.width, px(1.))),
                    rgba(0x0066ff1a),
                ));
            }
            for (origin, size) in [
                (
                    point(bounds.size.width / 2. - px(1.), px(0.)),
                    size(px(2.), bounds.size.height),
                ),
                (
                    point(px(0.), bounds.size.height / 2. - px(1.)),
                    size(bounds.size.width, px(2.)),
                ),
            ] {
                window.paint_quad(fill(
                    Bounds::new(bounds.origin + origin, size),
                    rgba(0x10b98180),
                ));
            }
        },
    )
    .absolute()
    .inset_0()
}
