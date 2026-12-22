use mt_computations::{ComputeContext, ComputedOutput, ProcessorId, TickRate};
use mt_model::{contract::capabilities::Capabilities, sim::live::Game};
use mt_sim_iracing::native::{Context, Projection};
use mt_source::{
    live::{Live, Mode, Presence},
    tape::{TapeReader, TapeRecord},
    SourceFrame,
};
use mt_telemetry::{
    loop_state::LoopState,
    native::{Clock, Demand, Products},
};
use std::{path::PathBuf, time::Duration};

#[test]
#[ignore = "set MT_TEST_TAPE and MT_TEST_FRAMES to a local recording and prefix length"]
fn compare_recording() {
    use ProcessorId::*;
    let path = PathBuf::from(std::env::var_os("MT_TEST_TAPE").unwrap());
    let limit: usize = std::env::var("MT_TEST_FRAMES").unwrap().parse().unwrap();
    let mut tape = TapeReader::open(&path).unwrap();
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    let mut projection = Projection::new(["Speed", "FuelLevel", "Throttle", "RPM"]);
    let mut clock = Clock::default();
    let products = [
        Coach,
        CornerSpeeds,
        Fuel,
        LapDelta,
        LapLog,
        PaceCar,
        PitStops,
        Proximity,
        Incidents,
        ReferenceLap,
        Relative,
        DriverEntries,
        SafetyRating,
        TrackShape,
    ]
    .into_iter()
    .fold(Products::default(), Products::with);
    let mut screen = clock.subscribe(Demand {
        products,
        ..Default::default()
    });
    let mut legacy = LoopState::new(Default::default());
    let mut pending: Option<(u64, Box<SourceFrame>)> = None;
    let mut last_time = None;
    let mut incident_step = None;
    let mut incident_registry = mt_computations::ProcessorRegistry::default();
    let mut compared = 0;
    let mut counts = [0usize; 14];
    while compared < limit {
        // In v1 a Session follows the Frame it describes. Hold that frame until the next one.
        let next = match tape.next_record() {
            Some(TapeRecord::Session { yaml }) => {
                assert!(projection.session(&yaml));
                continue;
            }
            Some(TapeRecord::Frame { at_ms, frame }) => Some((at_ms, frame)),
            None => None,
        };
        let Some((at_ms, frame)) = std::mem::replace(&mut pending, next) else {
            assert!(pending.is_some());
            continue;
        };
        let previous = live.session();
        projection.apply(
            &mut live,
            &frame,
            Context {
                driving: true,
                ..Default::default()
            },
            Duration::from_millis(at_ms),
        );
        if previous != live.session() {
            eprintln!(
                "at {at_ms} {previous:?} -> {:?} simulation {last_time:?} -> {:?}",
                live.session(),
                frame.session.session_time
            );
            legacy = LoopState::new(Default::default());
        }
        last_time = frame.session.session_time;
        let Some(parsed) = projection.parsed() else {
            continue;
        };
        let session = &parsed.snapshot;
        legacy.update_start_positions(session);
        let context = ComputeContext {
            car_dynamics: &frame.car_dynamics,
            car_inputs: &frame.car_inputs,
            car_idx: &frame.car_idx,
            pacing: &frame.pacing,
            lap_timing: &frame.lap_timing,
            car_status: &frame.car_status,
            pit_service: &frame.pit_service,
            chassis: &frame.chassis,
            environment: &frame.environment,
            session,
            track_length_m: session.track_length_m,
            car_length_m: legacy.config.car_length_m,
            start_positions: &legacy.start_positions,
            fuel_settings: legacy.config.fuel,
            lap_delta_active: true,
            session_num: frame.session.session_num,
            session_time: frame.session.session_time,
            session_time_remain: frame.session.session_time_remain,
            session_state: frame.session.session_state,
            session_flags: frame.session.session_flags,
        };
        clock.tick_session(&live, &frame, projection.parsed(), Capabilities::all());
        let batch = screen.take().unwrap();
        let results = &batch.view.computed.as_ref().unwrap().0;
        for rate in [TickRate::OverlayClock, TickRate::Hz10, TickRate::Hz4] {
            for expected in legacy.registry.run(rate, Capabilities::all(), &context) {
                if matches!(expected, ComputedOutput::Incidents(_)) {
                    continue;
                }
                let (id, actual) = results
                    .outputs
                    .iter()
                    .find(|(_, value)| {
                        std::mem::discriminant(value.as_ref()) == std::mem::discriminant(&expected)
                    })
                    .expect("missing native result");
                assert!(
                    format!("{actual:?}") == format!("{expected:?}"),
                    "difference at {at_ms} ms for {id:?}"
                );
                counts[*id as usize] += 1;
                if let ComputedOutput::DriverEntries(field) = expected {
                    let table = results.field.as_ref().unwrap();
                    assert_eq!(table.rows.len(), field.entries.len());
                    assert!(table
                        .rows
                        .iter()
                        .all(|row| row.live.car_idx == row.car.car_idx));
                }
            }
        }
        if previous != live.session() {
            incident_step = None;
            incident_registry.reset_all();
        }
        let step = frame
            .session
            .session_time
            .map(|time| (time * 10.).floor() as i64);
        if step.is_some() && step != incident_step {
            let expected = incident_registry
                .run(TickRate::Hz10, Capabilities::STANDINGS, &context)
                .into_iter()
                .find(|output| matches!(output, ComputedOutput::Incidents(_)))
                .unwrap();
            let actual = results.output(Incidents).unwrap();
            assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
            counts[Incidents as usize] += 1;
        }
        incident_step = step;
        compared += 1;
        if pending.is_none() {
            break;
        }
    }
    assert_eq!(compared, limit);
    assert_eq!(counts[DriverEntries as usize], limit);
    eprintln!("{compared} frames, matches in ProcessorId order {counts:?}");
}
