use crate::{
    hud::SharedScreens,
    shell::icons::{icon, Icon},
    standings,
};
use gpui::{prelude::*, *};
use mt_app::{
    profile::schema::Widget,
    screens::{Error, PanelTarget, ScreenId, Screens},
};
use mt_design::{theme::*, Catalog, Language};
use mt_presentation::{Content, Frame, Item};
use mt_widget_settings_ui::{BindingSummary, Change, Panel, Read, Surface};
use mt_widgets::Registry;
use std::{collections::HashMap, rc::Rc, sync::Arc, time::Instant};

type Action = Box<dyn FnOnce(&mut Screens) -> Result<(), Error>>;
pub type Mutate = Rc<dyn Fn(Action) -> Result<(), String>>;
pub type Save = Rc<dyn Fn(ViewPreferences) -> Result<(), String>>;

#[derive(Clone, Copy, Default)]
pub struct ViewPreferences {
    pub alphabetical: bool,
    pub preview_left: bool,
}

pub struct Widgets {
    screens: SharedScreens,
    mutate: Mutate,
    save: Save,
    registry: Rc<Registry>,
    previews: Rc<HashMap<&'static str, Content>>,
    preferences: ViewPreferences,
    catalog: Catalog,
    selected: Option<&'static str>,
    panel: Option<Entity<Panel>>,
    bindings: Option<BindingSummary>,
    fit: bool,
    body: ScrollHandle,
    menu: ScrollHandle,
    pan: ScrollHandle,
    drag: Option<(Point<Pixels>, Point<Pixels>)>,
    error: Option<String>,
}

impl Widgets {
    pub fn new(
        screens: SharedScreens,
        mutate: Mutate,
        save: Save,
        preferences: ViewPreferences,
    ) -> anyhow::Result<Self> {
        let registry = Registry::built_in().map_err(|error| anyhow::anyhow!("{error:?}"))?;
        registry.register(&mut screens.borrow_mut());
        let previews = HashMap::from([(
            "standings",
            Content::Standings(Arc::new(standings::load("default", 0, 1.)?.0)),
        )]);
        Ok(Self {
            screens,
            mutate,
            save,
            registry: Rc::new(registry),
            previews: Rc::new(previews),
            preferences,
            catalog: Catalog::new(Language::En),
            selected: None,
            panel: None,
            bindings: None,
            fit: true,
            body: ScrollHandle::new(),
            menu: ScrollHandle::new(),
            pan: ScrollHandle::new(),
            drag: None,
            error: None,
        })
    }

    pub(crate) fn layouts(&self, directory: std::path::PathBuf) -> crate::layouts::Layouts {
        crate::layouts::Layouts::new(
            self.screens.clone(),
            self.mutate.clone(),
            self.registry.clone(),
            self.previews.clone(),
            directory,
        )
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

    fn select(&mut self, kind: Option<&'static str>, cx: &mut Context<Self>) {
        if self.selected == kind {
            return;
        }
        self.selected = kind;
        self.body.set_offset(point(px(0.), px(0.)));
        self.pan.set_offset(point(px(0.), px(0.)));
        self.panel = kind.map(|kind| {
            let screens = self.screens.clone();
            let read: Read = Rc::new(move |target| screens.borrow().panel_widget(target));
            let mutate = self.mutate.clone();
            let owner = cx.weak_entity();
            let change: Change = Rc::new(move |target, edit, cx| {
                let target = target.clone();
                mutate(Box::new(move |screens| screens.edit_widget(&target, edit)))?;
                let _ = owner.update(cx, |_, cx| cx.notify());
                Ok(())
            });
            cx.new(|_| {
                Panel::new(
                    PanelTarget::Template(kind.into()),
                    read,
                    change,
                    Surface::Widgets,
                    self.catalog.language(),
                )
                .with_bindings(self.bindings.clone())
            })
        });
        cx.notify();
    }

    fn preferences(&mut self, preferences: ViewPreferences, cx: &mut Context<Self>) {
        match (self.save)(preferences) {
            Ok(()) => {
                self.preferences = preferences;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
    }

    fn button(&self, id: impl Into<ElementId>, title: String, on: bool) -> Stateful<Div> {
        self.interactive(id, title.clone(), on).child(title)
    }

    fn interactive(&self, id: impl Into<ElementId>, title: String, on: bool) -> Stateful<Div> {
        div()
            .id(id)
            .role(Role::Button)
            .focusable()
            .aria_label(title.clone())
            .tab_stop(true)
            .cursor_pointer()
            .flex()
            .justify_center()
            .items_center()
            .min_h(px(26.))
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(13.))
            .text_color(rgb(if on { WHITE } else { MUTED }))
            .when(on, |button| button.bg(rgb(RAISED)))
            .hover(|style| style.text_color(rgb(WHITE)))
    }

    pub(crate) fn title(kind: &str) -> String {
        kind.split('-')
            .map(|part| {
                let mut chars = part.chars();
                chars
                    .next()
                    .into_iter()
                    .flat_map(char::to_uppercase)
                    .chain(chars)
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn ordered(&self, alphabetical: bool) -> Vec<&'static str> {
        let mut kinds: Vec<_> = self
            .registry
            .manifests()
            .map(|manifest| manifest.kind)
            .collect();
        if !alphabetical {
            kinds.sort_by_key(|kind| (!is_core(kind), *kind));
        }
        kinds
    }

    fn sidebar(&self, width: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut sidebar = div()
            .id("widget-nav")
            .track_scroll(&self.menu)
            .overflow_y_scroll()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .h_full()
            .w(px(width))
            .pl(px(14.))
            .pr(px(10.))
            .pt(px(8.))
            .pb(px(16.))
            .child(
                div()
                    .flex()
                    .p(px(2.))
                    .mb(px(8.))
                    .rounded(px(6.))
                    .bg(rgb(SUNKEN))
                    .children([false, true].map(|alphabetical| {
                        let key = if alphabetical {
                            "widgetsPage.sort.az"
                        } else {
                            "widgetsPage.sort.tier"
                        };
                        self.button(
                            ("sort", usize::from(alphabetical)),
                            self.catalog.text(key),
                            self.preferences.alphabetical == alphabetical,
                        )
                        .flex_1()
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.preferences(
                                ViewPreferences {
                                    alphabetical,
                                    ..view.preferences
                                },
                                cx,
                            );
                        }))
                    })),
            )
            .child(self.menu_item(None, self.catalog.text("widgetsPage.allWidgets"), cx));
        let mut tier = None;
        for kind in self.ordered(self.preferences.alphabetical) {
            let group = !self.preferences.alphabetical && is_core(kind);
            if tier != Some(group) {
                sidebar =
                    sidebar.child(div().h(px(1.)).bg(rgba(SUNKEN_EDGE)).mx(px(10.)).my(px(8.)));
                tier = Some(group);
            }
            sidebar = sidebar.child(self.menu_item(Some(kind), Self::title(kind), cx));
        }
        sidebar
    }

    fn menu_item(
        &self,
        kind: Option<&'static str>,
        title: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.button(kind.unwrap_or("all-widgets"), title, self.selected == kind)
            .justify_start()
            .min_h(px(35.))
            .px(px(10.))
            .on_click(cx.listener(move |view, _, _, cx| view.select(kind, cx)))
    }

    fn preview_item(&self, kind: &str, widget: &Widget, width: f32, height: f32) -> Option<Item> {
        self.registry.preview(
            kind,
            &widget.settings,
            Frame {
                left: 0.,
                top: 0.,
                width,
                height,
            },
            self.previews.get(kind)?,
            &self.catalog,
        )
    }

    fn grid(&self, width: f32, cx: &mut Context<Self>) -> Div {
        const GAP: f32 = 14.;
        const ROW_UNIT: f32 = 2.;
        let count = (((width + GAP) / 214.).floor() as usize).max(1);
        let column_width = (width - GAP * (count - 1) as f32) / count as f32;
        let max_height = column_width * 1.5 - 20.;
        let mut rows: Vec<Vec<bool>> = Vec::new();
        let mut grid = div().relative();
        for kind in self.ordered(false) {
            let Some(widget) = self
                .screens
                .borrow()
                .panel_widget(&PanelTarget::Template(kind.into()))
            else {
                continue;
            };
            let desired_columns = ((widget.frame.width / 300.).round() as usize).clamp(1, count);
            let room = desired_columns as f32 * (column_width + GAP) - GAP - 20.;
            let scale =
                (room / widget.frame.width as f32).min(max_height / widget.frame.height as f32);
            let Some(item) = self.preview_item(
                kind,
                &widget,
                widget.frame.width as f32 * scale,
                widget.frame.height as f32 * scale,
            ) else {
                continue;
            };
            let span = (((item.frame.width + GAP) / (column_width + GAP)).ceil() as usize)
                .clamp(1, desired_columns);
            let height = item.frame.height + 20.;
            let row_span = ((height + GAP) / ROW_UNIT).ceil() as usize;
            let (row, column) = place_tile(&mut rows, count, span, row_span);
            let card = div()
                .id(SharedString::from(format!("catalog-{kind}")))
                .role(Role::Button)
                .focusable()
                .aria_label(Self::title(kind))
                .tab_stop(true)
                .cursor_pointer()
                .absolute()
                .left(px(column as f32 * (column_width + GAP)))
                .top(px(row as f32 * ROW_UNIT))
                .w(px(span as f32 * (column_width + GAP) - GAP))
                .h(px(height))
                .flex()
                .justify_center()
                .items_center()
                .rounded(px(8.))
                .bg(rgb(SUNKEN))
                .border_1()
                .border_color(rgba(SUNKEN_EDGE))
                .hover(|style| style.border_color(rgb(EDGE)))
                .child(
                    div()
                        .w(px(item.frame.width))
                        .h(px(item.frame.height))
                        .child(mt_screen::compose(&[item], cx)),
                )
                .on_click(cx.listener(move |view, _, _, cx| view.select(Some(kind), cx)));
            grid = grid.child(card);
        }
        grid.h(px(rows.len() as f32 * ROW_UNIT))
    }

    fn add_target(&self, kind: &str) -> Option<(ScreenId, String, bool)> {
        let screens = self.screens.borrow();
        let layout = screens.active()?;
        let monitor = layout
            .monitors
            .iter()
            .find(|monitor| !monitor.remote())
            .or_else(|| layout.monitors.first())?;
        let id = ScreenId::new(&layout.id, &monitor.name);
        let now = Instant::now();
        let page = screens.visible(&id, now)?.to_string();
        let shown = layout.monitors.iter().any(|monitor| {
            let id = ScreenId::new(&layout.id, &monitor.name);
            screens
                .projection(&id, now)
                .is_some_and(|widgets| widgets.iter().any(|widget| widget.r#type == kind))
        });
        Some((id, page, shown))
    }

    fn actions(&self, kind: &'static str, window: &Window, cx: &mut Context<Self>) -> Div {
        let target = self.add_target(kind);
        let shown = target.as_ref().is_some_and(|(_, _, shown)| *shown);
        let add_text = self.catalog.text(if shown {
            "widgetsPage.onScreen"
        } else {
            "widgetsPage.addToLayout"
        });
        let add = self
            .interactive("add-widget", add_text.clone(), false)
            .gap(px(6.))
            .child(icon(
                if shown { Icon::Check } else { Icon::Plus },
                15.,
                MUTED,
                window,
            ))
            .child(add_text)
            .border_1()
            .border_color(rgb(EDGE))
            .when(shown || target.is_none(), |button| {
                button.opacity(0.45).cursor_not_allowed()
            })
            .when_some(
                target.filter(|(_, _, shown)| !shown),
                |button, (screen, page, _)| {
                    button.on_click(cx.listener(move |view, _, _, cx| {
                        let screen = screen.clone();
                        let page = page.clone();
                        view.error = (view.mutate)(Box::new(move |screens| {
                            screens.enable(&screen, &page, kind).map(|_| ())
                        }))
                        .err();
                        cx.notify();
                    }))
                },
            );
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(6.))
                    .bg(rgb(SUNKEN))
                    .children([false, true].map(|preview_left| {
                        let key = if preview_left {
                            "widgetsPage.previewLeft"
                        } else {
                            "widgetsPage.previewTop"
                        };
                        self.interactive(
                            ("position", usize::from(preview_left)),
                            self.catalog.text(key),
                            self.preferences.preview_left == preview_left,
                        )
                        .child(icon(
                            if preview_left {
                                Icon::PanelLeft
                            } else {
                                Icon::PanelTop
                            },
                            15.,
                            WHITE,
                            window,
                        ))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.preferences(
                                ViewPreferences {
                                    preview_left,
                                    ..view.preferences
                                },
                                cx,
                            );
                        }))
                    })),
            )
            .child(add)
    }

    fn stage(
        &self,
        kind: &'static str,
        widget: &Widget,
        (width, room): (f32, f32),
        fill: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let shrink = if self.fit {
            ((width - 32.) / widget.frame.width as f32)
                .min((room - 32.) / widget.frame.height as f32)
                .min(1.)
        } else {
            1.
        };
        let item = self.preview_item(
            kind,
            widget,
            widget.frame.width as f32 * shrink,
            widget.frame.height as f32 * shrink,
        );
        let height = if fill {
            room
        } else {
            item.as_ref()
                .map_or(room, |item| (item.frame.height + 32.).min(room))
        };
        let overflow = item
            .as_ref()
            .is_some_and(|item| item.frame.width + 32. > width || item.frame.height + 32. > height);
        div()
            .relative()
            .flex_shrink_0()
            .w(px(width))
            .h(px(height))
            .rounded(px(10.))
            .border_1()
            .border_color(rgba(SUNKEN_EDGE))
            .bg(rgb(SUNKEN))
            .overflow_hidden()
            .child(checkerboard())
            .child(
                div()
                    .id("preview-stage")
                    .when(overflow, |stage| {
                        stage
                            .track_scroll(&self.pan)
                            .overflow_scroll()
                            .cursor_grab()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|view, event: &MouseDownEvent, _, _| {
                                    view.drag = Some((event.position, view.pan.offset()));
                                }),
                            )
                            .on_mouse_move(cx.listener(
                                |view, event: &MouseMoveEvent, window, _| {
                                    if let Some((start, offset)) =
                                        view.drag.filter(|_| event.dragging())
                                    {
                                        view.pan.set_offset(offset + event.position - start);
                                        window.refresh();
                                    }
                                },
                            ))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|view, _, _, _| view.drag = None),
                            )
                    })
                    .size_full()
                    .flex()
                    .children(item.map(|item| {
                        div()
                            .flex()
                            .justify_center()
                            .items_center()
                            .flex_shrink_0()
                            .w(px(width.max(item.frame.width + 32.)))
                            .h(px(height.max(item.frame.height + 32.)))
                            .child(
                                div()
                                    .w(px(item.frame.width))
                                    .h(px(item.frame.height))
                                    .child(mt_screen::compose(&[item], cx)),
                            )
                    })),
            )
            .child(
                div()
                    .absolute()
                    .top(px(8.))
                    .right(px(8.))
                    .flex()
                    .gap(px(2.))
                    .children([true, false].map(|fit| {
                        let key = if fit {
                            "widgetsPage.previewFit"
                        } else {
                            "widgetsPage.previewActualSize"
                        };
                        self.interactive(
                            ("zoom", usize::from(fit)),
                            self.catalog.text(key),
                            self.fit == fit,
                        )
                        .child(icon(
                            if fit { Icon::Shrink } else { Icon::Maximize },
                            13.,
                            WHITE,
                            window,
                        ))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.fit = fit;
                            view.pan.set_offset(point(px(0.), px(0.)));
                            cx.notify();
                        }))
                    })),
            )
    }
}

fn is_core(kind: &str) -> bool {
    matches!(
        kind,
        "input-trace" | "proximity-radar" | "radar-bar" | "relative" | "standings"
    )
}

fn place_tile(
    rows: &mut Vec<Vec<bool>>,
    columns: usize,
    span: usize,
    height: usize,
) -> (usize, usize) {
    for row in 0..=rows.len() {
        for column in 0..=columns - span {
            if rows
                .iter()
                .skip(row)
                .take(height)
                .any(|line| line[column..column + span].contains(&true))
            {
                continue;
            }
            if rows.len() < row + height {
                rows.resize_with(row + height, || vec![false; columns]);
            }
            for line in &mut rows[row..row + height] {
                line[column..column + span].fill(true);
            }
            return (row, column);
        }
    }
    (0, 0)
}

fn checkerboard() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, (), window, _| {
            let cell = 8.;
            let columns = (f32::from(bounds.size.width) / cell).ceil() as usize;
            let rows = (f32::from(bounds.size.height) / cell).ceil() as usize;
            for row in 0..rows {
                for column in (row % 2..columns).step_by(2) {
                    let origin =
                        bounds.origin + point(px(column as f32 * cell), px(row as f32 * cell));
                    window.paint_quad(fill(
                        Bounds::new(origin, size(px(cell), px(cell))),
                        rgb(BACKGROUND),
                    ));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

impl Render for Widgets {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let sidebar = if size.width <= px(900.) { 168. } else { 236. };
        let content = (f32::from(size.width) - sidebar - 60.).max(100.);
        let title = self
            .selected
            .map_or_else(|| self.catalog.text("widgetsPage.allWidgets"), Self::title);
        let mut header = div()
            .flex()
            .items_center()
            .justify_between()
            .mt(px(8.))
            .h(px(46.))
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when(self.selected.is_none(), |title| {
                        title.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(
                            self.catalog.count(
                                "widgetsPage.widgetsCount",
                                self.registry.manifests().count() as u32,
                            ),
                        ))
                    }),
            );
        let mut body = div().flex().flex_col().flex_1().min_h_0().pt(px(8.));
        if let Some(kind) = self.selected {
            header = header.child(self.actions(kind, window, cx));
            let template = self
                .screens
                .borrow()
                .panel_widget(&PanelTarget::Template(kind.into()));
            if let (Some(widget), Some(panel)) = (template, self.panel.as_ref()) {
                let left = self.preferences.preview_left && size.width > px(1100.);
                let settings_width = if left { 440. } else { content };
                let stage_width = if left {
                    content - settings_width - 16.
                } else {
                    content
                };
                let height = (f32::from(size.height) - 190.).max(100.);
                body = body.when(left, |body| body.flex_row().gap(px(16.))).child(
                    div().pt(px(8.)).child(self.stage(
                        kind,
                        &widget,
                        (stage_width, if left { height } else { 0.6 * height }),
                        left,
                        window,
                        cx,
                    )),
                );
                panel.update(cx, |panel, cx| {
                    panel.configure(self.catalog.language(), px(settings_width), None, cx)
                });
                body = body.child(
                    div()
                        .id("widget-fields")
                        .track_scroll(&self.body)
                        .overflow_y_scroll()
                        .when(left, |body| body.w(px(settings_width)))
                        .when(!left, |body| body.flex_1().mt(px(16.)))
                        .min_h_0()
                        .pb(px(24.))
                        .child(panel.clone()),
                );
            }
        } else {
            body = body.child(
                div()
                    .id("widget-catalog")
                    .track_scroll(&self.body)
                    .overflow_y_scroll()
                    .min_h_0()
                    .pb(px(24.))
                    .child(self.grid(content, cx)),
            );
        }
        div()
            .flex()
            .size_full()
            .min_h_0()
            .child(self.sidebar(sidebar, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .px(px(24.))
                    .child(header)
                    .children(self.error.clone().map(|error| div().child(error)))
                    .child(body),
            )
    }
}
