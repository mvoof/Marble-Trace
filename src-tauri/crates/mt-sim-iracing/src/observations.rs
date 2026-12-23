//! Dev-only allowlist of kerb observations, before frame_map. No command transport.
use crate::frame_map::spotter_from_iracing;
use mt_model::sim::{cars::SpotterState, live::*};
use serde::{Deserialize, Serialize};
mod capture;
pub(crate) use capture::Capture;
use std::io::{self, BufRead, Write};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::thread::{Builder, JoinHandle};
use std::time::Duration;
use tracing::warn;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
pub enum Source {
    Kerb,
    Synthetic,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    format: String,
    version: u32,
    source: Source,
}

const FORMAT: &str = "iracing-observations";
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Kind {
    Snapshot,
    Patch,
    NotReady,
    Disconnected,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Field {
    Speed(Option<f32>),
    Throttle(Option<f32>),
    FuelLevel(Option<f32>),
    Rpm(Option<f32>),
    Position(Option<Vec<i32>>),
    LapFraction(Option<Vec<Option<f32>>>),
    Spotter(Option<i32>),
    Pit(Option<bool>),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub at_us: u64,
    pub session: i32,
    pub tick: Option<i32>,
    pub seconds: Option<f64>,
    pub kind: Kind,
    pub fields: Vec<Field>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Footer {
    end: u64,
}

#[derive(Default)]
pub struct State {
    pub dynamics: Dynamics,
    pub position: Option<Vec<i32>>,
    pub lap_fraction: Option<Vec<Option<f32>>>,
    pub spotter: Option<SpotterState>,
    pub pit: Option<bool>,
}

fn measured<Value>(value: Option<Value>) -> Change<Value> {
    Change::Set(value.map_or(Reading::Missing, |value| {
        Reading::Current(value, Origin::Measured)
    }))
}

impl State {
    fn apply(&mut self, event: &Observation) -> io::Result<()> {
        if event.kind == Kind::Snapshot || event.kind == Kind::Disconnected {
            *self = Self::default();
        }
        let simulation = event
            .seconds
            .map(Duration::try_from_secs_f64)
            .transpose()
            .map_err(|_| invalid("invalid simulation time"))?;
        let mut update = Update::stamp(Stamp {
            received: Duration::from_micros(event.at_us),
            simulation,
        });
        if event.kind == Kind::Snapshot {
            update.speed = Change::Unsupported;
            update.throttle = Change::Unsupported;
            update.fuel = Change::Unsupported;
            update.engine_speed = Change::Unsupported;
        }

        for field in &event.fields {
            match field {
                Field::Speed(value) => {
                    update.speed = measured(value.map(f64::from).and_then(MetresPerSecond::new))
                }
                Field::Throttle(value) => {
                    update.throttle = measured(value.map(f64::from).and_then(PedalFraction::new))
                }
                Field::FuelLevel(value) => {
                    update.fuel = measured(value.map(f64::from).and_then(Litres::new))
                }
                Field::Rpm(value) => {
                    update.engine_speed =
                        measured(value.map(f64::from).and_then(RevolutionsPerMinute::new))
                }
                Field::Position(value) => self.position.clone_from(value),
                Field::LapFraction(value) => self.lap_fraction.clone_from(value),
                Field::Spotter(value) => self.spotter = value.map(spotter_from_iracing),
                Field::Pit(value) => self.pit = *value,
            }
        }
        self.dynamics.merge(update);
        Ok(())
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Seek by rebuilding the prefix. Equal timestamps retain file order.
/// Only a successful return certifies a complete stream.
pub fn replay(
    reader: impl BufRead,
    from_us: u64,
    mut visit: impl FnMut(&Observation, &State),
) -> io::Result<Source> {
    let mut lines = reader.lines();
    let header: Header =
        serde_json::from_str(&lines.next().ok_or_else(|| invalid("missing header"))??)?;
    if header.format != FORMAT || header.version != VERSION {
        return Err(invalid("unknown observation format or version"));
    }
    let mut state = State::default();
    let mut session = None;
    let mut previous = 0;
    let mut seconds = None;
    let mut count = 0;
    while let Some(line) = lines.next() {
        let line = line?;
        if let Ok(footer) = serde_json::from_str::<Footer>(&line) {
            if footer.end != count || lines.next().is_some() {
                return Err(invalid("invalid observation count or trailing data"));
            }
            return Ok(header.source);
        }
        let event: Observation = serde_json::from_str(&line)?;
        if event.at_us < previous {
            return Err(invalid("read clock moved backwards"));
        }
        match event.kind {
            Kind::Snapshot => {
                session = Some(event.session);
                seconds = event.seconds;
            }
            Kind::Patch => {
                if session != Some(event.session)
                    || event
                        .seconds
                        .zip(seconds)
                        .is_some_and(|(next, last)| next < last)
                {
                    return Err(invalid("snapshot required after reset"));
                }
                seconds = event.seconds.or(seconds);
            }
            Kind::NotReady | Kind::Disconnected => {
                if !event.fields.is_empty() {
                    return Err(invalid("unexpected measurements"));
                }
                if event.kind == Kind::Disconnected {
                    session = None;
                }
            }
        }
        state.apply(&event)?;
        if event.at_us >= from_us {
            visit(&event, &state);
        }
        previous = event.at_us;
        count += 1;
    }
    Err(io::Error::new(
        io::ErrorKind::UnexpectedEof,
        "missing observation footer",
    ))
}

const QUEUE_SIZE: usize = 256;

pub struct Recorder<Sink: Write + Send + 'static> {
    sender: Option<SyncSender<Observation>>,
    worker: Option<JoinHandle<io::Result<Sink>>>,
    failed: bool,
    count: u64,
}

fn line(sink: &mut impl Write, record: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *sink, record)?;
    sink.write_all(b"\n")
}

impl<Sink: Write + Send + 'static> Recorder<Sink> {
    pub fn start(mut sink: Sink, source: Source) -> io::Result<Self> {
        let (sender, receiver) = sync_channel::<Observation>(QUEUE_SIZE);
        let worker = Builder::new()
            .name("iracing-observations".into())
            .spawn(move || {
                line(
                    &mut sink,
                    &Header {
                        format: FORMAT.into(),
                        version: VERSION,
                        source,
                    },
                )?;

                for event in receiver {
                    line(&mut sink, &event)?;
                }
                sink.flush()?;
                Ok(sink)
            })?;
        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
            failed: false,
            count: 0,
        })
    }

    /// Never block a read. A lost event invalidates the entire recording.
    pub fn push(&mut self, event: Observation) -> io::Result<()> {
        if self.failed {
            return Err(invalid("recorder already stopped"));
        }
        let sender = self
            .sender
            .as_ref()
            .ok_or_else(|| invalid("closed recorder"))?;
        if let Err(error) = sender.try_send(event) {
            self.failed = true;
            return Err(io::Error::other(error.to_string()));
        }
        self.count += 1;
        Ok(())
    }

    fn close(&mut self) -> io::Result<Sink> {
        self.sender.take();
        let worker = self
            .worker
            .take()
            .ok_or_else(|| invalid("closed recorder"))?;
        let mut sink = worker
            .join()
            .map_err(|_| io::Error::other("recording thread failed"))??;
        if self.failed {
            return Err(invalid("incomplete recording"));
        }
        line(&mut sink, &Footer { end: self.count })?;
        sink.flush()?;
        Ok(sink)
    }

    pub fn finish(mut self) -> io::Result<Sink> {
        self.close()
    }
}

impl<Sink: Write + Send + 'static> Drop for Recorder<Sink> {
    fn drop(&mut self) {
        if self.worker.is_some() {
            if let Err(error) = self.close() {
                warn!("Observation recording failed: {error}");
            }
        }
    }
}
