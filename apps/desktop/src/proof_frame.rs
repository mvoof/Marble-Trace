//! Shared layout and PC-prepared vector layers for the migration proof.
use gpui::{div, prelude::*, px};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Frame {
    pub table: crate::standings::Panel,
    pub map: [String; 2],
    pub radar: String,
    pub meter: String,
    pub trace: String,
}

pub fn layout(
    scale: f32,
    table: impl IntoElement,
    map: impl IntoElement,
    radar: impl IntoElement,
    meter: impl IntoElement,
    trace: impl IntoElement,
) -> impl IntoElement {
    let place = |left, top, width, height| {
        div()
            .absolute()
            .left(px(left * scale))
            .top(px(top * scale))
            .w(px(width * scale))
            .h(px(height * scale))
    };
    div()
        .size_full()
        .child(place(20., 20., 1010., 500.).child(table))
        .child(place(1060., 20., 600., 600.).child(map))
        .child(place(20., 580., 180., 180.).child(radar))
        .child(place(220., 550., 240., 240.).child(meter))
        .child(place(490., 610., 526., 120.).child(trace))
}
