use gpui::{prelude::*, *};
use mt_design::theme::*;

pub const GAP: Pixels = px(6.);
pub const MIN_WIDTH: Pixels = px(220.);
const MAX_HEIGHT: Pixels = px(420.);

#[derive(Clone, Copy)]
pub enum BarStyle {
    Docked,
    Floating,
}

pub fn bar(style: BarStyle) -> Div {
    let bar = div().flex().items_center().font_family("Inter").occlude();

    match style {
        BarStyle::Docked => bar
            .flex_wrap()
            .gap(px(6.))
            .px(px(12.))
            .py(px(6.))
            .bg(rgb(SIDEBAR)),
        BarStyle::Floating => bar
            .gap(px(5.))
            .px(px(8.))
            .py(px(5.))
            .rounded(px(11.))
            .border_1()
            .border_color(rgba(0xffffff1c))
            .bg(rgba(0x0d0e12e0))
            .shadow_lg(),
    }
}

pub enum ButtonStyle {
    Plain,
    Active,
    Select(bool),
    Finish,
}

pub fn button(
    id: impl Into<ElementId>,
    title: String,
    label: Option<String>,
    style: ButtonStyle,
    narrow: bool,
    draw_icon: impl FnOnce(u32) -> Div,
    draw_caret: impl FnOnce(bool) -> Div,
) -> Stateful<Div> {
    let finish = matches!(style, ButtonStyle::Finish);
    let select = matches!(style, ButtonStyle::Select(_));
    let color = match style {
        ButtonStyle::Plain => MUTED,
        ButtonStyle::Active | ButtonStyle::Select(_) => WHITE,
        ButtonStyle::Finish => BACKGROUND,
    };
    action(id, title)
        .h(px(26.))
        .px(px(if select { 7. } else { 8. }))
        .rounded(px(6.))
        .gap(px(5.))
        .text_size(px(12.))
        .text_color(rgb(color))
        .font_weight(if finish {
            FontWeight::SEMIBOLD
        } else if select {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .when(finish, |button| button.bg(rgb(WHITE)))
        .when(matches!(style, ButtonStyle::Active), |button| {
            button.bg(rgb(RAISED))
        })
        .hover(move |button| {
            if finish {
                button.bg(rgb(0xffffff)).text_color(rgb(0))
            } else {
                button.bg(rgba(0xffffff0d)).text_color(rgb(WHITE))
            }
        })
        .when(label.is_none() && !select, |button| {
            button.w(px(26.)).px_0()
        })
        .child(draw_icon(color))
        .when_some(label, |button, label| {
            button.child(
                div()
                    .max_w(px(if select && narrow { 110. } else { 180. }))
                    .truncate()
                    .child(label),
            )
        })
        .when(select, |button| {
            button.child(draw_caret(matches!(style, ButtonStyle::Select(true))))
        })
}

pub fn separator() -> Div {
    div().w(px(1.)).h(px(16.)).flex_shrink_0().bg(rgb(EDGE))
}

pub struct Tooltip(pub SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded_md()
            .px_2()
            .py_1()
            .bg(rgb(ELEVATED))
            .text_sm()
            .text_color(rgb(WHITE))
            .shadow_md()
            .child(self.0.clone())
    }
}

pub fn action(id: impl Into<ElementId>, title: String) -> Stateful<Div> {
    let title: SharedString = title.into();
    div()
        .id(id)
        .occlude()
        .role(Role::Button)
        .aria_label(title.clone())
        .tooltip(move |_, cx| cx.new(|_| Tooltip(title.clone())).into())
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex_shrink_0()
        .flex()
        .justify_center()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(transparent_black())
        .focus_visible(|style| style.border_color(rgb(WHITE)))
}

#[derive(Clone, Copy)]
pub enum PanelStyle {
    Menu,
    Catalog,
    Select,
    Widget,
}

pub fn panel(id: &'static str, width: Pixels, style: PanelStyle) -> Stateful<Div> {
    let panel = div()
        .id(id)
        .role(Role::Menu)
        .w(width)
        .max_h(MAX_HEIGHT)
        .flex()
        .flex_col()
        .font_family("Inter")
        .occlude()
        .shadow_lg();

    match style {
        PanelStyle::Menu => panel
            .p(px(4.))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgba(0x111216f7)),
        PanelStyle::Catalog => panel
            .rounded(px(6.))
            .border_1()
            .border_color(rgba(0xffffff1f))
            .bg(rgba(0x0d0e12f5))
            .overflow_hidden(),
        PanelStyle::Select => panel.p(px(4.)).rounded(px(4.)).bg(rgb(0x1d1f25)),
        PanelStyle::Widget => panel
            .gap(px(4.))
            .p(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(BACKGROUND))
            .text_color(rgb(WHITE))
            .text_size(px(13.)),
    }
}

pub fn list(id: &'static str, separator: bool, viewport_height: Pixels) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .min_h_0()
        .overflow_y_scroll()
        .max_h(px(240.).min(viewport_height * 0.44))
        .when(separator, |list| {
            list.mt(px(4.))
                .pt(px(4.))
                .border_t_1()
                .border_color(rgb(0x1d1f25))
        })
}

pub struct MenuItem {
    pub label: String,
    pub note: Option<String>,
    pub checked: Option<bool>,
    pub wrap: bool,
}

pub fn item(
    id: impl Into<ElementId>,
    item: MenuItem,
    icon: Option<Div>,
    check: impl FnOnce() -> Div,
) -> Stateful<Div> {
    let accessible = item.note.as_ref().map_or_else(
        || item.label.clone(),
        |note| format!("{} {note}", item.label),
    );
    let checked = item.checked.unwrap_or_default();
    let role = if item.checked.is_some() {
        Role::MenuItemCheckBox
    } else {
        Role::MenuItem
    };
    let label = div()
        .flex_1()
        .min_w_0()
        .when(!item.wrap, |label| label.truncate())
        .child(item.label);
    div()
        .id(id)
        .role(role)
        .aria_label(accessible)
        .focusable()
        .tab_stop(true)
        .when_some(item.checked, |row, checked| {
            row.aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            })
        })
        .flex_1()
        .flex_shrink_0()
        .min_w_0()
        .min_h(px(28.))
        .px(px(8.))
        .gap(px(8.))
        .when(!item.wrap, |row| row.h(px(28.)))
        .when(item.wrap, |row| row.py(px(4.)))
        .flex()
        .items_center()
        .font_family("Inter")
        .cursor_pointer()
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(rgb(if checked { WHITE } else { MUTED }))
        .hover(|row| row.bg(rgba(0xffffff0d)).text_color(rgb(WHITE)))
        .focus_visible(|row| row.bg(rgb(RAISED)).text_color(rgb(WHITE)))
        .child(div().w(px(14.)).flex_shrink_0().children(icon))
        .child(label)
        .when_some(item.note, |row, note| {
            row.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(rgb(TEXT_DIM))
                    .child(note),
            )
        })
        .when(checked, |row| row.child(check()))
}

pub fn catalog_row(
    id: impl Into<ElementId>,
    title: String,
    description: String,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title.clone())
        .aria_disabled(!enabled)
        .px(px(8.))
        .py(px(6.))
        .flex()
        .flex_col()
        .gap(px(1.))
        .rounded(px(4.))
        .font_family("Inter")
        .flex_shrink_0()
        .when(enabled, |row| {
            row.cursor_pointer()
                .focusable()
                .tab_stop(true)
                .hover(|style| style.bg(rgba(0xffffff12)))
        })
        .when(!enabled, |row| {
            row.opacity(0.35).cursor(CursorStyle::OperationNotAllowed)
        })
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(WHITE))
                .child(title),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(rgba(0xffffff73))
                .truncate()
                .child(description),
        )
}
