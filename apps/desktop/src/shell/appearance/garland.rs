use std::{
    f32::consts::{PI, TAU},
    sync::LazyLock,
};

use gpui::{
    black, point, px, rgb, size, white, App, Bounds, Hsla, PathBuilder, Pixels, Point, Size, Window,
};
use mt_app::shell::{HolidayLightMode, HolidayOptions};

use super::dot;
use sprite::{Mask, Sprite};

mod sprite;
mod spruce;

type Color = [u8; 3];
type Position = Point<f32>;

const PHASE_SPEED: f32 = 0.55;
const GOLD: Color = [240, 204, 118];
const BRIGHT_GOLD: Color = [255, 236, 174];
const BULB_COLORS: [Color; 5] = [
    [255, 82, 82],
    [255, 206, 72],
    [64, 226, 142],
    [82, 178, 255],
    [255, 134, 208],
];

#[derive(Default)]
pub(super) struct Garland {
    layout: Layout,
    previous_pointer: Option<Position>,
    seconds: f32,
}

pub(super) struct Frame {
    pub bounds: Bounds<Pixels>,
    pub pointer: Option<Position>,
    pub burst: bool,
    pub step: f32,
    pub reduced_motion: bool,
    pub options: HolidayOptions,
}

#[derive(Default)]
struct Layout {
    width: f32,
    height: f32,
    edges_only: bool,
    height_scale: f32,
    boughs: Vec<Bough>,
    loops: Vec<BeadLoop>,
    pendants: Vec<Pendant>,
    baubles: Vec<Bauble>,
    bulbs: Vec<Bulb>,
}

#[derive(Default)]
struct Spring {
    displacement: f32,
    velocity: f32,
}

impl Spring {
    fn push(&mut self, force: f32, limit: f32) {
        self.velocity = (self.velocity + force).clamp(-limit, limit);
    }

    fn step(&mut self, seconds: f32, stiffness: f32, damping: f32, limits: [f32; 2]) {
        let acceleration = -stiffness * self.displacement - damping * self.velocity;
        self.velocity += acceleration * seconds;
        self.displacement =
            (self.displacement + self.velocity * seconds).clamp(limits[0], limits[1]);
    }
}

struct Bough {
    anchor: Position,
    angle: f32,
    scale: f32,
    flip: f32,
    variant: usize,
    seed: f32,
    amplitude: f32,
    spring: Spring,
}

struct BeadLoop {
    start: Position,
    end: Position,
    sag: f32,
    seed: f32,
    spring: Spring,
}

impl BeadLoop {
    fn center(&self) -> Position {
        point(
            (self.start.x + self.end.x) * 0.5,
            self.start.y.max(self.end.y) + self.sag,
        )
    }
}

struct Pendant {
    anchor: Position,
    length: f32,
    star: bool,
    seed: f32,
    spring: Spring,
}

#[derive(Clone, Copy)]
enum Theme {
    Gold,
    Ruby,
    Pearl,
}

impl Theme {
    fn colors(self) -> [Color; 4] {
        match self {
            Self::Gold => [
                [255, 246, 206],
                [224, 178, 92],
                [132, 86, 24],
                [255, 212, 128],
            ],
            Self::Ruby => [[255, 160, 162], [204, 22, 38], [112, 8, 18], [255, 110, 78]],
            Self::Pearl => [
                [255, 255, 255],
                [236, 232, 226],
                [148, 142, 138],
                [255, 234, 206],
            ],
        }
    }

    fn companion(self) -> Self {
        match self {
            Self::Ruby => Self::Gold,
            Self::Gold | Self::Pearl => Self::Ruby,
        }
    }
}

struct Bauble {
    anchor: Position,
    radius: f32,
    cord: f32,
    theme: Theme,
    seed: f32,
    spring: Spring,
}

struct Bulb {
    anchor: Position,
    angle: f32,
    offset: f32,
    speed: f32,
}

fn noise(seed: f64) -> f32 {
    let value = (seed * 127.1 + 311.7).sin() * 43758.5453123;
    (value - value.floor()) as f32
}

fn mix(from: Color, to: Color, share: f32) -> Color {
    std::array::from_fn(|index| {
        let start = f32::from(from[index]);
        (start + (f32::from(to[index]) - start) * share).round() as u8
    })
}

fn tint([red, green, blue]: Color, alpha: f32) -> Hsla {
    Hsla::from(rgb(u32::from_be_bytes([0, red, green, blue]))).opacity(alpha)
}

fn screen(origin: Point<Pixels>, position: Position) -> Point<Pixels> {
    origin + point(px(position.x), px(position.y))
}

fn rotate(position: Position, angle: f32) -> Position {
    let (sin, cos) = angle.sin_cos();
    point(
        position.x * cos - position.y * sin,
        position.x * sin + position.y * cos,
    )
}

fn quadratic(start: Position, control: Position, end: Position, share: f32) -> Position {
    let inverse = 1. - share;
    start * inverse.powi(2) + control * (2. * inverse * share) + end * share.powi(2)
}

impl Layout {
    fn new(width: f32, height: f32, edges_only: bool) -> Self {
        let mut layout = Self {
            width,
            height,
            edges_only,
            height_scale: (height / 112.).clamp(0.76, 1.22),
            ..Self::default()
        };
        let scale = layout.height_scale;
        let edge_span = 310_f32.min(width * 0.34);
        let allowed = |x| !edges_only || x <= edge_span || x >= width - edge_span;
        let spacing = 34.;
        let count = (width / spacing).ceil() as i32 + 3;
        for index in -1..=count {
            let seed = f64::from(index);
            let x = index as f32 * spacing + (noise(seed * 11.3) - 0.5) * 14.;
            if !allowed(x) {
                continue;
            }

            let forward = index % 2 == 0;
            let angle = if forward { 0.24 } else { PI - 0.24 };
            layout.boughs.push(Bough {
                anchor: point(x, -6. + noise(seed * 5.7) * 12.),
                angle: angle + (noise(seed * 17.1) - 0.5) * 0.38,
                scale: (0.78 + noise(seed * 19.3) * 0.34) * scale,
                flip: if noise(seed * 29.1) > 0.5 { -1. } else { 1. },
                variant: (noise(seed * 31.7) * 4.) as usize,
                seed: index as f32 * 0.9,
                amplitude: 0.025 + noise(seed * 7.1) * 0.02,
                spring: Spring::default(),
            });
            let angle = if forward { PI - 0.36 } else { 0.36 };
            layout.boughs.push(Bough {
                anchor: point(x + spacing * 0.45, -10. + noise(seed * 41.3) * 8.),
                angle: angle + (noise(seed * 47.9) - 0.5) * 0.32,
                scale: (0.68 + noise(seed * 53.1) * 0.28) * scale,
                flip: if noise(seed * 59.3) > 0.5 { -1. } else { 1. },
                variant: (noise(seed * 61.7) * 4.) as usize,
                seed: index as f32 * 1.4 + 2.,
                amplitude: 0.02 + noise(seed * 67.3) * 0.018,
                spring: Spring::default(),
            });
        }

        const LOOP_SPAN: f32 = 135.;
        for index in 0..(width / LOOP_SPAN).ceil() as usize {
            let x = index as f32 * LOOP_SPAN;
            if allowed(x + LOOP_SPAN * 0.5) {
                let seed = index as f64;
                let height = |index| (24. + noise(index * 13.1) * 8.) * scale;
                layout.loops.push(BeadLoop {
                    start: point(x, height(seed)),
                    end: point(x + LOOP_SPAN, height(seed + 1.)),
                    sag: (22. + noise(seed * 21.7) * 14.) * scale,
                    seed: index as f32 * 1.7,
                    spring: Spring::default(),
                });
            }
        }

        const PENDANT_STEP: f32 = 92.;
        for index in 0..=(width / PENDANT_STEP) as usize {
            let seed = index as f64;
            let x = 38. + index as f32 * PENDANT_STEP + (noise(seed * 71.3) - 0.5) * 34.;
            if (18. ..=width - 18.).contains(&x) && allowed(x) {
                layout.pendants.push(Pendant {
                    anchor: point(x, (18. + noise(seed * 73.9) * 10.) * scale),
                    length: (28. + noise(seed * 79.1) * 30.) * scale,
                    star: noise(seed * 83.7) > 0.45,
                    seed: index as f32 * 2.1,
                    spring: Spring::default(),
                });
            }
        }

        const BAUBLE_STEP: f32 = 64.;
        const THEMES: [Theme; 5] = [
            Theme::Gold,
            Theme::Ruby,
            Theme::Pearl,
            Theme::Gold,
            Theme::Ruby,
        ];
        for index in 0..=(width / BAUBLE_STEP) as usize {
            let seed = index as f64;
            let x = 26. + index as f32 * BAUBLE_STEP + (noise(seed * 97.1) - 0.5) * 24.;
            if !(16. ..=width - 16.).contains(&x) || !allowed(x) {
                continue;
            }

            let hanging = noise(seed * 101.3) > 0.58;
            let radius = if hanging {
                7.5 + noise(seed * 103.7) * 4.5
            } else {
                8.5 + noise(seed * 107.1) * 5.8
            } * scale;
            let theme = THEMES[(index + (noise(seed * 109.9) * 2.) as usize) % THEMES.len()];
            let height = if hanging {
                18. + noise(seed * 113.3) * 8.
            } else {
                14. + noise(seed * 113.3) * 16.
            };
            layout.baubles.push(Bauble {
                anchor: point(x, height * scale),
                radius,
                cord: if hanging {
                    (18. + noise(seed * 127.7) * 24.) * scale
                } else {
                    0.
                },
                theme,
                seed: index as f32 * 1.85,
                spring: Spring::default(),
            });
            if noise(seed * 131.9) > 0.55 {
                let side = if noise(seed * 137.3) > 0.5 { 1. } else { -1. };
                layout.baubles.push(Bauble {
                    anchor: point(
                        x + side * (radius * 1.15 + 4.),
                        (16. + noise(seed * 139.1) * 14.) * scale,
                    ),
                    radius: (4.8 + noise(seed * 149.3) * 2.6) * scale,
                    cord: 0.,
                    theme: theme.companion(),
                    seed: index as f32 * 2.7 + 1.,
                    spring: Spring::default(),
                });
            }
        }

        const BULB_STEP: f32 = 28.;
        for index in 0..=(width / BULB_STEP) as usize {
            let seed = index as f64;
            let x = 14. + index as f32 * BULB_STEP + (noise(seed * 151.7) - 0.5) * 12.;
            if (8. ..=width - 8.).contains(&x) && allowed(x) {
                let y = 14. + (index as f32 * 0.85).sin() * 10. + noise(seed * 157.3) * 12.;
                layout.bulbs.push(Bulb {
                    anchor: point(x, y * scale),
                    angle: (noise(seed * 163.1) - 0.5) * 0.9,
                    offset: noise(seed * 167.9) * TAU,
                    speed: 1.6 + noise(seed * 173.3) * 2.,
                });
            }
        }

        layout
    }

    fn apply_pointer(&mut self, pointer: Position, delta: Position, burst: bool) {
        let horizontal = delta.x.clamp(-28., 28.);
        let burst_direction = |dx| if dx >= 0. { -1. } else { 1. };
        let impulse = |center: Position, reach: f32| {
            let offset = center - pointer;
            (offset.x, (1. - offset.x.hypot(offset.y) / reach).max(0.))
        };
        for bauble in &mut self.baubles {
            let center = bauble.anchor + point(0., bauble.cord + bauble.radius);
            let (dx, strength) = impulse(center, bauble.radius + 78.);
            let scale = if bauble.cord > 0. { 0.14 } else { 0.045 };
            let direction = if burst {
                burst_direction(dx) * 14.
            } else {
                -horizontal
            };
            bauble.spring.push(direction * strength * scale, 7.);
        }
        for pendant in &mut self.pendants {
            let (dx, strength) = impulse(pendant.anchor + point(0., pendant.length * 0.65), 85.);
            let direction = if burst {
                burst_direction(dx) * 14.
            } else {
                -horizontal
            };
            pendant.spring.push(direction * strength * 0.16, 7.5);
        }
        for beads in &mut self.loops {
            let (_, strength) = impulse(beads.center(), 110.);
            let push = if burst {
                28.
            } else {
                (delta.x.hypot(delta.y) * 0.8 + delta.y.abs() * 0.6).min(26.)
            };
            beads.spring.push(push * strength * 1.4, 45.);
        }
        for bough in &mut self.boughs {
            let (dx, strength) = impulse(bough.anchor + point(0., 24.), 95.);
            let direction = if burst {
                burst_direction(dx) * -10.
            } else {
                horizontal
            };
            bough.spring.push(direction * strength * 0.028, 2.6);
        }
    }

    fn step(&mut self, seconds: f32) {
        for bauble in &mut self.baubles {
            let (stiffness, damping) = if bauble.cord > 0. {
                (22., 3.2)
            } else {
                (42., 5.5)
            };
            bauble
                .spring
                .step(seconds, stiffness, damping, [-0.65, 0.65]);
        }
        for pendant in &mut self.pendants {
            pendant.spring.step(seconds, 18., 2.6, [-0.72, 0.72]);
        }
        for beads in &mut self.loops {
            beads.spring.step(seconds, 26., 4.2, [-14., 18.]);
        }
        for bough in &mut self.boughs {
            bough.spring.step(seconds, 32., 5.2, [-0.24, 0.24]);
        }
    }
}

impl Garland {
    pub(super) fn paint(&mut self, frame: Frame, window: &mut Window, cx: &App) {
        let Frame {
            bounds,
            pointer,
            burst,
            step,
            reduced_motion,
            options,
        } = frame;
        let width: f32 = bounds.size.width.into();
        let height: f32 = bounds.size.height.into();
        if (width, height, options.edges_only)
            != (
                self.layout.width,
                self.layout.height,
                self.layout.edges_only,
            )
        {
            self.layout = Layout::new(width, height, options.edges_only);
        }

        if let Some(position) = pointer {
            let delta = self
                .previous_pointer
                .map_or(point(0., 0.), |previous| position - previous);
            if burst || delta != point(0., 0.) {
                self.layout.apply_pointer(position, delta, burst);
            }
        }
        self.previous_pointer = pointer;
        self.seconds += step;
        self.layout.step(step);
        let seconds = if reduced_motion { 0. } else { self.seconds };
        let phase = seconds * PHASE_SPEED;
        let origin = bounds.origin;

        if options.snow {
            paint_sparkles(origin, width, height, phase, window);
        }
        if options.ornaments {
            for beads in &self.layout.loops {
                paint_beads(beads, origin, phase, window);
            }
            for pendant in &self.layout.pendants {
                paint_pendant(pendant, origin, phase, self.layout.height_scale, window);
            }
        }
        for bough in &self.layout.boughs {
            let sway =
                (phase * 0.85 + bough.seed).sin() * bough.amplitude + bough.spring.displacement;
            spruce::paint(
                bough.variant,
                screen(origin, bough.anchor),
                bough.angle + sway,
                size(bough.scale, bough.scale * bough.flip),
                window,
                cx,
            );
        }
        if options.ornaments {
            for bauble in &self.layout.baubles {
                paint_bauble(bauble, origin, phase, window, cx);
            }
        }
        paint_bulbs(
            &self.layout.bulbs,
            origin,
            seconds,
            pointer,
            options,
            window,
            cx,
        );
    }
}

fn paint_sparkles(origin: Point<Pixels>, width: f32, height: f32, phase: f32, window: &mut Window) {
    for index in 0..34 {
        let seed = f64::from(index);
        let offset = noise(seed * 19.7) * TAU;
        let height_share = (noise(seed * 7.3) + phase * (0.05 + noise(seed * 5.9) * 0.11)) % 1.;
        let drift =
            (phase * (0.6 + noise(seed * 17.1)) + offset).sin() * (5. + noise(seed * 13.3) * 9.);
        let radius = 0.75 + noise(seed * 11.7) * 1.5;
        let center = point(noise(seed * 3.1) * width + drift, height * height_share);
        let twinkle = (0.45 + 0.55 * (phase * 2.4 + offset).sin()).max(0.);
        let color = if noise(seed * 23.3) > 0.42 {
            [255, 224, 134]
        } else {
            [224, 238, 255]
        };
        dot(
            window,
            screen(origin, center),
            radius,
            tint(color, 0.46 * twinkle * (1. - height_share * 0.45)),
        );
    }
}

fn paint(window: &mut Window, path: PathBuilder, color: Hsla) {
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn paint_line(
    window: &mut Window,
    start: Point<Pixels>,
    end: Point<Pixels>,
    width: f32,
    color: Hsla,
) {
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(start);
    path.line_to(end);
    paint(window, path, color);
}

fn paint_beads(beads: &BeadLoop, origin: Point<Pixels>, phase: f32, window: &mut Window) {
    let control = beads.center()
        + point(
            0.,
            (phase * 0.9 + beads.seed).sin() * 1.8 + beads.spring.displacement,
        );
    let mut cord = PathBuilder::stroke(px(0.7));
    cord.move_to(screen(origin, beads.start));
    cord.curve_to(screen(origin, beads.end), screen(origin, control));
    paint(window, cord, tint(GOLD, 0.44));

    const COUNT: usize = 15;
    for index in 1..COUNT {
        let share = index as f32 / COUNT as f32;
        let position = quadratic(beads.start, control, beads.end, share);
        let radius = 1.15 + (share * PI).sin() * 0.85;
        let color = if index % 3 == 0 { BRIGHT_GOLD } else { GOLD };
        dot(window, screen(origin, position), radius, tint(color, 0.85));
    }
}

fn ellipse(
    path: &mut PathBuilder,
    center: Point<Pixels>,
    radius: Position,
    angle: f32,
    reverse: bool,
) {
    const SEGMENTS: usize = 24;
    let direction = if reverse { -1. } else { 1. };
    for index in 0..SEGMENTS {
        let theta = direction * index as f32 * TAU / SEGMENTS as f32;
        let position = screen(
            center,
            rotate(point(theta.cos() * radius.x, theta.sin() * radius.y), angle),
        );
        if index == 0 {
            path.move_to(position);
        } else {
            path.line_to(position);
        }
    }
    path.close();
}

fn paint_pendant(
    pendant: &Pendant,
    origin: Point<Pixels>,
    phase: f32,
    scale: f32,
    window: &mut Window,
) {
    let angle = (phase * 1.1 + pendant.seed).sin() * 0.055 + pendant.spring.displacement;
    let transform = |x, y| screen(origin, pendant.anchor + rotate(point(x, y), angle));
    paint_line(
        window,
        transform(0., 0.),
        transform(0., pendant.length),
        0.75,
        tint(GOLD, 0.58),
    );
    let count = ((pendant.length / 7.5).floor() as usize).max(3);
    for index in 1..=count {
        let y = index as f32 * pendant.length / (count as f32 + 0.5);
        let radius = if index == count && !pendant.star {
            2.6
        } else {
            1.15 + (index % 2) as f32 * 0.45
        };
        let color = if index % 2 == 0 { BRIGHT_GOLD } else { GOLD };
        dot(window, transform(0., y), radius, tint(color, 0.93));
    }

    if pendant.star {
        let center = pendant.length + 4.;
        let radius = 6.2 * scale;
        let mut star = PathBuilder::fill();
        for index in 0..8 {
            let theta = index as f32 * PI / 4.;
            let tip = if index % 2 == 0 {
                radius
            } else {
                radius * 0.24
            };
            let position = transform(theta.cos() * tip, center + theta.sin() * tip);
            if index == 0 {
                star.move_to(position);
            } else {
                star.line_to(position);
            }
        }
        star.close();
        paint(window, star, tint(BRIGHT_GOLD, 0.96 * 0.85));
        let diagonal = radius * 0.58;
        for side in [-diagonal, diagonal] {
            paint_line(
                window,
                transform(side, center - diagonal),
                transform(-side, center + diagonal),
                0.9,
                tint(BRIGHT_GOLD, 0.96),
            );
        }
    }
}

fn paint_bauble(bauble: &Bauble, origin: Point<Pixels>, phase: f32, window: &mut Window, cx: &App) {
    let base_swing = if bauble.cord > 0. {
        (phase * 1.1 + bauble.seed).sin() * 0.065
    } else {
        (phase * 0.8 + bauble.seed).sin() * 0.015
    };
    let angle = base_swing + bauble.spring.displacement;
    let transform = |x, y| screen(origin, bauble.anchor + rotate(point(x, y), angle));
    let cap = [234, 196, 108];
    if bauble.cord > 0. {
        paint_line(
            window,
            transform(0., 0.),
            transform(0., bauble.cord),
            0.85,
            tint(cap, 0.55),
        );
    }

    let radius = bauble.radius;
    let center = bauble.cord + radius;
    dot(
        window,
        transform(1.5, center + 2.),
        radius * 1.02,
        black().opacity(0.34),
    );
    let mut cap_path = PathBuilder::fill();
    cap_path.move_to(transform(-radius * 0.24, bauble.cord - radius * 0.18));
    cap_path.line_to(transform(radius * 0.24, bauble.cord - radius * 0.18));
    cap_path.line_to(transform(radius * 0.24, bauble.cord + radius * 0.06));
    cap_path.line_to(transform(-radius * 0.24, bauble.cord + radius * 0.06));
    cap_path.close();
    paint(window, cap_path, tint(cap, 0.92));
    let [light, mid, dark, rim] = bauble.theme.colors();
    let inner = transform(-radius * 0.32, center - radius * 0.34);
    paint_radial(
        &BAUBLE_BANDS,
        transform(0., center),
        angle,
        radius,
        &[
            (0., light, 1.),
            (0.38, mid, 1.),
            (0.84, dark, 1.),
            (1., rim, 0.88),
        ],
        window,
        cx,
    );
    let mut highlight = PathBuilder::fill();
    ellipse(
        &mut highlight,
        inner,
        point(radius * 0.24, radius * 0.14),
        angle - 0.65,
        false,
    );
    paint(window, highlight, white().opacity(0.77));
}

const RADIAL_BANDS: usize = 20;
const RADIAL_MASK_RADIUS: f32 = 32.;
const RADIAL_DIMENSIONS: Size<f32> = size(RADIAL_MASK_RADIUS * 2., RADIAL_MASK_RADIUS * 2.);
const RADIAL_PIVOT: Position = point(RADIAL_MASK_RADIUS, RADIAL_MASK_RADIUS);
static BAUBLE_BANDS: LazyLock<[Mask; RADIAL_BANDS]> =
    LazyLock::new(|| radial_bands("bauble", point(-0.32, -0.34), 0.08));
static GLOW_BANDS: LazyLock<[Mask; RADIAL_BANDS]> =
    LazyLock::new(|| radial_bands("glow", point(0., 0.), 0.5 / RADIAL_MASK_RADIUS));

fn radial_bands(name: &str, focus: Position, inner_radius: f32) -> [Mask; RADIAL_BANDS] {
    let circle = |share: f32| {
        let center = focus * ((1. - share) * RADIAL_MASK_RADIUS);
        let radius = RADIAL_MASK_RADIUS * (inner_radius + (1. - inner_radius) * share);
        let left = center.x - radius;
        let diameter = radius * 2.;
        format!("M {left} {} a {radius} {radius} 0 1 0 {diameter} 0 a {radius} {radius} 0 1 0 -{diameter} 0 Z", center.y)
    };

    std::array::from_fn(|index| {
        let outer = circle((index + 1) as f32 / RADIAL_BANDS as f32);
        let inner = if index == 0 {
            String::new()
        } else {
            circle(index as f32 / RADIAL_BANDS as f32)
        };
        let geometry = format!(r#"<path fill="white" fill-rule="evenodd" d="{outer} {inner}"/>"#,);
        Mask::new(
            &format!("{name}-{index}"),
            RADIAL_DIMENSIONS,
            RADIAL_PIVOT,
            &geometry,
        )
    })
}

fn paint_radial(
    bands: &[Mask; RADIAL_BANDS],
    center: Point<Pixels>,
    angle: f32,
    radius: f32,
    stops: &[(f32, Color, f32)],
    window: &mut Window,
    cx: &App,
) {
    let scale = radius / RADIAL_MASK_RADIUS;
    let sprite = Sprite::new(
        RADIAL_DIMENSIONS,
        RADIAL_PIVOT,
        center,
        angle,
        size(scale, scale),
        window.scale_factor(),
    );

    for (index, band) in bands.iter().enumerate() {
        let middle = (index as f32 + 0.5) / RADIAL_BANDS as f32;
        if let Some(pair) = stops.windows(2).find(|pair| middle <= pair[1].0) {
            let (start, color, alpha) = pair[0];
            let (end, next_color, next_alpha) = pair[1];
            let share = (middle - start) / (end - start);
            let tint = tint(
                mix(color, next_color, share),
                alpha + (next_alpha - alpha) * share,
            );
            band.paint(&sprite, tint, window, cx);
        }
    }
}

fn bulb_intensity(light: &Bulb, index: usize, seconds: f32, mode: HolidayLightMode) -> f32 {
    let wave_share = |value: f32| (value.sin() + 1.) * 0.5;
    match mode {
        HolidayLightMode::Alternate => {
            let alternate = (index % 2) as f32 * PI;
            0.12 + 0.88 * wave_share(seconds * 3.2 + alternate).powf(1.7)
        }
        HolidayLightMode::Twinkle => {
            let fast = (seconds * light.speed * 1.45 + light.offset).sin();
            let slow = (seconds * light.speed * 0.73 + light.offset * 1.9).sin();
            0.1 + 0.9 * ((fast * 0.65 + slow * 0.35 + 1.) * 0.5).powf(2.2)
        }
        HolidayLightMode::Breathe => {
            let shimmer = 0.88 + 0.12 * (seconds * 3.1 + light.offset).sin();
            (0.16 + 0.84 * wave_share(seconds * 1.7).powf(1.4)) * shimmer
        }
        HolidayLightMode::Wave => {
            let wave = wave_share(index as f32 * 0.52 - seconds * 3.4);
            let glint = wave_share(index as f32 * 1.1 + seconds * 1.6);
            0.14 + 0.86 * (wave * 0.82 + glint * 0.18).powf(1.65)
        }
    }
}

fn paint_bulbs(
    bulbs: &[Bulb],
    origin: Point<Pixels>,
    seconds: f32,
    pointer: Option<Position>,
    options: HolidayOptions,
    window: &mut Window,
    cx: &App,
) {
    let phase = seconds * PHASE_SPEED;
    let mut cord = PathBuilder::stroke(px(1.));
    let mut previous: Option<Position> = None;
    for light in bulbs {
        let point = light.anchor;
        if let Some(last) = previous.filter(|last| (point.x - last.x).abs() <= 120.) {
            let control = (last + point) * 0.5 + gpui::point(0., 5.);
            cord.curve_to(screen(origin, point), screen(origin, control));
        } else {
            cord.move_to(screen(origin, point));
        }
        previous = Some(point);
    }
    paint(window, cord, tint([46, 56, 42], 0.55));

    for (index, light) in bulbs.iter().enumerate() {
        let mut power = bulb_intensity(light, index, seconds, options.light_mode);
        if let Some(pointer) = pointer {
            let delta = light.anchor - pointer;
            let reach = (1. - delta.x.hypot(delta.y) / 115.).max(0.);
            power = (power + 0.78 * reach.powf(1.6)).min(1.);
        }
        let color = if options.colored_lights {
            BULB_COLORS[index % BULB_COLORS.len()]
        } else {
            [255, 206, 108]
        };
        let core = if options.colored_lights {
            mix(color, [255, 255, 255], 0.72)
        } else {
            [255, 250, 224]
        };
        let center = screen(origin, light.anchor);
        if power > 0.04 {
            paint_radial(
                &GLOW_BANDS,
                center,
                0.,
                11. + 18. * power,
                &[
                    (0., core, 0.72 * power),
                    (0.35, color, 0.36 * power),
                    (1., color, 0.),
                ],
                window,
                cx,
            );
            if power > 0.58 {
                let length = px((power - 0.58) * 26.);
                let shine = tint(core, (power - 0.58) * 1.45);
                for axis in [point(length, px(0.)), point(px(0.), length)] {
                    paint_line(window, center - axis, center + axis, 0.9, shine);
                }
            }
        }
        let mut glass = PathBuilder::fill();
        let angle = light.angle + (phase * 0.8 + light.offset).sin() * 0.08;
        ellipse(
            &mut glass,
            center,
            point(1.9 + power * 0.6, 3.2 + power * 0.7),
            angle,
            false,
        );
        paint(
            window,
            glass,
            tint(mix([110, 114, 122], core, power), 0.72 + power * 0.28),
        );
    }
}

#[test]
fn edge_mode_preserves_decoration_positions_outside_the_center() {
    let full = Layout::new(1280., 80., false);
    let edges = Layout::new(1280., 80., true);
    let outer_bulbs = full
        .bulbs
        .iter()
        .filter(|light| light.anchor.x <= 310. || light.anchor.x >= 970.)
        .map(|light| light.anchor)
        .collect::<Vec<_>>();
    let edge_bulbs = edges
        .bulbs
        .iter()
        .map(|light| light.anchor)
        .collect::<Vec<_>>();
    assert_eq!(edge_bulbs, outer_bulbs);
    assert!(edges.baubles.len() < full.baubles.len());
    assert!(edges.pendants.len() < full.pendants.len());
}

#[test]
fn a_click_disturbs_nearby_branches_only_and_the_spring_settles() {
    let mut layout = Layout::new(1280., 80., false);
    let twig = layout.boughs[0].anchor;
    layout.apply_pointer(twig + point(2., 24.), point(0., 0.), true);
    layout.step(0.016);
    assert!(layout.boughs[0].spring.displacement.abs() > 0.);
    assert_eq!(
        layout.boughs.last().map(|twig| twig.spring.displacement),
        Some(0.)
    );
    for _ in 0..300 {
        layout.step(0.016);
    }
    assert!(layout.boughs[0].spring.displacement.abs() < 0.0001);
}
