use std::{
    cell::{Cell, RefCell},
    hash::{BuildHasher, RandomState},
    rc::Rc,
    time::Instant,
};

use gpui::{prelude::*, *};
use mt_app::shell::{HeaderAnimationMode, ShellPreferences};

mod garland;

pub(super) fn allows_motion() -> bool {
    use windows::{
        core::BOOL,
        Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        },
    };

    let mut enabled = BOOL(1);
    // SAFETY: this query writes one BOOL into the local output for the duration of the call.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        );
    }
    enabled.as_bool()
}

pub(super) fn style(settings: &ShellPreferences) -> HeaderAnimationMode {
    if settings.header_animation_mode != HeaderAnimationMode::Auto {
        return settings.header_animation_mode;
    }

    #[cfg(windows)]
    {
        // SAFETY: GetLocalTime populates and returns a SYSTEMTIME value.
        let date = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        if date.wMonth == 12 || (date.wMonth == 1 && date.wDay <= 15) {
            return HeaderAnimationMode::Holiday;
        }
    }

    HeaderAnimationMode::Wave
}

pub(super) struct Animation {
    settings: ShellPreferences,
    clock: Rc<RefCell<WaveClock>>,
    garland: Rc<RefCell<garland::Garland>>,
    clicked: Rc<Cell<bool>>,
    connected: bool,
}

impl Animation {
    pub(super) fn new(settings: ShellPreferences) -> Self {
        Self {
            settings,
            clock: Rc::default(),
            garland: Rc::default(),
            clicked: Rc::default(),
            connected: false,
        }
    }

    pub(super) fn update_settings(&mut self, settings: ShellPreferences, cx: &mut Context<Self>) {
        if self.settings.header_animation != settings.header_animation
            || style(&self.settings) != style(&settings)
        {
            *self.clock.borrow_mut() = WaveClock::default();
            *self.garland.borrow_mut() = garland::Garland::default();
        }
        self.settings = settings;
        cx.notify();
    }

    pub(super) fn set_connected(&mut self, connected: bool, cx: &mut Context<Self>) {
        if self.connected != connected {
            self.connected = connected;
            cx.notify();
        }
    }

    pub(super) fn click(&mut self, cx: &mut Context<Self>) {
        if self.settings.header_animation
            && style(&self.settings) == HeaderAnimationMode::Holiday
            && allows_motion()
        {
            self.clicked.set(true);
            cx.notify();
        }
    }
}

impl Render for Animation {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let active = window.is_window_active() && window.visibility().is_visible();
        let motion = allows_motion();
        let holiday = style(&self.settings) == HeaderAnimationMode::Holiday;
        let options = self.settings.holiday_options;
        let clock = self.clock.clone();
        let garland = self.garland.clone();
        let clicked = self.clicked.clone();
        let connected = self.connected;

        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let mut clock = clock.borrow_mut();
                let pointer = window.mouse_position() - bounds.origin;
                let seconds = clock.step(active, connected, motion, pointer, bounds.size);
                let burst = clicked.replace(false);
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    if holiday {
                        let pointer =
                            (active && motion && bounds.contains(&window.mouse_position()))
                                .then(|| point(pointer.x.into(), pointer.y.into()));
                        let frame = garland::Frame {
                            bounds,
                            pointer,
                            burst,
                            step: if motion { seconds } else { 0. },
                            reduced_motion: !motion,
                            options,
                        };
                        garland.borrow_mut().paint(frame, window, cx);
                    } else {
                        wave(bounds, &clock, window);
                    }
                });

                if active && (!holiday || motion) {
                    window.request_animation_frame();
                }
            },
        )
        .size_full()
    }
}

const MAX_STEP: f32 = 0.05;
const WAVE_SAMPLES: usize = 160;
const POINTER_BAND: f32 = 24.;

#[derive(Default)]
struct WaveClock {
    last_frame: Option<Instant>,
    phase: f32,
    liveness: f32,
    pointer_x: f32,
    pointer_lift: f32,
}

impl WaveClock {
    fn step(
        &mut self,
        active: bool,
        connected: bool,
        motion: bool,
        pointer: Point<Pixels>,
        size: Size<Pixels>,
    ) -> f32 {
        let target_liveness = if connected { 1. } else { 0. };
        if !active {
            self.last_frame = None;
            self.liveness = target_liveness;
            self.pointer_lift = 0.;
            return 0.;
        }

        let now = Instant::now();
        let seconds = self.last_frame.replace(now).map_or(0., |last| {
            now.duration_since(last).as_secs_f32().min(MAX_STEP)
        });
        self.phase += seconds * 0.55;
        self.liveness += (target_liveness - self.liveness) * seconds * 3.;
        let in_band = motion
            && pointer.x >= px(0.)
            && pointer.x <= size.width
            && pointer.y >= size.height - px(POINTER_BAND)
            && pointer.y <= size.height;
        let target_lift = if in_band {
            self.pointer_x = pointer.x.into();
            10.
        } else {
            0.
        };
        self.pointer_lift += (target_lift - self.pointer_lift) * (1. - (-14. * seconds).exp());
        seconds
    }
}

struct WaveLine {
    offset: f32,
    alpha: f32,
    live_alpha: f32,
    width: f32,
    dome: f32,
    live_rgb: [u8; 3],
}

const WAVE_LINES: [WaveLine; 3] = [
    WaveLine {
        offset: 0.,
        alpha: 0.16,
        live_alpha: 0.26,
        width: 1.,
        dome: 9.,
        live_rgb: [255, 96, 64],
    },
    WaveLine {
        offset: 1.3,
        alpha: 0.08,
        live_alpha: 0.2,
        width: 0.8,
        dome: 6.,
        live_rgb: [64, 220, 140],
    },
    WaveLine {
        offset: 2.6,
        alpha: 0.05,
        live_alpha: 0.17,
        width: 0.7,
        dome: 4.,
        live_rgb: [80, 170, 255],
    },
];

fn gaussian(value: f32, center: f32, spread: f32) -> f32 {
    (-0.5 * ((value - center) / spread).powi(2)).exp()
}

fn wave_point(
    bounds: Bounds<Pixels>,
    clock: &WaveClock,
    line: &WaveLine,
    index: usize,
    peak: f32,
    share: f32,
) -> Point<Pixels> {
    let width: f32 = bounds.size.width.into();
    let xpos = share * width;
    let taper = (xpos / 40.).min((width - xpos) / 40.).min(1.);
    let dome = line.dome + (clock.phase * 0.8 + index as f32).sin() * 0.8;
    let stagger = index as f32 * 6.;
    let other_peak = 0.5 + 0.42 * (clock.phase * 0.07 + 2.1).sin();
    let lift = (xpos * 0.012 - clock.phase + line.offset).sin() * 1.6
        + (xpos * 0.027 + clock.phase * 0.7 + line.offset).cos() * 0.8
        + dome * gaussian(xpos, peak * width + stagger, 80.)
        + dome * 0.4 * gaussian(xpos, other_peak * width + stagger, 110.)
        + clock.pointer_lift * gaussian(xpos, clock.pointer_x, 48.);
    bounds.origin + point(px(xpos), bounds.size.height - px(3. + lift * taper))
}

fn wave(bounds: Bounds<Pixels>, clock: &WaveClock, window: &mut Window) {
    let peak = 0.5 + 0.38 * (clock.phase * 0.11).sin();
    let stops = [
        (0., 0.),
        ((peak - 0.35).max(0.02), 0.5),
        (peak, 1.),
        ((peak + 0.35).min(0.98), 0.5),
        (1., 0.),
    ];
    for (index, line) in WAVE_LINES.iter().enumerate() {
        let [red, green, blue] = line.live_rgb.map(|channel| {
            ((224. + (f32::from(channel) - 224.) * clock.liveness).round() as u32) & 0xff
        });
        let color = Hsla::from(rgb(red << 16 | green << 8 | blue));
        if index == 0 {
            let mut fill = PathBuilder::fill();
            fill.move_to(bounds.bottom_left());
            for sample in 0..=WAVE_SAMPLES {
                let share = sample as f32 / WAVE_SAMPLES as f32;
                fill.line_to(wave_point(bounds, clock, line, index, peak, share));
            }
            fill.line_to(bounds.bottom_right());
            fill.close();
            if let Ok(path) = fill.build() {
                let alpha = 0.035 + 0.025 * clock.liveness;
                window.paint_path(
                    path,
                    linear_gradient(
                        180.,
                        linear_color_stop(color.opacity(0.), 0.),
                        linear_color_stop(color.opacity(alpha), 1.),
                    ),
                );
            }
        }

        let alpha = line.alpha + line.live_alpha * clock.liveness;
        for pair in stops.windows(2) {
            let [(from, from_alpha), (to, to_alpha)] = [pair[0], pair[1]];
            let mut path = PathBuilder::stroke(px(line.width));
            path.move_to(wave_point(bounds, clock, line, index, peak, from));
            let first = (from * WAVE_SAMPLES as f32).floor() as usize + 1;
            let last = (to * WAVE_SAMPLES as f32).ceil() as usize;
            for sample in first..last {
                let share = sample as f32 / WAVE_SAMPLES as f32;
                path.line_to(wave_point(bounds, clock, line, index, peak, share));
            }
            path.line_to(wave_point(bounds, clock, line, index, peak, to));
            if let Ok(path) = path.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        90.,
                        linear_color_stop(color.opacity(alpha * from_alpha), 0.),
                        linear_color_stop(color.opacity(alpha * to_alpha), 1.),
                    ),
                );
            }
        }
    }
}

pub(super) fn dot(window: &mut Window, center: Point<Pixels>, radius: f32, color: Hsla) {
    let diameter = px(radius * 2.);
    let bounds = Bounds::new(
        center - point(px(radius), px(radius)),
        size(diameter, diameter),
    );
    window.paint_quad(quad(
        bounds,
        Corners::all(px(radius)),
        color,
        Edges::all(px(0.)),
        transparent_black(),
        BorderStyle::Solid,
    ));
}

#[derive(Default)]
pub(super) struct CursorTrail {
    previous: Option<Point<Pixels>>,
    particles: Vec<Particle>,
    last_frame: Option<Instant>,
    entropy: RandomState,
    sequence: u64,
}

#[derive(Clone, Copy)]
struct Particle {
    position: Point<Pixels>,
    velocity: Point<Pixels>,
    life: f32,
    decay: f32,
    radius: f32,
    gold: bool,
}

impl CursorTrail {
    pub(super) fn new(window: &mut Window, cx: &Context<Self>) -> Self {
        cx.observe_window_activation(window, |trail, window, cx| {
            if !window.is_window_active() {
                trail.reset();
                cx.notify();
            }
        })
        .detach();
        Self::default()
    }

    pub(super) fn move_pointer(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let previous = self.previous.replace(position);
        if previous.is_some_and(|previous| {
            let delta = position - previous;
            f32::from(delta.x).hypot(delta.y.into()) > 3.5
        }) {
            self.spawn(position, 2, 0.85);
            cx.notify();
        }
    }

    pub(super) fn click(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.spawn(position, 12, 1.35);
        cx.notify();
    }

    pub(super) fn reset(&mut self) {
        self.previous = None;
        self.last_frame = None;
        self.particles.clear();
    }

    fn random(&mut self) -> f32 {
        self.sequence = self.sequence.wrapping_add(1);
        let sample = self.entropy.hash_one(self.sequence) >> 40;
        sample as f32 / (1 << 24) as f32
    }

    fn spawn(&mut self, position: Point<Pixels>, count: usize, speed: f32) {
        if self.particles.is_empty() {
            self.last_frame = Some(Instant::now());
        }

        const LIMIT: usize = 76;
        let overflow = (self.particles.len() + count).saturating_sub(LIMIT);
        self.particles.drain(..overflow);
        for _ in 0..count {
            let angle = self.random() * std::f32::consts::TAU;
            let speed = (14. + self.random() * 34.) * speed;
            let particle = Particle {
                position: position
                    + point(
                        px((self.random() - 0.5) * 10.),
                        px((self.random() - 0.5) * 10.),
                    ),
                velocity: point(
                    px(angle.cos() * speed),
                    px(angle.sin() * speed * 0.65 + 12.),
                ),
                life: 1.,
                decay: 1.1 + self.random() * 0.9,
                radius: 1. + self.random() * 1.8,
                gold: self.random() > 0.3,
            };
            self.particles.push(particle);
        }
    }
}

impl Render for CursorTrail {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if !window.is_window_active() || !window.visibility().is_visible() || !allows_motion() {
            self.reset();
        }

        let now = Instant::now();
        let seconds = self.last_frame.replace(now).map_or(0., |last| {
            now.duration_since(last).as_secs_f32().min(MAX_STEP)
        });
        self.particles.retain_mut(|particle| {
            particle.position += particle.velocity * seconds;
            particle.velocity.x *= 1. - 2.4 * seconds;
            particle.velocity.y += px(24. * seconds);
            particle.life -= particle.decay * seconds;
            particle.life > 0.
        });
        let particles = self.particles.clone();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                for particle in &particles {
                    let color = if particle.gold {
                        rgb(0xffe080)
                    } else {
                        rgb(0xe8f4ff)
                    };
                    dot(
                        window,
                        particle.position,
                        particle.radius * (0.4 + 0.6 * particle.life),
                        Hsla::from(color).opacity(particle.life * 0.9),
                    );
                }
                if !particles.is_empty() {
                    window.request_animation_frame();
                }
            },
        )
        .size_full()
    }
}
