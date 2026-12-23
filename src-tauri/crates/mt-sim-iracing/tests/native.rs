use mt_model::sim::live::*;
use mt_sim_iracing::native::{Context, Projection};
use mt_source::{live::*, SourceFrame};
use std::time::Duration;

const SESSION: &str = "
DriverInfo:
  DriverCarIdx: 2
  Drivers:
    - {CarIdx: 2, UserID: 31, CarID: 9, CarClassID: 11, IsSpectator: 0}
    - {CarIdx: 4, UserID: 32, CarID: 6, IsSpectator: 0}
";

#[test]
fn joins_mid_session_and_keeps_camera_separate_from_driver() {
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    let mut projection = Projection::new(["Speed", "RPM"]);
    assert!(projection.session(SESSION));
    let mut frame = SourceFrame::default();
    frame.session.session_num = Some(3);
    frame.session.player_car_idx = Some(2);
    frame.car_dynamics.speed = 21.5;
    let context = Context {
        camera: Some(4),
        driving: true,
        ..Default::default()
    };
    projection.apply(&mut live, &frame, context, Duration::ZERO);
    let player = live.roles().controlled.unwrap();
    assert_eq!(live.roles().user_entry, Some(player));
    assert_ne!(player, live.roles().observed.unwrap());
    assert_eq!(
        live.roster()[&player].driver,
        Some(Driver(live.session(), 31))
    );
    let data = live.data(player).unwrap();
    assert_eq!(data.speed.value().unwrap().get(), 21.5);
    assert_eq!(data.fuel.support, Support::Unsupported);
}

#[test]
fn leaving_the_car_withdraws_samples_and_revokes_commands() {
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    let mut projection = Projection::new(["Speed"]);
    assert!(projection.session(SESSION));
    let mut frame = SourceFrame::default();
    frame.session.player_car_idx = Some(2);
    let mut context = Context {
        driving: true,
        camera: Some(4),
        ..Default::default()
    };
    projection.apply(&mut live, &frame, context, Duration::ZERO);
    let entry = live.roles().controlled.unwrap();
    let command = live.target().unwrap();
    context.driving = false;
    projection.apply(&mut live, &frame, context, Duration::from_secs(1));
    assert!(live.roles().controlled.is_none());
    assert!(live.data(entry).unwrap().speed.value().is_none());
    assert!(!live.dispatch(command, |_| panic!("left the car")));
    assert!(projection.session(&SESSION.replace("IsSpectator: 0}", "IsSpectator: 1}")));
    projection.apply(&mut live, &frame, context, Duration::from_secs(2));
    assert!(live.roles().user_entry.is_none());
    assert!(live.roster().is_empty());
}

#[test]
fn car_replacement_replay_rewind_and_session_change_isolate_targets() {
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    let mut projection = Projection::new(["Speed"]);
    assert!(projection.session(SESSION));
    let mut frame = SourceFrame::default();
    frame.session.player_car_idx = Some(2);
    let mut context = Context {
        driving: true,
        camera: Some(4),
        ..Default::default()
    };
    projection.apply(&mut live, &frame, context, Duration::ZERO);
    let old = live.roles().controlled.unwrap();
    let command = live.target().unwrap();
    assert!(projection.session(&SESSION.replace("CarID: 9", "CarID: 12")));
    projection.apply(&mut live, &frame, context, Duration::from_secs(1));
    assert_ne!(live.roles().controlled.unwrap(), old);
    assert!(live.data(old).is_none());
    assert!(!live.dispatch(command, |_| panic!("reused slot")));
    let active = live.target().unwrap();
    context.replay = true;
    context.replay_time = Some(Duration::from_secs(5));
    projection.apply(&mut live, &frame, context, Duration::from_secs(2));
    assert!(live.roles().controlled.is_none());
    assert!(live.roles().observed.is_some());
    assert!(!live.dispatch(active, |_| panic!("replay")));
    let replay = live.session();
    context.replay_time = Some(Duration::from_secs(1));
    projection.apply(&mut live, &frame, context, Duration::from_secs(3));
    assert_ne!(live.session(), replay);
    context.replay = false;
    projection.apply(&mut live, &frame, context, Duration::from_secs(4));
    let resumed = live.session();
    frame.session.session_num = Some(1);
    projection.apply(&mut live, &frame, context, Duration::from_secs(5));
    assert_ne!(live.session(), resumed);
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Closed)]);
    assert!(live.roster().is_empty());
    assert!(live.target().is_none());
}

#[test]
fn team_driver_change_preserves_the_entry_but_revokes_the_previous_order() {
    let mut live = Live::default();
    live.scan(Mode::Auto, &[(Game::IRacing, Presence::Ready)]);
    let mut projection = Projection::new(["Speed"]);
    assert!(!projection.session("{}"));
    let team = format!(
        "WeekendInfo: {{TeamRacing: 1}}\n{}",
        SESSION.replace("UserID: 31", "UserID: 31, TeamID: 87")
    );
    assert!(projection.session(&team));
    let mut frame = SourceFrame::default();
    frame.session.player_car_idx = Some(2);
    let context = Context {
        driving: true,
        ..Default::default()
    };
    projection.apply(&mut live, &frame, context, Duration::ZERO);
    let entry = live.roles().controlled.unwrap();
    let command = live.target().unwrap();
    assert!(projection.session(&team.replace("UserID: 31", "UserID: 45")));
    projection.apply(&mut live, &frame, context, Duration::from_secs(1));
    assert_eq!(live.roles().controlled, Some(entry));
    assert_eq!(
        live.roster()[&entry].driver,
        Some(Driver(live.session(), 45))
    );
    assert!(!live.dispatch(command, |_| panic!("previous driver")));
}
