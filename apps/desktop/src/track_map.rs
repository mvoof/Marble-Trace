//! Track Map proof using the preview oval and the September 7 snapshot.
use crate::{disc, Playback};
use gpui::{div, img, prelude::*, px, Context, Window};
use std::fmt::Write;

const SIZE: f64 = 600.;
const SAMPLES: usize = 240;
struct Track {
    points: Vec<(f64, f64)>,
    path: String,
    length: f64,
}

impl Track {
    fn new(rotated: bool) -> Self {
        // A quarter turn uses the recorder's rounded 2% padded viewBox.
        let scale = 570. / if rotated { 874. } else { 1000. };
        let mut path = String::new();
        let mut points = Vec::new();
        for index in 0..SAMPLES {
            let angle = index as f64 * std::f64::consts::TAU / SAMPLES as f64;
            let (left, top) = (-420. * angle.sin(), 240. * angle.cos());
            let (left, top) = if rotated { (-top, left) } else { (left, top) };
            points.push((300. + left * scale, 300. + top * scale));
            let command = if index == 0 { 'M' } else { 'L' };
            let _ = write!(
                path,
                "{command}{:.4} {:.4}",
                300. + left * scale,
                300. + top * scale
            );
        }
        path.push('Z');
        let length = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(start, end)| (end.0 - start.0).hypot(end.1 - start.1))
            .sum();
        Self {
            points,
            path,
            length,
        }
    }
    fn position(&self, pct: f64) -> (f64, f64) {
        // getPointAtPct clamps the final unsampled interval before wrapping.
        let offset = (pct.rem_euclid(1.) * SAMPLES as f64).min((SAMPLES - 1) as f64);
        let index = (offset as usize).min(SAMPLES - 2);
        let start = self.points[index];
        let end = self.points[index + 1];
        let fraction = offset - index as f64;
        (
            start.0 + (end.0 - start.0) * fraction,
            start.1 + (end.1 - start.1) * fraction,
        )
    }
}

// Visible cars in TrackMapWidget paint order. Lap fractions come from
// test-data/telemetry-snapshot-2026-09-07_02-13.json, car_idx_lap_dist_pct.
const FIELD: &[(&str, f64, &str)] = &[
    ("9", 0.008040474, "#ffd259"),
    ("12", 0.985146, "#ffd259"),
    ("6", 0.8844037, "#ffd259"),
    ("8", 0.5757041, "#ffd259"),
    ("36", 0.3954133, "#4d7bd9"),
    ("25", 0.36565924, "#4d7bd9"),
    ("11", 0.30140814, "#4d7bd9"),
    ("28", 0.041868325, "#ffd259"),
    ("3", 0.19104737, "#ffd259"),
    ("34", 0.025821157, "#ef4444"),
    ("5", 0.025131296, "#ef4444"),
    ("19", 0.9831623, "#4d7bd9"),
    ("14", 0.9883468, "#4d7bd9"),
    ("1", 0.8462167, "#ef4444"),
    ("30", 0.8328689, "#ef4444"),
    ("22", 0.6713578, "#4d7bd9"),
    ("32", 0.07270109, "#4d7bd9"),
    ("39", 0.94538546, "#ef4444"),
    ("18", 0.98691136, "#ef4444"),
    ("37", 0.8529293, "#4d7bd9"),
    ("2", 0.6731236, "#ef4444"),
    ("20", 0.3121067, "#ef4444"),
    ("10", 0.9953656, "#4d7bd9"),
    ("33", 0.00047569498, "#4d7bd9"),
    ("23", 0.208734, "#4d7bd9"),
];

fn svg(content: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="600" height="600" font-family="Inter" text-anchor="middle">{content}</svg>"#
    )
}

impl Track {
    fn surface(&self, sectors: bool) -> String {
        let path = &self.path;
        let mut drawing = format!(
            r##"<g fill="none" stroke-linejoin="round"><path d="{path}" stroke="#252525" stroke-width="3" opacity=".6"/><path d="{path}" stroke="#272727" stroke-width="10"/>"##
        );
        if sectors {
            for (index, color) in ["#b34d4d", "#4db36a", "#884db3"].iter().enumerate() {
                drawing.push_str(&self.arc(index as f64 / 3., 1. / 3., color, 6., 0.8));
            }
        }
        drawing.push_str("</g>");
        svg(&drawing)
    }

    fn arc(&self, start: f64, span: f64, color: &str, width: f64, opacity: f64) -> String {
        let length = self.length;
        format!(
            r#"<path d="{}" fill="none" stroke="{}" stroke-width="{width}" opacity="{opacity}" stroke-dasharray="0 {} {} {length}"/>"#,
            self.path,
            color,
            start * length,
            span * length
        )
    }

    fn zones(&self, dim: bool) -> String {
        let mut drawing = String::new();
        for (start, opacity) in [
            (0.360030786, if dim { 0.42 } else { 1. }),
            (0.710030786, 0.45),
        ] {
            let outer = self.arc(start, 0.097956899, "white", 10., 1.);
            let inner = self.arc(start, 0.097956899, "black", 5.6, 1.);
            let stripes = self.arc(start, 0.097956899, "url(#stripe)", 10., opacity * 0.95);
            let _ = write!(
                drawing,
                r#"<mask id="rail{start}" maskUnits="userSpaceOnUse" x="0" y="0" width="600" height="600">{outer}{inner}</mask><g mask="url(#rail{start})">{stripes}</g>"#
            );
        }
        let phase = if dim { 10.5 * 0.55 / 1.6 } else { 0. };
        format!(
            r##"<pattern id="stripe" patternUnits="userSpaceOnUse" width="10.5" height="10.5" patternTransform="translate(15 129) rotate(45) translate({phase} 0)"><rect width="10.5" height="10.5" fill="#eab308" opacity=".34"/><rect width="5.25" height="10.5" fill="#eab308"/></pattern>{drawing}"##
        )
    }

    fn markers(&self, frame: u8) -> String {
        let mut drawing = if matches!(frame, 5 | 6) {
            self.zones(frame == 6)
        } else {
            String::new()
        };
        let (left, top) = self.position(0.);
        let next = self.position(0.01);
        let angle = (next.1 - top).atan2(next.0 - left).to_degrees();
        let _ = write!(
            drawing,
            r##"<pattern id="finish" width="4.286" height="4.286" patternUnits="userSpaceOnUse"><rect width="4.286" height="4.286" fill="white"/><path fill="#101014" d="M0 0h2.143v2.143H0zM2.143 2.143h2.143v2.143H2.143z"/></pattern><rect transform="translate({left} {top}) rotate({angle})" x="-2.143" y="-11.429" width="4.286" height="22.858" fill="url(#finish)" stroke="#101014"/>"##
        );
        for &(number, pct, color) in FIELD {
            let progress = if frame >= 8 {
                if number != "23" {
                    continue;
                }
                [0.99, 1., 1.01][usize::from(frame - 8)]
            } else {
                pct
            };
            let (left, top) = self.position(progress);
            let _ = write!(
                drawing,
                r##"<g transform="translate({left} {top})"><circle r="10" stroke="{color}" stroke-width="2.5" fill="#18181b"/><text y="4.8" font-weight="700" font-size="12" fill="white">{number}</text></g>"##
            );
        }
        if frame == 4 {
            let (left, top) = self.position(0.35);
            let _ = write!(
                drawing,
                r##"<g transform="translate({left} {top})"><polygon points="0,-14 14,0 0,14 -14,0" fill="#facc15" stroke="#111" stroke-width="2.8" stroke-linejoin="round"/><text y="3.675" font-weight="800" font-size="10.5" fill="#111">SC</text></g>"##
            );
        }
        svg(&drawing)
    }
}

fn recording(active: bool) -> String {
    let (message, progress) = if active {
        ("Recording track...", 45)
    } else {
        ("Waiting for Start/Finish line...", 0)
    };
    let width = 452.4 * progress as f64 / 100.;
    svg(&format!(
        r##"<linearGradient id="progress"><stop stop-color="#10b981"/><stop offset="1" stop-color="#3b82f6"/></linearGradient>
    <g fill="white" font-size="15"><text x="300" y="249" font-weight="900" letter-spacing="1.5">CHARLOTTE MOTOR SPEEDWAY</text>
    <text x="300" y="288" opacity=".35">{message}</text>
    <rect x="73.3" y="312.5" width="453.4" height="13" rx="4" fill="#27272a" fill-opacity=".5" stroke="white" stroke-opacity=".15"/>
    <rect x="73.8" y="313" width="{width}" height="12" rx="4" fill="url(#progress)"/>
    <text x="300" y="362" font-family="JetBrains Mono" opacity=".35">{progress}%</text></g>"##
    ))
}

pub struct Map {
    frame: u8,
    scale: f32,
    options: resvg::usvg::Options<'static>,
    track: Option<Track>,
    surface: disc::Layer,
    markers: disc::Layer,
}

impl Map {
    pub fn vectors(&self) -> Option<[String; 2]> {
        let track = self.track.as_ref()?;
        Some([track.surface(self.frame == 3), track.markers(self.frame)])
    }

    pub fn new(frame: u8, scale: f32) -> Self {
        let mut options = disc::fonts();
        for font in [
            include_bytes!("../assets/inter400.ttf").as_slice(),
            include_bytes!("../assets/inter900.ttf").as_slice(),
            include_bytes!("../assets/jetbrains-mono400.ttf").as_slice(),
        ] {
            options.fontdb_mut().load_font_data(font.to_vec());
        }
        let mut view = Self {
            frame: 0,
            scale,
            options,
            track: None,
            surface: Default::default(),
            markers: Default::default(),
        };
        view.set_frame(frame);
        view
    }
}
impl Playback for Map {
    const FRAMES: u8 = 11;
    fn set_frame(&mut self, frame: u8) {
        if frame < 2 || (frame == 7) != (self.frame == 7) {
            self.track = None;
            self.surface.invalidate();
        }
        if frame >= 2 && self.track.is_none() {
            self.track = Some(Track::new(frame == 7));
        }
        if (frame == 3) != (self.frame == 3) {
            self.surface.invalidate();
        }
        self.markers.invalidate();
        self.frame = frame;
    }
    fn timestamps(&self) -> Vec<std::time::Duration> {
        [
            1000, 2000, 3000, 4000, 5000, 5550, 6100, 7100, 8100, 9100, 10100,
        ]
        .map(std::time::Duration::from_millis)
        .to_vec()
    }
}
impl Render for Map {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let size = SIZE as f32 * self.scale;
        let pixels = (size * window.scale_factor()).round() as u32;
        self.surface.prepare(window, pixels);
        self.markers.prepare(window, pixels);
        let raster = |scene| disc::raster(scene, &self.options, SIZE as f32, pixels);
        if let Some(track) = &self.track {
            if self.surface.image.is_none() {
                self.surface.image = raster(track.surface(self.frame == 3));
            }
            if self.markers.image.is_none() {
                self.markers.image = raster(track.markers(self.frame));
            }
        } else if self.markers.image.is_none() {
            self.markers.image = raster(recording(self.frame == 1));
        }
        let layers = self
            .surface
            .image
            .iter()
            .chain(&self.markers.image)
            .map(|image| img(image.clone()).absolute().size_full());
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(div().relative().size(px(size)).children(layers))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_and_finish_crossing() {
        let track = Track::new(false);
        let (left, top) = track.position(0.208734);
        assert!((left - 68.56).abs() < 0.1 && (top - 335.07).abs() < 0.1);
        assert_eq!(track.position(1.), track.position(0.));
        assert!(track.position(0.999).0 > 300.);
        assert!(track.position(1.001).0 < 300.);
    }
}
