use super::{Field, Kind, Observation, Recorder, Source};
use kerb::iracing::IracingFrame;
use mt_source::raw::RawVarMeta;
use std::fs::File;
use std::io::BufWriter;
use std::time::{Instant, SystemTime};

pub(crate) struct Capture {
    recorder: Recorder<BufWriter<File>>,
    start: Instant,
    session: i32,
    stopped: bool,
}

impl Capture {
    pub(crate) fn requested() -> Option<Self> {
        let directory = std::path::PathBuf::from(std::env::var_os("MARBLE_TRACE_OBSERVATIONS")?);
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
            .inspect_err(|error| tracing::warn!("Cannot record observations: {error}"))
            .ok()?;
        Some(Self {
            recorder,
            start: Instant::now(),
            session: 0,
            stopped: false,
        })
    }

    pub(crate) fn record(&mut self, read: &kerb::ReadResult<IracingFrame>, vars: &[RawVarMeta]) {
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
            kerb::ReadResult::NotReady => {}
            kerb::ReadResult::Disconnected => event.kind = Kind::Disconnected,
            kerb::ReadResult::Frame(frame) => {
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
                    Field::Speed(has("Speed").then(|| finite(frame.speed)).flatten()),
                    Field::Throttle(has("Throttle").then(|| finite(frame.throttle)).flatten()),
                    Field::FuelLevel(has("FuelLevel").then(|| finite(frame.fuel_level)).flatten()),
                    Field::Rpm(has("RPM").then(|| finite(frame.rpm)).flatten()),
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
            }
        }
        if let Err(error) = self.recorder.push(event) {
            self.stopped = true;
            tracing::warn!("Observation lost: {error}");
        }
    }
}
