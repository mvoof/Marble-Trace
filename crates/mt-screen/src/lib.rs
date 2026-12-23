use gpui::{div, prelude::*, px, rgba, App, Div};
use mt_presentation::{Content, Item};

pub mod standings;

/// Items arrive in paint order, with logical coordinates relative to the screen.
pub fn compose(items: &[Item], app: &App) -> Div {
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .children(items.iter().map(|item| {
            let frame = item.frame;
            let appearance = item.appearance;
            let mut slot = div()
                .absolute()
                .left(px(frame.left))
                .top(px(frame.top))
                .w(px(frame.width))
                .h(px(frame.height))
                .overflow_hidden()
                .opacity(appearance.opacity);
            let Content::Standings(data) = &item.content;
            if let Some(empty) = data.no_data {
                slot = slot
                    .rounded(px(6.))
                    .bg(rgba(appearance.background.unwrap_or(0x15161acc)))
                    .border_2()
                    .border_color(rgba(appearance.border.unwrap_or(0xffffff1a)))
                    .child(standings::no_data(empty, data.scale));
            } else {
                if let Some(background) = appearance.background {
                    slot = slot.bg(rgba(background));
                }
                if let Some(border) = appearance.border {
                    slot = slot.border_1().border_color(rgba(border));
                }
                slot = slot.child(standings::render(
                    data,
                    app,
                    appearance.background.is_some(),
                ));
            }
            slot
        }))
}
