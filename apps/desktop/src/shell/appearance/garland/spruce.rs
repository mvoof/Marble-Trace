use std::{f32::consts::PI, fmt::Write, sync::LazyLock};

use gpui::*;

use super::{
    mix, noise, quadratic,
    sprite::{Mask, Sprite},
    tint, Position,
};

const STEM: [u8; 3] = [54, 38, 22];
const DEEP: [u8; 3] = [10, 38, 22];
const MID: [u8; 3] = [24, 78, 44];
const BRIGHT: [u8; 3] = [56, 126, 70];
const TIP: [u8; 3] = [110, 168, 108];
const FROST: [u8; 3] = [224, 240, 248];
const DIMENSIONS: Size<f32> = size(160., 112.);
const PIVOT: Point<f32> = point(16., 56.);
static SPRIGS: LazyLock<[Vec<(Mask, Hsla)>; 4]> =
    LazyLock::new(|| std::array::from_fn(|variant| Sprig::new(variant).into_masks(variant)));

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

impl Sprig {
    fn into_masks(self, variant: usize) -> Vec<(Mask, Hsla)> {
        let branches = self.branches.into_iter().map(|branch| {
            let path = format!(
                "M {} {} Q {} {} {} {}",
                branch.start.x,
                branch.start.y,
                branch.control.x,
                branch.control.y,
                branch.end.x,
                branch.end.y,
            );
            (path, 2.6 * branch.weight, tint(STEM, 0.85))
        });
        let foliage = self.foliage.into_iter().map(|needles| {
            let mut path = String::new();
            for (start, end) in needles.segments {
                let _ = write!(path, "M{} {}L{} {} ", start.x, start.y, end.x, end.y);
            }
            (path, needles.width, needles.color)
        });

        branches.chain(foliage).enumerate().map(|(index, (path, width, color))| {
            let geometry = format!(
                r#"<path d="{path}" fill="none" stroke="white" stroke-width="{width}" stroke-linecap="round"/>"#,
            );
            (
                Mask::new(&format!("sprig-{variant}-{index}"), DIMENSIONS, PIVOT, &geometry),
                color,
            )
        }).collect()
    }
}

pub(super) fn paint(
    variant: usize,
    anchor: Point<Pixels>,
    angle: f32,
    scale: Size<f32>,
    window: &mut Window,
    cx: &App,
) {
    let sprite = Sprite::new(
        DIMENSIONS,
        PIVOT,
        anchor,
        angle,
        scale,
        window.scale_factor(),
    );
    for (mask, color) in &SPRIGS[variant] {
        mask.paint(&sprite, *color, window, cx);
    }
}
