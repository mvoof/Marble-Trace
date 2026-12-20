//! Input Trace proof. The recording groups two source ticks per bundle.
//! Selecting a frame reconstructs exactly the same history as continuous play.
use crate::{disc, Playback};
use gpui::{div, img, prelude::*, px, rgba, Context, Window};
use std::{fmt::Write, time::Duration};

const HISTORY: usize = 300;
const SHOWCASE: usize = 360;
const COLORS: [&str; 3] = ["#10b981", "#ef4444", "#3b82f6"];
const WHEEL: &str = include_str!("../../../src/assets/wheels/formula-conspit.svg");
const LOGO: &str = include_str!("../../../src/assets/brand-mark.svg");

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    pedals: [f32; 3],
    angle: f32,
}
const DEFAULT: Sample = Sample {
    pedals: [0.6, 0., 0.],
    angle: 0.5,
};
const HEAVY: Sample = Sample {
    pedals: [0., 0.95, 0.],
    ..DEFAULT
};
const TRAIL: Sample = Sample {
    pedals: [0.3, 0.5, 0.],
    ..DEFAULT
};

fn recording(index: usize) -> Sample {
    match index {
        0..SHOWCASE => {
            let phase = index as f64 / 60. * 1.4;
            Sample {
                pedals: [
                    phase.sin().max(0.).powf(0.6) as f32,
                    (-(phase + 0.7).sin()).max(0.) as f32 * 0.85,
                    0.,
                ],
                ..DEFAULT
            }
        }
        360..=369 => DEFAULT,
        370 => HEAVY,
        371..=389 => DEFAULT,
        390..=399 => HEAVY,
        _ => TRAIL,
    }
}

#[derive(PartialEq)]
enum Layout {
    Dial,
    Formula,
    Graph,
    Instruments,
}

pub struct Trace {
    layout: Layout,
    width: f32,
    scale: f32,
    samples: Vec<Sample>,
    current: Sample,
    count: usize,
    options: resvg::usvg::Options<'static>,
    cached: crate::disc::Layer,
}

impl Trace {
    pub fn new(name: &str, frame: u8, scale: f32, width: Option<u16>) -> Option<Self> {
        let (layout, current, count) = match name {
            "Showcase" => (
                Layout::Formula,
                Sample {
                    angle: 2.4,
                    ..recording(359)
                },
                SHOWCASE,
            ),
            "OnlyGraphic" => (Layout::Graph, recording(359), SHOWCASE),
            "NoTrace" => (Layout::Instruments, DEFAULT, 0),
            "SteeringLeft" => (
                Layout::Dial,
                Sample {
                    angle: 1.5,
                    ..DEFAULT
                },
                0,
            ),
            "SteeringRight" => (
                Layout::Dial,
                Sample {
                    angle: -1.5,
                    ..DEFAULT
                },
                0,
            ),
            "HeavyBraking" => (Layout::Dial, HEAVY, 0),
            "TrailBraking" => (Layout::Dial, TRAIL, 0),
            "sequence" if frame < Self::FRAMES => {
                let count = (usize::from(frame) + 1) * 2;
                (Layout::Formula, recording(count - 1), count)
            }
            _ => return None,
        };
        let length = if name == "sequence" {
            usize::from(Self::FRAMES) * 2
        } else {
            count
        };
        let width = width.unwrap_or(if layout == Layout::Graph { 320 } else { 336 });
        if !(80..=1200).contains(&width) || (name != "sequence" && frame != 0) {
            return None;
        }
        println!("Input Trace {name} ticks={count} chart={width} current={current:?}");
        Some(Self {
            layout,
            width: width.into(),
            scale,
            samples: (0..length).map(recording).collect(),
            current,
            count,
            options: Default::default(),
            cached: Default::default(),
        })
    }
    pub fn is_sequence(&self) -> bool {
        self.samples.len() > SHOWCASE
    }
    fn history(&self) -> &[Sample] {
        &self.samples[self.count.saturating_sub(HISTORY)..self.count]
    }
    fn panel_width(&self) -> f32 {
        match self.layout {
            Layout::Graph => self.width + 8.,
            Layout::Instruments => 194.,
            _ => self.width + 190.,
        }
    }

    fn chart(&self, scene: &mut String) {
        let width = self.width;
        let _ = write!(
            scene,
            r##"<defs><clipPath id="chart"><rect width="{width}" height="104" rx="4"/></clipPath></defs>
        <g transform="translate(4 8)" clip-path="url(#chart)">
        <rect width="{width}" height="104" fill="black" opacity=".3"/>
        <path d="M0 26H{width} M0 52H{width} M0 78H{width}" stroke="#fafafa" opacity=".1" stroke-width=".75" stroke-dasharray="2 4"/>
        <g fill="none" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round">"##
        );
        for (channel, color) in COLORS.iter().chain(["white"].iter()).enumerate() {
            let steering = channel == 3;
            if self.history().len() < 2 || (steering && self.layout == Layout::Graph) {
                break;
            }
            let opacity = if steering { 0.7 } else { 1. };
            let _ = write!(
                scene,
                r#"<polyline stroke="{color}" opacity="{opacity}" points=""#
            );
            for (index, sample) in self.history().iter().enumerate() {
                let value = if steering {
                    0.5 + sample.angle.to_degrees() / 900.
                } else {
                    sample.pedals[channel]
                };
                let left = index as f32 * width / (HISTORY - 1) as f32;
                let top = 1.75 + (1. - value) * 100.5;
                let _ = write!(scene, "{left},{top} ");
            }
            scene.push_str("\"/>");
        }
        scene.push_str("</g></g>");
    }

    fn instruments(&self, scene: &mut String, center: f32) {
        for (slot, channel) in [2, 1, 0].into_iter().enumerate() {
            let left = center - 118. + slot as f32 * 22.;
            let color = COLORS[channel];
            let value = self.current.pedals[channel];
            let height = value * 94.;
            let top = 107. - height;
            let percent = (value * 100.).round();
            let stop = |lit| if lit { color } else { "rgba(255,255,255,0.1)" };
            let min = stop(percent > 0.);
            let max = stop(percent >= 100.);
            let _ = write!(
                scene,
                r#"<g transform="translate({left} 0)">
            <rect y="8" width="18" height="3" fill="{max}"/>
            <rect y="13" width="18" height="94" fill="white" opacity=".1"/>
            "#
            );
            if height > 0. {
                let _ = write!(
                    scene,
                    r#"<rect y="{top}" width="18" height="{height}" fill="{color}"/>"#
                );
            }
            let _ = write!(
                scene,
                r#"
            <rect y="109" width="18" height="3" fill="{min}"/></g>"#
            );
        }
        let rotation = -self.current.angle.to_degrees();
        let _ = write!(scene, r#"<g transform="translate({center} 60)">"#);
        if self.layout == Layout::Formula {
            let wheel=WHEEL.replace("<svg ",r#"<svg width="562" height="562" "#).replace("currentColor","#16161c").replace("<path ",r#"<path fill-opacity=".92" stroke="white" stroke-opacity=".7" stroke-width="7.32" "#);
            let _ = write!(
                scene,
                r#"<g transform="rotate({rotation}) translate(-48 -48) scale({})">{wheel}</g><rect x="-12.5" y="-.5" width="25" height="1" fill="white" opacity=".25"/>"#,
                96. / 562.
            );
        } else {
            let logo = LOGO.replace("currentColor", "white");
            let _ = write!(
                scene,
                r##"<defs>
            <radialGradient id="pad" r="71%"><stop stop-color="#25252b"/><stop offset="1" stop-color="#16161c"/></radialGradient>
            <radialGradient id="ring"><stop offset=".8" stop-color="#16161c" stop-opacity=".45"/><stop offset="1" stop-color="#030304" stop-opacity=".94"/></radialGradient>
            <clipPath id="rim"><circle r="48"/></clipPath></defs>
            <circle r="48" fill="url(#ring)"/><g clip-path="url(#rim)"><path transform="rotate({rotation})" d="M-6 -48H6L0 0Z" fill="white"/></g>
            <circle r="40" fill="url(#pad)" stroke="#404046" stroke-opacity=".094"/>
            <g transform="translate(-19.92 -22.32) scale(.1993)">{logo}</g>"##
            );
        }
        scene.push_str("</g>");
    }

    pub fn scene(&self) -> String {
        let width = self.panel_width();
        let center = width - 60.;
        let shape = if self.layout == Layout::Graph {
            format!("M0 0H{width}V120H0Z")
        } else {
            format!("M0 0H{center}a60 60 0 0 1 0 120H0Z")
        };
        let mut scene = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="120"><defs><clipPath id="panel"><path d="{shape}"/></clipPath></defs><path clip-path="url(#panel)" d="{shape}" fill="#15161a" fill-opacity=".8" stroke="white" stroke-opacity=".1" stroke-width="4"/>"##
        );
        if self.layout != Layout::Instruments {
            self.chart(&mut scene);
        }
        if self.layout != Layout::Graph {
            // NoTrace keeps the story's extra trailing inset.
            let inset = if self.layout == Layout::Instruments {
                12.
            } else {
                0.
            };
            self.instruments(&mut scene, center - inset);
        }
        scene.push_str("</svg>");
        scene
    }
}
impl Playback for Trace {
    const FRAMES: u8 = 210;
    fn timestamps(&self) -> Vec<Duration> {
        (1..=Self::FRAMES)
            .map(|frame| Duration::from_secs_f64(f64::from(frame) * 2. / 60.))
            .collect()
    }
    fn set_frame(&mut self, frame: u8) {
        self.count = (usize::from(frame) + 1) * 2;
        self.current = self.samples[self.count - 1];
        self.cached.invalidate();
    }
}

impl Render for Trace {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let width = self.panel_width();
        let scale = self.scale;
        let density = scale * window.scale_factor();
        let pixels = (width * density).round() as u32;
        if self.cached.prepare(window, pixels) {
            self.cached.image = disc::raster_panel(
                self.scene(),
                &self.options,
                width,
                pixels,
                (120. * density).round() as u32,
            );
        }
        let label = |value: &'static str, top: f32, color| {
            div()
                .absolute()
                .left(px((width - 85.) * scale))
                .top(px(top * scale))
                .w(px(50. * scale))
                .text_center()
                .font_family("Inter")
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(px(13.6 * scale))
                .line_height(px(14. * scale))
                .text_color(rgba(color))
                .child(value)
        };
        let panel = div()
            .relative()
            .w(px(width * scale))
            .h(px(120. * scale))
            .children(
                self.cached
                    .image
                    .iter()
                    .map(|image| img(image.clone()).size_full()),
            )
            .when(self.layout == Layout::Formula, |panel| {
                panel
                    .child(label("184", 43., 0xffffffff))
                    .child(label("4", 63., 0xffffffb3))
            });
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_history_and_released_pedals_have_no_degenerate_shapes() {
        let scene = Trace::new("HeavyBraking", 0, 1., None).unwrap().scene();
        assert!(!scene.contains("<polyline"));
        assert!(!scene.contains(r#"height="0""#));
        assert!(scene.contains(COLORS[1]));
    }

    #[test]
    fn intermediate_brake_survives_seek_and_replay() {
        let mut trace = Trace::new("sequence", 0, 1., None).unwrap();
        for frame in 0..=185 {
            trace.set_frame(frame);
        }
        assert_eq!(trace.history().len(), HISTORY);
        assert_eq!(&trace.history()[HISTORY - 3..], &[DEFAULT, HEAVY, DEFAULT]);
        assert_eq!(trace.current, DEFAULT);
        let frozen = Trace::new("sequence", 185, 1., None).unwrap();
        assert_eq!(trace.scene(), frozen.scene());
        trace.set_frame(195);
        assert_eq!(trace.current, HEAVY);
        trace.set_frame(200);
        assert_eq!(trace.current, TRAIL);
        trace.set_frame(0);
        assert_eq!(trace.history().len(), 2);
        trace.set_frame(185);
        assert_eq!(trace.scene(), frozen.scene());
    }

    #[test]
    fn story_layouts_keep_reference_dimensions() {
        for (name, width) in [("Showcase", 526.), ("OnlyGraphic", 328.), ("NoTrace", 194.)] {
            let trace = Trace::new(name, 0, 1., None).unwrap();
            assert_eq!(trace.panel_width(), width);
            let scene = trace.scene();
            assert_eq!(
                scene.matches("<polyline").count(),
                match name {
                    "Showcase" => 4,
                    "OnlyGraphic" => 3,
                    _ => 0,
                }
            );
            assert!(disc::raster_panel(scene, &trace.options, width, width as u32, 120).is_some());
        }
    }
}
