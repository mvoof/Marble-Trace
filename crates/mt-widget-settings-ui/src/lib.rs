use gpui::{prelude::*, *};
use gpui_base::{
    slider::{Slider, SliderEvent, SliderIndicator, SliderState, SliderThumb, SliderTrack},
    ElementExt,
};
use mt_app::{
    profile::schema::Widget,
    screens::{PanelTarget, WidgetEdit},
};
use mt_design::{theme::*, Catalog, Language};
use mt_ui::input::{number_field, InputEvent, InputState};
use mt_widgets::{parse_widget_color, widget_color_with_opacity};
use serde_json::Value;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

pub type Read = Rc<dyn Fn(&PanelTarget) -> Option<Widget>>;
pub type Change = Rc<dyn Fn(&PanelTarget, WidgetEdit, &mut App) -> Result<(), String>>;
pub type BindingSummary = Rc<dyn Fn(&str, &mut Window, &mut App) -> Div>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Widgets,
    Layouts,
    Overlay,
}

const COLORS: [(&str, &str, u32); 2] = [
    ("backgroundOpacity", "backgroundColor", 0x15161acc),
    ("borderOpacity", "borderColor", 0xffffff1a),
];

#[derive(Clone, Copy)]
enum SliderEdit {
    Number(&'static str),
    Opacity(&'static str, u32),
}

impl SliderEdit {
    fn key(self) -> &'static str {
        match self {
            Self::Number(key) | Self::Opacity(key, _) => key,
        }
    }

    fn change(self, value: f32, widget: &Widget) -> Option<WidgetEdit> {
        let next = match self {
            Self::Number(_) => Value::from(value),
            Self::Opacity(key, default) => {
                widget_color_with_opacity(color_of(widget, key, default)?, value.round() as u8)
                    .into()
            }
        };
        Some(WidgetEdit::Setting(self.key().into(), next))
    }
}

fn color_of(widget: &Widget, key: &str, default: u32) -> Option<u32> {
    match widget.settings.get(key) {
        Some(value) => value.as_str().and_then(parse_widget_color),
        None => Some(default),
    }
}

struct Toggle {
    id: &'static str,
    title: String,
    description: Option<String>,
    value: bool,
    edit: WidgetEdit,
    compact: bool,
}

mod standings;

pub struct Panel {
    target: PanelTarget,
    read: Read,
    change: Change,
    surface: Surface,
    bindings: Option<BindingSummary>,
    expanded: HashMap<PanelTarget, HashSet<&'static str>>,
    catalog: Catalog,
    width: Pixels,
    title: Option<String>,
    layer: Option<Entity<InputState>>,
    slider_focus: HashMap<&'static str, FocusHandle>,
    sliders: HashMap<&'static str, Entity<SliderState>>,
    error: Option<String>,
    reset_target: Option<PanelTarget>,
    reset_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Panel {
    pub fn new(
        target: PanelTarget,
        read: Read,
        change: Change,
        surface: Surface,
        language: Language,
    ) -> Self {
        Self {
            target,
            read,
            change,
            surface,
            bindings: None,
            catalog: Catalog::new(language),
            width: px(440.),
            title: None,
            expanded: HashMap::new(),
            layer: None,
            slider_focus: HashMap::new(),
            sliders: HashMap::new(),
            error: None,
            reset_target: None,
            reset_bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }

    pub fn with_bindings(mut self, bindings: Option<BindingSummary>) -> Self {
        self.bindings = bindings;
        self
    }

    pub fn configure(
        &mut self,
        language: Language,
        width: Pixels,
        title: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.catalog.language() != language || self.width != width || self.title != title {
            self.catalog = Catalog::new(language);
            self.width = width;
            self.title = title;
            cx.notify();
        }
    }

    pub fn select(&mut self, target: PanelTarget, cx: &mut Context<Self>) {
        if self.target != target {
            self.target = target;
            self.clear_inputs();
            self.error = None;
            self.reset_target = None;
            cx.notify();
        }
    }

    fn clear_inputs(&mut self) {
        self.layer = None;
        self.sliders.clear();
    }

    fn edit(&mut self, edit: WidgetEdit, cx: &mut Context<Self>) {
        let reset = matches!(edit, WidgetEdit::Reset);
        self.error = (self.change)(&self.target, edit, cx).err();
        if reset && self.error.is_none() {
            self.clear_inputs();
        }
        cx.notify();
    }

    fn group(&self, key: &'static str, body: Div, cx: &mut Context<Self>) -> Div {
        let title = self.catalog.text(&format!("widgetSettings.groups.{key}"));
        let card = div().flex().flex_col().rounded(px(10.));
        if self.surface == Surface::Widgets {
            return card
                .mb(px(14.))
                .bg(rgb(CARD))
                .border_1()
                .border_color(rgba(SUNKEN_EDGE))
                .child(
                    div()
                        .h(px(46.))
                        .flex()
                        .items_center()
                        .px(px(16.))
                        .border_b_1()
                        .border_color(rgba(SUNKEN_EDGE))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(body.px(px(16.)).py(px(14.)));
        }
        let open = self
            .expanded
            .get(&self.target)
            .is_some_and(|group| group.contains(key));
        card.mb(px(8.))
            .child(
                div()
                    .id(key)
                    .role(Role::Button)
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .hover(|style| style.text_color(rgb(WHITE)))
                    .child(if open { "⌄" } else { "›" })
                    .child(title.to_uppercase())
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        let expanded = panel.expanded.entry(panel.target.clone()).or_default();
                        if !expanded.remove(key) {
                            expanded.insert(key);
                        }
                        cx.notify();
                    })),
            )
            .when(open, |card| {
                card.child(
                    body.mt(px(8.))
                        .mb(px(8.))
                        .p(px(12.))
                        .bg(rgb(CARD))
                        .border_1()
                        .border_color(rgb(EDGE))
                        .rounded(px(6.)),
                )
            })
    }

    fn toggle(
        &self,
        Toggle {
            id,
            title,
            description,
            value,
            edit,
            compact,
        }: Toggle,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let narrow = self.width <= px(480.) && !compact;
        let label = div()
            .when(!compact && !narrow, |label| label.flex_1())
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .child(title.clone())
            .children(description.map(hint));
        let switch = mt_ui::switch(value, !compact).flex_shrink_0();
        let row = div()
            .id(id)
            .role(Role::Switch)
            .focusable()
            .aria_label(title)
            .tab_stop(true)
            .aria_toggled(if value { Toggled::True } else { Toggled::False })
            .cursor_pointer()
            .flex()
            .gap(px(8.))
            .when(narrow, |row| row.flex_col().items_start())
            .when(!narrow, |row| row.items_center());
        let row = if compact {
            row.h(px(25.)).pl(px(4.)).child(switch).child(label)
        } else {
            row.child(label).child(switch)
        };
        row.on_click(cx.listener(move |panel, _, _, cx| panel.edit(edit.clone(), cx)))
    }

    fn layer(&mut self, widget: &Widget, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let value = widget.frame.z.unwrap_or_default();
        let target = self.target.clone();
        let input = self.layer.get_or_insert_with(|| {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value.to_string()));
            cx.subscribe_in(&input, window, move |panel, input, event, window, cx| {
                if panel.target != target
                    || panel.layer.as_ref() != Some(input)
                    || !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur)
                {
                    return;
                }
                let entered = input.read(cx).value().parse::<f64>();
                if let Ok(entered) = entered {
                    panel.edit(WidgetEdit::Layer(entered), cx);
                }
                let actual =
                    (panel.read)(&panel.target).map(|widget| widget.frame.z.unwrap_or_default());
                if let Some(actual) = actual {
                    input.update(cx, |input, cx| {
                        input.set_value(actual.to_string(), window, cx)
                    });
                }
            })
            .detach();
            input
        });
        if !input.focus_handle(cx).is_focused(window)
            && input.read(cx).value().as_ref() != value.to_string()
        {
            input.update(cx, |input, cx| {
                input.set_value(value.to_string(), window, cx)
            });
        }
        div()
            .flex_1()
            .min_w_0()
            .child(field_label(self.catalog.text("widgetSettings.layerDepth")))
            .child(number_field(input, window, cx))
    }

    fn slider(
        &mut self,
        edit: SliderEdit,
        label: String,
        value: f32,
        range: (f32, f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Slider {
        let key = edit.key();
        let target = self.target.clone();
        let state = self.sliders.entry(key).or_insert_with(|| {
            let slider = cx.new(|_| {
                SliderState::new()
                    .min(range.0)
                    .max(range.1)
                    .step(range.2)
                    .default_value(value)
            });
            cx.subscribe(&slider, move |panel, slider, event, cx| {
                if panel.target != target || panel.sliders.get(key) != Some(&slider) {
                    return;
                }
                if let SliderEvent::Change(value) = event {
                    if let Some(change) =
                        (panel.read)(&target).and_then(|widget| edit.change(value.start(), &widget))
                    {
                        panel.edit(change, cx);
                    }
                }
            })
            .detach();
            slider
        });
        let value = value.clamp(range.0, range.1);
        if (state.read(cx).value().start() - value).abs() > 0.0001 {
            state.update(cx, |slider, cx| slider.set_value(value, window, cx));
        }
        let focus = self
            .slider_focus
            .entry(key)
            .or_insert_with(|| cx.focus_handle().tab_stop(true));
        slider_control(state, focus, label, cx)
    }

    fn opacity(
        &mut self,
        (label, key, default): (&'static str, &'static str, u32),
        widget: &Widget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let color = color_of(widget, key, default);
        let opacity = color.map_or(0., |color| {
            (f32::from(color.to_be_bytes()[3]) * 100. / 255.).round()
        });
        let title = self.catalog.text(&format!("widgetSettings.{label}"));
        let mut row = mt_ui::line()
            .justify_between()
            .mb(px(8.))
            .child(field_label(title.clone()).mb_0());
        if color.is_some() {
            row = row.child(
                mt_ui::digits(format!("{opacity:.0}%"))
                    .text_size(px(12.))
                    .text_color(rgb(MUTED)),
            );
        }
        let slider = self.slider(
            SliderEdit::Opacity(key, default),
            title,
            opacity,
            (0., 100., 1.),
            window,
            cx,
        );
        div().child(row).child(slider.disabled(color.is_none()))
    }

    fn reset_control(&self, cx: &mut Context<Self>) -> Div {
        let bounds = self.reset_bounds.clone();
        let open = self.reset_target.as_ref() == Some(&self.target);
        let trigger = mt_ui::button("reset", self.catalog.text("layoutEditor.reset"), false)
            .aria_expanded(open)
            .on_prepaint(move |area, _, _| bounds.set(area))
            .on_click(cx.listener(|panel, _, _, cx| {
                panel.reset_target = if panel.reset_target.is_some() {
                    None
                } else {
                    Some(panel.target.clone())
                };
                cx.notify();
            }));
        let mut row = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .text_size(px(14.))
            .child(self.catalog.text("layoutEditor.resetSettings"))
            .child(trigger);
        if open {
            let target = self.reset_bounds.get();
            let content = self.catalog.text("layoutEditor.resetSettingsConfirm");
            let popup = div()
                .id("reset-confirmation")
                .role(Role::AlertDialog)
                .aria_label(content.clone())
                .w(px(288.))
                .p_3()
                .rounded_md()
                .shadow_lg()
                .bg(rgb(ELEVATED))
                .occlude()
                .on_mouse_down_out(cx.listener(move |panel, event: &MouseDownEvent, _, cx| {
                    if !target.contains(&event.position) {
                        panel.reset_target = None;
                        cx.notify();
                    }
                }))
                .child(
                    mt_ui::line()
                        .items_start()
                        .child(div().text_color(rgb(0xfbbf24)).child("⚠"))
                        .child(div().flex_1().text_size(px(14.)).child(content)),
                )
                .child(
                    mt_ui::line()
                        .mt_3()
                        .justify_end()
                        .child(
                            mt_ui::button(
                                "reset-cancel",
                                self.catalog.text("layoutEditor.cancel"),
                                false,
                            )
                            .on_click(cx.listener(
                                |panel, _, _, cx| {
                                    panel.reset_target = None;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            mt_ui::button(
                                "reset-confirm",
                                self.catalog.text("layoutEditor.resetSettingsOk"),
                                false,
                            )
                            .bg(rgb(WHITE))
                            .text_color(rgb(BACKGROUND))
                            .hover(|style| style.bg(rgb(MUTED)))
                            .on_click(cx.listener(
                                |panel, _, _, cx| {
                                    if panel.reset_target.take().as_ref() == Some(&panel.target) {
                                        panel.edit(WidgetEdit::Reset, cx);
                                    }
                                },
                            )),
                        ),
                );
            row = row.child(
                deferred(
                    anchored()
                        .attach(target, Anchor::TopLeft)
                        .anchor(Anchor::BottomLeft)
                        .offset(point(px(0.), px(-8.)))
                        .child(popup),
                )
                .with_priority(2),
            );
        }
        row
    }
}

fn slider_control(
    state: &Entity<SliderState>,
    focus: &FocusHandle,
    label: String,
    cx: &App,
) -> Slider {
    let percent = state.read(cx).percentage().end;
    Slider::new(state)
        .track_focus(focus)
        .accessibility_label(label)
        .child(
            SliderTrack::new(state)
                .relative()
                .h(px(18.))
                .w_full()
                .flex()
                .items_center()
                .cursor_pointer()
                .child(
                    SliderIndicator::new(state)
                        .relative()
                        .w_full()
                        .h(px(4.))
                        .rounded_full()
                        .bg(rgb(TRACK))
                        .child(
                            div()
                                .h_full()
                                .w(relative(percent))
                                .rounded_full()
                                .bg(rgb(MUTED)),
                        )
                        .child(
                            SliderThumb::new(state)
                                .absolute()
                                .top_1_2()
                                .left(relative(percent))
                                .ml(px(-5.))
                                .mt(px(-5.))
                                .size(px(10.))
                                .rounded_full()
                                .bg(rgb(CARD))
                                .border_2()
                                .border_color(rgb(MUTED)),
                        ),
                ),
        )
}
fn field_label(text: String) -> Div {
    div()
        .mb(px(8.))
        .text_size(px(11.))
        .text_color(rgb(MUTED))
        .child(text.to_uppercase())
}

fn hint(text: impl Into<SharedString>) -> Div {
    div()
        .mt(px(4.))
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .child(text.into())
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(widget) = (self.read)(&self.target) else {
            return hint(self.catalog.text("widgetSettings.notFound"))
                .id("widget-settings-missing");
        };
        let narrow = self.width <= px(480.);
        let mut root = div()
            .id("widget-settings-panel")
            .flex()
            .flex_col()
            .w_full()
            .text_color(rgb(WHITE))
            .on_key_down(cx.listener(|panel, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && panel.reset_target.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }));
        if self.surface == Surface::Overlay {
            root = root.child(
                div()
                    .mb(px(if narrow { 16. } else { 40. }))
                    .child(field_label(
                        self.catalog.text("widgetSettings.moduleConfig"),
                    ))
                    .child(
                        div()
                            .text_size(px(if narrow { 18. } else { 24. }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title.clone().unwrap_or_else(|| widget.r#type.clone())),
                    ),
            );
        }
        if widget.r#type == "standings" {
            root = root.children(self.standings_groups(&widget, window, cx));
        }
        let size = div()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(self.layer(&widget, window, cx));
        let font = widget
            .settings
            .get("fontScale")
            .and_then(Value::as_f64)
            .unwrap_or(1.) as f32;
        let label = self.catalog.text("widgetSettings.fontScale");
        let slider = self.slider(
            SliderEdit::Number("fontScale"),
            label.clone(),
            font,
            (0.4, 1.8, 0.05),
            window,
            cx,
        );
        let size = size.child(
            div()
                .child(field_label(label))
                .child(slider)
                .child(hint(self.catalog.text("widgetSettings.fontScaleDesc"))),
        );
        root = root.child(self.group("size", size, cx));
        if !["radar-bar", "led-flags", "flat-flags"].contains(&widget.r#type.as_str()) {
            let colors = div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .children(COLORS.map(|color| self.opacity(color, &widget, window, cx)));
            root = root.child(self.group("background", colors, cx));
        }
        let summary = self
            .bindings
            .as_ref()
            .map(|summary| summary(&widget.r#type, window, cx));
        if self.surface == Surface::Widgets {
            if let Some(summary) = summary {
                root = root.child(self.group("hotkeys", summary, cx));
            }
        } else if self.surface == Surface::Layouts
            && matches!(self.target, PanelTarget::Instance { .. })
        {
            let visibility = self.toggle(
                Toggle {
                    id: "enabled",
                    title: self.catalog.text("widgetSettings.visibility"),
                    description: None,
                    value: widget.enabled,
                    edit: WidgetEdit::Enabled(!widget.enabled),
                    compact: false,
                },
                cx,
            );
            root = root.child(self.group("behaviour", div().child(visibility), cx));
            let hotkeys = widget.hotkeys != Some(false);
            let toggle = self.toggle(
                Toggle {
                    id: "widget-hotkeys-participation",
                    title: self.catalog.text("layoutEditor.hotkeysActOn"),
                    description: Some(self.catalog.text("layoutEditor.hotkeysActOnDesc")),
                    value: hotkeys,
                    edit: WidgetEdit::Hotkeys(!hotkeys),
                    compact: false,
                },
                cx,
            );
            root = root
                .child(
                    self.group(
                        "hotkeys",
                        div().children(summary).child(
                            div()
                                .mt_3()
                                .pt_3()
                                .border_t_1()
                                .border_color(rgb(ELEVATED))
                                .child(toggle),
                        ),
                        cx,
                    ),
                )
                .child(self.reset_control(cx));
        }
        root.children(self.error.clone().map(hint))
    }
}
