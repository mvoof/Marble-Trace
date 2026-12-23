//! Four seconds of synthetic input for the Windows composition check.
use crate::{
    input_trace::Trace, meter::Meter, radar::Radar, standings::Panel, track_map::Map, Playback,
};
use anyhow::{Context as _, Result};
use gpui::{prelude::*, App, Context, Entity, Window};
use std::time::Duration;

pub struct Scene {
    table: Entity<Panel>,
    radar: Entity<Radar>,
    meter: Entity<Meter>,
    trace: Entity<Trace>,
    map: Entity<Map>,
    frame: u8,
    scale: f32,
}

fn samples(frame: u8) -> [u8; 5] {
    let second = frame / 60;
    [
        second,
        [2, 1, 3, 5][usize::from(second)],
        frame,
        90 + frame / 2,
        2 + second,
    ]
}

impl Scene {
    pub fn new(app: &mut App, frame: u8, reference: bool) -> Result<Self> {
        Self::scaled(app, frame, reference, 1.)
    }

    pub fn scaled(app: &mut App, frame: u8, reference: bool, scale: f32) -> Result<Self> {
        let [table, radar, meter, trace, map] = samples(frame);
        let table = crate::standings::load("default", table, scale)?;
        let meter = Meter::new(if reference { "Idle" } else { "fading" }, meter, scale)
            .context("Missing corner samples")?;
        let trace = if reference {
            Trace::new("HeavyBraking", 0, scale, None)
        } else {
            Trace::new("sequence", trace, scale, None)
        }
        .context("Missing input samples")?;
        Ok(Self {
            table: app.new(|_| table),
            radar: app.new(|_| Radar::new(radar, scale)),
            meter: app.new(|_| meter),
            trace: app.new(|_| trace),
            map: app.new(|_| Map::new(map, scale)),
            frame,
            scale,
        })
    }
}

impl Playback for Scene {
    const FRAMES: u8 = 240;

    fn timestamps(&self) -> Vec<Duration> {
        (1..=Self::FRAMES)
            .map(|tick| Duration::from_secs_f64(f64::from(tick) / 60.))
            .collect()
    }

    fn set_frame(&mut self, frame: u8) {
        self.frame = frame;
    }

    fn advance(&mut self, frame: u8, context: &mut Context<Self>) {
        let previous = samples(self.frame);
        let next = samples(frame);
        update(&self.table, previous[0], next[0], context);
        update(&self.radar, previous[1], next[1], context);
        update(&self.meter, previous[2], next[2], context);
        update(&self.trace, previous[3], next[3], context);
        update(&self.map, previous[4], next[4], context);
        self.frame = frame;
    }
}

fn update<T: Playback>(entity: &Entity<T>, previous: u8, next: u8, app: &mut App) {
    if previous != next {
        entity.update(app, |view, context| {
            view.set_frame(next);
            context.notify();
        });
    }
}

pub fn web_frame() -> Result<crate::proof_frame::Frame> {
    let [table, radar, meter, _, map] = samples(0);
    Ok(crate::proof_frame::Frame {
        table: crate::standings::load("default", table, 1.)?,
        radar: crate::radar::scene(radar, 180.),
        meter: Meter::new("Idle", meter, 1.)
            .context("Missing meter")?
            .vector(),
        trace: Trace::new("HeavyBraking", 0, 1., None)
            .context("Missing trace")?
            .scene(),
        map: Map::new(map, 1.).vectors().context("Missing track")?,
    })
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::proof_frame::layout(
            self.scale,
            self.table.clone(),
            self.map.clone(),
            self.radar.clone(),
            self.meter.clone(),
            self.trace.clone(),
        )
    }
}

#[test]
fn scene_replays_the_braking_spike_before_wrapping() {
    assert_eq!(samples(0), [0, 2, 0, 90, 2]);
    assert_eq!(samples(190), [3, 5, 190, 185, 5]);
    assert_eq!(samples(239), [3, 5, 239, 209, 5]);
}
