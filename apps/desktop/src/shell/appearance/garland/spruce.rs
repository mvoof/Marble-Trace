use std::{f32::consts::PI, sync::LazyLock};

use gpui::*;

use super::{mix, noise, quadratic, rotate, screen, tint, Position};

const STEM: [u8; 3] = [54, 38, 22];
const DEEP: [u8; 3] = [10, 38, 22];
const MID: [u8; 3] = [24, 78, 44];
const BRIGHT: [u8; 3] = [56, 126, 70];
const TIP: [u8; 3] = [110, 168, 108];
const FROST: [u8; 3] = [224, 240, 248];
static SPRIGS: LazyLock<[Sprig; 4]> = LazyLock::new(|| std::array::from_fn(Sprig::new));

struct Branch {
    start: Position,
    control: Position,
    end: Position,
    weight: f32,
}

impl Branch {
    fn new(start: f32, length: f32, angle: f32, curve: f32, weight: f32) -> Self {
        let start = point(start, 0.);
        let end = start + point(angle.cos(), angle.sin()) * length;
        Self {
            start,
            control: (start + end) * 0.5 + point(0., curve),
            end,
            weight,
        }
    }

    fn tangent(&self, share: f32) -> f32 {
        let delta = (self.control - self.start) * (2. * (1. - share))
            + (self.end - self.control) * (2. * share);
        delta.y.atan2(delta.x)
    }
}

struct Needles {
    color: Hsla,
    width: f32,
    segments: Vec<(Position, Position)>,
}

struct Sprig {
    branches: [Branch; 3],
    foliage: Vec<Needles>,
}

struct Layer {
    color: [u8; 3],
    alpha: f32,
    scale: f32,
    width: f32,
    density: f32,
}

const LAYERS: [Layer; 3] = [
    Layer {
        color: DEEP,
        alpha: 0.96,
        scale: 1.08,
        width: 1.9,
        density: 28.,
    },
    Layer {
        color: MID,
        alpha: 0.92,
        scale: 0.96,
        width: 1.4,
        density: 34.,
    },
    Layer {
        color: BRIGHT,
        alpha: 0.86,
        scale: 0.84,
        width: 1.05,
        density: 28.,
    },
];

impl Sprig {
    fn new(variant: usize) -> Self {
        let seed = variant as f64;
        let branches = [
            Branch::new(
                0.,
                112.,
                (noise(seed * 3.1) - 0.5) * 0.14,
                (noise(seed * 5.3) - 0.5) * 14.,
                1.,
            ),
            Branch::new(24., 66., -0.44 - noise(seed * 7.7) * 0.16, -6., 0.78),
            Branch::new(32., 62., 0.42 + noise(seed * 9.1) * 0.16, 6., 0.78),
        ];
        let mut foliage = Vec::new();
        for (index, layer) in LAYERS.iter().enumerate() {
            let colors = [
                layer.color,
                TIP,
                mix(layer.color, FROST, 0.52),
                mix(TIP, FROST, 0.52),
            ];
            let mut buckets = colors.map(|color| Needles {
                color: tint(color, layer.alpha),
                width: layer.width,
                segments: Vec::new(),
            });
            for (branch_index, branch) in branches.iter().enumerate() {
                let count = (layer.density * branch.weight).round() as usize;
                for needle in 0..=count {
                    let share = needle as f32 / count as f32;
                    let start = quadratic(branch.start, branch.control, branch.end, share);
                    let tangent = branch.tangent(share);
                    let profile = (share.powf(0.72) * PI * 0.92 + 0.14).sin();
                    for (side, seed_offset) in [(-1., 2), (1., 1)] {
                        let seed = (variant * 1000
                            + index * 200
                            + branch_index * 70
                            + needle * 3
                            + seed_offset) as f64;
                        let length_noise = noise(seed);
                        let spread = noise(seed + 13.7);
                        let length =
                            (13. + length_noise * 12.) * profile * layer.scale * branch.weight;
                        let angle = tangent + (0.34 + spread * 0.62) * side;
                        let end = start + point(angle.cos(), angle.sin()) * length;
                        let colored_tip = index == 2 && length_noise > 0.68;
                        let frosted = index == 2 && spread > 0.84;
                        let bucket = usize::from(colored_tip) + usize::from(frosted) * 2;
                        buckets[bucket].segments.push((start, end));
                    }
                }
            }
            foliage.extend(
                buckets
                    .into_iter()
                    .filter(|bucket| !bucket.segments.is_empty()),
            );
        }
        Self { branches, foliage }
    }
}

#[derive(Default)]
pub(super) struct CachedPaths {
    placement: Option<(Point<Pixels>, f32)>,
    layers: Vec<(Path, Hsla)>,
}

impl CachedPaths {
    pub(super) fn paint(
        &mut self,
        variant: usize,
        anchor: Point<Pixels>,
        angle: f32,
        scale: f32,
        flip: f32,
        window: &mut Window,
    ) {
        // A 112 px twig shifts under half a pixel before the transformed paths are rebuilt.
        const ANGLE_STEP: f32 = 0.004;
        let angle = (angle / ANGLE_STEP).round() * ANGLE_STEP;
        if self.placement != Some((anchor, angle)) {
            self.placement = Some((anchor, angle));
            self.layers.clear();
            let sprig = &SPRIGS[variant];
            let transform = |position: Position| {
                screen(
                    anchor,
                    rotate(point(position.x, position.y * flip) * scale, angle),
                )
            };
            let mut stroke = |width: f32, color, draw: &mut dyn FnMut(&mut PathBuilder)| {
                let style = PathStyle::Stroke(StrokeOptions {
                    line_width: width * scale,
                    line_cap: LineCap::Round,
                    ..StrokeOptions::default()
                });
                let mut path = PathBuilder::stroke(px(width)).with_style(style);
                draw(&mut path);
                if let Ok(path) = path.build() {
                    self.layers.push((path, color));
                }
            };
            for branch in &sprig.branches {
                stroke(2.6 * branch.weight, tint(STEM, 0.85), &mut |path| {
                    path.move_to(transform(branch.start));
                    path.curve_to(transform(branch.end), transform(branch.control));
                });
            }
            for needles in &sprig.foliage {
                stroke(needles.width, needles.color, &mut |path| {
                    for (start, end) in &needles.segments {
                        path.move_to(transform(*start));
                        path.line_to(transform(*end));
                    }
                });
            }
        }

        for (path, color) in &self.layers {
            window.paint_path(path.clone(), *color);
        }
    }
}
