use mt_app::telemetry::Telemetry;
use mt_telemetry::{native::Demand, settings::TelemetrySettings};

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
