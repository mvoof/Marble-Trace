use mt_app::telemetry::{ConnectionStatus, Telemetry};
use mt_telemetry::{native::Demand, settings::TelemetrySettings};
use std::{env::var_os, thread::sleep, time::Duration};

#[test]
fn owner_accepts_subscriptions_and_rejects_bad_settings_before_shutdown() {
    let owner = Telemetry::start().unwrap();
    let _screen = owner
        .subscribe(Demand::default())
        .unwrap()
        .blocking_recv()
        .unwrap();
    let settings = TelemetrySettings {
        car_length_m: 4.,
        overlay_update_hz: 0,
        pit_warning_laps: 1.,
        fuel_avg_window: 1,
        fuel_count_yellow_laps: false,
    };
    assert!(owner
        .configure(settings)
        .unwrap()
        .blocking_recv()
        .unwrap()
        .is_err());
    owner.shutdown().unwrap();
}

#[test]
#[ignore = "measure offline waits with MARBLE_TRACE_REPLAY set to exclude the live SDK"]
fn offline_waits_and_control_burst() {
    assert!(var_os("MARBLE_TRACE_REPLAY").is_some());
    let owner = Telemetry::start().unwrap();
    let status = owner.status();
    assert_eq!(*status.borrow(), ConnectionStatus::Idle);
    let mut replies = Vec::new();
    for _ in 0..32 {
        replies.push(owner.subscribe(Demand::default()).unwrap());
    }
    for reply in replies {
        drop(reply.blocking_recv().unwrap());
    }
    sleep(Duration::from_millis(2100));
    assert!(!status.has_changed().unwrap());
    let report = owner.shutdown().unwrap();
    assert_eq!(report.requests, 32);
    assert_eq!(report.reads, 0);
    assert!(report.retry_timeouts >= 2);
    println!("{report:?}");
}
