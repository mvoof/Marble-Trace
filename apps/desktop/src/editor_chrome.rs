use crate::shell::icons::{icon, Icon};
use gpui::{prelude::*, *};
use mt_app::screens::{Edge, Geometry, Handle, Position, WidgetOutline};
use mt_design::theme::*;

pub const ACCENT: u32 = 0x10b981;
pub const OUTLINE: u32 = 0x10b9818c;

#[derive(Clone, Copy)]
pub struct ResizeChrome {
    scale: f64,
    corner: f64,
    edge: f64,
}

impl ResizeChrome {
    pub const OVERLAY: Self = Self {
        scale: 1.,
        corner: 16.,
        edge: 6.,
    };

    pub fn layouts(scale: f64) -> Self {
        Self {
            scale,
            corner: 18.,
            edge: 8.,
        }
    }

    pub fn bounds(self, frame: Geometry, handle: Handle) -> Geometry {
        let corner = self.corner * self.scale;
        let edge = self.edge * self.scale;
        let cross = handle.horizontal == Edge::Fixed || handle.vertical == Edge::Fixed;
        let extent = if cross { edge } else { corner };
        let measure = |axis, span: f64| match axis {
            Edge::Fixed => {
                let inset = corner.min(span / 2.);
                (inset, span - inset * 2.)
            }
            Edge::Start => (0., extent.min(span)),
            Edge::End => ((span - extent).max(0.), extent.min(span)),
        };
        let (left, width) = measure(handle.horizontal, frame.width);
        let (top, height) = measure(handle.vertical, frame.height);
        Geometry {
            origin: Position {
                x: frame.origin.x + left,
                y: frame.origin.y + top,
            },
            width,
            height,
        }
    }

    pub fn element(self, frame: Geometry, handle: Handle) -> Stateful<Div> {
        let hit = self.bounds(
            Geometry {
                origin: Position::default(),
                ..frame
            },
            handle,
        );
        let position = |value: f64| px(value as f32);
        let scale = |value: f64| position(value * self.scale);
        let horizontal = handle.horizontal;
        let vertical = handle.vertical;
        let cursor = match (horizontal, vertical) {
            (Edge::Fixed, _) => CursorStyle::ResizeUpDown,
            (_, Edge::Fixed) => CursorStyle::ResizeLeftRight,
            (Edge::Start, Edge::Start) | (Edge::End, Edge::End) => {
                CursorStyle::ResizeUpLeftDownRight
            }
            _ => CursorStyle::ResizeUpRightDownLeft,
        };
        let ordinal = |edge| match edge {
            Edge::Start => 0usize,
            Edge::Fixed => 1,
            Edge::End => 2,
        };
        let index = ordinal(vertical) * 3 + ordinal(horizontal);
        let mark = div().id("resize-mark").absolute().rounded(scale(1.));
        let mark = match (horizontal, vertical) {
            (Edge::Fixed, side) => mark
                .when(side == Edge::Start, |mark| mark.top(scale(-2.)))
                .when(side == Edge::End, |mark| mark.bottom(scale(-2.)))
                .left(relative(0.32))
                .right(relative(0.32))
                .h(scale(5.))
                .bg(rgb(ACCENT))
                .group_hover("resize-grip", |mark| {
                    mark.left(scale(-self.corner)).right(scale(-self.corner))
                }),
            (side, Edge::Fixed) => mark
                .when(side == Edge::Start, |mark| mark.left(scale(-2.)))
                .when(side == Edge::End, |mark| mark.right(scale(-2.)))
                .top(relative(0.32))
                .bottom(relative(0.32))
                .w(scale(5.))
                .bg(rgb(ACCENT))
                .group_hover("resize-grip", |mark| {
                    mark.top(scale(-self.corner)).bottom(scale(-self.corner))
                }),
            (horizontal, vertical) => mark
                .size(scale(16.))
                .border_color(rgb(ACCENT))
                .when(horizontal == Edge::Start, |mark| {
                    mark.left(scale(-2.)).border_l(scale(5.))
                })
                .when(horizontal == Edge::End, |mark| {
                    mark.right(scale(-2.)).border_r(scale(5.))
                })
                .when(vertical == Edge::Start, |mark| {
                    mark.top(scale(-2.)).border_t(scale(5.))
                })
                .when(vertical == Edge::End, |mark| {
                    mark.bottom(scale(-2.)).border_b(scale(5.))
                })
                .group_hover("resize-grip", |mark| mark.size(scale(20.))),
        };
        div()
            .id(("resize-grip", index))
            .absolute()
            .group("resize-grip")
            .cursor(cursor)
            .left(position(hit.origin.x))
            .top(position(hit.origin.y))
            .w(position(hit.width))
            .h(position(hit.height))
            .child(mark)
    }
}

pub fn selection(outline: WidgetOutline, frame: Geometry, design: Geometry, scale: f64) -> Div {
    let ellipse = (frame.width.min(frame.height) * 0.5) as f32;
    let scaled = |value: f64| (value * scale) as f32;
    let [top_left, top_right, bottom_right, bottom_left] = match outline {
        WidgetOutline::Circle => [ellipse; 4],
        WidgetOutline::RaceDash => {
            [52., 14., 14., 52.].map(|radius| (radius * frame.width / design.width) as f32)
        }
        WidgetOutline::SteeringPlate => {
            let leading = (12. * frame.height / design.height) as f32;
            [leading, ellipse, ellipse, leading]
        }
        _ => [scaled(6.); 4],
    };
    div()
        .absolute()
        .inset_0()
        .rounded_tl(px(top_left))
        .rounded_tr(px(top_right))
        .rounded_br(px(bottom_right))
        .rounded_bl(px(bottom_left))
        .border(px(scaled(1.)))
        .border_color(rgba(OUTLINE))
}

pub fn placeholder_outline(scale: f64) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let unit = px(scale as f32);
            let mut draw = |length, horizontal| {
                let mut offset = px(0.);
                while offset < length {
                    let dash = (length - offset).min(unit * 4.);
                    let (geometry, first, second) = if horizontal {
                        (
                            size(dash, unit),
                            point(offset, px(0.)),
                            point(offset, bounds.size.height - unit),
                        )
                    } else {
                        (
                            size(unit, dash),
                            point(px(0.), offset),
                            point(bounds.size.width - unit, offset),
                        )
                    };
                    for origin in [first, second] {
                        window.paint_quad(fill(
                            Bounds::new(bounds.origin + origin, geometry),
                            rgba(0xffffff40),
                        ));
                    }
                    offset += unit * 7.;
                }
            };
            draw(bounds.size.width, true);
            draw(bounds.size.height, false);
        },
    )
    .absolute()
    .inset_0()
}

pub use mt_ui::toolbar::{separator as toolbar_separator, ButtonStyle as ToolbarStyle};

pub fn toolbar_button(
    id: impl Into<ElementId>,
    title: String,
    label: Option<String>,
    symbol: Icon,
    style: ToolbarStyle,
    window: &Window,
) -> Stateful<Div> {
    mt_ui::toolbar::button(
        id,
        title,
        label,
        style,
        window.viewport_size().width <= px(1000.),
        |color| icon(symbol, 14., color, window),
        |expanded| {
            icon(
                if expanded {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                },
                14.,
                WHITE,
                window,
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{Edge, Geometry, Handle, Position, ResizeChrome};

    #[test]
    fn resize_chrome_uses_full_pullable_edges_and_scaled_hit_areas() {
        use mt_app::screens::ResizeRule;

        let frame = Geometry {
            origin: Position { x: 10., y: 20. },
            width: 200.,
            height: 100.,
        };
        let top = Handle {
            horizontal: Edge::Fixed,
            vertical: Edge::Start,
        };
        let overlay = ResizeChrome::OVERLAY.bounds(frame, top);
        assert_eq!(
            overlay,
            Geometry {
                origin: Position { x: 26., y: 20. },
                width: 168.,
                height: 6.
            }
        );
        let stage = ResizeChrome::layouts(0.5).bounds(frame, top);
        assert_eq!(
            stage,
            Geometry {
                origin: Position { x: 19., y: 20. },
                width: 182.,
                height: 4.
            }
        );

        for (kind, point) in [
            ("coach", Position { x: 110., y: 22. }),
            ("race-dash", Position { x: 110., y: 22. }),
            ("input-trace", Position { x: 110., y: 22. }),
            ("radio", Position { x: 11., y: 70. }),
        ] {
            assert!(
                ResizeRule::for_widget(kind)
                    .handles()
                    .all(|handle| !ResizeChrome::OVERLAY.bounds(frame, handle).contains(point)),
                "{kind}"
            );
        }
    }
}
