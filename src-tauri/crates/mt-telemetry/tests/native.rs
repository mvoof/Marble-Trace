use mt_model::contract::capabilities::Capabilities;
use mt_model::sim::live::{
    Change, Entry, Game, Litres, MetresPerSecond, Occupant, Origin, Reading, Roles, Stamp, Update,
};
use mt_source::live::Continuity;
use mt_source::{
    live::{Live, Mode, Presence},
    SourceFrame,
};
use mt_telemetry::native::{Clock, Demand};
use mt_telemetry::settings::TelemetrySettings;
use std::{
    future::Future,
    pin::pin,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    task::{Context, Wake, Waker},
    time::Duration,
};

#[test]
fn two_monitors_retain_a_one_tick_peak_without_waking_the_static_view() {
    let (live, _) = driver().unwrap();
    let mut clock = Clock::default();
    let mut trace = clock.subscribe(Demand {
        trace: true,
        ..Default::default()
    });
    let mut still = clock.subscribe(Demand::default());
    let mut frame = SourceFrame::default();
    clock.tick(&live, &frame);
    assert!(still.take().is_some());
    frame.car_inputs.brake = 1.;
    clock.tick(&live, &frame);
    frame.car_inputs.brake = 0.;
    clock.tick(&live, &frame);
    assert!(still.take().is_none());
    let batch = trace.take().unwrap();
    assert_eq!(
        batch
            .samples
            .iter()
            .map(|sample| sample.brake)
            .collect::<Vec<_>>(),
        [0., 1., 0.]
    );
    assert!(trace.take().is_none());
}

fn driver() -> Option<(Live, Entry)> {
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    let target = live.target()?;
    let entry = live.register(target, "1", Occupant::default(), Continuity::New)?;
    assert!(live.set_roles(
        target,
        Roles {
            controlled: Some(entry),
            ..Default::default()
        }
    ));
    Some((live, entry))
}

#[test]
fn partial_groups_accumulate_before_replacement_and_pause_invalidates_commands() {
    let (mut live, entry) = driver().unwrap();
    let target = live.target().unwrap();
    let mut clock = Clock::default();
    let mut screen = clock.subscribe(Demand {
        motion: true,
        fuel: true,
        trace: true,
        ..Default::default()
    });
    let frame = SourceFrame::default();
    for index in 0..3 {
        let mut update = Update::stamp(Stamp {
            received: Duration::from_millis(index),
            simulation: None,
        });
        if index == 1 {
            update.fuel = Change::Set(Reading::Current(
                Litres::new(12.).unwrap(),
                Origin::Measured,
            ));
        } else {
            update.speed = Change::Set(Reading::Current(
                MetresPerSecond::new(index as f64).unwrap(),
                Origin::Measured,
            ));
        }
        assert!(live.apply(target, entry, update));
        clock.tick(&live, &frame);
    }
    let batch = screen.take().unwrap();
    assert_eq!(batch.view.speed.unwrap().get(), 2.);
    assert_eq!(batch.view.fuel.unwrap().get(), 12.);
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Paused)]);
    clock.tick(&live, &frame);
    let paused = screen.take().unwrap();
    assert!(paused.reset && paused.samples.is_empty() && paused.view.speed.is_none());
    clock.tick(&live, &frame);
    assert!(screen.take().is_none());
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    clock.tick(&live, &frame);
    let resumed = screen.take().unwrap();
    assert!(resumed.reset && resumed.view.target != Some(target));
    assert_eq!(resumed.samples.len(), 1);
    live.new_session(live.target().unwrap()).unwrap();
    clock.tick(&live, &frame);
    let cleared = screen.take().unwrap();
    assert!(cleared.reset && cleared.samples.is_empty() && cleared.view.fuel.is_none());
}

#[test]
fn lag_reports_gaps_and_resumes_at_the_latest_complete_result() {
    let (live, _) = driver().unwrap();
    let mut clock = Clock::default();
    clock
        .configure(TelemetrySettings {
            car_length_m: 4.,
            overlay_update_hz: 30,
            pit_warning_laps: 1.,
            fuel_avg_window: 1,
            fuel_count_yellow_laps: false,
        })
        .unwrap();
    let mut frame = SourceFrame::default();
    let demand = Demand {
        trace: true,
        shifts: true,
        ..Default::default()
    };
    let mut slow = clock.subscribe(demand);
    let mut fast = clock.subscribe(demand);
    let mut reads = 0;
    for index in 0..6001 {
        frame.car_dynamics.gear = index % 2;
        clock.tick(&live, &frame);
        if let Some(batch) = fast.take() {
            assert_eq!(batch.missed_samples, 0);
            reads += 1;
        }
    }
    let batch = slow.take().unwrap();
    assert_eq!(batch.tick, 6001);
    assert_eq!((batch.samples.len(), batch.missed_samples), (30, 5971));
    assert_eq!((batch.shifts.len(), batch.missed_shifts), (30, 5970));
    assert_eq!(batch.view.gear, Some(0));
    assert_eq!(reads, 3001);
    assert!(slow.take().is_none());
    println!(
        "6001 ticks, {reads} fast reads, 1 slow read, {} retained payload bytes per full window",
        clock.retained_bytes() / 2
    );
    clock.tick(&live, &frame);
    clock.tick(&live, &frame);
    let batch = slow.take().unwrap();
    assert_eq!((batch.samples.len(), batch.missed_samples), (2, 0));
    drop(slow);
    drop(fast);
    for _ in 0..6000 {
        clock.tick(&live, &frame);
    }
    assert_eq!(clock.retained_bytes(), 0);
}

#[test]
fn non_finite_inputs_do_not_escape() {
    let (live, _) = driver().unwrap();
    let mut clock = Clock::default();
    let mut screen = clock.subscribe(Demand {
        trace: true,
        ..Default::default()
    });
    let mut frame = SourceFrame::default();
    frame.car_inputs.clutch = Some(f32::INFINITY);
    clock.tick(&live, &frame);
    assert_eq!(screen.take().unwrap().samples[0].clutch, None);
    frame.car_inputs.throttle = f32::NAN;
    clock.tick(&live, &frame);
    clock.tick(&live, &frame);
    assert!(screen.take().is_none());
}

#[test]
fn one_pending_wake_per_monitor_until_the_renderer_reads() {
    #[derive(Default)]
    struct Count(AtomicUsize);
    impl Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    let (live, _) = driver().unwrap();
    let mut clock = Clock::default();
    let frame = SourceFrame::default();
    let mut screen = clock.subscribe(Demand {
        trace: true,
        ..Default::default()
    });
    let count = Arc::new(Count::default());
    let waker = Waker::from(count.clone());
    let mut context = Context::from_waker(&waker);
    let mut idle = clock.subscribe(Demand::default());
    let idle_count = Arc::new(Count::default());
    let idle_waker = Waker::from(idle_count.clone());
    let mut idle_context = Context::from_waker(&idle_waker);
    clock.tick(&live, &frame);
    assert!(idle.take().is_some());
    assert!(screen.take().is_some());
    let mut unchanged = pin!(idle.next());
    assert!(unchanged.as_mut().poll(&mut idle_context).is_pending());
    let mut waiting = pin!(screen.next());
    assert!(waiting.as_mut().poll(&mut context).is_pending());
    for _ in 0..6000 {
        clock.tick(&live, &frame);
    }
    assert_eq!(idle_count.0.load(Ordering::Relaxed), 0);
    assert_eq!(count.0.load(Ordering::Relaxed), 1);
    assert!(waiting.as_mut().poll(&mut context).is_ready());
}

#[test]
fn shift_detector_tracks_the_driver_even_with_no_monitors() {
    let (live, _) = driver().unwrap();
    let mut clock = Clock::default();
    let mut frame = SourceFrame::default();
    frame.car_dynamics.gear = 2;
    clock.tick(&live, &frame);
    let mut screen = clock.subscribe(Demand {
        shifts: true,
        ..Default::default()
    });
    frame.car_dynamics.gear = 3;
    clock.tick(&live, &frame);
    assert_eq!(screen.take().unwrap().shifts, [3]);
    drop(screen);
    frame.car_dynamics.gear = 4;
    clock.tick(&live, &frame);
    let mut screen = clock.subscribe(Demand {
        shifts: true,
        ..Default::default()
    });
    clock.tick(&live, &frame);
    let batch = screen.take().unwrap();
    assert_eq!(batch.view.gear, Some(4));
    assert!(batch.shifts.is_empty());
}

#[test]
fn history_survives_without_subscribers_and_resets_on_rewind() {
    use mt_computations::{ComputedOutput, ProcessorId::*};
    use mt_telemetry::native::Products;
    let (mut live, _) = driver().unwrap();
    let mut clock = Clock::default();
    let parsed = mt_source::ParsedSession {
        snapshot: Default::default(),
        weather_forecast: Vec::new(),
    };
    let mut frame = SourceFrame::default();
    for lap in [0, 1, 1, 2] {
        frame.lap_timing.lap = Some(lap);
        frame.lap_timing.lap_last_lap_time = Some(if lap < 2 { -1. } else { 90. });
        clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
    }
    let mut screen = clock.subscribe(Demand {
        products: Products::default().with(LapLog),
        ..Default::default()
    });
    let mut radar = clock.subscribe(Demand {
        products: Products::default().with(Proximity),
        ..Default::default()
    });
    clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
    let batch = screen.take().unwrap();
    let results = &batch.view.computed.as_ref().unwrap().0;
    assert!(results.output(Proximity).is_none());
    let Some(ComputedOutput::LapLog(log)) = results.output(LapLog) else {
        panic!("missing history")
    };
    assert_eq!(log.history[0].lap_time, Some(90.));
    let other = radar.take().unwrap();
    let other = &other.view.computed.as_ref().unwrap().0;
    assert!(other.output(Proximity).is_some());
    assert!(other.output(LapLog).is_none());
    live.new_session(live.target().unwrap()).unwrap();
    clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
    let batch = screen.take().unwrap();
    assert!(batch.reset);
    let Some(ComputedOutput::LapLog(log)) = batch.view.computed.as_ref().unwrap().0.output(LapLog)
    else {
        panic!("missing history")
    };
    assert!(log.history.is_empty());
}

#[test]
fn camera_switch_keeps_player_reference_and_team_identity() {
    use mt_computations::{ComputedOutput, ProcessorId::*};
    use mt_model::sim::session::CarEntry;
    use mt_telemetry::native::Products;
    let (mut live, player) = driver().unwrap();
    let target = live.target().unwrap();
    let rival = live
        .register(target, "2", Occupant::default(), Continuity::New)
        .unwrap();
    let mut clock = Clock::default();
    let mut parsed = mt_source::ParsedSession {
        snapshot: Default::default(),
        weather_forecast: Vec::new(),
    };
    parsed.snapshot.player_car_idx = 1;
    parsed.snapshot.track_length_m = 4000.;
    parsed.snapshot.cars = vec![
        CarEntry {
            car_idx: 1,
            car_class_id: 10,
            user_name: "First".into(),
            ..Default::default()
        },
        CarEntry {
            car_idx: 2,
            car_class_id: 15,
            ..Default::default()
        },
    ];
    let mut frame = SourceFrame::default();
    frame.car_idx.car_idx_position = vec![0, 1, 2];
    frame.car_idx.car_idx_best_lap_time = vec![-1., 92., 89., 0.];
    frame.car_idx.car_idx_lap_dist_pct = vec![-1., 0.999, 0.001];
    let mut screen = clock.subscribe(Demand {
        products: Products::default()
            .with(DriverEntries)
            .with(Relative)
            .with(Proximity),
        ..Default::default()
    });
    for (observed, name) in [(player, "First"), (rival, "Second")] {
        parsed.snapshot.cars[0].user_name = name.into();
        assert!(live.set_roles(
            target,
            Roles {
                user_entry: Some(player),
                observed: Some(observed),
                ..Default::default()
            }
        ));
        clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
        let batch = screen.take().unwrap();
        let results = &batch.view.computed.as_ref().unwrap().0;
        let table = results.field.as_ref().unwrap();
        assert_eq!(table.classes, 2);
        assert_eq!(table.best_lap_seconds, Some(89.));
        let row = &table.rows[table.player.unwrap()];
        assert_eq!(row.entry, Some(player));
        assert_eq!(row.car.user_name, name);
        assert_eq!(row.car.lic_string, "R 0.00");
        let Some(ComputedOutput::Relative(relative)) = results.output(Relative) else {
            panic!("missing relative")
        };
        assert_eq!(relative.player_car_idx, 1);
        let Some(ComputedOutput::Proximity(radar)) = results.output(Proximity) else {
            panic!("missing radar")
        };
        assert_eq!(radar.nearby_cars[0].car_idx, 2);
    }
}

#[test]
fn paused_simulation_does_not_confirm_a_stopped_car() {
    use mt_computations::{ComputedOutput, ProcessorId::Incidents};
    use mt_model::sim::enums::TrackSurface;
    use mt_telemetry::native::Products;
    let (live, _) = driver().unwrap();
    let mut clock = Clock::default();
    let mut parsed = mt_source::ParsedSession {
        snapshot: Default::default(),
        weather_forecast: Vec::new(),
    };
    parsed.snapshot.track_length_m = 4000.;
    let mut frame = SourceFrame::default();
    frame.car_idx.car_idx_lap_dist_pct = vec![0.4];
    frame.car_idx.car_idx_track_surface = vec![TrackSurface::OnTrack];
    let mut screen = clock.subscribe(Demand {
        products: Products::default().with(Incidents),
        ..Default::default()
    });
    for (time, expected) in std::iter::repeat_n((0., 0), 120)
        .chain((1..=20).map(|step| (f64::from(step) / 10., usize::from(step >= 13))))
    {
        frame.session.session_time = Some(time);
        clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
        let batch = screen.take().unwrap();
        let Some(ComputedOutput::Incidents(incidents)) =
            batch.view.computed.as_ref().unwrap().0.output(Incidents)
        else {
            panic!("missing incidents")
        };
        assert_eq!(incidents.incidents.len(), expected, "at {time}");
    }
}

#[test]
fn replacing_a_rival_does_not_complete_the_previous_entries_pit_traversal() {
    use mt_computations::{ComputedOutput, ProcessorId::TrackShape};
    use mt_model::sim::session::CarEntry;
    use mt_telemetry::native::Products;
    let (mut live, _) = driver().unwrap();
    let target = live.target().unwrap();
    let mut clock = Clock::default();
    let mut parsed = mt_source::ParsedSession {
        snapshot: Default::default(),
        weather_forecast: Vec::new(),
    };
    parsed.snapshot.player_car_idx = 1;
    parsed.snapshot.cars.push(CarEntry {
        car_idx: 2,
        ..Default::default()
    });
    let mut frame = SourceFrame::default();
    let mut screen = clock.subscribe(Demand {
        products: Products::default().with(TrackShape),
        ..Default::default()
    });
    for (replace, pit, expected) in [
        (true, true, false),
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        if replace {
            live.register(target, "2", Occupant::default(), Continuity::New)
                .unwrap();
        }
        frame.car_idx.car_idx_on_pit_road = vec![false, false, pit];
        frame.car_idx.car_idx_lap_dist_pct = vec![-1., -1., if pit { 0.90 } else { 0.05 }];
        clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
        let batch = screen.take().unwrap();
        let results = &batch.view.computed.as_ref().unwrap().0;
        assert_eq!(
            results
                .outputs
                .iter()
                .any(|(_, output)| matches!(output.as_ref(), ComputedOutput::PitLanePct { .. })),
            expected
        );
    }
}

#[test]
fn team_handover_preserves_laps_but_changing_player_car_does_not() {
    use mt_computations::{ComputedOutput, ProcessorId::LapLog};
    use mt_model::sim::live::Driver;
    use mt_telemetry::native::Products;
    let (mut live, player) = driver().unwrap();
    let target = live.target().unwrap();
    live.register(target, "2", Occupant::default(), Continuity::New)
        .unwrap();
    let mut clock = Clock::default();
    let mut parsed = mt_source::ParsedSession {
        snapshot: Default::default(),
        weather_forecast: Vec::new(),
    };
    parsed.snapshot.player_car_idx = 1;
    let mut frame = SourceFrame::default();
    for lap in [0, 1, 1, 2] {
        frame.lap_timing.lap = Some(lap);
        frame.lap_timing.lap_last_lap_time = Some(if lap < 2 { -1. } else { 90. });
        clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
    }
    let mut screen = clock.subscribe(Demand {
        products: Products::default().with(LapLog),
        ..Default::default()
    });
    live.register(
        target,
        "1",
        Occupant {
            driver: Some(Driver(live.session(), 42)),
            ..Default::default()
        },
        Continuity::Confirmed(player),
    )
    .unwrap();
    for (slot, count) in [(1, 1), (2, 0)] {
        parsed.snapshot.player_car_idx = slot;
        clock.tick_session(&live, &frame, Some(&parsed), Capabilities::all());
        let batch = screen.take().unwrap();
        let Some(ComputedOutput::LapLog(log)) =
            batch.view.computed.as_ref().unwrap().0.output(LapLog)
        else {
            panic!("missing history")
        };
        assert_eq!(log.history.len(), count);
    }
}

#[test]
fn revoked_capabilities_drop_cached_and_current_outputs() {
    use mt_computations::ProcessorId::*;
    use mt_telemetry::native::Products;
    let (live, _) = driver().unwrap();
    let mut clock = Clock::default();
    let parsed = mt_source::ParsedSession {
        snapshot: Default::default(),
        weather_forecast: Vec::new(),
    };
    let mut frame = SourceFrame::default();
    frame.session.session_time = Some(0.);
    let products = Products::default()
        .with(DriverEntries)
        .with(Proximity)
        .with(Incidents);
    let mut screen = clock.subscribe(Demand {
        products,
        ..Default::default()
    });
    for capabilities in [
        Capabilities::all(),
        Capabilities::empty(),
        Capabilities::RADAR,
    ] {
        clock.tick_session(&live, &frame, Some(&parsed), capabilities);
        let batch = screen.take().unwrap();
        let results = &batch.view.computed.as_ref().unwrap().0;
        assert_eq!(
            results.output(Proximity).is_some(),
            capabilities.contains(Capabilities::RADAR)
        );
        assert_eq!(
            results.output(Incidents).is_some(),
            capabilities.contains(Capabilities::STANDINGS)
        );
        assert_eq!(
            results.field.is_some(),
            capabilities.contains(Capabilities::STANDINGS)
        );
    }
}
