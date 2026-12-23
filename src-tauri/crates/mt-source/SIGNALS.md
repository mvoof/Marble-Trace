# Live signal map

The inventory below describes the Tauri reference at e255d6588. The four
entry signals in the native catalogue exercise the source boundary. All other
rows are migration inputs with unknown native support until mapped and tested.
The [iRacing adapter](../mt-sim-iracing/src/native.rs) was exercised on Windows
on 2026-12-22. No rounded bundle values enter this model.

### Reproduce the iRacing check

Join a session as a driver. From the workspace root, in a fresh PowerShell
without MARBLE_TRACE_REPLAY, run the following. The test creates a new
directory, records temporary pairs and removes them after each connection.

```powershell
$env:MARBLE_TRACE_OBSERVATIONS = Join-Path $env:TEMP ("mt-sdk-"+[guid]::NewGuid())
cargo test -p mt-sim-iracing --features dev --test live_sdk -- --ignored --nocapture
Remove-Item Env:MARBLE_TRACE_OBSERVATIONS
cargo test -p mt-sim-iracing -p mt-source --features dev
```

The same running game yielded 121 + 121 paired frames at 60.15 and 60.07 Hz,
337 declarations and 61 roster entries. The test drops and reopens the SDK
handle. It checks SessionTime (s), SessionNum, Speed (m/s), RPM (rev/min),
FuelLevel (L), Throttle (fraction despite the % label), CarIdxPosition (rank),
CarIdxLapDistPct (fraction including the raw absent sentinel), OnPitRoad
(boolean) and CarLeftRight (spotter enum). Both arrays had 72 slots.
This measures received frames, not independent channel rates. These results
apply to one configuration. Catalogue declarations remain unverified for
arbitrary vehicles. Other fields below have mapping and fixture coverage only.

| Data                                     | Source and verification                                                                                                                                                                                        |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| All tick groups below                    | [frame_map](../mt-sim-iracing/src/frame_map.rs) maps each SourceFrame member. Compare Native::variables with the SDK inventory and the adapted tape. DeclaredVars masks unavailable controls and radio.        |
| Flags, classes, car logos                | [flags](../mt-sim-iracing/src/flags.rs), [car_classes](../mt-sim-iracing/src/car_classes.rs), [car_badges](../mt-sim-iracing/src/car_badges.rs) module tests. Keep model ID separate from class ID.            |
| Session, results, roster, sectors, tyres | [session_parse](../mt-sim-iracing/src/session_parse.rs) on YAML version changes. Verify against parses_all_consumed_sections and native transition tests.                                                      |
| Radio and weather                        | [radio](../mt-sim-iracing/src/radio.rs) and [weather](../mt-sim-iracing/src/weather.rs) parse session metadata and forecast. Transmission and measured conditions arrive on ticks. Run the module tests.       |
| Pit orders and chat macros               | [pit_command](../mt-sim-iracing/src/pit_command.rs) maps 13 kinds and macro slots. Test SDK codes and empty orders offline. Native::dispatch requires a current driver target. No broadcasts during the probe. |
| Disk logging                             | [app_ini](../mt-sim-iracing/src/app_ini.rs) tests only. Preserve the existing explicit offline opt-in for irsdkAutoLogDisk.                                                                                    |

After source selection, retain Live and the same Instant across Native::connect
calls. Read on the owner thread. Recheck the target before each command.
NotReady suspends commands. Drop on Disconnected. Only a separate confirmed
process exit warrants Presence::Closed. Session parsing here is synchronous.
Measure it when integrating the processing loop. The live probe did not
restart the game or exercise spectator, replay, driver swap or car changes.
Those transitions use scripted frames in tests/native.rs. IsReplayPlaying
indicates playback only. A paused replay alone cannot establish control.
Roles.user remains unset because this adapter has no verified independent
account ID. DriverCarIdx and PlayerCarIdx identify a slot. Its current UserID
can belong to a teammate. Roles.reference belongs to the calculation owner.

| Entry signal | Unit     | iRacing    | LMU                                                  | AC EVO                                |
| ------------ | -------- | ---------- | ---------------------------------------------------- | ------------------------------------- |
| Speed        | m/s      | speed      | local_vel magnitude candidate, axes and sign unknown | speed_kmh / 3.6                       |
| EngineSpeed  | rev/min  | rpm        | engine_rpm                                           | rpm, display source precision unknown |
| Fuel         | L        | fuel_level | fuel, unit to verify                                 | physics fuel, unit to verify          |
| Throttle     | fraction | throttle   | filtered_throttle vs unfiltered_throttle unresolved  | gas, range to verify                  |

Candidates come from kerb 0.6.0 iracing/types.rs and {lmu,ac_evo}/structs.rs.
Validate per vehicle and game version. A raw default zero cannot establish
support. Resolve variable availability before adaptation. Send one Update per
synchronous group, with elapsed monotonic receipt time and optional simulation
time (iRacing session_time, LMU elapsed_time candidate, AC EVO unknown).
Use separate groups for distinct timestamps. A repeated time is valid on pause.
Only pass the common simulation clock for rewind detection, never a delayed
channel's local timestamp. Start a new session explicitly on reset.
Stale retains its origin but is excluded from current values. Freshness limits
remain signal-specific and unmeasured.

Use Catalogue::declare for each adapter configuration and Catalogue::map for each game.
Keep this evidence across seeks. Live::apply rejects a group crossing a rewind.
Refresh the target and roster before resubmitting that group.
Re-evaluate requires with the feature's current inputs when configuration or
capabilities change. No verification follows from reading a struct definition.

## Identity

Keep one Live per running source owner. Carry Target with deferred commands
and check dispatch immediately before sending. Reacquire after interruptions,
seeks and session changes. Never reuse commands across owners. Observe process
exit even if a game restarts quickly. Only the selected adapter reads frames.

In iRacing CarEntry.car_idx is a temporary slot, car_id identifies a model,
car_class_id a class. Team and driver names are labels. The native parser keeps positive UserID and TeamID alongside the
legacy snapshot as session-local keys. Confirm external IDs before storing
them with Game. Keep track_id separate from track_config_name, sub_session_id
separate from session_num. Preserve existing iRacing records unchanged.
Resolve player_car_idx against the current roster. Do not infer the user,
controlled car, camera subject or calculation reference from one another.
LMU is_player and driver_name and AC EVO driver_name do not prove durable
identity or camera focus. Leave unresolved roles empty. A driver swap needs
confirmed entry continuity, otherwise register a new entry.

## Legacy inventory

Rows inherit scope and time from their group. Tick means the adapted
SourceFrame at receipt, snapshot means session parse at receipt. Independent
field timestamps and provenance are unknown unless documented. Option means
the reference can encode absence. Plain fields may contain defaults. The
notes retain documented reference units. A missing unit is unknown or
inapplicable.

## [PacingFrame](../mt-model/src/sim/cars.rs) (field, tick)

| Field               | Reference type  | Reference notes                                      |
| ------------------- | --------------- | ---------------------------------------------------- |
| `formation`         | `PaceFormation` | Unknown                                              |
| `car_idx_pace_line` | `Vec<i32>`      | Column of each car in the formation (-1 = not in it) |

## [CarIdxFrame](../mt-model/src/sim/cars.rs) (field by slot, tick)

| Field                    | Reference type         | Reference notes                                                                                                                                                                                                                                                                                           |
| ------------------------ | ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `car_idx_lap_dist_pct`   | `Vec<f32>`             | Percentage distance around lap for each car (-1 = not on track)                                                                                                                                                                                                                                           |
| `car_idx_on_pit_road`    | `Vec<bool>`            | Whether each car is on pit road                                                                                                                                                                                                                                                                           |
| `car_idx_position`       | `Vec<i32>`             | Overall race position for each car                                                                                                                                                                                                                                                                        |
| `car_idx_class_position` | `Vec<i32>`             | Class position for each car                                                                                                                                                                                                                                                                               |
| `car_idx_lap`            | `Vec<i32>`             | Current lap number for each car                                                                                                                                                                                                                                                                           |
| `car_idx_laps_completed` | `Vec<i32>`             | Laps completed by each car (-1 = unknown, the sim's own marker for a car that has left the world). Unlike `car_idx_lap`, which counts the lap being driven, this is on the same scale as `ResultsPositions.LapsComplete`, so the official results stand in for it seamlessly once the live value is gone. |
| `car_idx_last_lap_time`  | `Vec<f32>`             | Last lap time in seconds for each car (-1 = no time)                                                                                                                                                                                                                                                      |
| `car_idx_best_lap_time`  | `Vec<f32>`             | Best lap time in seconds for each car (-1 = no time)                                                                                                                                                                                                                                                      |
| `car_idx_f2_time`        | `Vec<f32>`             | Race time behind leader or fastest car in seconds                                                                                                                                                                                                                                                         |
| `car_idx_est_time`       | `Vec<f32>`             | Estimated time around track for each car in seconds                                                                                                                                                                                                                                                       |
| `car_idx_track_surface`  | `Vec<TrackSurface>`    | Track surface type for each car (irsdk_TrkLoc enum)                                                                                                                                                                                                                                                       |
| `car_idx_tire_compound`  | `Vec<i32>`             | Tire compound index per car. Maps into DriverInfo.DriverTires[]. -1 = unknown.                                                                                                                                                                                                                            |
| `car_idx_session_flags`  | `Vec<u32>`             | Raw iRacing per-car session flag bits; decoded on the frontend for now.                                                                                                                                                                                                                                   |
| `spotter`                | `Option<SpotterState>` | What the spotter reports about cars alongside the player.                                                                                                                                                                                                                                                 |

## [CarPositionsFrame](../mt-model/src/sim/cars.rs) (field by slot, tick)

| Field                   | Reference type | Reference notes                                                                                        |
| ----------------------- | -------------- | ------------------------------------------------------------------------------------------------------ |
| `car_idx_lap_dist_pct`  | `Vec<f32>`     | Lap distance percentage for each car (-1 = not on track)                                               |
| `car_idx_track_surface` | `Vec<i32>`     | Track surface type for each car (-1=NotInWorld, 0=OffTrack, 1=InPitStall, 2=AproachingPits, 3=OnTrack) |

## [EnvironmentFrame](../mt-model/src/sim/environment.rs) (session, tick)

| Field                  | Reference type  | Reference notes                                                                                                                                                                       |
| ---------------------- | --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `air_temp`             | `Option<f32>`   | Ambient air temperature in °C                                                                                                                                                         |
| `track_temp`           | `Option<f32>`   | Track surface temperature in °C, as measured by the crew around the track. Filled from `TrackTempCrew` — iRacing deprecated `TrackTemp` and now just copies the crew reading into it. |
| `wind_vel`             | `Option<f32>`   | Wind velocity in m/s                                                                                                                                                                  |
| `wind_dir`             | `Option<f32>`   | Wind direction in radians                                                                                                                                                             |
| `relative_humidity`    | `Option<f32>`   | Relative humidity (0.0 to 1.0)                                                                                                                                                        |
| `skies`                | `Option<Skies>` | Skies (0=clear, 1=partly cloudy, 2=mostly cloudy, 3=overcast)                                                                                                                         |
| `precipitation`        | `Option<f32>`   | Current amount of precipitation at start/finish (0.0 to 1.0)                                                                                                                          |
| `track_wetness`        | `Option<i32>`   | Estimate of overall track wetness (0=dry to 7=flooded)                                                                                                                                |
| `weather_declared_wet` | `Option<bool>`  | Whether rain tires are officially allowed                                                                                                                                             |

## [WeatherForecastEntry](../mt-model/src/sim/environment.rs) (session, snapshot)

| Field        | Reference type | Reference notes |
| ------------ | -------------- | --------------- |
| `time`       | `f32`          | Unknown         |
| `temp`       | `f32`          | Unknown         |
| `wind_speed` | `f32`          | Unknown         |
| `wind_dir`   | `f32`          | Unknown         |
| `skies`      | `Skies`        | Unknown         |
| `humidity`   | `f32`          | Unknown         |
| `fog`        | `f32`          | Unknown         |
| `rain_pct`   | `f32`          | Unknown         |

## [RaceFlags](../mt-model/src/sim/flags.rs) (session, tick)

| Field            | Reference type | Reference notes                                                  |
| ---------------- | -------------- | ---------------------------------------------------------------- |
| `checkered`      | `bool`         | Unknown                                                          |
| `white`          | `bool`         | Unknown                                                          |
| `green`          | `bool`         | Unknown                                                          |
| `yellow`         | `bool`         | Unknown                                                          |
| `red`            | `bool`         | Unknown                                                          |
| `blue`           | `bool`         | Unknown                                                          |
| `debris`         | `bool`         | Unknown                                                          |
| `yellow_waving`  | `bool`         | Unknown                                                          |
| `caution`        | `bool`         | Unknown                                                          |
| `caution_waving` | `bool`         | Unknown                                                          |
| `black`          | `bool`         | Unknown                                                          |
| `disqualify`     | `bool`         | Unknown                                                          |
| `meatball`       | `bool`         | True when both servicible + repair bits are set (meatball flag). |
| `furled`         | `bool`         | Unknown                                                          |
| `repair`         | `bool`         | Unknown                                                          |

## [CarDynamicsFrame](../mt-model/src/sim/player.rs) (player car, tick)

| Field                  | Reference type | Reference notes                                                     |
| ---------------------- | -------------- | ------------------------------------------------------------------- |
| `speed`                | `f32`          | Vehicle speed in meters/sec                                         |
| `rpm`                  | `f32`          | Engine revolutions per minute                                       |
| `gear`                 | `i32`          | Current gear: -1=Reverse, 0=Neutral, 1..n=Forward                   |
| `steering_wheel_angle` | `f32`          | Steering wheel angle in radians                                     |
| `velocity_x`           | `Option<f32>`  | Vehicle velocity along X axis (forward, in the car's frame) in m/s  |
| `velocity_y`           | `Option<f32>`  | Vehicle velocity along Y axis (sideways, in the car's frame) in m/s |
| `velocity_z`           | `Option<f32>`  | Vehicle velocity along Z axis (vertical, in the car's frame) in m/s |
| `lat_accel`            | `Option<f32>`  | Lateral acceleration in m/s²                                        |
| `long_accel`           | `Option<f32>`  | Longitudinal acceleration in m/s²                                   |
| `yaw`                  | `Option<f32>`  | Yaw angle (heading) in radians                                      |
| `yaw_rate`             | `Option<f32>`  | Yaw rate (rotation speed) in rad/s                                  |
| `pitch`                | `Option<f32>`  | Pitch angle in radians                                              |
| `roll`                 | `Option<f32>`  | Roll angle in radians                                               |
| `shift_indicator_pct`  | `Option<f32>`  | Shift indicator: 0.0 (idle) to 1.0 (shift now)                      |
| `shift_grind_rpm`      | `Option<f32>`  | RPM at which grinding occurs during shift                           |

## [CarInputsFrame](../mt-model/src/sim/player.rs) (player car, tick)

| Field              | Reference type | Reference notes                                                                                                                            |
| ------------------ | -------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `throttle`         | `f32`          | Throttle pedal position: 0.0 (released) to 1.0 (fully pressed)                                                                             |
| `brake`            | `f32`          | Brake pedal position: 0.0 (released) to 1.0 (fully pressed)                                                                                |
| `clutch`           | `Option<f32>`  | Clutch pedal: 0.0 = disengaged (pedal pressed), 1.0 = engaged (pedal released). Note: iRacing provides clutch engagement, not pedal input. |
| `brake_abs_active` | `bool`         | True if ABS is active                                                                                                                      |

## [CarStatusFrame](../mt-model/src/sim/player.rs) (player car, tick)

| Field                            | Reference type         | Reference notes                                                                                                                                                                                 |
| -------------------------------- | ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `fuel_level`                     | `f32`                  | Fuel level in liters                                                                                                                                                                            |
| `fuel_level_pct`                 | `Option<f32>`          | Fuel level as percentage: 0.0 to 1.0                                                                                                                                                            |
| `fuel_use_per_hour`              | `Option<f32>`          | Fuel consumption rate in kg/h                                                                                                                                                                   |
| `oil_temp`                       | `Option<f32>`          | Engine oil temperature in °C                                                                                                                                                                    |
| `oil_press`                      | `Option<f32>`          | Engine oil pressure in kPa                                                                                                                                                                      |
| `water_temp`                     | `Option<f32>`          | Engine water temperature in °C                                                                                                                                                                  |
| `voltage`                        | `Option<f32>`          | Electrical system voltage                                                                                                                                                                       |
| `on_pit_road`                    | `Option<bool>`         | Whether car is on pit road                                                                                                                                                                      |
| `is_on_track`                    | `Option<bool>`         | Whether car is on track (not in garage/pits)                                                                                                                                                    |
| `spotter`                        | `Option<SpotterState>` | What the spotter reports about cars alongside the player.                                                                                                                                       |
| `engine_warnings`                | `Option<u32>`          | Engine warning bitmask; bit 0x10 = pit speed limiter active                                                                                                                                     |
| `player_car_sl_shift_rpm`        | `Vec<f32>`             | Per-gear RPM threshold at which shift lights turn fully on (one value per gear, index = gear number)                                                                                            |
| `player_car_sl_blink_rpm`        | `Vec<f32>`             | Per-gear RPM threshold at which shift lights blink (one value per gear, index = gear number)                                                                                                    |
| `flags`                          | `RaceFlags`            | Decoded race flag state for the session and the player's car.                                                                                                                                   |
| `dc_abs`                         | `Option<f32>`          | In car abs adjustment                                                                                                                                                                           |
| `dc_brake_bias`                  | `Option<f32>`          | In car brake bias adjustment                                                                                                                                                                    |
| `dc_traction_control`            | `Option<f32>`          | In car traction control adjustment                                                                                                                                                              |
| `dc_throttle_shape`              | `Option<f32>`          | In car throttle shape adjustment                                                                                                                                                                |
| `dc_traction_control_2`          | `Option<f32>`          | Second traction control channel, where the car has one (TC2 / TC slip)                                                                                                                          |
| `dc_engine_braking`              | `Option<f32>`          | In car engine braking adjustment                                                                                                                                                                |
| `dc_brake_bias_fine`             | `Option<f32>`          | Fine brake bias trim, in percentage points on top of `dc_brake_bias`                                                                                                                            |
| `dc_peak_brake_bias`             | `Option<f32>`          | Peak brake bias adjustment                                                                                                                                                                      |
| `dc_anti_roll_front`             | `Option<f32>`          | Front anti-roll bar, adjusted from the wheel                                                                                                                                                    |
| `dc_anti_roll_rear`              | `Option<f32>`          | Rear anti-roll bar, adjusted from the wheel                                                                                                                                                     |
| `dc_brake_misc`                  | `Option<f32>`          | The car's spare brake rotary. iRacing hangs whatever that car adjusts on it — brake bias migration on the hybrid prototypes — so what it means is per car, and the panel labels it accordingly. |
| `dc_diff_entry`                  | `Option<f32>`          | Differential setting on corner entry                                                                                                                                                            |
| `dc_diff_middle`                 | `Option<f32>`          | Differential setting mid corner                                                                                                                                                                 |
| `dc_diff_exit`                   | `Option<f32>`          | Third differential setting — corner exit on some cars, high speed on others                                                                                                                     |
| `energy_ers_battery_pct`         | `Option<f32>`          | Hybrid battery state of charge: 0.0 to 1.0                                                                                                                                                      |
| `power_mgu_k`                    | `Option<f32>`          | MGU-K power in watts — negative while harvesting, positive while deploying                                                                                                                      |
| `energy_battery_to_mgu_k_lap`    | `Option<f32>`          | Energy sent from the battery to the MGU-K this lap, in joules                                                                                                                                   |
| `dc_mguk_deploy_mode`            | `Option<f32>`          | In car MGU-K deployment mode, where the car exposes a selector                                                                                                                                  |
| `drs`                            | `Option<DrsState>`     | Drag reduction system state, on the cars that have one                                                                                                                                          |
| `player_car_my_incident_count`   | `Option<i32>`          | The local driver's own incident points this session — not the team's, and live, unlike `CurDriverIncidentCount` in the session YAML.                                                            |
| `player_car_team_incident_count` | `Option<i32>`          | The whole crew's incident points in a team race, which is what the session's incident limit and penalties count.                                                                                |

## [PitServiceFrame](../mt-model/src/sim/player.rs) (player car, tick)

| Field                    | Reference type | Reference notes                                                                                                                |
| ------------------------ | -------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `flags`                  | `Option<u32>`  | Raw `PitSvFlags` bitfield — decoded into the flags below.                                                                      |
| `change_lf`              | `bool`         | Individual service checkboxes decoded from `flags`.                                                                            |
| `change_rf`              | `bool`         | Unknown                                                                                                                        |
| `change_lr`              | `bool`         | Unknown                                                                                                                        |
| `change_rr`              | `bool`         | Unknown                                                                                                                        |
| `add_fuel`               | `bool`         | Unknown                                                                                                                        |
| `clean_windshield`       | `bool`         | Unknown                                                                                                                        |
| `fast_repair`            | `bool`         | Unknown                                                                                                                        |
| `fuel_amount`            | `Option<f32>`  | Ordered fuel amount in liters.                                                                                                 |
| `lf_pressure`            | `Option<f32>`  | Ordered pressures per corner in kPa.                                                                                           |
| `rf_pressure`            | `Option<f32>`  | Unknown                                                                                                                        |
| `lr_pressure`            | `Option<f32>`  | Unknown                                                                                                                        |
| `rr_pressure`            | `Option<f32>`  | Unknown                                                                                                                        |
| `tire_compound`          | `Option<i32>`  | Selected tire compound index, when the car supports more than one.                                                             |
| `repair_left_s`          | `Option<f32>`  | Mandatory repair time left in seconds — the car cannot leave until it hits zero.                                               |
| `opt_repair_left_s`      | `Option<f32>`  | Optional (aero) repair time left in seconds — can be skipped.                                                                  |
| `tow_time_s`             | `Option<f32>`  | Tow countdown in seconds; greater than zero means the car is being recovered.                                                  |
| `fast_repairs_available` | `Option<i32>`  | Fast repairs available and already used this session.                                                                          |
| `fast_repairs_used`      | `Option<i32>`  | Unknown                                                                                                                        |
| `service_status`         | `Option<i32>`  | Service status reported by the sim (`PlayerCarPitSvStatus`).                                                                   |
| `in_pit_stall`           | `bool`         | Whether the car is in its own pit stall rather than just on pit road.                                                          |
| `service_active`         | `bool`         | Whether the crew is actually working on the car (). The sim reports no service duration, so this is what a stop clock runs on. |

## [ChassisFrame](../mt-model/src/sim/player.rs) (player car, tick)

| Field            | Reference type | Reference notes |
| ---------------- | -------------- | --------------- |
| `lf_ride_height` | `Option<f32>`  | Unknown         |
| `rf_ride_height` | `Option<f32>`  | Unknown         |
| `lr_ride_height` | `Option<f32>`  | Unknown         |
| `rr_ride_height` | `Option<f32>`  | Unknown         |
| `lf_shock_defl`  | `Option<f32>`  | Unknown         |
| `rf_shock_defl`  | `Option<f32>`  | Unknown         |
| `lr_shock_defl`  | `Option<f32>`  | Unknown         |
| `rr_shock_defl`  | `Option<f32>`  | Unknown         |
| `lf_temp_cl`     | `Option<f32>`  | Unknown         |
| `lf_temp_cm`     | `Option<f32>`  | Unknown         |
| `lf_temp_cr`     | `Option<f32>`  | Unknown         |
| `rf_temp_cl`     | `Option<f32>`  | Unknown         |
| `rf_temp_cm`     | `Option<f32>`  | Unknown         |
| `rf_temp_cr`     | `Option<f32>`  | Unknown         |
| `lr_temp_cl`     | `Option<f32>`  | Unknown         |
| `lr_temp_cm`     | `Option<f32>`  | Unknown         |
| `lr_temp_cr`     | `Option<f32>`  | Unknown         |
| `rr_temp_cl`     | `Option<f32>`  | Unknown         |
| `rr_temp_cm`     | `Option<f32>`  | Unknown         |
| `rr_temp_cr`     | `Option<f32>`  | Unknown         |
| `lf_pressure`    | `Option<f32>`  | Unknown         |
| `rf_pressure`    | `Option<f32>`  | Unknown         |
| `lr_pressure`    | `Option<f32>`  | Unknown         |
| `rr_pressure`    | `Option<f32>`  | Unknown         |
| `lf_wear_l`      | `Option<f32>`  | Unknown         |
| `lf_wear_m`      | `Option<f32>`  | Unknown         |
| `lf_wear_r`      | `Option<f32>`  | Unknown         |
| `rf_wear_l`      | `Option<f32>`  | Unknown         |
| `rf_wear_m`      | `Option<f32>`  | Unknown         |
| `rf_wear_r`      | `Option<f32>`  | Unknown         |
| `lr_wear_l`      | `Option<f32>`  | Unknown         |
| `lr_wear_m`      | `Option<f32>`  | Unknown         |
| `lr_wear_r`      | `Option<f32>`  | Unknown         |
| `rr_wear_l`      | `Option<f32>`  | Unknown         |
| `rr_wear_m`      | `Option<f32>`  | Unknown         |
| `rr_wear_r`      | `Option<f32>`  | Unknown         |
| `lf_brake_temp`  | `Option<f32>`  | Unknown         |
| `rf_brake_temp`  | `Option<f32>`  | Unknown         |
| `lr_brake_temp`  | `Option<f32>`  | Unknown         |
| `rr_brake_temp`  | `Option<f32>`  | Unknown         |

## [LapTimingFrame](../mt-model/src/sim/player.rs) (player car, tick)

| Field                                 | Reference type | Reference notes                                 |
| ------------------------------------- | -------------- | ----------------------------------------------- |
| `lap`                                 | `Option<i32>`  | Current lap number                              |
| `lap_dist`                            | `Option<f32>`  | Distance traveled on current lap in meters      |
| `lap_dist_pct`                        | `Option<f32>`  | Percentage of current lap completed: 0.0 to 1.0 |
| `lap_current_lap_time`                | `f32`          | Current lap time in seconds                     |
| `lap_last_lap_time`                   | `Option<f32>`  | Last completed lap time in seconds              |
| `lap_best_lap_time`                   | `Option<f32>`  | Best lap time in seconds                        |
| `player_car_position`                 | `Option<i32>`  | Player's overall position in the race           |
| `player_car_class_position`           | `Option<i32>`  | Player's position within their car class        |
| `lap_delta_to_session_best_live`      | `Option<f32>`  | Live delta to session best lap                  |
| `lap_delta_to_session_optimal_live`   | `Option<f32>`  | Live delta to session optimal lap               |
| `lap_delta_to_driver_best_live`       | `Option<f32>`  | Live delta to driver's personal best lap        |
| `lap_delta_to_best_lap`               | `Option<f32>`  | Unknown                                         |
| `lap_delta_to_best_lap_dd`            | `Option<bool>` | Unknown                                         |
| `lap_delta_to_best_lap_ok`            | `Option<bool>` | Unknown                                         |
| `lap_delta_to_optimal_lap`            | `Option<f32>`  | Unknown                                         |
| `lap_delta_to_optimal_lap_dd`         | `Option<bool>` | Unknown                                         |
| `lap_delta_to_optimal_lap_ok`         | `Option<bool>` | Unknown                                         |
| `lap_delta_to_session_best_lap`       | `Option<f32>`  | Unknown                                         |
| `lap_delta_to_session_best_lap_dd`    | `Option<bool>` | Unknown                                         |
| `lap_delta_to_session_best_lap_ok`    | `Option<bool>` | Unknown                                         |
| `lap_delta_to_session_lastl_lap`      | `Option<f32>`  | Unknown                                         |
| `lap_delta_to_session_lastl_lap_dd`   | `Option<bool>` | Unknown                                         |
| `lap_delta_to_session_lastl_lap_ok`   | `Option<bool>` | Unknown                                         |
| `lap_delta_to_session_optimal_lap`    | `Option<f32>`  | Unknown                                         |
| `lap_delta_to_session_optimal_lap_dd` | `Option<bool>` | Unknown                                         |
| `lap_delta_to_session_optimal_lap_ok` | `Option<bool>` | Unknown                                         |

## [RadioFrame](../mt-model/src/sim/radio.rs) (session, tick)

| Field          | Reference type              | Reference notes                                                                                                                               |
| -------------- | --------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `transmission` | `Option<RadioTransmission>` | Unknown                                                                                                                                       |
| `push_to_talk` | `bool`                      | The player holds the push-to-talk button. The sim leaves the player's own transmission out of `transmission`, so this is the only sign of it. |

## [RadioTransmission](../mt-model/src/sim/radio.rs) (transmitter, tick)

| Field           | Reference type | Reference notes                                              |
| --------------- | -------------- | ------------------------------------------------------------ |
| `car_idx`       | `i32`          | Unknown                                                      |
| `radio_num`     | `i32`          | Matches `RadioFrequencyEntry::radio_num` in the session.     |
| `frequency_num` | `i32`          | Matches `RadioFrequencyEntry::frequency_num` in the session. |

## [RadioFrequencyEntry](../mt-model/src/sim/radio.rs) (session, snapshot)

| Field           | Reference type | Reference notes                                                                                                                                                  |
| --------------- | -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `radio_num`     | `i32`          | Unknown                                                                                                                                                          |
| `frequency_num` | `i32`          | Unknown                                                                                                                                                          |
| `channel`       | `RadioChannel` | Unknown                                                                                                                                                          |
| `name`          | `String`       | The sim's own name for the frequency, as written.                                                                                                                |
| `label`         | `String`       | The name as a plate shows it: the sim's markup taken off, words shortened to fit a tab ("RACE CTRL", "DRIVERS"); a frequency someone created keeps its own name. |

## [SessionFrame](../mt-model/src/sim/session.rs) (session, tick)

| Field                    | Reference type         | Reference notes                                                                                                               |
| ------------------------ | ---------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `session_time`           | `Option<f64>`          | Seconds since the session started                                                                                             |
| `session_time_remain`    | `Option<f64>`          | Seconds remaining in the session                                                                                              |
| `session_state`          | `Option<SessionState>` | Session state enum value (invalid, warmup, racing, etc.)                                                                      |
| `session_flags`          | `Option<u32>`          | Session flags bit field (green, yellow, red, etc.)                                                                            |
| `session_num`            | `Option<i32>`          | Index of the current session (practice=0, qualifying=1, race=2, etc.)                                                         |
| `session_time_of_day`    | `Option<f32>`          | In-simulator time of day in seconds since midnight                                                                            |
| `session_laps_remain_ex` | `Option<i32>`          | Laps remaining in the session (leader-based, preferred over SessionLapsRemain)                                                |
| `player_car_idx`         | `Option<i32>`          | Index of the player's car in CarIdx arrays                                                                                    |
| `player_car_flags`       | `Option<u32>`          | Per-car session flags for the player's car (black flag, DQ, meatball, etc.) Extracted from CarIdxSessionFlags[player_car_idx] |

## [SessionSnapshot](../mt-model/src/sim/session.rs) (session, snapshot)

| Field                         | Reference type             | Reference notes                                                                                                                                                                                                                     |
| ----------------------------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `track_id`                    | `i32`                      | Unknown                                                                                                                                                                                                                             |
| `track_name`                  | `String`                   | Directory-style track name (e.g. "okayama full").                                                                                                                                                                                   |
| `track_display_name`          | `String`                   | Unknown                                                                                                                                                                                                                             |
| `track_config_name`           | `String`                   | Unknown                                                                                                                                                                                                                             |
| `driver_pit_trk_pct`          | `Option<f32>`              | Unknown                                                                                                                                                                                                                             |
| `track_length_m`              | `f32`                      | Track length in meters, parsed from iRacing's "3.70 km" / "2.30 mi".                                                                                                                                                                |
| `track_pit_speed_limit`       | `String`                   | Raw iRacing display strings with units (e.g. "56.33 kph", "25.55 C").                                                                                                                                                               |
| `track_weather_type`          | `String`                   | Unknown                                                                                                                                                                                                                             |
| `track_air_temp`              | `String`                   | Unknown                                                                                                                                                                                                                             |
| `track_surface_temp`          | `String`                   | Unknown                                                                                                                                                                                                                             |
| `track_wind_vel`              | `String`                   | Unknown                                                                                                                                                                                                                             |
| `track_wind_dir`              | `String`                   | Unknown                                                                                                                                                                                                                             |
| `track_relative_humidity`     | `String`                   | Unknown                                                                                                                                                                                                                             |
| `weekend_date`                | `String`                   | Simulated session date from WeekendOptions (e.g. "2026-06-11").                                                                                                                                                                     |
| `incident_limit`              | `Option<i32>`              | Incident count that disqualifies a driver. `None` when the sim reports "unlimited" — the usual value in practice and hosted sessions.                                                                                               |
| `incident_penalty_initial`    | `Option<i32>`              | Incident count that earns the first penalty (a drive-through or a stop-and-go). `None` when the session hands out none.                                                                                                             |
| `incident_penalty_subsequent` | `Option<i32>`              | Incidents between each further penalty after the first. `None` when only the first one is given.                                                                                                                                    |
| `track_num_turns`             | `Option<i32>`              | Corners on this layout (`WeekendInfo.TrackNumTurns`) — the count iRacing scores Safety Rating by, but for the layouts in `SCORED_CORNERS` (`mt-computations/src/rating/safety_rating.rs`). `None` when the sim does not report it.  |
| `team_racing`                 | `bool`                     | A team event (`WeekendInfo.TeamRacing`): the incident limit and the penalties count the crew's points, not one driver's.                                                                                                            |
| `league_id`                   | `Option<i32>`              | The league the session runs in (`WeekendInfo.LeagueID`); `None` outside a league. A league session never changes Safety Rating.                                                                                                     |
| `is_official`                 | `bool`                     | Whether the sim marks the event as official. Only used by backend rating calculations.                                                                                                                                              |
| `sub_session_id`              | `Option<i32>`              | The event this server runs (`WeekendInfo.SubSessionID`): practice, qualifying and race share it. `None` offline, where the sim sends none.                                                                                          |
| `event_type`                  | `String`                   | What the server is for (`WeekendInfo.EventType`): `Race` for an event with practice, qualifying and a race; `Practice`, `Test` or `Time Trial` for a server that is only that. Empty when not reported.                             |
| `current_session_num`         | `i32`                      | Unknown                                                                                                                                                                                                                             |
| `sessions`                    | `Vec<SessionEntry>`        | Unknown                                                                                                                                                                                                                             |
| `player_car_idx`              | `i32`                      | Unknown                                                                                                                                                                                                                             |
| `fuel_capacity_ltr`           | `Option<f32>`              | Fuel the player may carry in this session, in litres: the physical tank (`DriverCarFuelMaxLtr`) scaled by the series/BoP limit (`DriverCarMaxFuelPct`). Not the tank size — a car with an 83 L tank capped at 60 % reports 50 here. |
| `driver_car_red_line`         | `Option<f32>`              | Player car constants from DriverInfo (None when absent in YAML).                                                                                                                                                                    |
| `driver_car_sl_shift_rpm`     | `Option<f32>`              | Unknown                                                                                                                                                                                                                             |
| `driver_car_sl_blink_rpm`     | `Option<f32>`              | Unknown                                                                                                                                                                                                                             |
| `cars`                        | `Vec<CarEntry>`            | Unknown                                                                                                                                                                                                                             |
| `driver_tires`                | `Vec<TireCompoundEntry>`   | Unknown                                                                                                                                                                                                                             |
| `sectors`                     | `Vec<SectorEntry>`         | Unknown                                                                                                                                                                                                                             |
| `qualify_results`             | `Vec<QualifyResultEntry>`  | Unknown                                                                                                                                                                                                                             |
| `radio_frequencies`           | `Vec<RadioFrequencyEntry>` | Every frequency of every radio the player has, to name the one a `RadioTransmission` is on.                                                                                                                                         |
| `player_radio`                | `Option<RadioTune>`        | The frequency the player's selected radio is tuned to: where the player's own voice goes. `None` when the session names no radio.                                                                                                   |

## [SessionEntry](../mt-model/src/sim/session.rs) (session, snapshot)

| Field                | Reference type        | Reference notes                                                               |
| -------------------- | --------------------- | ----------------------------------------------------------------------------- |
| `session_type`       | `SessionType`         | Unknown                                                                       |
| `session_type_label` | `String`              | Original label from the sim ("Lone Qualify", "Race", etc.) — use for display. |
| `track_rubber_state` | `Option<String>`      | Rubber at session start, including "carry over" when inherited.               |
| `session_laps`       | `String`              | "unlimited" or a lap count as string (iRacing emits both forms).              |
| `results_positions`  | `Vec<ResultPosition>` | Unknown                                                                       |

## [ResultPosition](../mt-model/src/sim/session.rs) (entry, snapshot)

| Field            | Reference type | Reference notes                                                                |
| ---------------- | -------------- | ------------------------------------------------------------------------------ |
| `car_idx`        | `i32`          | Unknown                                                                        |
| `position`       | `i32`          | Unknown                                                                        |
| `class_position` | `Option<i32>`  | Unknown                                                                        |
| `lap`            | `Option<i32>`  | Unknown                                                                        |
| `time`           | `Option<f32>`  | Unknown                                                                        |
| `fastest_time`   | `Option<f32>`  | Best lap of the session, kept by the sim after the car leaves the world.       |
| `last_time`      | `Option<f32>`  | Last completed lap, kept by the sim after the car leaves the world.            |
| `laps_complete`  | `Option<i32>`  | Unknown                                                                        |
| `reason_out_id`  | `Option<i32>`  | 0 while the car is still running; non-zero once the sim marks it retired/DQ'd. |

## [CarEntry](../mt-model/src/sim/session.rs) (entry, snapshot)

| Field                    | Reference type | Reference notes                                                                                                                                                                                                          |
| ------------------------ | -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `car_idx`                | `i32`          | Unknown                                                                                                                                                                                                                  |
| `user_name`              | `String`       | Unknown                                                                                                                                                                                                                  |
| `team_name`              | `String`       | iRacing's `TeamName`, a free-text name the sim fills in itself with `Team <driver>` when the team never picked one. The same for every driver of a car; only means something when `SessionSnapshot::team_racing` is set. |
| `car_number`             | `String`       | Unknown                                                                                                                                                                                                                  |
| `car_id`                 | `i32`          | iRacing's `CarID` — the car model. Keys the car badge table (`mt-sim-iracing/src/car_badges.rs`).                                                                                                                        |
| `car_class_id`           | `i32`          | Unknown                                                                                                                                                                                                                  |
| `car_class_short_name`   | `String`       | The class badge, resolved by `mt-sim-iracing/src/car_classes.rs` — not the sim's `CarClassShortName`, which is empty in AI and hosted sessions.                                                                          |
| `car_class_color`        | `String`       | Raw iRacing color string (e.g. "0xffda59").                                                                                                                                                                              |
| `car_screen_name`        | `String`       | Unknown                                                                                                                                                                                                                  |
| `car_screen_name_short`  | `String`       | Unknown                                                                                                                                                                                                                  |
| `flair_id`               | `i32`          | iRacing's `FlairID` — the country flag the driver picked for their profile. `0` is "no flag chosen"; the id → ISO code table lives on the frontend.                                                                      |
| `i_rating`               | `i32`          | Unknown                                                                                                                                                                                                                  |
| `lic_string`             | `String`       | Unknown                                                                                                                                                                                                                  |
| `lic_color`              | `String`       | Unknown                                                                                                                                                                                                                  |
| `lic_level`              | `Option<i32>`  | iRacing's `LicLevel`, 1..24: the licence class and the whole-number Safety Rating band in one — level 13 is class B band 1. `None` until the sim has sent it.                                                            |
| `lic_sub_level`          | `Option<i32>`  | iRacing's `LicSubLevel`: the Safety Rating × 100 (`347` is 3.47). `None` until the sim has sent it; never a default, a made-up rating would give a confidently wrong estimate.                                           |
| `incident_count`         | `i32`          | Unknown                                                                                                                                                                                                                  |
| `is_pace_car`            | `bool`         | Unknown                                                                                                                                                                                                                  |
| `is_ai`                  | `bool`         | The sim is driving this car. AI drivers carry no `flair_id`, so this is what the country-flag column falls back on.                                                                                                      |
| `is_spectator`           | `bool`         | Unknown                                                                                                                                                                                                                  |
| `car_class_est_lap_time` | `f32`          | Unknown                                                                                                                                                                                                                  |

## [TireCompoundEntry](../mt-model/src/sim/session.rs) (session, snapshot)

| Field                | Reference type | Reference notes |
| -------------------- | -------------- | --------------- |
| `tire_index`         | `i32`          | Unknown         |
| `tire_compound_type` | `String`       | Unknown         |

## [SectorEntry](../mt-model/src/sim/session.rs) (session, snapshot)

| Field              | Reference type | Reference notes |
| ------------------ | -------------- | --------------- |
| `sector_num`       | `i32`          | Unknown         |
| `sector_start_pct` | `f64`          | Unknown         |

## [QualifyResultEntry](../mt-model/src/sim/session.rs) (entry, snapshot)

| Field            | Reference type | Reference notes                                                      |
| ---------------- | -------------- | -------------------------------------------------------------------- |
| `car_idx`        | `i32`          | Unknown                                                              |
| `position`       | `i32`          | Unknown                                                              |
| `class_position` | `Option<i32>`  | Unknown                                                              |
| `fastest_time`   | `Option<f32>`  | Lap time that earned the grid slot. `None` when the car set no time. |
| `fastest_lap`    | `Option<i32>`  | Lap number the qualifying time was set on.                           |

## [SimPerfFrame](../mt-model/src/sim/sim_perf.rs) (client, tick)

| Field          | Reference type | Reference notes                                                         |
| -------------- | -------------- | ----------------------------------------------------------------------- |
| `frame_rate`   | `Option<f32>`  | Average frames per second rendered by the sim.                          |
| `gpu_usage`    | `Option<f32>`  | Percent of available time the GPU took, 1 second average.               |
| `cpu_usage_fg` | `Option<f32>`  | Percent of available time the foreground thread took, 1 second average. |
