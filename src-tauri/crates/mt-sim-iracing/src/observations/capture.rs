use super::{Field, Kind, Observation, Recorder, Source};
use kerb::iracing::IracingFrame;
use kerb::ReadResult;
use mt_source::raw::RawVarMeta;
use std::env;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::time::{Instant, SystemTime};
use tracing::warn;

pub(crate) struct Capture {
    recorder: Recorder<BufWriter<File>>,
    start: Instant,
    session: i32,
    stopped: bool,
}

impl Capture {
    pub(crate) fn requested() -> Option<Self> {
        let directory = PathBuf::from(env::var_os("MARBLE_TRACE_OBSERVATIONS")?);
        if directory.as_os_str().is_empty() {
            return None;
        }
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let path = directory.join(format!("iracing-{nanos}.observations.jsonl"));
        let recorder = File::create_new(&path)
            .and_then(|file| Recorder::start(BufWriter::new(file), Source::Kerb))
            .inspect_err(|error| warn!("Cannot record observations: {error}"))
            .ok()?;
        Some(Self {
            recorder,
            start: Instant::now(),
            session: 0,
            stopped: false,
        })
    }

    pub(crate) fn record(&mut self, read: &ReadResult<IracingFrame>, vars: &[RawVarMeta]) {
        if self.stopped {
            return;
        }

        let mut event = Observation {
            at_us: self.start.elapsed().as_micros() as u64,
            session: self.session,
            tick: None,
            seconds: None,
            kind: Kind::NotReady,
            fields: Vec::new(),
        };
        match read {
            ReadResult::NotReady => {}
            ReadResult::Disconnected => event.kind = Kind::Disconnected,
            ReadResult::Frame(frame) => {
                let has = |name: &str| {
                    vars.binary_search_by(|var| var.name.as_str().cmp(name))
                        .is_ok()
                };
                let finite = |value: f32| value.is_finite().then_some(value);
                event.kind = Kind::Snapshot;
                self.session = frame.session_num;
                event.session = self.session;
                event.tick = has("SessionTick").then_some(frame.session_tick);
                event.seconds = (has("SessionTime")
                    && frame.session_time.is_finite()
                    && frame.session_time >= 0.)
                    .then_some(frame.session_time);
                event.fields = vec![
                    Field::Position(has("CarIdxPosition").then(|| frame.car_idx_position.clone())),
                    Field::LapFraction(has("CarIdxLapDistPct").then(|| {
                        frame
                            .car_idx_lap_dist_pct
                            .iter()
                            .copied()
                            .map(finite)
                            .collect()
                    })),
                    Field::Pit(has("OnPitRoad").then_some(frame.on_pit_road)),
                    Field::Spotter(has("CarLeftRight").then_some(frame.car_left_right)),
                ];
                for (name, field) in [
                    ("Speed", Field::Speed(finite(frame.speed))),
                    ("Throttle", Field::Throttle(finite(frame.throttle))),
                    ("FuelLevel", Field::FuelLevel(finite(frame.fuel_level))),
                    ("RPM", Field::Rpm(finite(frame.rpm))),
                ] {
                    if has(name) {
                        event.fields.push(field);
                    }
                }
            }
        }
        if let Err(error) = self.recorder.push(event) {
            self.stopped = true;
            warn!("Observation lost: {error}");
        }
    }
}
