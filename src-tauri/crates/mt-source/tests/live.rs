use mt_model::sim::live::*;
use mt_source::live::*;
use std::time::Duration;

#[test]
fn conflict_requires_choice_and_only_closure_allows_failover() {
    let mut live = Live::default();
    let both = [
        (Game::IRacing, Presence::Ready),
        (Game::Lmu, Presence::Ready),
    ];
    assert_eq!(live.scan(Mode::Auto, &both), Selection::Choose);
    live.scan(Mode::Manual(Game::Lmu), &both);
    let first = live.target().unwrap();
    live.scan(Mode::Auto, &both);
    assert_eq!(live.target(), Some(first));
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    assert_eq!(live.selected(), Some(Game::Lmu));
    assert!(live.target().is_none());
    live.scan(Mode::Auto, &both);
    assert!(!live.dispatch(first, |_| panic!("stale command")));
    live.scan(
        Mode::Auto,
        &[
            (Game::IRacing, Presence::Ready),
            (Game::Lmu, Presence::Closed),
        ],
    );
    assert_eq!(live.selected(), Some(Game::IRacing));
    assert!(!live.dispatch(first, |_| panic!("wrong game")));
    assert_eq!(
        live.scan(Mode::Manual(Game::AcEvo), &both),
        Selection::Waiting(Game::AcEvo)
    );
}

#[test]
fn roster_preserves_entry_only_for_confirmed_continuity() {
    let mut live = Live::default();
    let probes = [(Game::Lmu, Presence::Ready)];
    live.scan(Mode::Auto, &probes);
    let target = live.target().unwrap();
    let first = live
        .register(target, "blue", Occupant::default(), Continuity::New)
        .unwrap();
    let second = live
        .register(
            target,
            "blue",
            Occupant {
                driver: Some(Driver(live.session(), 9)),
                ..Default::default()
            },
            Continuity::Confirmed(first),
        )
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(
        live.roster()[&first].driver,
        Some(Driver(live.session(), 9))
    );
    let replacement = live
        .register(target, "blue", Occupant::default(), Continuity::New)
        .unwrap();
    assert_ne!(replacement, first);
    assert!(!live.roster().contains_key(&first));
    assert!(live
        .register(
            target,
            "blue",
            Occupant::default(),
            Continuity::Confirmed(first)
        )
        .is_none());
    live.scan(Mode::Manual(Game::IRacing), &probes);
    assert!(live.roster().is_empty());
}

#[test]
fn partial_measurements_survive_pause_but_never_cross_rewind_or_session() {
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::AcEvo, Presence::Ready)]);
    let target = live.target().unwrap();
    let vehicle = live
        .register(target, "red", Occupant::default(), Continuity::New)
        .unwrap();
    let mut source = synthetic::scenario();
    for _ in 0..2 {
        assert!(live.apply(target, vehicle, source.next().unwrap()));
    }
    let data = live.data(vehicle).unwrap();
    assert_eq!(data.speed.value().unwrap().get(), 0.);
    assert_eq!(data.fuel.value().unwrap().get(), 12.);
    assert_eq!(data.fuel.stamp.unwrap().received.as_millis(), 0);
    assert_eq!(data.speed.stamp.unwrap().received.as_millis(), 10);
    assert_eq!(data.throttle.support, Support::Unsupported);
    assert!(live.apply(target, vehicle, source.next().unwrap()));
    assert!(live.data(vehicle).unwrap().speed.value().is_none());
    assert_eq!(
        live.data(vehicle).unwrap().speed.support,
        Support::Supported
    );
    assert_eq!(live.data(vehicle).unwrap().fuel.value().unwrap().get(), 11.);
    let previous_driver = Driver(live.session(), 9);
    assert!(!live.apply(target, vehicle, source.next().unwrap()));
    assert!(live.data(vehicle).is_none());
    assert!(live.roster().is_empty());
    let current = live.target().unwrap();
    assert!(!live.set_roles(
        current,
        Roles {
            user: Some(previous_driver),
            ..Default::default()
        }
    ));
    assert!(live
        .register(
            current,
            "red",
            Occupant {
                driver: Some(previous_driver),
                ..Default::default()
            },
            Continuity::New
        )
        .is_none());
    assert!(!live.dispatch(target, |_| panic!("pre-seek command")));
    let fresh = live.target().unwrap();
    let restored = live
        .register(fresh, "red", Occupant::default(), Continuity::New)
        .unwrap();
    assert_ne!(vehicle, restored);
    assert!(live.apply(fresh, restored, synthetic::scenario().last().unwrap()));
    assert_eq!(
        live.data(restored).unwrap().speed.value().unwrap().get(),
        5.
    );
    assert!(live.data(restored).unwrap().fuel.value().is_none());
    live.new_session(fresh).unwrap();
    assert!(live.data(restored).is_none());
    assert!(live.data(vehicle).is_none());
    assert!(!live.apply(fresh, vehicle, synthetic::scenario().next().unwrap()));
    assert!(MetresPerSecond::new(f64::NAN).is_none());
}
#[cfg(test)]
#[path = "live/synthetic.rs"]
mod synthetic;

#[test]
fn waiting_for_an_unseen_game_is_not_a_connection() {
    let mut live = Live::default();
    let single = [(Game::Lmu, Presence::Ready)];
    live.scan(Mode::Manual(Game::AcEvo), &single);
    assert!(live.connection().is_none());
    live.scan(Mode::Auto, &single);
    assert_eq!(live.selected(), Some(Game::Lmu));
    let connection = live.connection().unwrap();
    let first = live.target().unwrap();
    let vehicle = live
        .register(first, "alpha", Occupant::default(), Continuity::New)
        .unwrap();
    live.apply(first, vehicle, synthetic::scenario().next().unwrap());
    for presence in [Presence::Paused, Presence::Loading, Presence::Interrupted] {
        live.scan(
            Mode::Auto,
            &[(Game::Lmu, presence), (Game::IRacing, Presence::Ready)],
        );
        assert_eq!(live.connection(), Some(connection));
        assert!(live.target().is_none());
        assert!(live.data(vehicle).is_some());
    }
    live.scan(Mode::Auto, &single);
    let resumed = live.target().unwrap();
    assert!(live.dispatch(resumed, |game| assert_eq!(game, Game::Lmu)));
    live.scan(Mode::Manual(Game::Lmu), &[(Game::Lmu, Presence::Closed)]);
    live.scan(Mode::Manual(Game::Lmu), &single);
    assert_ne!(live.connection(), Some(connection));
    assert!(live.data(vehicle).is_none());
    assert!(!live.dispatch(resumed, |_| panic!("reopened game")));
}

#[test]
fn swap_keeps_history_and_slot_reuse_invalidates_only_affected_roles() {
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    let target = live.target().unwrap();
    let user_entry = live
        .register(target, "user_entry", Occupant::default(), Continuity::New)
        .unwrap();
    let other = live
        .register(target, "other", Occupant::default(), Continuity::New)
        .unwrap();
    assert!(live.set_roles(
        target,
        Roles {
            user: Some(Driver(live.session(), 13)),
            user_entry: Some(user_entry),
            controlled: None,
            observed: Some(other),
            reference: Some(other)
        }
    ));
    assert!(live.apply(target, other, synthetic::scenario().next().unwrap()));
    live.register(
        target,
        "other",
        Occupant {
            driver: Some(Driver(live.session(), 2)),
            ..Default::default()
        },
        Continuity::Confirmed(other),
    )
    .unwrap();
    assert_eq!(live.data(other).unwrap().fuel.value().unwrap().get(), 12.);
    live.register(target, "other", Occupant::default(), Continuity::New)
        .unwrap();
    assert!(live.data(other).is_none());
    assert_eq!(live.roles().user_entry, Some(user_entry));
    assert_eq!(live.roles().user, Some(Driver(live.session(), 13)));
    assert!(live.roles().observed.is_none());
    assert!(live.roles().reference.is_none());
    assert!(!live.set_roles(
        target,
        Roles {
            observed: Some(other),
            ..Default::default()
        }
    ));
}

#[test]
fn catalogue_separates_test_evidence_from_availability_and_freshness() {
    let mut data = Dynamics::default();
    data.merge(synthetic::scenario().next().unwrap());
    assert_eq!(
        data.requires(&[Signal::Speed, Signal::EngineSpeed]),
        Support::Unknown
    );
    assert_eq!(
        data.requires(&[Signal::Speed, Signal::Throttle]),
        Support::Unsupported
    );
    let mut catalogue = Catalogue::default();
    catalogue.declare(Game::Lmu, Signal::Speed, Support::Supported, true);
    assert!(catalogue
        .map(Game::Lmu)
        .any(|record| record.signal == Signal::Speed && record.verified));
    assert!(catalogue
        .map(Game::AcEvo)
        .all(|record| record.support == Support::Unknown && !record.verified));
    let fuel = catalogue
        .map(Game::Lmu)
        .find(|record| record.signal == Signal::Fuel)
        .unwrap();
    assert_eq!(fuel.unit, "L");
    assert!(!fuel.verified);
    let mut update = Update::stamp(Stamp {
        received: Duration::from_secs(2),
        simulation: None,
    });
    update.fuel = Change::Set(Reading::Stale(Litres::new(12.).unwrap(), Origin::Estimated));
    data.merge(update);
    assert!(data.fuel.value().is_none());
    assert_eq!(data.requires(&[Signal::Fuel]), Support::Supported);
}
