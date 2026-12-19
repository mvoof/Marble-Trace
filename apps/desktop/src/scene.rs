//! Four seconds of synthetic input for the Windows composition check.
use crate::{
    input_trace::Trace, meter::Meter, radar::Radar, standings::Panel, track_map::Map, Playback,
};
use anyhow::{Context as _, Result};
use gpui::{div, prelude::*, px, App, Context, Entity, Window};
use std::time::Duration;

pub struct Scene {
    table: Entity<Panel>,
    radar: Entity<Radar>,
    meter: Entity<Meter>,
    trace: Entity<Trace>,
    map: Entity<Map>,
    frame: u8,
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
        let [table, radar, meter, trace, map] = samples(frame);
        let table = Panel::load("default", table, 1.)?;
        let meter = Meter::new(if reference { "Idle" } else { "fading" }, meter, 1.)
            .context("Missing corner samples")?;
        let trace = if reference {
            Trace::new("HeavyBraking", 0, 1., None)
        } else {
            Trace::new("sequence", trace, 1., None)
        }
        .context("Missing input samples")?;
        Ok(Self {
            table: app.new(|_| table),
            radar: app.new(|_| Radar::new(radar, 1.)),
            meter: app.new(|_| meter),
            trace: app.new(|_| trace),
            map: app.new(|_| Map::new(map, 1.)),
            frame,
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

fn place(view: impl IntoElement, left: f32, top: f32, width: f32, height: f32) -> impl IntoElement {
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .h(px(height))
        .child(view)
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(place(self.table.clone(), 20., 20., 1010., 500.))
            .child(place(self.map.clone(), 1060., 20., 600., 600.))
            .child(place(self.radar.clone(), 20., 580., 180., 180.))
            .child(place(self.meter.clone(), 220., 550., 240., 240.))
            .child(place(self.trace.clone(), 490., 610., 526., 120.))
    }
}

#[test]
fn scene_replays_the_braking_spike_before_wrapping() {
    assert_eq!(samples(0), [0, 2, 0, 90, 2]);
    assert_eq!(samples(190), [3, 5, 190, 185, 5]);
    assert_eq!(samples(239), [3, 5, 239, 209, 5]);
}
