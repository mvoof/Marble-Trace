use gpui::{prelude::*, *};
pub use gpui_base::ElementExt;
use mt_design::theme::*;
pub mod color;
pub mod input;
pub mod popover;
pub mod toolbar;

pub fn line() -> Div {
    div().flex().items_center().gap(px(10.))
}
pub fn label(text: impl Into<SharedString>) -> Div {
    div().min_w_0().flex_1().truncate().child(text.into())
}
pub fn digits(value: impl Into<SharedString>) -> Div {
    div().font_family("JetBrains Mono").child(value.into())
}
pub fn control(id: impl Into<ElementId>, focus: &FocusHandle, row: Div) -> Stateful<Div> {
    row.id(id)
        .track_focus(focus)
        .cursor_pointer()
        .border_1()
        .border_color(transparent_black())
        .focus(|style| style.border_color(rgb(WHITE)))
        .hover(|style| style.bg(rgb(RAISED)))
}
pub fn table_row() -> Div {
    line()
        .mx(px(16.))
        .h(px(30.))
        .mb(px(2.))
        .rounded(px(5.))
        .px(px(8.))
        .bg(rgb(RAISED))
}
pub fn table(id: impl Into<ElementId>, scroll: &ScrollHandle, rows: Div) -> Stateful<Div> {
    rows.flex_1()
        .min_h_0()
        .id(id)
        .track_scroll(scroll)
        .overflow_y_scroll()
}
pub fn menu<T: Render>(
    id: &'static str,
    items: impl IntoIterator<Item = String>,
    selected: usize,
    context: &mut Context<T>,
    select: fn(&mut T, usize, &mut Window, &mut Context<T>),
) -> Div {
    let mut popup = div()
        .rounded(px(8.))
        .p(px(4.))
        .bg(rgb(RAISED))
        .shadow_lg()
        .occlude();
    for (index, item) in items.into_iter().enumerate() {
        popup = popup.child(
            line()
                .id((id, index))
                .cursor_pointer()
                .h(px(30.))
                .px(px(8.))
                .rounded(px(4.))
                .when(index == selected, |row| row.bg(rgb(TRACK)))
                .hover(|style| style.bg(rgb(EDGE)))
                .child(label(item))
                .on_click(
                    context.listener(move |view, _, window, cx| select(view, index, window, cx)),
                ),
        );
    }
    popup
}
pub fn dialog(title: String, body: Div, actions: Div) -> Div {
    div()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(380.))
                .rounded(px(8.))
                .bg(rgb(ELEVATED))
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(div().text_size(px(16.)).child(title))
                .child(body)
                .child(actions.justify_end()),
        )
}
pub fn swatch(color: u32) -> Div {
    div().size(px(22.)).rounded(px(4.)).bg(rgb(color))
}
pub fn parse_color(value: &str) -> Option<u32> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}
pub fn switch(on: bool, large: bool) -> Div {
    let height = if large { 22. } else { 16. };
    line()
        .w(px(if large { 44. } else { 28. }))
        .h(px(height))
        .px(px(2.))
        .rounded_full()
        .bg(rgb(if on { WHITE } else { CARD }))
        .when(on, |row| row.justify_end())
        .child(div().size(px(height - 4.)).rounded_full().bg(rgb(TEXT_DIM)))
}

/// A focusable control with pointer, Space and Enter activation.
pub fn button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let text = text.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .rounded_md()
        .border_1()
        .border_color(rgb(if selected { TRACK } else { EDGE }))
        .bg(rgb(if selected { TRACK } else { RAISED }))
        .focus(|style| style.border_color(rgb(WHITE)))
        .hover(|style| style.bg(rgb(ELEVATED)))
        .px_3()
        .py_1()
        .child(text)
}

#[cfg(test)]
mod tests {
    use super::parse_color;
    #[test]
    fn hex_colors() {
        assert_eq!(parse_color("#12aB00"), Some(0x12ab00));
        assert_eq!(parse_color("+aaaaa"), None);
        assert_eq!(parse_color("#ab"), None);
    }
}
