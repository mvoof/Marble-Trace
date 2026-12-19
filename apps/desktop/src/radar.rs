//! Layout proof only. Rebuild the vector scene on each demo tick or DPI change.
//! Composite the disc once to avoid additive alpha across overlapping GPUI quads.
use crate::Playback;
use gpui::{div, img, prelude::*, px, Context, RenderImage, Window};
use resvg::{tiny_skia, usvg};
use std::{f32::consts::TAU, fmt::Write, sync::Arc};

const RANGE: f32 = 10.;
const SIDE: f32 = 3.4;
const LENGTH: f32 = 4.4;
const REACH: f32 = RANGE * 1.5;
type Traffic = (f32, f32, &'static str); // lateral, longitudinal, preview number
const SURROUNDED: &[Traffic] = &[
    (-SIDE, 1.6, "28"),
    (-SIDE, -2.1, "15"),
    (SIDE, 0.9, "9"),
    (0., -7.8, "24"),
];

fn traffic(frame: u8) -> &'static [Traffic] {
    match frame {
        1 => &[(-SIDE, 0.6, "28"), (SIDE, -0.4, "9")],
        2 | 13 => SURROUNDED,
        3 => &[(SIDE, 0.5, ""), (SIDE, -5.5, "")],
        // The two otherColumn cars of PaceFormation never enter a lane.
        4 => &[(0., 6.5, ""), (0., -6.4, "")],
        5 => &[(-SIDE, 0.4, ""), (-SIDE, 1.1, "")],
        6 => &[(0., 9., ""), (SIDE, 0.5, "")],
        7 => &[(0., 10., ""), (SIDE, 0.5, "")],
        8 => &[(0., 15., ""), (SIDE, 0.5, "")],
        9 => &[(0., 15.1, ""), (SIDE, 0.5, "")],
        _ => &[],
    }
}

pub struct Radar {
    frame: u8,
    size: f32,
    options: usvg::Options<'static>,
    cached: Option<(u32, Arc<RenderImage>)>,
}

impl Playback for Radar {
    const FRAMES: u8 = 14;
    fn set_frame(&mut self, frame: u8) {
        self.frame = frame;
        self.cached = None;
    }
}

impl Radar {
    pub fn new(frame: u8, scale: f32) -> Self {
        let mut options = usvg::Options::default();
        for font in [
            include_bytes!("../assets/inter600.ttf").as_slice(),
            include_bytes!("../assets/inter700.ttf").as_slice(),
        ] {
            options.fontdb_mut().load_font_data(font.to_vec());
        }
        Self {
            frame,
            size: (180. * scale).round(),
            options,
            cached: None,
        }
    }

    fn raster(&self, pixels: u32) -> Option<Arc<RenderImage>> {
        let svg = scene(self.frame, self.size);
        let tree = usvg::Tree::from_str(&svg, &self.options)
            .map_err(|error| eprintln!("{error}"))
            .ok()?;
        let mut surface = tiny_skia::Pixmap::new(pixels, pixels)?;
        let scale = pixels as f32 / self.size;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut surface.as_mut(),
        );
        let buffer = image::RgbaImage::from_fn(pixels, pixels, |column, row| {
            let color = surface.pixels()[(row * pixels + column) as usize].demultiply();
            image::Rgba([color.blue(), color.green(), color.red(), color.alpha()])
        });
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
    }
}

impl Render for Radar {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let root = div().size_full().flex().items_center().justify_center();
        // Empty for the default two seconds after the last in-range sample.
        if self.frame == 12 {
            return root;
        }
        let pixels = (self.size * window.scale_factor()).round() as u32;
        if self.cached.as_ref().map(|entry| entry.0) != Some(pixels) {
            self.cached = self.raster(pixels).map(|bitmap| (pixels, bitmap));
        }
        match &self.cached {
            Some((_, bitmap)) => root.child(img(bitmap.clone()).size(px(self.size))),
            None => root,
        }
    }
}

fn scene(frame: u8, size: f32) -> String {
    let radius = size / 2.;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="-{radius} -{radius} {size} {size}">
    <clipPath id="disc"><circle r="{radius}"/></clipPath>
    <g clip-path="url(#disc)" font-family="Inter" font-weight="700" text-anchor="middle" fill="#fafafa">
    <circle r="{radius}" fill="#0c0e12" fill-opacity=".55" stroke="white" stroke-opacity=".18" stroke-width="4"/>"##
    );
    for ring in 1..=5 {
        for dot in 0..ring * 8 {
            let angle = TAU * dot as f32 / (ring * 8) as f32;
            let distance = radius * ring as f32 / 5.;
            let _ = write!(
                svg,
                r#"<circle cx="{}" cy="{}" r=".9" opacity=".02"/>"#,
                angle.cos() * distance,
                angle.sin() * distance
            );
        }
    }
    if frame != 2 {
        grid(&mut svg, radius);
    }
    for lateral in [0., -SIDE, SIDE] {
        lane(&mut svg, frame, radius, lateral);
    }
    body(&mut svg, radius, 0., 0., "", true);
    svg.push_str("</g></svg>");
    svg
}

fn grid(svg: &mut String, radius: f32) {
    let font = (radius * 0.11).round().max(8.);
    let ring = radius / 2.;
    let cut = font * 0.5 + 2.;
    let gap = radius * 0.14;
    let start = radius * 0.22 + 4.;
    let width = font * 0.77 + 2.;
    let height = (ring * ring - width * width).sqrt();
    for rotation in [0, 180] {
        let _ = write!(
            svg,
            r##"<g transform="rotate({rotation})" stroke="#fafafa" stroke-opacity=".12" fill="none">
        <path stroke-width=".5" stroke-dasharray="1.5 2.5" d="M {gap} 0 H {radius} M {width} -{height} A {ring} {ring} 0 0 1 {width} {height}"/>
        <path stroke-dasharray="12 3" d="M 0 {start} V {} M 0 {} V {radius}"/></g>"##,
            ring - cut,
            ring + cut
        );
    }
    for offset in [-ring, ring] {
        let _ = write!(
            svg,
            r#"<text y="{}" font-size="{font}" font-weight="600" opacity=".45">5m</text>"#,
            offset + font * 0.35
        );
    }
}

fn body(svg: &mut String, radius: f32, lateral: f32, longitudinal: f32, label: &str, player: bool) {
    let unit = radius / RANGE;
    let width = 1.8 * unit;
    let height = LENGTH * unit;
    let center = lateral * unit;
    let top = -longitudinal * unit;
    let _ = write!(
        svg,
        r#"<rect x="{}" y="{}" width="{width}" height="{height}" rx="{}" opacity="{}"/>"#,
        center - width / 2.,
        top - height / 2.,
        0.35 * unit,
        if player { 0.9 } else { 0.82 }
    );
    let mut font = (unit * 1.3).round().min(13.);
    // Canvas advance widths in em for the fixed demo roster.
    let em = match label {
        "28" | "24" => 1.22,
        "15" => 1.13,
        "×2" => 1.21,
        _ => 0.64,
    };
    while font >= 8. && font * em > width - 4. {
        font -= 1.;
    }
    if !label.is_empty() && font >= 8. {
        let _ = write!(
            svg,
            r##"<text x="{center}" y="{}" font-size="{font}" fill="#08090a" opacity=".92">{label}</text>"##,
            top + font * 0.35
        );
    }
}

fn span(lateral: f32, longitudinal: f32) -> (f32, f32) {
    let center = lateral.atan2(longitudinal);
    let mut low = center;
    let mut high = center;
    for side in [-0.9, 0.9] {
        for end in [-LENGTH / 2., LENGTH / 2.] {
            let delta = (lateral + side).atan2(longitudinal + end) - center;
            let angle = center + delta.sin().atan2(delta.cos());
            low = low.min(angle);
            high = high.max(angle);
        }
    }
    (low - 2f32.to_radians(), high + 2f32.to_radians())
}

fn lane(svg: &mut String, frame: u8, radius: f32, lateral: f32) {
    let mut cars: Vec<_> = traffic(frame)
        .iter()
        .copied()
        .filter(|car| car.0 == lateral && car.1.abs() <= REACH)
        .collect();
    cars.sort_by(|first, second| first.1.abs().total_cmp(&second.1.abs()));
    let mut rows: Vec<(f32, &str, usize)> = Vec::new();
    let mut labeled = [false; 2];
    for (_, offset, number) in cars {
        let distance = lateral.hypot(offset);
        let bounds = span(lateral, offset);
        if lateral == 0. {
            let gap = (offset.abs() - LENGTH).max(0.);
            let direction = usize::from(offset < 0.);
            let color = if frame == 4 { "#fafafad1" } else { threat(gap) };
            if frame != 4 {
                beam(svg, radius, bounds, distance, color);
            }
            if distance <= RANGE {
                body(svg, radius, lateral, offset, number, false);
                if !labeled[direction] {
                    label(svg, radius, bounds, gap, color);
                    labeled[direction] = true;
                }
            }
        } else if let Some(row) = rows.iter_mut().find(|row| (row.0 - offset).abs() < 2.5) {
            row.2 += 1;
        } else {
            rows.push((offset, number, 1));
        }
    }
    rows.retain(|&(offset, _, _)| {
        let distance = lateral.hypot(offset);
        if distance > RANGE {
            beam(
                svg,
                radius,
                span(lateral, offset),
                distance,
                threat(offset.abs()),
            );
        }
        distance <= RANGE
    });
    if let Some(&(nearest, _, _)) = rows.first() {
        let bounds = rows
            .iter()
            .fold(span(lateral, nearest), |(low, high), row| {
                let (start, end) = span(lateral, row.0);
                (low.min(start), high.max(end))
            });
        let color = threat(nearest.abs());
        beam(svg, radius, bounds, lateral.hypot(nearest), color);
        label(svg, radius, bounds, nearest.abs(), color);
        for (offset, number, count) in rows {
            let merged;
            let number = if count > 1 {
                merged = format!("×{count}");
                &merged
            } else {
                number
            };
            body(svg, radius, lateral, offset, number, false);
        }
    }
}

fn threat(gap: f32) -> &'static str {
    if gap <= 1. {
        "#ff2a55"
    } else if gap <= 2.5 {
        "#eab308"
    } else {
        "#22c55e"
    }
}

fn beam(svg: &mut String, radius: f32, (low, high): (f32, f32), distance: f32, color: &str) {
    if distance > REACH {
        return;
    }
    let presence = ((RANGE - distance) / (RANGE * 0.35)).clamp(0., 1.);
    let center = (low + high) / 2.;
    let half = ((high - low) / 2.).max(0.07);
    let arc = |length: f32| {
        let offset = length * half.sin();
        let top = -length * half.cos();
        format!(
            "M -{offset} {top} A {length} {length} 0 {} 1 {offset} {top}",
            u8::from(half > TAU / 4.)
        )
    };
    let _ = write!(svg, r#"<g transform="rotate({})">"#, center.to_degrees());
    if presence > 0. {
        let id = svg.len();
        let _ = write!(
            svg,
            r##"<radialGradient id="wash{id}" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{radius}">
        <stop offset=".1" stop-color="{color}" stop-opacity="0"/><stop offset="1" stop-color="{color}" stop-opacity="{}"/></radialGradient>
        <path d="{} L 0 0 Z" fill="url(#wash{id})"/>"##,
            0.35 * presence,
            arc(radius)
        );
    }
    let _ = write!(
        svg,
        r#"<path d="{}" fill="none" stroke="{color}" stroke-width="2" stroke-opacity="{}"/></g>"#,
        arc(radius - 1.),
        0.875 * (0.6 + 0.4 * presence)
    );
}

fn label(svg: &mut String, radius: f32, (low, high): (f32, f32), gap: f32, color: &str) {
    let angle = (low + high) / 2.;
    let font = (radius * 0.19).round().max(11.);
    let distance = radius
        - 3.
        - angle.sin().abs() * (font * 0.735 + 1.5)
        - angle.cos().abs() * (font / 2. + 1.5);
    let center = distance * angle.sin();
    let baseline = -distance * angle.cos() + font * 0.35;
    let _ = write!(
        svg,
        r#"<g font-size="{font}" fill="{color}" stroke="black" stroke-opacity=".9" stroke-width="1.5" stroke-linejoin="round" paint-order="stroke">"#
    );
    for (index, digit) in format!("{gap:.1}").chars().enumerate() {
        let position = center + (index as f32 - 1.) * font * 0.417;
        let _ = write!(svg, r#"<text x="{position}" y="{baseline}">{digit}</text>"#);
    }
    svg.push_str("</g>");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warning_disappears_only_beyond_marker_reach() {
        let marker = |frame| scene(frame, 180.).contains("#22c55e");
        assert!(marker(7));
        assert!(marker(8));
        assert!(!marker(9));
        assert!(!scene(4, 180.).contains("radialGradient"));
    }

    #[test]
    fn lanes_merge_overlaps_but_keep_the_queue() {
        let queue = scene(3, 180.);
        assert_eq!(queue.matches("<rect ").count(), 3);
        assert_eq!(queue.matches("<radialGradient ").count(), 1);
        let overlap = scene(5, 180.);
        assert_eq!(overlap.matches("<rect ").count(), 2);
        assert!(overlap.contains("×2"));
        assert!(!scene(5, 90.).contains("×2"));
    }
}
