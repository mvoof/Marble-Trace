//! Native owner thread. Call tick after the adapter has merged each source group.
//! A receiver never hands a watch guard to a renderer, even across an await.
use crate::{
    control::TelemetryConfig,
    delivery::scheduler::EmitScheduler,
    settings::{SettingsError, TelemetrySettings},
};
use mt_computations::driving::input_sample::input_sample;
use mt_model::{
    contract::defaults::SOURCE_TICK_HZ,
    sim::{live::*, player::InputSample},
};
use mt_source::{
    live::{Live, Target},
    SourceFrame,
};
use std::{collections::VecDeque, sync::Arc, time::Instant};
use tokio::sync::watch;

const HISTORY: usize = 30;
mod computations;
pub use computations::{Products, Results, Row, Snapshot, Table};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Demand {
    pub products: Products,
    pub motion: bool,
    pub fuel: bool,
    pub trace: bool,
    pub shifts: bool,
}

impl Demand {
    pub fn union(self, other: Self) -> Self {
        Self {
            products: self.products.union(other.products),
            motion: self.motion || other.motion,
            fuel: self.fuel || other.fuel,
            trace: self.trace || other.trace,
            shifts: self.shifts || other.shifts,
        }
    }
}

#[derive(Default, Debug, PartialEq)]
pub struct View {
    pub computed: Option<Snapshot>,
    pub target: Option<Target>,
    pub entry: Option<Entry>,
    pub speed: Option<MetresPerSecond>,
    pub rpm: Option<RevolutionsPerMinute>,
    pub fuel: Option<Litres>,
    pub gear: Option<i32>,
}

#[derive(Default)]
struct History<Item> {
    total: u64,
    items: VecDeque<Item>,
}

impl<Item: Copy> History<Item> {
    fn push(&mut self, item: Item) {
        if self.items.len() == HISTORY {
            self.items.pop_front();
        }
        self.items.push_back(item);
        self.total += 1;
    }
    fn since(&self, cursor: &mut u64) -> (Vec<Item>, u64) {
        let count = self.total - *cursor;
        *cursor = self.total;
        let start = self.items.len() - count.min(self.items.len() as u64) as usize;
        (
            self.items.range(start..).copied().collect(),
            count.saturating_sub(self.items.len() as u64),
        )
    }
}

struct Pending {
    epoch: u64,
    tick: u64,
    view: Arc<View>,
    samples: History<InputSample>,
    shifts: History<i32>,
}

pub struct Batch {
    pub tick: u64,
    pub reset: bool,
    pub view: Arc<View>,
    pub samples: Vec<InputSample>,
    pub shifts: Vec<i32>,
    pub missed_samples: u64,
    pub missed_shifts: u64,
}

pub struct Screen {
    inbox: watch::Receiver<Option<Pending>>,
    epoch: Option<u64>,
    samples: u64,
    shifts: u64,
}

impl Screen {
    pub async fn next(&mut self) -> Option<Batch> {
        self.inbox.changed().await.ok()?;
        self.read()
    }
    pub fn take(&mut self) -> Option<Batch> {
        if !self.inbox.has_changed().ok()? {
            return None;
        }
        self.read()
    }
    fn read(&mut self) -> Option<Batch> {
        let guard = self.inbox.borrow_and_update();
        let pending = guard.as_ref()?;
        let reset = self.epoch != Some(pending.epoch);
        if reset {
            self.samples = 0;
            self.shifts = 0;
            self.epoch = Some(pending.epoch);
        }
        let (samples, missed_samples) = pending.samples.since(&mut self.samples);
        let (shifts, missed_shifts) = pending.shifts.since(&mut self.shifts);
        Some(Batch {
            tick: pending.tick,
            reset,
            view: pending.view.clone(),
            samples,
            shifts,
            missed_samples,
            missed_shifts,
        })
    }
}

struct Subscriber {
    demand: Demand,
    outbox: watch::Sender<Option<Pending>>,
    samples: Vec<InputSample>,
    shifts: Vec<i32>,
}

impl Subscriber {
    fn publish(&mut self, epoch: u64, tick: u64, view: View) {
        self.outbox.send_if_modified(|slot| {
            if slot.as_ref().is_none_or(|last| last.epoch != epoch) {
                *slot = Some(Pending {
                    epoch,
                    tick,
                    view: Arc::new(view),
                    samples: History {
                        items: VecDeque::new(),
                        total: 0,
                    },
                    shifts: History::default(),
                });
            } else if let Some(last) = slot {
                if *last.view != view {
                    last.view = Arc::new(view);
                } else if self.samples.is_empty() && self.shifts.is_empty() {
                    return false;
                }
                last.tick = tick;
            }
            if let Some(last) = slot {
                for sample in self.samples.drain(..) {
                    last.samples.push(sample);
                }
                for shift in self.shifts.drain(..) {
                    last.shifts.push(shift);
                }
            }
            true
        });
    }
}

#[derive(Default)]
pub struct Clock {
    computations: Option<computations::Computations>,
    screens: Vec<Subscriber>,
    schedule: EmitScheduler,
    config: Option<TelemetryConfig>,
    context: Option<(Session, Option<Entry>, Option<Target>)>,
    epoch: u64,
    ticks: u64,
    gear: Option<i32>,
}

impl Clock {
    pub fn subscribe(&mut self, demand: Demand) -> Screen {
        self.screens.retain(|screen| !screen.outbox.is_closed());
        let (outbox, inbox) = watch::channel(None);
        self.screens.push(Subscriber {
            demand,
            outbox,
            samples: Vec::new(),
            shifts: Vec::new(),
        });
        Screen {
            inbox,
            epoch: None,
            samples: 0,
            shifts: 0,
        }
    }
    /// Allocated sample and event storage, excluding channel and snapshot overhead.
    pub fn retained_bytes(&self) -> usize {
        self.screens
            .iter()
            .map(|screen| {
                let guard = screen.outbox.borrow();
                let samples = screen.samples.capacity()
                    + guard
                        .as_ref()
                        .map_or(0, |slot| slot.samples.items.capacity());
                let shifts = screen.shifts.capacity()
                    + guard
                        .as_ref()
                        .map_or(0, |slot| slot.shifts.items.capacity());
                samples * size_of::<InputSample>() + shifts * size_of::<i32>()
            })
            .sum()
    }
    pub fn configure(&mut self, settings: TelemetrySettings) -> Result<(), SettingsError> {
        settings.validate()?;
        settings.apply_to(self.config.get_or_insert_default());
        Ok(())
    }
    pub fn tick(&mut self, live: &Live, frame: &SourceFrame) {
        self.tick_session(
            live,
            frame,
            None,
            mt_model::contract::capabilities::Capabilities::empty(),
        );
    }

    pub fn tick_session(
        &mut self,
        live: &Live,
        frame: &SourceFrame,
        parsed: Option<&mt_source::ParsedSession>,
        capabilities: mt_model::contract::capabilities::Capabilities,
    ) {
        let entry = live.roles().controlled;
        let target = live.target();
        let context = (live.session(), entry, target);
        self.screens.retain(|screen| !screen.outbox.is_closed());
        if self.context != Some(context) {
            self.context = Some(context);
            self.epoch += 1;
            self.gear = None;
            self.schedule = EmitScheduler::new();
            for screen in &mut self.screens {
                screen.samples.clear();
                screen.shifts.clear();
            }
        }
        self.ticks += 1;
        let due = self.schedule.due(
            Instant::now(),
            self.config
                .as_ref()
                .map_or(1, |config| SOURCE_TICK_HZ / config.overlay_update_hz),
        );
        let requested = self
            .screens
            .iter()
            .fold(Products::default(), |union, screen| {
                union.union(screen.demand.products)
            });
        let computed = parsed.filter(|_| target.is_some()).and_then(|parsed| {
            self.computations
                .get_or_insert_with(|| computations::Computations::new(live))
                .advance(
                    live,
                    frame,
                    &parsed.snapshot,
                    self.config.unwrap_or_default(),
                    if due.publish {
                        requested
                    } else {
                        Products::default()
                    },
                    capabilities,
                )
        });
        if live.connection().is_none() {
            self.computations = None;
        }
        let active = target.and(entry);
        let gear = active.map(|_| frame.car_dynamics.gear);
        let shift = gear.filter(|current| self.gear.is_some_and(|last| last != *current));
        self.gear = gear;
        let data = active.and_then(|entry| live.data(entry));
        let sample = if active.is_some() && self.screens.iter().any(|screen| screen.demand.trace) {
            valid_input(frame)
        } else {
            None
        };
        for screen in &mut self.screens {
            let demand = screen.demand;
            if demand.trace {
                screen.samples.extend(sample);
            }
            if demand.shifts {
                screen.shifts.extend(shift);
            }
            if due.publish {
                let mut view = View {
                    computed: computed
                        .as_ref()
                        .and_then(|snapshot| snapshot.select(demand.products, requested)),
                    entry,
                    target,
                    ..Default::default()
                };
                if demand.shifts {
                    view.gear = gear;
                }
                if let Some(data) = data {
                    if demand.motion {
                        view.speed = data.speed.value();
                        view.rpm = data.engine_speed.value();
                    }
                    if demand.fuel {
                        view.fuel = data.fuel.value();
                    }
                }
                screen.publish(self.epoch, self.ticks, view);
            }
        }
    }
}

fn valid_input(frame: &SourceFrame) -> Option<InputSample> {
    let mut sample = input_sample(&frame.car_inputs, &frame.car_dynamics);
    sample.clutch = sample.clutch.filter(|value| value.is_finite());
    sample.body_slip_deg = sample.body_slip_deg.filter(|value| value.is_finite());
    (sample.throttle.is_finite()
        && sample.brake.is_finite()
        && sample.steering_wheel_angle.is_finite())
    .then_some(sample)
}
