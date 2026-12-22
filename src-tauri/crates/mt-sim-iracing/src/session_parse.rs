/// Project-owned normalized session model, built from the raw iRacing
/// session YAML (`kerb` `session_yaml()`). Contains only the fields actually
/// consumed by computations and the frontend — not a mirror of iRacing's
/// full YAML schema.
///
/// Emitted to the frontend as `sim://session` (camelCase via serde).
use std::collections::HashMap;

use serde::Deserialize;

use super::car_classes::{apply_class_badges, normalize_class_color};
use super::radio::{parse_radio_info, RawRadioInfo};
use super::weather::parse_weather_forecast;
use mt_model::sim::session::{
    CarEntry, QualifyResultEntry, ResultPosition, SectorEntry, SessionEntry, SessionSnapshot,
    SessionType, TireCompoundEntry,
};
use mt_source::ParsedSession;

/// The session context of one `SessionInfo.Sessions[]` entry, by its
/// `SessionType` alone — the same value the widgets show. Heats and
/// consolations arrive as `Race`, told apart only by `SessionSubType`.
fn session_context(session_type: &str) -> SessionType {
    match session_type {
        "Practice" | "Lone Practice" | "Open Practice" | "Warmup" | "Testing"
        | "Offline Testing" => SessionType::Practice,
        "Qualify" | "Lone Qualify" | "Open Qualify" | "Time Trial" => SessionType::Qualify,
        "Race" | "Heat" | "Consolation" => SessionType::Race,
        _ => SessionType::Unknown,
    }
}

/// iRacing emits these user-controlled text fields unquoted, so names like
/// `? ?` or values containing `: ` break YAML parsing. Only these keys are
/// sanitized — everything else in the document is machine-generated.
const FREE_TEXT_YAML_KEYS: [&str; 5] = [
    "UserName",
    "AbbrevName",
    "Initials",
    "TeamName",
    "DriverSetupName",
];

/// Checks if a character is allowed in YAML according to the YAML 1.2 specification:
/// `#x9 | #xA | #xD | [#x20-#x7E] | #x85 | [#xA0-#xD7FF] | [#xE000-#xFFFD] | [#x10000-#x10FFFF]`
fn is_allowed_yaml_char(c: char) -> bool {
    let val = c as u32;
    val == 0x9
        || val == 0xA
        || val == 0xD
        || (0x20..=0x7E).contains(&val)
        || val == 0x85
        || (0xA0..=0xD7FF).contains(&val)
        || (0xE000..=0xFFFD).contains(&val)
        || (0x10000..=0x10FFFF).contains(&val)
}

/// Quote the values of free-text keys so arbitrary driver/team names cannot
/// break the YAML document structure.
pub(crate) fn sanitize_session_yaml(yaml: &str) -> String {
    let cleaned: String = yaml.chars().filter(|&c| is_allowed_yaml_char(c)).collect();
    let mut sanitized = String::with_capacity(cleaned.len() + 256);

    for line in cleaned.lines() {
        let trimmed_start = line.trim_start();
        let key_part = trimmed_start.strip_prefix("- ").unwrap_or(trimmed_start);

        let needs_quoting = FREE_TEXT_YAML_KEYS.iter().any(|key| {
            key_part
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(": "))
        });

        if needs_quoting {
            if let Some(colon_pos) = line.find(": ") {
                let (prefix, value) = line.split_at(colon_pos + 2);
                let value = value.trim_end();

                if !value.is_empty() && !value.starts_with('\'') && !value.starts_with('"') {
                    sanitized.push_str(prefix);
                    sanitized.push('\'');
                    sanitized.push_str(&value.replace('\'', "''"));
                    sanitized.push('\'');
                    sanitized.push('\n');

                    continue;
                }
            }
        }

        sanitized.push_str(line);
        sanitized.push('\n');
    }

    sanitized
}

/// The session YAML as a generic tree, in the document's own key order, for
/// the inspector. Only the quoting `sanitize_session_yaml` adds to let it parse
/// at all; nothing is read into the project model. `Null` when it still does
/// not parse.
pub fn session_tree(yaml: &str) -> serde_yaml_ng::Value {
    serde_yaml_ng::from_str(&sanitize_session_yaml(yaml)).unwrap_or_else(|e| {
        tracing::warn!("Session YAML does not parse as a tree: {e}");

        serde_yaml_ng::Value::Null
    })
}

/// Parse the raw iRacing session YAML into the project model.
/// Returns `None` only if the YAML does not parse at all.
pub fn parse_session(yaml: &str) -> Option<ParsedSession> {
    parse_with_ids(yaml).map(|(parsed, _)| parsed)
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Identity {
    pub driver: Option<u64>,
    pub team: Option<u64>,
}

pub(crate) fn parse_with_ids(yaml: &str) -> Option<(ParsedSession, HashMap<i32, Identity>)> {
    let yaml = sanitize_session_yaml(yaml);

    let raw: RawSession = match serde_yaml_ng::from_str(&yaml) {
        Ok(raw) => raw,
        Err(e) => {
            tracing::warn!("Session YAML parse error: {e}");

            return None;
        }
    };

    let weekend = raw.weekend_info.unwrap_or_default();
    let session_info = raw.session_info.unwrap_or_default();
    let driver_info = raw.driver_info.unwrap_or_default();

    let identities = driver_info
        .drivers
        .iter()
        .flatten()
        .filter_map(|car| {
            let positive =
                |value: &serde_yaml_ng::Value| value.as_u64().filter(|number| *number > 0);
            Some((
                car.car_idx?,
                Identity {
                    driver: positive(&car.user_id),
                    team: positive(&car.team_id),
                },
            ))
        })
        .collect();
    let weather_forecast = parse_weather_forecast(&weekend.extra);
    let weekend_options = weekend.weekend_options;

    let sessions = session_info
        .sessions
        .unwrap_or_default()
        .into_iter()
        .map(|raw_session| {
            let raw_label = raw_session.session_type.unwrap_or_default();
            SessionEntry {
                session_type: session_context(&raw_label),
                session_type_label: raw_label,
                track_rubber_state: raw_session.session_track_rubber_state,
                session_laps: raw_session.session_laps.unwrap_or_default(),
                results_positions: raw_session
                    .results_positions
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|raw_pos| {
                        Some(ResultPosition {
                            car_idx: raw_pos.car_idx?,
                            // `Position` is 1-indexed in the session YAML but
                            // `ClassPosition` is 0-indexed. Both leave here
                            // 1-indexed so nothing downstream has to know that.
                            position: raw_pos.position?,
                            class_position: raw_pos.class_position.map(|pos| pos + 1),
                            lap: raw_pos.lap,
                            time: raw_pos.time.filter(|t| t.is_finite()),
                            fastest_time: raw_pos
                                .fastest_time
                                .filter(|t| t.is_finite() && *t > 0.0),
                            last_time: raw_pos.last_time.filter(|t| t.is_finite() && *t > 0.0),
                            laps_complete: raw_pos.laps_complete,
                            reason_out_id: raw_pos.reason_out_id,
                        })
                    })
                    .collect(),
            }
        })
        .collect();

    // Two independent markers for the same car, because neither is reliable on
    // its own: `CarIsPaceCar` is missing from the driver entry in some session
    // types, while `PaceCarIdx` is absent whenever the session runs without one.
    // A car named by either is the pace car. `-1` is the sim's own marker for
    // "no pace car in this session", so it is filtered out rather than matched
    // against a car index.
    let pace_car_idx = driver_info.pace_car_idx.filter(|idx| *idx >= 0);

    let mut cars: Vec<CarEntry> = driver_info
        .drivers
        .unwrap_or_default()
        .into_iter()
        .filter_map(|raw_driver| {
            Some(CarEntry {
                car_idx: raw_driver.car_idx?,
                user_name: raw_driver.user_name.unwrap_or_default(),
                team_name: raw_driver.team_name.unwrap_or_default().trim().to_string(),
                car_number: raw_driver.car_number.unwrap_or_default(),
                car_id: raw_driver.car_id.unwrap_or(-1),
                car_class_id: raw_driver.car_class_id.unwrap_or(-1),
                car_class_short_name: raw_driver
                    .car_class_short_name
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
                car_class_color: normalize_class_color(
                    raw_driver.car_class_color.as_deref().unwrap_or_default(),
                ),
                car_screen_name: raw_driver.car_screen_name.unwrap_or_default(),
                car_screen_name_short: raw_driver.car_screen_name_short.unwrap_or_default(),
                flair_id: raw_driver.flair_id.unwrap_or(0),
                i_rating: raw_driver.i_rating.unwrap_or(0),
                lic_string: raw_driver.lic_string.unwrap_or_default(),
                lic_color: raw_driver.lic_color.unwrap_or_default(),
                lic_level: raw_driver.lic_level.filter(|level| *level > 0),
                lic_sub_level: raw_driver.lic_sub_level.filter(|sub_level| *sub_level >= 0),
                incident_count: raw_driver.cur_driver_incident_count.unwrap_or(0),
                is_pace_car: raw_driver.car_is_pace_car == Some(1)
                    || (pace_car_idx.is_some() && raw_driver.car_idx == pace_car_idx),
                is_ai: raw_driver.car_is_ai == Some(1),
                is_spectator: raw_driver.is_spectator == Some(1),
                car_class_est_lap_time: raw_driver
                    .car_class_est_lap_time
                    .filter(|t| t.is_finite())
                    .unwrap_or(0.0) as f32,
            })
        })
        .collect();

    apply_class_badges(&mut cars);

    let driver_tires = driver_info
        .driver_tires
        .unwrap_or_default()
        .into_iter()
        .filter_map(|raw_tire| {
            Some(TireCompoundEntry {
                tire_index: raw_tire.tire_index?,
                tire_compound_type: raw_tire.tire_compound_type.unwrap_or_default(),
            })
        })
        .collect();

    let sectors = raw
        .split_time_info
        .unwrap_or_default()
        .sectors
        .unwrap_or_default()
        .into_iter()
        .filter_map(|raw_sector| {
            Some(SectorEntry {
                sector_num: raw_sector.sector_num?,
                sector_start_pct: raw_sector.sector_start_pct?,
            })
        })
        .collect();

    let qualify_results = raw
        .qualify_results_info
        .unwrap_or_default()
        .results
        .unwrap_or_default()
        .into_iter()
        .filter_map(|raw_result| {
            Some(QualifyResultEntry {
                car_idx: raw_result.car_idx?,
                // QualifyResultsInfo counts both from zero, unlike
                // ResultsPositions. Normalised to 1-indexed here.
                position: raw_result.position? + 1,
                class_position: raw_result.class_position.map(|pos| pos + 1),
                // The sim writes a placeholder time for a car that never set one.
                fastest_time: raw_result
                    .fastest_time
                    .filter(|time| time.is_finite() && *time > 0.0),
                fastest_lap: raw_result.fastest_lap.filter(|lap| *lap >= 0),
            })
        })
        .collect();

    let radio = parse_radio_info(raw.radio_info);

    let snapshot = SessionSnapshot {
        track_id: weekend.track_id.unwrap_or(-1),
        track_name: weekend.track_name.unwrap_or_default(),
        track_display_name: weekend.track_display_name.unwrap_or_default(),
        track_config_name: weekend.track_config_name.unwrap_or_default(),
        driver_pit_trk_pct: driver_info.driver_pit_trk_pct,
        track_length_m: parse_track_length(&weekend.track_length.unwrap_or_default()),
        track_pit_speed_limit: weekend.track_pit_speed_limit.unwrap_or_default(),
        track_weather_type: weekend.track_weather_type.unwrap_or_default(),
        track_air_temp: weekend.track_air_temp.unwrap_or_default(),
        track_surface_temp: weekend.track_surface_temp.unwrap_or_default(),
        track_wind_vel: weekend.track_wind_vel.unwrap_or_default(),
        track_wind_dir: weekend.track_wind_dir.unwrap_or_default(),
        track_relative_humidity: weekend.track_relative_humidity.unwrap_or_default(),
        weekend_date: weekend_options
            .as_ref()
            .and_then(|options| options.date.clone())
            .unwrap_or_default(),
        incident_limit: parse_incident_count(
            weekend_options
                .as_ref()
                .and_then(|options| options.incident_limit.as_ref()),
        ),
        incident_penalty_initial: parse_incident_count(
            weekend_options
                .as_ref()
                .and_then(|options| options.incident_warning_initial_limit.as_ref()),
        ),
        incident_penalty_subsequent: parse_incident_count(
            weekend_options
                .as_ref()
                .and_then(|options| options.incident_warning_subsequent_limit.as_ref()),
        ),
        track_num_turns: weekend.track_num_turns.filter(|turns| *turns > 0),
        team_racing: weekend.team_racing.unwrap_or(0) != 0,
        league_id: weekend.league_id.filter(|league| *league > 0),
        is_official: weekend.official == Some(1) && weekend.unofficial != Some(1),
        event_type: weekend.event_type.unwrap_or_default(),
        sub_session_id: weekend.sub_session_id.filter(|id| *id > 0),
        current_session_num: session_info.current_session_num.unwrap_or(0),
        sessions,
        player_car_idx: driver_info.driver_car_idx.unwrap_or(-1),
        fuel_capacity_ltr: allowed_fuel_capacity(
            driver_info.driver_car_fuel_max_ltr,
            driver_info.driver_car_max_fuel_pct,
        ),
        driver_car_red_line: driver_info.driver_car_red_line.filter(|v| v.is_finite()),
        driver_car_sl_shift_rpm: driver_info
            .driver_car_sl_shift_rpm
            .filter(|v| v.is_finite()),
        driver_car_sl_blink_rpm: driver_info
            .driver_car_sl_blink_rpm
            .filter(|v| v.is_finite()),
        cars,
        driver_tires,
        sectors,
        qualify_results,
        radio_frequencies: radio.frequencies,
        player_radio: radio.player_radio,
    };

    Some((
        ParsedSession {
            snapshot,
            weather_forecast,
        },
        identities,
    ))
}

// ---------------------------------------------------------------------------
// Raw deserialization mirrors of the iRacing YAML sections we consume.
// Every field is Option so a missing/odd section never fails the whole parse.
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawSession {
    weekend_info: Option<RawWeekendInfo>,
    session_info: Option<RawSessionInfo>,
    driver_info: Option<RawDriverInfo>,
    split_time_info: Option<RawSplitTimeInfo>,
    qualify_results_info: Option<RawQualifyResultsInfo>,
    radio_info: Option<RawRadioInfo>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawWeekendInfo {
    #[serde(rename = "TrackID")]
    track_id: Option<i32>,
    track_name: Option<String>,
    track_display_name: Option<String>,
    track_config_name: Option<String>,
    track_length: Option<String>,
    track_pit_speed_limit: Option<String>,
    track_weather_type: Option<String>,
    track_air_temp: Option<String>,
    track_surface_temp: Option<String>,
    track_wind_vel: Option<String>,
    track_wind_dir: Option<String>,
    track_relative_humidity: Option<String>,
    track_num_turns: Option<i32>,
    team_racing: Option<i32>,
    #[serde(rename = "LeagueID")]
    league_id: Option<i32>,
    official: Option<i32>,
    unofficial: Option<i32>,
    event_type: Option<String>,
    #[serde(rename = "SubSessionID")]
    sub_session_id: Option<i32>,
    weekend_options: Option<RawWeekendOptions>,
    /// Unmodeled WeekendInfo keys — the weather forecast lives here
    /// (WeatherForecastList / WeatherForecast, format varies by build).
    #[serde(flatten)]
    extra: HashMap<String, serde_yaml_ng::Value>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawWeekendOptions {
    date: Option<String>,
    /// Either a plain count or the literal "unlimited", so the raw node is kept
    /// and narrowed in `parse_incident_count`. Same for the two penalty steps.
    incident_limit: Option<serde_yaml_ng::Value>,
    incident_warning_initial_limit: Option<serde_yaml_ng::Value>,
    incident_warning_subsequent_limit: Option<serde_yaml_ng::Value>,
}

/// `IncidentLimit` and the `IncidentWarning*Limit` penalty steps are a number
/// when the session sets them and the string "unlimited" (or 0) otherwise.
/// Anything unrecognised is treated as not set.
fn parse_incident_count(raw: Option<&serde_yaml_ng::Value>) -> Option<i32> {
    let value = raw?;

    if let Some(number) = value.as_i64() {
        return i32::try_from(number).ok().filter(|limit| *limit > 0);
    }

    value
        .as_str()?
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|limit| *limit > 0)
}

/// `DriverCarFuelMaxLtr` is the physical tank; `DriverCarMaxFuelPct` is the
/// share of it the series lets the car fill (0.6 for an 83 L tank capped at
/// 50 L). A missing or nonsensical fraction means no restriction.
fn allowed_fuel_capacity(tank_ltr: Option<f32>, max_fuel_pct: Option<f32>) -> Option<f32> {
    let tank = tank_ltr.filter(|value| value.is_finite())?;
    let fraction = max_fuel_pct
        .filter(|value| value.is_finite() && *value > 0.0 && *value <= 1.0)
        .unwrap_or(1.0);

    Some(tank * fraction)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawSessionInfo {
    current_session_num: Option<i32>,
    sessions: Option<Vec<RawSessionEntry>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawSessionEntry {
    session_type: Option<String>,
    session_track_rubber_state: Option<String>,
    session_laps: Option<String>,
    results_positions: Option<Vec<RawResultPosition>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawResultPosition {
    car_idx: Option<i32>,
    position: Option<i32>,
    class_position: Option<i32>,
    lap: Option<i32>,
    time: Option<f32>,
    fastest_time: Option<f32>,
    last_time: Option<f32>,
    laps_complete: Option<i32>,
    reason_out_id: Option<i32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawDriverInfo {
    driver_car_idx: Option<i32>,
    driver_car_fuel_max_ltr: Option<f32>,
    driver_car_max_fuel_pct: Option<f32>,
    driver_car_red_line: Option<f32>,
    #[serde(rename = "DriverCarSLShiftRPM")]
    driver_car_sl_shift_rpm: Option<f32>,
    #[serde(rename = "DriverCarSLBlinkRPM")]
    driver_car_sl_blink_rpm: Option<f32>,
    #[serde(rename = "DriverPitTrkPct")]
    driver_pit_trk_pct: Option<f32>,
    pace_car_idx: Option<i32>,
    drivers: Option<Vec<RawDriver>>,
    driver_tires: Option<Vec<RawDriverTire>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawDriver {
    #[serde(default, rename = "UserID")]
    user_id: serde_yaml_ng::Value,
    #[serde(default, rename = "TeamID")]
    team_id: serde_yaml_ng::Value,
    car_idx: Option<i32>,
    user_name: Option<String>,
    team_name: Option<String>,
    car_number: Option<String>,
    #[serde(rename = "CarID")]
    car_id: Option<i32>,
    #[serde(rename = "CarClassID")]
    car_class_id: Option<i32>,
    car_class_short_name: Option<String>,
    car_class_color: Option<String>,
    car_screen_name: Option<String>,
    car_screen_name_short: Option<String>,
    #[serde(rename = "FlairID")]
    flair_id: Option<i32>,
    #[serde(rename = "IRating")]
    i_rating: Option<i32>,
    lic_string: Option<String>,
    lic_color: Option<String>,
    lic_level: Option<i32>,
    lic_sub_level: Option<i32>,
    cur_driver_incident_count: Option<i32>,
    car_is_pace_car: Option<i32>,
    #[serde(rename = "CarIsAI")]
    car_is_ai: Option<i32>,
    is_spectator: Option<i32>,
    car_class_est_lap_time: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawDriverTire {
    tire_index: Option<i32>,
    tire_compound_type: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawSplitTimeInfo {
    sectors: Option<Vec<RawSector>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawSector {
    sector_num: Option<i32>,
    sector_start_pct: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawQualifyResultsInfo {
    results: Option<Vec<RawQualifyResult>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct RawQualifyResult {
    car_idx: Option<i32>,
    position: Option<i32>,
    class_position: Option<i32>,
    fastest_time: Option<f32>,
    fastest_lap: Option<i32>,
}

/// Reads `WeekendInfo.TrackLength` ("3.70 km", "2.24 mi") as metres, `0.0`
/// when it does not parse.
fn parse_track_length(s: &str) -> f32 {
    let s = s.trim().to_lowercase();
    let s = s.as_str();

    if let Some(km_idx) = s.find("km") {
        let num_str = s[..km_idx].trim();

        return num_str.parse::<f32>().unwrap_or(0.0) * 1000.0;
    }

    if let Some(mi_idx) = s.find("mi") {
        let num_str = s[..mi_idx].trim();

        return num_str.parse::<f32>().unwrap_or(0.0) * 1609.34;
    }

    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_YAML: &str = r#"
WeekendInfo:
 TrackDisplayName: Okayama International Circuit
 TrackLength: 3.70 km
 TrackPitSpeedLimit: 56.33 kph
 TrackWeatherType: Static
 TrackAirTemp: 25.55 C
 TrackSurfaceTemp: 39.75 C
 TrackWindVel: 0.89 m/s
 TrackWindDir: 0.00 rad
 TrackRelativeHumidity: 45 %
 TrackNumTurns: 13
 TeamRacing: 1
 LeagueID: 0
 EventType: Race
 SubSessionID: 89241518
 WeekendOptions:
  Date: 2025-05-21
  IncidentLimit: 17
  IncidentWarningInitialLimit: 8
  IncidentWarningSubsequentLimit: 4
SessionInfo:
 CurrentSessionNum: 1
 Sessions:
 - SessionNum: 0
   SessionType: Practice
   SessionLaps: unlimited
 - SessionNum: 1
   SessionType: Race
   SessionTrackRubberState: moderate usage
   SessionLaps: 20
   ResultsPositions:
   - Position: 1
     CarIdx: 7
     ClassPosition: 0
     Lap: 5
     Time: 83.123
   - Position: 2
     CarIdx: 3
     ClassPosition: 1
     Lap: 5
     Time: 84.456
DriverInfo:
 DriverCarIdx: 3
 DriverCarFuelMaxLtr: 45.500
 DriverCarMaxFuelPct: 0.600
 DriverCarRedLine: 7200.00
 DriverCarSLShiftRPM: 6900.00
 DriverCarSLBlinkRPM: 7100.00
 DriverTires:
 - TireIndex: 0
   TireCompoundType: "Hard"
 Drivers:
 - CarIdx: 3
   UserName: Test Driver
   CarNumber: "11"
   CarID: 67
   CarClassID: 4011
   CarClassShortName: MX5
   CarClassColor: 0xffda59
   CarScreenName: Mazda MX-5
   CarScreenNameShort: MX-5
   IRating: 2350
   LicLevel: 19
   LicSubLevel: 351
   LicString: A 3.51
   LicColor: 0x0153db
   CurDriverIncidentCount: 2
   CarIsPaceCar: 0
   CarIsAI: 0
   FlairID: 203
   IsSpectator: 0
   CarClassEstLapTime: 99.1
 - CarIdx: 5
   UserName: AI Driver
   CarIsAI: 1
 - CarIdx: 0
   UserName: Pace Car
   CarIsPaceCar: 1
SplitTimeInfo:
 Sectors:
 - SectorNum: 0
   SectorStartPct: 0.000000
 - SectorNum: 1
   SectorStartPct: 0.493951
QualifyResultsInfo:
 Results:
 - Position: 0
   ClassPosition: 0
   CarIdx: 3
   FastestLap: 4
   FastestTime: 88.5432
 - Position: 1
   ClassPosition: 1
   CarIdx: 7
   FastestLap: -1
   FastestTime: -1.0000
"#;

    #[test]
    fn reads_official_status_for_rating_without_exporting_it() {
        let ranked = SAMPLE_YAML.replace("WeekendInfo:", "WeekendInfo:\n Official: 1");
        let unranked =
            SAMPLE_YAML.replace("WeekendInfo:", "WeekendInfo:\n Official: 1\n Unofficial: 1");

        let snapshot = parse_session(&ranked).unwrap().snapshot;
        assert!(snapshot.is_official);
        assert!(!parse_session(&unranked).unwrap().snapshot.is_official);
        assert!(!parse_session(SAMPLE_YAML).unwrap().snapshot.is_official);
        assert!(serde_json::to_value(snapshot)
            .unwrap()
            .get("isOfficial")
            .is_none());
    }

    #[test]
    fn parses_all_consumed_sections() {
        let parsed = parse_session(SAMPLE_YAML).expect("sample YAML must parse");
        let snapshot = parsed.snapshot;

        assert_eq!(snapshot.track_display_name, "Okayama International Circuit");
        assert!((snapshot.track_length_m - 3700.0).abs() < 0.01);
        assert_eq!(snapshot.track_air_temp, "25.55 C");
        assert_eq!(snapshot.weekend_date, "2025-05-21");
        assert_eq!(snapshot.incident_limit, Some(17));
        assert_eq!(snapshot.incident_penalty_initial, Some(8));
        assert_eq!(snapshot.incident_penalty_subsequent, Some(4));
        assert_eq!(snapshot.track_num_turns, Some(13));
        assert!(snapshot.team_racing);
        assert_eq!(snapshot.league_id, None, "LeagueID 0 is no league");
        assert_eq!(snapshot.event_type, "Race");
        assert_eq!(snapshot.sub_session_id, Some(89_241_518));
        assert_eq!(snapshot.current_session_num, 1);
        assert_eq!(snapshot.sessions.len(), 2);
        assert_eq!(snapshot.sessions[0].session_laps, "unlimited");
        assert_eq!(snapshot.sessions[1].session_type, SessionType::Race);
        assert_eq!(snapshot.sessions[1].session_type_label, "Race");
        assert_eq!(snapshot.sessions[0].track_rubber_state, None);
        assert_eq!(
            snapshot.sessions[1].track_rubber_state.as_deref(),
            Some("moderate usage")
        );
        assert_eq!(snapshot.sessions[1].session_laps, "20");
        assert_eq!(snapshot.sessions[1].results_positions.len(), 2);
        assert_eq!(snapshot.sessions[1].results_positions[0].car_idx, 7);
        assert_eq!(snapshot.player_car_idx, 3);
        assert_eq!(snapshot.fuel_capacity_ltr, Some(45.5 * 0.6));
        assert_eq!(snapshot.driver_car_red_line, Some(7200.0));
        assert_eq!(snapshot.driver_car_sl_shift_rpm, Some(6900.0));
        assert_eq!(snapshot.driver_car_sl_blink_rpm, Some(7100.0));
        assert_eq!(snapshot.cars.len(), 3);

        let player = &snapshot.cars[0];
        assert_eq!(player.car_class_id, 4011);
        assert_eq!(player.car_id, 67);
        // The badge map wins over the sim's own class name.
        assert_eq!(player.car_class_short_name, "MX-5");
        assert_eq!(player.car_class_color, "#ffd259");
        assert_eq!(player.i_rating, 2350);
        assert_eq!(player.lic_level, Some(19));
        assert_eq!(player.lic_sub_level, Some(351));
        assert_eq!(
            snapshot.cars[1].lic_sub_level, None,
            "a rating the sim has not sent is unknown, not zero"
        );
        assert!(!player.is_pace_car);
        // An AI session publishes no `FlairID` at all, so the robot badge in the
        // country-flag column hangs on this flag alone.
        assert_eq!(player.flair_id, 203);
        assert!(!player.is_ai);
        assert_eq!(snapshot.cars[1].flair_id, 0);
        assert!(snapshot.cars[1].is_ai);
        assert!(snapshot.cars[2].is_pace_car);

        assert_eq!(snapshot.driver_tires[0].tire_compound_type, "Hard");
        assert_eq!(snapshot.sectors.len(), 2);
        assert!((snapshot.sectors[1].sector_start_pct - 0.493951).abs() < 1e-9);
        assert_eq!(snapshot.qualify_results.len(), 2);

        // The YAML says `Position: 0` / `ClassPosition: 0` for the pole sitter
        // and `1`/`1` for second; ResultsPositions counts its `Position` from
        // one and its `ClassPosition` from zero. Everything leaves the parser
        // 1-indexed.
        assert_eq!(snapshot.qualify_results[0].position, 1);
        assert_eq!(snapshot.qualify_results[0].class_position, Some(1));
        assert_eq!(snapshot.qualify_results[1].position, 2);
        assert_eq!(snapshot.qualify_results[1].class_position, Some(2));
        assert_eq!(snapshot.sessions[1].results_positions[0].position, 1);
        assert_eq!(
            snapshot.sessions[1].results_positions[0].class_position,
            Some(1)
        );
        assert_eq!(snapshot.sessions[1].results_positions[1].position, 2);
        assert_eq!(
            snapshot.sessions[1].results_positions[1].class_position,
            Some(2)
        );
        assert_eq!(snapshot.qualify_results[0].fastest_time, Some(88.5432));
        assert_eq!(snapshot.qualify_results[0].fastest_lap, Some(4));

        // A car that never set a time: the sim writes placeholders, not absent keys.
        assert_eq!(snapshot.qualify_results[1].fastest_time, None);
        assert_eq!(snapshot.qualify_results[1].fastest_lap, None);
    }

    #[test]
    fn sanitizes_unescaped_free_text_fields() {
        let yaml = "DriverInfo:\n DriverCarIdx: 5\n Drivers:\n - CarIdx: 5\n   UserName: ? ?\n   AbbrevName: ?, ?\n   Initials: ??\n   TeamName: O'Brien: Racing\n   CarNumber: \"6\"\n";
        let parsed = parse_session(yaml).expect("sanitized YAML must parse");

        assert_eq!(parsed.snapshot.cars.len(), 1);
        assert_eq!(parsed.snapshot.cars[0].user_name, "? ?");
        assert_eq!(parsed.snapshot.cars[0].team_name, "O'Brien: Racing");
    }

    #[test]
    fn sanitize_keeps_quoted_values_untouched() {
        let yaml = "Drivers:\n - UserName: \"Already Quoted\"\n";

        assert_eq!(sanitize_session_yaml(yaml), yaml);
    }

    // The inspector shows the document as the sim wrote it: its key order, and a
    // driver name that would break a plain parse.
    #[test]
    fn session_tree_keeps_document_order_and_parses_free_text() {
        let yaml = "WeekendInfo:\n TrackName: spa\n TrackID: 163\nDriverInfo:\n Drivers:\n - UserName: Max: The Fast\n";
        let tree = session_tree(yaml);
        let json = serde_json::to_string(&tree).expect("tree serializes");

        assert_eq!(
            json,
            r#"{"WeekendInfo":{"TrackName":"spa","TrackID":163},"DriverInfo":{"Drivers":[{"UserName":"Max: The Fast"}]}}"#
        );
    }

    #[test]
    fn session_tree_is_null_for_text_that_does_not_parse() {
        assert_eq!(session_tree("a: [unclosed\n"), serde_yaml_ng::Value::Null);
    }

    #[test]
    fn empty_yaml_yields_defaults() {
        let parsed = parse_session("---\n{}\n").expect("empty mapping must parse");

        assert_eq!(parsed.snapshot.cars.len(), 0);
        assert_eq!(parsed.snapshot.player_car_idx, -1);
        assert_eq!(parsed.snapshot.current_session_num, 0);
    }

    #[test]
    fn fuel_capacity_is_the_whole_tank_without_a_series_limit() {
        let yaml = "DriverInfo:
 DriverCarFuelMaxLtr: 83.333
";

        let parsed = parse_session(yaml).expect("yaml must parse");

        assert_eq!(parsed.snapshot.fuel_capacity_ltr, Some(83.333));
    }

    #[test]
    fn fuel_capacity_ignores_a_fraction_outside_zero_to_one() {
        assert_eq!(allowed_fuel_capacity(Some(80.0), Some(0.0)), Some(80.0));
        assert_eq!(allowed_fuel_capacity(Some(80.0), Some(1.5)), Some(80.0));
        assert_eq!(allowed_fuel_capacity(None, Some(0.6)), None);
    }

    #[test]
    fn unlimited_incident_limit_parses_as_none() {
        let yaml = "WeekendInfo:\n WeekendOptions:\n  IncidentLimit: unlimited\n";

        let parsed = parse_session(yaml).expect("yaml must parse");

        assert_eq!(parsed.snapshot.incident_limit, None);
    }

    #[test]
    fn quoted_incident_limit_parses_as_count() {
        let yaml = "WeekendInfo:\n WeekendOptions:\n  IncidentLimit: \"25\"\n";

        let parsed = parse_session(yaml).expect("yaml must parse");

        assert_eq!(parsed.snapshot.incident_limit, Some(25));
    }

    #[test]
    fn unset_incident_penalties_parse_as_none() {
        let yaml = "WeekendInfo:
 WeekendOptions:
  IncidentWarningInitialLimit: 0
  IncidentWarningSubsequentLimit: unlimited
";

        let parsed = parse_session(yaml).expect("yaml must parse");

        assert_eq!(parsed.snapshot.incident_penalty_initial, None);
        assert_eq!(parsed.snapshot.incident_penalty_subsequent, None);
    }

    #[test]
    fn filters_out_invalid_control_characters() {
        let yaml = "WeekendInfo:\n TrackDisplayName: Okayama\u{0007} International Circuit\n";

        let parsed =
            parse_session(yaml).expect("yaml must parse despite containing control character");

        assert_eq!(
            parsed.snapshot.track_display_name,
            "Okayama International Circuit"
        );
    }

    // A hosted or AI session can omit `CarIsPaceCar` from the driver entry, so
    // the header's `PaceCarIdx` is the only thing naming the car. Without it the
    // pace car reaches the widgets as an ordinary driver, which no per-widget
    // setting can hide.
    #[test]
    fn marks_the_pace_car_named_only_by_the_header() {
        let yaml = "DriverInfo:
 PaceCarIdx: 0
 DriverCarIdx: 3
 Drivers:
 - CarIdx: 0
   UserName: Pace Car
 - CarIdx: 3
   UserName: Test Driver
";
        let parsed = parse_session(yaml).expect("parses");

        assert!(parsed.snapshot.cars[0].is_pace_car);
        assert!(!parsed.snapshot.cars[1].is_pace_car);
    }

    #[test]
    fn brands_no_car_when_the_session_runs_without_a_pace_car() {
        let yaml = "DriverInfo:
 PaceCarIdx: -1
 DriverCarIdx: 0
 Drivers:
 - CarIdx: 0
   UserName: Test Driver
";
        let parsed = parse_session(yaml).expect("parses");

        assert!(!parsed.snapshot.cars[0].is_pace_car);
    }

    #[test]
    fn practice_kinds_land_in_practice() {
        for kind in [
            "Practice",
            "Lone Practice",
            "Open Practice",
            "Warmup",
            "Testing",
            "Offline Testing",
        ] {
            assert_eq!(session_context(kind), SessionType::Practice, "{kind}");
        }
    }

    #[test]
    fn qualify_kinds_land_in_qualify() {
        for kind in ["Qualify", "Lone Qualify", "Open Qualify", "Time Trial"] {
            assert_eq!(session_context(kind), SessionType::Qualify, "{kind}");
        }
    }

    #[test]
    fn race_kinds_land_in_race() {
        for kind in ["Race", "Heat", "Consolation"] {
            assert_eq!(session_context(kind), SessionType::Race, "{kind}");
        }
    }

    #[test]
    fn an_unrecognised_kind_stays_unknown() {
        assert_eq!(session_context("Drift Show"), SessionType::Unknown);
        assert_eq!(session_context(""), SessionType::Unknown);
    }

    #[test]
    fn a_lone_practice_named_time_trial_stays_practice() {
        let yaml = r#"
SessionInfo:
 Sessions:
 - SessionNum: 0
   SessionType: Lone Practice
   SessionName: TIME TRIAL
"#;
        let parsed = parse_session(yaml).expect("parses");

        assert_eq!(
            parsed.snapshot.sessions[0].session_type,
            SessionType::Practice
        );
        assert_eq!(
            parsed.snapshot.sessions[0].session_type_label,
            "Lone Practice"
        );
    }
}
