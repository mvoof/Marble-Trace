//! G-Meter layout proof. Only a new input sample advances the dial.
use crate::{disc, Playback};
use gpui::{div, img, prelude::*, px, Context, Window};
use std::{
    collections::VecDeque,
    f64::consts::{FRAC_PI_2, FRAC_PI_4, PI},
    fmt::Write,
};

const TURN: u32 = 0x3b82f6;
const GRAVITY: f64 = 9.81;
const STORY_GRAVITY: f64 = 9.80665;
const HISTORY_MS: f64 = 100_000. / 60.;
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Trail,
    Peak,
    Fading,
}
impl Mode {
    fn scale(self) -> f64 {
        match self {
            Self::Trail => 3.,
            Self::Peak => 2.,
            Self::Fading => 4.,
        }
    }
    fn color(self, lat: f64, lon: f64) -> u32 {
        match self {
            Self::Trail => TURN,
            Self::Peak if lon < -0.15 => 0xef4444,
            Self::Peak if lon > 0.15 => 0x10b981,
            Self::Peak => TURN,
            Self::Fading if lat.hypot(lon) < 0.1 => 0x9ca3af,
            Self::Fading => {
                let weight = (lon.abs().atan2(lat.abs()) / FRAC_PI_2).sqrt();
                let target = if lon < 0. {
                    [239., 68., 68.]
                } else {
                    [16., 185., 129.]
                };
                [59., 130., 246.]
                    .into_iter()
                    .zip(target)
                    .fold(0, |rgb, (from, to)| {
                        (rgb << 8) | (from * (1. - weight) + to * weight).round() as u32
                    })
            }
        }
    }
}

struct Sample {
    time: f64,
    lat: f64,
    lon: f64,
    color: u32,
}
struct State {
    lat: f64,
    lon: f64,
    peaks: [f64; 4],
    history: VecDeque<Sample>,
    envelope: [(f64, u32); 360],
}
impl State {
    fn empty() -> Self {
        Self {
            lat: 0.,
            lon: 0.,
            peaks: [0.; 4],
            history: VecDeque::new(),
            envelope: [(0., TURN); 360],
        }
    }
    fn axes(&self) -> [f64; 4] {
        [-self.lon, self.lon, -self.lat, self.lat]
    }
    fn advance(&mut self, mode: Mode, time: f64, lat_accel: f64, long_accel: f64) {
        let ticks = self.history.back().map_or(1., |last| {
            (time - last.time).clamp(0., 250.) / (1000. / 60.)
        });
        let smoothing = 1. - 0.88_f64.powf(ticks);
        self.lat += (lat_accel / GRAVITY - self.lat) * smoothing;
        self.lon += (long_accel / GRAVITY - self.lon) * smoothing;
        let mut distance = self.lat.hypot(self.lon);
        if distance > mode.scale() {
            let ratio = mode.scale() / distance;
            self.lat *= ratio;
            self.lon *= ratio;
            distance = mode.scale();
        }
        let decay = if mode == Mode::Fading {
            0.9992_f64.powf(ticks)
        } else {
            1.
        };
        for (peak, value) in self
            .peaks
            .iter_mut()
            .zip([-self.lon, self.lon, -self.lat, self.lat])
        {
            *peak = peak.max(value) * decay;
        }
        let color = mode.color(self.lat, self.lon);
        let degree = (self.lon.atan2(self.lat).to_degrees() + 0.5).floor() as i32;
        for offset in -10..=10 {
            let bin = &mut self.envelope[(degree + offset).rem_euclid(360) as usize];
            let radius = distance * f64::from(offset).to_radians().cos();
            if radius > bin.0 {
                *bin = (radius, color);
            }
        }
        for bin in &mut self.envelope {
            bin.0 *= decay;
        }
        self.history.push_back(Sample {
            time,
            lat: self.lat,
            lon: self.lon,
            color,
        });
        while self
            .history
            .front()
            .is_some_and(|point| time - point.time > HISTORY_MS)
        {
            self.history.pop_front();
        }
    }
}

pub struct Meter {
    mode: Mode,
    samples: Vec<[f64; 3]>,
    size: f32,
    state: State,
    options: resvg::usvg::Options<'static>,
    cached: crate::disc::Layer,
}
impl Meter {
    pub fn new(name: &str, frame: u8, scale: f32) -> Option<Self> {
        use Mode::*;
        let decimated = name.ends_with("-decimated");
        let name = name.strip_suffix("-decimated").unwrap_or(name);
        let (mode, constant) = match name {
            "Idle" => (Fading, Some((0., 0.))),
            "HighSpeedCorner" => (Fading, Some((2.8, -0.3))),
            "HeavyBraking" => (Fading, Some((0.1, -3.1))),
            "HardAcceleration" => (Fading, Some((-0.2, 1.8))),
            "TrailMono" => (Trail, Some((2.1, -1.2))),
            "PeakSimple" => (Peak, Some((1.9, -2.5))),
            "FadingAdvanced" => (Fading, Some((-2.6, 0.8))),
            "trail" => (Trail, None),
            "peak" => (Peak, None),
            "fading" => (Fading, None),
            _ => return None,
        };
        if decimated && constant.is_some() {
            return None;
        }
        // GMeterWidget.stories.tsx samples phase at the start of each interval
        // and publishes at its end. Keep every other endpoint in the short fixture.
        let stride = if decimated { 2 } else { 1 };
        let samples: Vec<_> = (1..=Self::FRAMES)
            .filter(|end| end % stride == 0)
            .map(|end| {
                let phase = f64::from(end - 1) / f64::from(Self::FRAMES);
                let (lat, lon) = constant.unwrap_or_else(|| {
                    let brake = (phase / 0.62 * FRAC_PI_2).cos().max(0.);
                    let exit = ((phase - 0.55) / 0.45 * FRAC_PI_2).sin().max(0.);
                    ((phase * PI).sin() * 2.3, exit * 0.9 - brake * 2.6)
                });
                [
                    f64::from(end) * 1000. / 60.,
                    lat * STORY_GRAVITY,
                    lon * STORY_GRAVITY,
                ]
            })
            .collect();
        Self::from_samples(mode, samples, frame, scale)
    }

    pub fn recorded(mut samples: Vec<[f64; 3]>, frame: u8, scale: f32) -> Option<Self> {
        if samples.len() > usize::from(Self::FRAMES)
            || samples.windows(2).any(|pair| pair[0][0] >= pair[1][0])
        {
            return None;
        }
        let start = samples.first()?[0];
        for sample in &mut samples {
            sample[0] = sample[0] - start + 1000. / 60.;
            if !sample.iter().all(|value| value.is_finite()) || sample[0] > 60_000. {
                return None;
            }
        }
        Self::from_samples(Mode::Fading, samples, frame, scale)
    }

    fn from_samples(mode: Mode, samples: Vec<[f64; 3]>, frame: u8, scale: f32) -> Option<Self> {
        if usize::from(frame) >= samples.len() {
            return None;
        }
        let mut meter = Self {
            mode,
            samples,
            size: (240. * scale).round(),
            state: State::empty(),
            options: disc::fonts(),
            cached: Default::default(),
        };
        for index in 0..=frame {
            meter.set_frame(index);
        }
        Some(meter)
    }
}
impl Playback for Meter {
    const FRAMES: u8 = 240;
    fn timestamps(&self) -> Vec<std::time::Duration> {
        self.samples
            .iter()
            .map(|sample| std::time::Duration::from_secs_f64(sample[0] / 1000.))
            .collect()
    }
    fn set_frame(&mut self, frame: u8) {
        if frame == 0 {
            self.state = State::empty();
        }
        let [time, lat, lon] = self.samples[usize::from(frame)];
        self.state.advance(self.mode, time, lat, lon);
        self.cached.invalidate();
    }
}
impl Render for Meter {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let pixels = (self.size * window.scale_factor()).round() as u32;
        if self.cached.prepare(window, pixels) {
            self.cached.image = disc::raster(
                scene(&self.state, self.mode, self.size.into()),
                &self.options,
                self.size,
                pixels,
            );
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .children(
                self.cached
                    .image
                    .iter()
                    .map(|image| img(image.clone()).size(px(self.size))),
            )
    }
}
fn arc(radius: f64, angle: f64, sweep: f64) -> String {
    let start = angle - sweep;
    let end = angle + sweep;
    format!(
        "M{} {} A{radius} {radius} 0 {} 1 {} {}",
        radius * start.cos(),
        radius * start.sin(),
        u8::from(sweep > FRAC_PI_2),
        radius * end.cos(),
        radius * end.sin()
    )
}

fn scene(state: &State, mode: Mode, size: f64) -> String {
    let half = size / 2.;
    let rim = half - 1.5;
    let radius = half * 0.78;
    let unit = radius / mode.scale();
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="-{half} -{half} {size} {size}">
 <clipPath id="disc"><circle r="{half}"/></clipPath>
 <g clip-path="url(#disc)" font-family="Inter" text-anchor="middle" fill="none">
 <circle r="{half}" fill="#15161a" fill-opacity=".8"/>
 <circle r="{rim}" stroke="#1e1f23" stroke-opacity=".8" stroke-width="3"/>
 <g stroke-width=".75" stroke-dasharray="2 4">"##
    );
    let label = (size / 20.).round();
    for number in 1..=mode.scale() as u8 {
        let ring = f64::from(number) * unit;
        let offset = ring * FRAC_PI_4.cos();
        let width = if number == 1 { 0.43 } else { 0.63 };
        let gap = ((label * width / 2. + 5.) / ring).min(PI / 3.);
        let path = arc(ring, PI - FRAC_PI_4, PI - gap);
        let _ = write!(
            svg,
            r##"<path d="{path}" stroke="#fafafa" stroke-opacity=".1"/><text x="{offset}" y="{}" font-weight="600" font-size="{label}" fill="#fafafa" fill-opacity=".4">{number}</text>"##,
            -offset + label * 0.36
        );
    }
    let _ = write!(
        svg,
        r##"<path d="M0 -{radius}V{radius} M-{radius} 0H{radius}" stroke="#fafafa" stroke-opacity=".08"/></g>"##
    );
    trace(&mut svg, state, mode, unit);
    let color = mode.color(state.lat, state.lon);
    let _ = write!(
        svg,
        r##"<circle cx="{}" cy="{}" r="4" fill="#{color:06x}"/>"##,
        state.lat * unit,
        state.lon * unit
    );
    let text_radius = (radius + rim) / 2.;
    let font = (size / 16.).round().max(8.);
    for (((angle, rotation), live), peak) in [(-FRAC_PI_2, 0), (FRAC_PI_2, 0), (PI, -90), (0., 90)]
        .into_iter()
        .zip(state.axes())
        .zip(state.peaks)
    {
        let (value, ink, alpha) = if live > 0.08 {
            let path = arc(rim, angle, FRAC_PI_4 * (live / mode.scale()).min(1.));
            let _ = write!(
                svg,
                r##"<path d="{path}" stroke="#{color:06x}" stroke-width="3"/>"##
            );
            (live, "white", 1.)
        } else {
            (peak.abs(), "#a0a5b2", 0.75)
        };
        let _ = write!(
            svg,
            r#"<g transform="translate({} {}) rotate({rotation})" font-weight="700" font-size="{font}" fill="{ink}" fill-opacity="{alpha}">"#,
            angle.cos() * text_radius,
            angle.sin() * text_radius
        );
        for (digit, position) in format!("{value:.2}").chars().zip([-0.8, -0.33, 0.14, 0.8]) {
            let _ = write!(
                svg,
                r#"<text x="{}" y="{}">{digit}</text>"#,
                position * font,
                font * 0.36
            );
        }
        svg.push_str("</g>");
    }
    svg.push_str("</g></svg>");
    svg
}
fn trace(svg: &mut String, state: &State, mode: Mode, unit: f64) {
    if mode == Mode::Trail {
        for (index, (prev, next)) in state
            .history
            .iter()
            .zip(state.history.iter().skip(1))
            .enumerate()
        {
            let _ = write!(
                svg,
                r##"<path d="M{} {}L{} {}" stroke="#{:06x}" stroke-opacity="{}" stroke-width="2" stroke-linecap="round"/>"##,
                prev.lat * unit,
                prev.lon * unit,
                next.lat * unit,
                next.lon * unit,
                next.color,
                (index + 1) as f64 / state.history.len() as f64
            );
        }
        return;
    }
    let mut outline = String::new();
    for (index, &(radius, color)) in state.envelope.iter().enumerate() {
        let next = state.envelope[(index + 1) % 360].0;
        if radius == 0. && next == 0. {
            continue;
        }
        let start = (index as f64).to_radians();
        let end = ((index + 1) as f64).to_radians();
        let edge = format!(
            "{} {}L{} {}",
            radius * unit * start.cos(),
            radius * unit * start.sin(),
            next * unit * end.cos(),
            next * unit * end.sin()
        );
        let _ = write!(
            svg,
            r##"<path d="M0 0L{edge}Z" fill="#{color:06x}" fill-opacity=".15"/>"##
        );
        let _ = write!(
            outline,
            r##"<path d="M{edge}" stroke="#{color:06x}" stroke-width="1.5" stroke-linecap="round"/>"##
        );
    }
    svg.push_str(&outline);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_labels_fit_four_digit_slots_without_negative_zero() {
        let idle = Meter::new("Idle", 0, 1.).unwrap();
        let svg = scene(&idle.state, idle.mode, 240.);
        assert!(!svg.contains(">-</text>"));
    }

    #[test]
    fn recorded_samples_preserve_intervals_and_reject_invalid_sequences() {
        let samples = vec![[600015., 0., -9.81], [600032., 1., 0.]];
        let meter = Meter::recorded(samples.clone(), 1, 1.).unwrap();
        let times = meter.timestamps();
        assert_eq!(times[1] - times[0], std::time::Duration::from_millis(17));
        assert!(Meter::recorded(samples, 2, 1.).is_none());
        assert!(Meter::recorded(vec![[0.; 3]; 2], 0, 1.).is_none());
        assert!(Meter::recorded(vec![[0.; 3]; 241], 0, 1.).is_none());
    }

    #[test]
    fn corner_matches_storybook_after_four_seconds() {
        // Captured from GMeterTrace with the same sample timestamps.
        for (suffix, last, points, lat, lon, peak, faded, envelope) in [
            ("", 239, 101, 0.24820, 0.88743, 1.99351, 2.08689, 2.32181),
            (
                "-decimated",
                119,
                51,
                0.23427,
                0.88816,
                1.98879,
                2.07787,
                2.31913,
            ),
        ] {
            let replay = |mode: &str| {
                Meter::new(&format!("{mode}{suffix}"), last, 1.)
                    .unwrap()
                    .state
            };
            let trail = replay("trail");
            assert_eq!(trail.history.len(), points);
            assert!((4000. - trail.history[0].time - HISTORY_MS).abs() < 1e-9);
            assert!((trail.lat - lat).abs() < 1e-5 && (trail.lon - lon).abs() < 1e-5);
            assert!((replay("peak").peaks[0] - peak).abs() < 1e-5);
            let fading = replay("fading");
            assert!((fading.peaks[0] - faded).abs() < 1e-5);
            let maximum = fading.envelope.iter().map(|bin| bin.0).fold(0., f64::max);
            assert!((maximum - envelope).abs() < 1e-5);
        }
    }

    #[test]
    fn direction_change_keeps_opposite_peaks_and_repaint_is_inert() {
        let mut state = State::empty();
        state.advance(Mode::Peak, 0., GRAVITY, -GRAVITY);
        state.advance(Mode::Peak, 100., -GRAVITY, GRAVITY);
        assert!(state.lat < 0. && state.lon > 0.);
        assert!(state.peaks.iter().all(|value| *value > 0.));
        let before = scene(&state, Mode::Peak, 240.);
        let _small = scene(&state, Mode::Peak, 80.);
        assert_eq!(before, scene(&state, Mode::Peak, 240.));
    }
}
