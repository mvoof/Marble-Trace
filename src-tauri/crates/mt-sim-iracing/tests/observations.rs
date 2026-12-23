#![cfg(feature = "dev")]
use mt_model::sim::cars::SpotterState;
use mt_model::sim::live::Support;
use mt_sim_iracing::observations::*;
use std::str;

const SCENE: &[u8] = include_bytes!("traffic.jsonl");

#[test]
fn replay_rebuilds_partial_state_in_file_order() {
    let run = |start| {
        let mut frames = Vec::new();
        replay(SCENE, start, |event, state| {
            frames.push((
                event.at_us,
                state.dynamics.speed.value().map(|speed| speed.get()),
                state.position.clone(),
                state.pit,
            ));
        })
        .unwrap();
        frames
    };
    let expected = vec![
        (0, Some(12.), Some(vec![2, 1]), Some(false)),
        (10000, Some(12.), Some(vec![2, 1]), Some(true)),
        (10000, None, Some(vec![2, 1]), Some(true)),
        (20000, Some(0.), None, None),
    ];
    assert_eq!(run(0), expected);
    assert_eq!(run(10000), expected[1..]);
    assert_eq!(run(0), expected);
}

#[test]
fn recording_round_trips_and_rejects_incomplete_or_unknown_streams() {
    let mut writer = Recorder::start(Vec::new(), Source::Synthetic).unwrap();
    replay(SCENE, 0, |event, _| writer.push(event.clone()).unwrap()).unwrap();
    let bytes = writer.finish().unwrap();
    let mut count = 0;
    assert_eq!(
        replay(&bytes[..], 0, |_, _| count += 1).unwrap(),
        Source::Synthetic
    );
    assert_eq!(count, 4);
    let text = String::from_utf8(bytes).unwrap();
    for broken in [
        text.replace("\"version\":1", "\"version\":2"),
        text[..text.rfind('{').unwrap()].to_owned(),
        text[..text.len() - 4].to_owned(),
    ] {
        assert!(replay(broken.as_bytes(), 0, |_, _| {}).is_err());
    }
}

#[test]
fn traffic_inputs_cover_map_graph_radar_and_service() {
    let mut samples = Vec::new();
    replay(SCENE, 0, |_, state| {
        samples.push((
            state.lap_fraction.clone(),
            state.dynamics.throttle.value().map(|value| value.get()),
            state.dynamics.fuel.value().map(|value| value.get()),
            state.spotter,
        ));
    })
    .unwrap();
    let cars = Some(vec![Some(0.99), Some(0.01)]);
    assert_eq!(
        samples,
        vec![
            (
                cars.clone(),
                Some(0.5),
                Some(20.),
                Some(SpotterState::CarLeft)
            ),
            (
                cars.clone(),
                Some(0.),
                Some(20.),
                Some(SpotterState::CarLeftRight)
            ),
            (cars, Some(0.), Some(21.), Some(SpotterState::CarLeftRight)),
            (None, None, None, None)
        ]
    );
}

#[test]
fn rewind_requires_a_snapshot_and_clears_future_values() {
    let scene = str::from_utf8(SCENE)
        .unwrap()
        .replace("\"session\":2", "\"session\":1");
    let patch = scene.replace(
        "\"kind\":\"Snapshot\",\"fields\":[{\"Speed\":0}]",
        "\"kind\":\"Patch\",\"fields\":[{\"Speed\":0}]",
    );
    assert!(replay(patch.as_bytes(), 0, |_, _| {}).is_err());
    let mut visited = false;
    replay(scene.as_bytes(), 20000, |_, state| {
        visited = true;
        assert!(state.dynamics.fuel.value().is_none());
    })
    .unwrap();
    assert!(visited);
}

#[test]
fn snapshot_distinguishes_undeclared_from_missing() {
    replay(SCENE, 10000, |event, state| {
        assert_eq!(state.dynamics.engine_speed.support, Support::Unsupported);
        if event.tick == Some(3) {
            assert_eq!(state.dynamics.speed.support, Support::Supported);
            assert!(state.dynamics.speed.value().is_none());
        }
    })
    .unwrap();
}
