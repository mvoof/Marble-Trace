//! Set MARBLE_TRACE_OBSERVATIONS to an unused temporary directory path.
//! cargo test -p mt-sim-iracing --features dev --test live_sdk -- --ignored --nocapture
#![cfg(feature = "dev")]

use mt_model::sim::enums::SimType;
use mt_model::sim::live::Dynamics;
use mt_sim_iracing::native::Native;
use mt_sim_iracing::observations::{replay, Kind, Source, State};
use mt_source::live::Live;
use mt_source::tape::{TapeHeader, TapeReader, TapeRecord, TapeWriter};
use mt_source::{SourceFrame, SourceReadResult};
use std::env::var_os;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CHANNELS: [&str; 8] = [
    "Speed",
    "RPM",
    "Throttle",
    "FuelLevel",
    "CarIdxPosition",
    "CarIdxLapDistPct",
    "OnPitRoad",
    "CarLeftRight",
];

struct RecordingDirectory(PathBuf);

impl Drop for RecordingDirectory {
    fn drop(&mut self) {
        if let Ok(files) = fs::read_dir(&self.0) {
            for file in files.flatten() {
                let name = file.file_name();
                let name = name.to_string_lossy();
                if name == "adapted.gz"
                    || (name.starts_with("iracing-") && name.ends_with(".observations.jsonl"))
                {
                    let _ = fs::remove_file(file.path());
                }
            }
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn compare_dynamics(inputs: &Dynamics, frame: &SourceFrame) {
    assert_eq!(
        inputs.speed.value().map(|value| value.get()),
        Some(f64::from(frame.car_dynamics.speed))
    );
    assert_eq!(
        inputs.engine_speed.value().map(|value| value.get()),
        Some(f64::from(frame.car_dynamics.rpm))
    );
    assert_eq!(
        inputs.throttle.value().map(|value| value.get()),
        Some(f64::from(frame.car_inputs.throttle))
    );
    assert_eq!(
        inputs.fuel.value().map(|value| value.get()),
        Some(f64::from(frame.car_status.fuel_level))
    );
}

fn compare(state: &State, frame: &SourceFrame) {
    compare_dynamics(&state.dynamics, frame);
    assert_eq!(state.spotter, frame.car_idx.spotter);
    assert_eq!(state.pit, frame.car_status.on_pit_road);
    assert_eq!(
        state.position.as_ref(),
        Some(&frame.car_idx.car_idx_position)
    );
    assert!(state
        .lap_fraction
        .as_ref()
        .is_some_and(|values| values.iter().copied().eq(frame
            .car_idx
            .car_idx_lap_dist_pct
            .iter()
            .copied()
            .map(Some))));
}

#[test]
#[ignore = "requires an active iRacing session and a new temporary directory"]
fn reconnect_and_compare_sdk_recordings() {
    assert!(var_os("MARBLE_TRACE_REPLAY").is_none());
    let mut live = Live::default();
    let clock = Instant::now();
    let mut connection = None;
    for attempt in 1..=2 {
        let path = PathBuf::from(var_os("MARBLE_TRACE_OBSERVATIONS").unwrap());
        fs::create_dir(&path).unwrap();
        let directory = RecordingDirectory(path);
        let previous = live.session();

        let mut source = Native::connect(&mut live, clock).expect("iRacing SDK unavailable");
        let variables = source.variables();
        for channel in CHANNELS {
            let metadata = variables
                .iter()
                .find(|variable| variable.name == channel)
                .unwrap_or_else(|| panic!("missing {channel}"));
            println!("{channel} [{}] x{}", metadata.unit, metadata.count);
        }
        let tape = directory.0.join("adapted.gz");
        let writer = TapeWriter::create(&tape, &TapeHeader::new(SimType::IRacing)).unwrap();
        let mut controlled = 0;
        let mut frames = 0;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            match source.read_frame(100) {
                SourceReadResult::Frame(frame) => {
                    if let Some(entry) = source.live().roles().controlled {
                        controlled += 1;
                        compare_dynamics(source.live().data(entry).unwrap(), &frame);
                    }
                    writer.push(TapeRecord::Frame {
                        at_ms: start.elapsed().as_millis() as u64,
                        frame: Box::new(frame),
                    });
                    frames += 1;
                }
                SourceReadResult::NotReady => continue,
                SourceReadResult::Disconnected => panic!("lost SDK connection"),
            }
        }
        let elapsed = start.elapsed().as_secs_f64();
        assert!(source.parsed().is_some());
        assert_ne!(previous, source.live().session());
        assert_ne!(connection, source.live().connection());
        connection = source.live().connection();
        assert!(!source.live().roster().is_empty());
        println!(
            "roster {}, driver {}, camera {}, user entry {}",
            source.live().roster().len(),
            source.live().roles().controlled.is_some(),
            source.live().roles().observed.is_some(),
            source.live().roles().user_entry.is_some()
        );
        drop(source);
        assert!(live.target().is_none());
        drop(writer);
        assert!(frames > 1);
        assert!(controlled > 0, "join the session as a driver");
        let observations = fs::read_dir(&directory.0)
            .unwrap()
            .map(|file| file.unwrap().path())
            .find(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "jsonl")
            })
            .unwrap();
        let mut reader = TapeReader::open(&tape).unwrap();
        let mut compared = 0;
        let origin = replay(
            BufReader::new(File::open(observations).unwrap()),
            0,
            |event, state| {
                if event.kind == Kind::Snapshot {
                    let Some(TapeRecord::Frame { frame, .. }) = reader.next_record() else {
                        panic!("missing adapted frame");
                    };
                    assert_eq!(event.seconds, frame.session.session_time);
                    assert_eq!(Some(event.session), frame.session.session_num);
                    compare(state, &frame);
                    compared += 1;
                }
            },
        )
        .unwrap();
        assert_eq!(origin, Source::Kerb);
        assert_eq!(frames, compared);
        assert!(reader.next_record().is_none());
        println!("Connection {attempt}: {frames} paired frames in {elapsed:.3}s ({:.2} Hz), {} declared variables", f64::from(frames) / elapsed, variables.len());
    }
}
