use gpui::{prelude::*, *};
pub use gpui_base::input::{InputEvent, InputState};
use gpui_base::{ColorTokens, Theme, ThemeAppearance, input::Input};
use mt_design::theme::*;

pub fn init(app: &mut App) {
    gpui_base::init(app);
    let theme = Theme::global_mut(app);
    theme.appearance = ThemeAppearance::Dark;
    theme.tokens.colors = ColorTokens::dark();
}

pub fn field(state: &Entity<InputState>, window: &Window, cx: &App) -> Div {
    let focused = state.focus_handle(cx).is_focused(window);
    div()
        .flex_1()
        .min_w_0()
        .h(px(32.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(if focused { WHITE } else { EDGE }))
        .bg(rgb(CARD))
        .text_color(rgb(WHITE))
        .text_size(px(14.))
        .line_height(px(22.))
        .child(Input::new(state))
}

pub fn number_field(state: &Entity<InputState>, window: &Window, cx: &App) -> impl IntoElement {
    gpui_base::NumberInput::new(state)
        .stepper(false)
        .input(field(state, window, cx))
        .flex()
        .w_full()
}

pub fn compact(state: &Entity<InputState>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .text_size(px(12.))
        .text_color(rgb(WHITE))
        .child(Input::new(state))
}
