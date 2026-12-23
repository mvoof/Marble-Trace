#![cfg(feature = "dev")]

use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use flate2::read::MultiGzDecoder;
use mt_source::replay::ReplaySource;
use mt_source::tape::{TapeReader, TapeRecord};
use mt_source::{SessionParsers, SourceReadResult, TelemetrySource};
use serde_json::to_vec;
use serde_yaml_ng::Value;

#[test]
#[ignore = "set MT_TEST_TAPE to a local v1 recording with session data"]
fn legacy_tape_repeats_and_seeks_without_game_actions() {
    let path = PathBuf::from(env::var_os("MT_TEST_TAPE").expect("set MT_TEST_TAPE"));
    let mut first = TapeReader::open(&path).unwrap();
    let mut second = TapeReader::open(&path).unwrap();
    let mut lines = BufReader::new(MultiGzDecoder::new(File::open(&path).unwrap())).lines();
    lines.next().unwrap().unwrap();

    let mut session = None;
    let mut target = None;
    let mut expected_session = None;
    for line in lines {
        line.unwrap();
        let record = first.next_record().expect("missing record");
        let repeated = second.next_record().expect("missing repeated record");
        assert!(to_vec(&record).unwrap() == to_vec(&repeated).unwrap());

        match record {
            TapeRecord::Session { yaml } => session = Some(yaml),
            TapeRecord::Frame { at_ms, frame } => {
                if target.is_none() && at_ms > 0 && session.is_some() {
                    target = Some((at_ms, frame));
                } else if target.is_some() && expected_session.is_none() {
                    // Session records following a frame belong to that same tick.
                    expected_session = session.take();
                }
            }
        }
    }
    assert!(first.next_record().is_none());
    assert!(second.next_record().is_none());

    let (offset, expected) = target.expect("need a frame after session data");
    let mut replay = ReplaySource::open(&path, offset, |_| SessionParsers {
        session: |_| None,
        tree: |_| Value::Null,
    })
    .unwrap();
    assert!(replay.pit_commander().is_none());
    let SourceReadResult::Frame(actual) = replay.read_frame(0) else {
        panic!("expected an immediate frame after seek");
    };
    assert!(to_vec(&actual).unwrap() == to_vec(&expected).unwrap());
    assert!(replay.poll_session() == expected_session.or(session));
    assert!(replay.pit_commander().is_none());
}
