//! Track shape processor — dead reckoning from 60 Hz speed/yaw telemetry.
//! Ports the TypeScript `TrackRecorder` class in full.
use std::collections::HashMap;
use std::time::Instant;

use crate::{ComputeContext, ComputedOutput, Processor, ProcessorCommand, ProcessorId, TickRate};
use mt_model::computed::track_shape::{TrackPoint, TrackRecordingFrame, TrackShapePayload};
use mt_model::contract::capabilities::Capabilities;
use mt_model::sim::enums::TrackSurface;

const DT_CAP_SECONDS: f32 = 0.1;
const DT_FALLBACK_SECONDS: f32 = 0.016;
const LAP_WRAP_THRESHOLD: f32 = 0.5;
const SAMPLING_THRESHOLD_PCT: f32 = 0.001;
const NEAR_END_THRESHOLD: f32 = 0.9;
const NEAR_START_THRESHOLD: f32 = 0.1;
const MIN_POINTS_FOR_COMPLETION: usize = 100;
const VIEWBOX_PADDING_FACTOR: f32 = 0.02;
const SPEED_THRESHOLD_MPS: f32 = 5.0;
/// Emit recording status every 15 60 Hz ticks (~4 Hz).
const STATUS_EMIT_INTERVAL: u64 = 15;
/// 60 Hz ticks the player must spend clear of the pit lane before an automatic
/// recording may start (~3 s). A car rolling out of the pit exit is still on the
/// pit exit road, not on the racing line, so a shape started there is skewed.
const PIT_EXIT_CLEARANCE_TICKS: u32 = 180;

struct TrackShapeState {
    points: Vec<TrackPoint>,
    x: f32,
    y: f32,
    recording: bool,
    complete: bool,
    prev_time: Option<Instant>,
    start_pct: f32,
    highest_pct: f32,
    last_lap_dist_pct: f32,
    points_count: usize,
}

impl Default for TrackShapeState {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            x: 0.0,
            y: 0.0,
            recording: false,
            complete: false,
            prev_time: None,
            start_pct: -1.0,
            highest_pct: -1.0,
            last_lap_dist_pct: -1.0,
            points_count: 0,
        }
    }
}

impl TrackShapeState {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn progress(&self) -> f32 {
        if self.complete {
            return 1.0;
        }

        if !self.recording || self.start_pct < 0.0 || self.highest_pct < 0.0 {
            return 0.0;
        }

        let mut pct = self.highest_pct - self.start_pct;

        if pct < 0.0 {
            pct += 1.0;
        }

        pct.clamp(0.0, 0.99)
    }

    fn start(&mut self) {
        self.reset();
        self.recording = true;
        self.prev_time = Some(Instant::now());
    }

    /// Feed one telemetry tick. Returns `true` if recording just completed.
    fn tick_with_dt(&mut self, speed: f32, yaw: f32, lap_dist_pct: f32, dt: f32) -> bool {
        if !self.recording || self.complete {
            return false;
        }

        if self.start_pct < 0.0 {
            if lap_dist_pct < 0.0 {
                return false;
            }

            self.start_pct = lap_dist_pct;
            self.highest_pct = lap_dist_pct;
            self.last_lap_dist_pct = lap_dist_pct;
            self.points.push(TrackPoint {
                x: 0.0,
                y: 0.0,
                pct: lap_dist_pct,
            });
            self.points_count = 1;

            return false;
        }

        let effective_dt = if dt > DT_CAP_SECONDS {
            DT_FALLBACK_SECONDS
        } else if dt <= 0.0 {
            return false;
        } else {
            dt
        };

        let dx = speed * yaw.sin() * effective_dt;
        let dy = speed * yaw.cos() * effective_dt;

        self.x += dx;
        self.y += dy;

        let mut pct_diff = lap_dist_pct - self.last_lap_dist_pct;

        if pct_diff < -LAP_WRAP_THRESHOLD {
            pct_diff += 1.0;
        }

        if pct_diff > LAP_WRAP_THRESHOLD {
            pct_diff -= 1.0;
        }

        if pct_diff.abs() >= SAMPLING_THRESHOLD_PCT {
            self.points.push(TrackPoint {
                x: self.x,
                y: self.y,
                pct: lap_dist_pct,
            });
            self.last_lap_dist_pct = lap_dist_pct;
            self.points_count += 1;
        }

        let mut current_rel = lap_dist_pct - self.start_pct;

        if current_rel < 0.0 {
            current_rel += 1.0;
        }

        let mut highest_rel = self.highest_pct - self.start_pct;

        if highest_rel < 0.0 {
            highest_rel += 1.0;
        }

        if current_rel > highest_rel && current_rel - highest_rel < NEAR_START_THRESHOLD {
            self.highest_pct = lap_dist_pct;
        }

        let crossed_start = highest_rel > NEAR_END_THRESHOLD && current_rel < NEAR_START_THRESHOLD;

        if crossed_start && self.points_count > MIN_POINTS_FOR_COMPLETION {
            self.complete = true;
            self.recording = false;
            self.post_process();
            return true;
        }

        false
    }

    fn post_process(&mut self) {
        if self.points.len() < 3 {
            return;
        }

        let mut highest_progress: f32 = 0.0;
        let mut clip_index: Option<usize> = None;

        for (i, p) in self.points.iter().enumerate() {
            let mut rel = p.pct - self.start_pct;

            if rel < 0.0 {
                rel += 1.0;
            }

            if rel > highest_progress {
                highest_progress = rel;
            }

            if highest_progress > 0.9 && rel < 0.1 {
                clip_index = Some(i);
                break;
            }
        }

        if let Some(idx) = clip_index {
            self.points.truncate(idx);
        }

        let n = self.points.len();

        if n > 1 {
            let start_x = self.points[0].x;
            let start_y = self.points[0].y;
            let end_x = self.points[n - 1].x;
            let end_y = self.points[n - 1].y;
            let drift_x = end_x - start_x;
            let drift_y = end_y - start_y;

            for (i, p) in self.points.iter_mut().enumerate() {
                let factor = i as f32 / (n - 1) as f32;
                p.x -= factor * drift_x;
                p.y -= factor * drift_y;
            }
        }
    }

    fn sorted_points(&self) -> Vec<TrackPoint> {
        let mut pts = self.points.clone();
        pts.sort_by(|a, b| {
            a.pct
                .partial_cmp(&b.pct)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        pts
    }
}

pub struct TrackShapeProcessor {
    state: TrackShapeState,
    last_track_id: Option<i32>,
    /// The user asked to start recording without waiting for the line.
    /// Consumed once the car is moving and out of the pits.
    force_start: bool,
    /// The user asked to recalibrate the pit lane. Consumed on the next tick.
    reset_pit_pcts: bool,
    /// The track id a cached shape was loaded for. Consumed by compute() on the
    /// first tick after a track_id change to skip re-recording.
    track_cached: Option<i32>,
    /// Set when the user manually clears the current track's recorded shape.
    /// Consumed on next tick to un-complete the in-memory recording state.
    reset_track_shape: bool,
    status_tick: u64,
    last_lap_dist_pct: f32,
    /// Previous frame's on_pit_road per car (CarIdx-indexed).
    prev_on_pit_road: Vec<bool>,
    /// Previous frame's track surface per car — used to reject pit stall exits.
    prev_track_surface: Vec<TrackSurface>,
    /// Recorded pit entry pct per car; present while car is inside pit lane, awaiting exit.
    pit_in_pcts_by_car: HashMap<usize, f32>,
    /// Consecutive 60 Hz ticks the player has been clear of the pit lane.
    off_pit_ticks: u32,
    simulation_time: Option<f64>,
}

impl Default for TrackShapeProcessor {
    fn default() -> Self {
        Self {
            state: TrackShapeState::default(),
            last_track_id: None,
            force_start: false,
            reset_pit_pcts: false,
            track_cached: None,
            reset_track_shape: false,
            status_tick: 0,
            last_lap_dist_pct: -1.0,
            prev_on_pit_road: Vec::new(),
            prev_track_surface: Vec::new(),
            pit_in_pcts_by_car: HashMap::new(),
            off_pit_ticks: 0,
            simulation_time: None,
        }
    }
}

impl Processor for TrackShapeProcessor {
    fn id(&self) -> ProcessorId {
        ProcessorId::TrackShape
    }

    fn required(&self) -> Capabilities {
        Capabilities::empty()
    }

    fn rate(&self) -> TickRate {
        TickRate::OverlayClock
    }

    fn compute(&mut self, ctx: &ComputeContext) -> Option<ComputedOutput> {
        self.advance(ctx, None)
    }

    fn compute_native(&mut self, ctx: &ComputeContext, _requested: bool) -> Option<ComputedOutput> {
        let current = ctx.session_time.filter(|time| time.is_finite());
        let delta = current
            .zip(self.simulation_time)
            .map_or(0., |(now, last)| (now - last) as f32);
        self.simulation_time = current;
        self.advance(ctx, Some(delta))
    }

    fn forget_slot(&mut self, slot: i32) {
        let Ok(index) = usize::try_from(slot) else {
            return;
        };
        self.pit_in_pcts_by_car.remove(&index);
        if let Some(flag) = self.prev_on_pit_road.get_mut(index) {
            *flag = false;
        }
        if let Some(surface) = self.prev_track_surface.get_mut(index) {
            *surface = TrackSurface::NotInWorld;
        }
    }
    fn reset(&mut self) {
        self.state.reset();
        self.last_track_id = None;
        self.simulation_time = None;
        self.status_tick = 0;
        self.last_lap_dist_pct = -1.0;
        self.prev_on_pit_road.clear();
        self.prev_track_surface.clear();
        self.pit_in_pcts_by_car.clear();
        self.off_pit_ticks = 0;
    }

    fn command(&mut self, command: &ProcessorCommand) {
        match *command {
            ProcessorCommand::ForceTrackStart => self.force_start = true,
            ProcessorCommand::ClearTrackShape => self.reset_track_shape = true,
            ProcessorCommand::ResetPitLane => self.reset_pit_pcts = true,
            ProcessorCommand::TrackCached(track_id) => self.track_cached = Some(track_id),
            _ => {}
        }
    }
}

impl TrackShapeProcessor {
    fn advance(
        &mut self,
        ctx: &ComputeContext,
        simulation_delta: Option<f32>,
    ) -> Option<ComputedOutput> {
        let track_id = ctx.session.track_id;
        let on_pit_road = ctx.car_status.on_pit_road.unwrap_or(false);

        if std::mem::take(&mut self.reset_track_shape) {
            self.state.reset();
            self.status_tick = 0;
            self.last_lap_dist_pct = -1.0;
        }

        if self.last_track_id != Some(track_id) {
            self.state.reset();
            self.last_track_id = Some(track_id);
            self.status_tick = 0;
            self.prev_on_pit_road.clear();
            self.prev_track_surface.clear();
            self.pit_in_pcts_by_car.clear();
            self.off_pit_ticks = 0;

            // A cached track was loaded from disk for this track_id — skip re-recording.
            if self.track_cached.take() == Some(track_id) {
                self.state.complete = true;
            }
        }

        let speed = ctx.car_dynamics.speed;
        let yaw = ctx.car_dynamics.yaw.unwrap_or(0.0);
        let lap_dist_pct = ctx.lap_timing.lap_dist_pct.unwrap_or(-1.0);
        let is_moving = speed > SPEED_THRESHOLD_MPS;
        let player_idx = ctx.session.player_car_idx as usize;
        let player_surface = ctx
            .car_idx
            .car_idx_track_surface
            .get(player_idx)
            .copied()
            .unwrap_or(TrackSurface::OnTrack);
        let player_in_pits = on_pit_road
            || player_surface == TrackSurface::InPitStall
            || player_surface == TrackSurface::AproachingPits;

        if player_in_pits {
            self.off_pit_ticks = 0;
        } else {
            self.off_pit_ticks = self.off_pit_ticks.saturating_add(1);
        }

        // A lap driven through the pit lane is not the track — drop it and wait for
        // a clean start/finish crossing instead of baking the pit lane into the shape.
        if self.state.recording && player_in_pits {
            self.state.reset();
        }

        // Reset pit tracking if commanded by the user (manual recalibrate).
        if std::mem::take(&mut self.reset_pit_pcts) {
            self.prev_on_pit_road.clear();
            self.prev_track_surface.clear();
            self.pit_in_pcts_by_car.clear();
        }

        // Detect pit entry / exit for every car using CarIdx arrays (10 Hz, less noisy than
        // the player's own 60 Hz OnPitRoad signal which can glitch for 1-2 frames on entry).
        // Any car that completes a valid pit lane traversal calibrates the track.
        let mut pit_lane_output: Option<ComputedOutput> = None;

        let current_on_pit_road = &ctx.car_idx.car_idx_on_pit_road;
        let current_lap_dist = &ctx.car_idx.car_idx_lap_dist_pct;
        let current_surface = &ctx.car_idx.car_idx_track_surface;

        for (i, &is_on_pit) in current_on_pit_road.iter().enumerate() {
            let was_on_pit = self.prev_on_pit_road.get(i).copied().unwrap_or(false);
            let car_lap_dist = match current_lap_dist.get(i).copied() {
                Some(d) if d >= 0.0 => d,
                _ => continue,
            };

            // Pit entry: false → true
            if !was_on_pit && is_on_pit {
                let prev_surface = self
                    .prev_track_surface
                    .get(i)
                    .copied()
                    .unwrap_or(TrackSurface::NotInWorld);

                // Reject cars leaving a pit stall — their on_pit_road transition goes false→true
                // just like a real track→pit entry, but we don't want to record that.
                if prev_surface != TrackSurface::InPitStall {
                    self.pit_in_pcts_by_car.insert(i, car_lap_dist);
                }
            }

            // Pit exit: true → false
            if was_on_pit && !is_on_pit {
                if let Some(pit_in) = self.pit_in_pcts_by_car.remove(&i) {
                    let lane_length_pct = (car_lap_dist - pit_in + 1.0) % 1.0;

                    // Sanity: pit lane must be 3–30% of track length.
                    // <3% catches on_pit_road glitch frames; >30% catches reversed/warped data.
                    if (0.03..=0.30).contains(&lane_length_pct) && pit_lane_output.is_none() {
                        pit_lane_output = Some(ComputedOutput::PitLanePct {
                            track_id,
                            pit_in_pct: pit_in,
                            pit_exit_pct: car_lap_dist,
                        });
                    }
                }
            }
        }

        // Update previous-frame snapshots for next tick.
        self.prev_on_pit_road.clear();
        self.prev_on_pit_road.extend_from_slice(current_on_pit_road);
        self.prev_track_surface.clear();
        self.prev_track_surface.extend_from_slice(current_surface);

        if pit_lane_output.is_some() {
            return pit_lane_output;
        }

        let player_is_recording_pit = self.pit_in_pcts_by_car.contains_key(&player_idx);

        if self.state.complete {
            self.status_tick += 1;
            if self.status_tick.is_multiple_of(STATUS_EMIT_INTERVAL) {
                return Some(ComputedOutput::TrackRecording(TrackRecordingFrame {
                    is_recording: false,
                    is_waiting_for_sf: false,
                    progress: 1.0,
                    pit_lane_recording: player_is_recording_pit,
                }));
            }
            return None;
        }

        let force = std::mem::take(&mut self.force_start);

        if !self.state.recording && !self.state.complete && is_moving {
            let lap_dist = ctx.lap_timing.lap_dist_pct.unwrap_or(-1.0);
            let clear_of_pit_exit = self.off_pit_ticks >= PIT_EXIT_CLEARANCE_TICKS;

            let crossed_sf = !player_in_pits
                && clear_of_pit_exit
                && self.last_lap_dist_pct > 0.8
                && (0.0..0.2).contains(&lap_dist);

            if (crossed_sf || force) && !player_in_pits && lap_dist >= 0.0 {
                self.state.start();
            }
        }

        if lap_dist_pct >= 0.0 {
            self.last_lap_dist_pct = lap_dist_pct;
        }

        let just_completed = if self.state.recording {
            let dt = simulation_delta.unwrap_or_else(|| {
                let now = Instant::now();
                let dt = self
                    .state
                    .prev_time
                    .map(|t| now.duration_since(t).as_secs_f32())
                    .unwrap_or(DT_FALLBACK_SECONDS);
                self.state.prev_time = Some(now);
                dt
            });
            self.state.tick_with_dt(speed, yaw, lap_dist_pct, dt)
        } else {
            false
        };

        if just_completed {
            return Some(ComputedOutput::TrackShape(build_payload(
                track_id,
                &self.state,
            )));
        }

        self.status_tick += 1;

        if self.status_tick.is_multiple_of(STATUS_EMIT_INTERVAL) {
            let is_waiting = is_moving && !self.state.recording && !self.state.complete && !force;

            return Some(ComputedOutput::TrackRecording(TrackRecordingFrame {
                is_recording: self.state.recording,
                is_waiting_for_sf: is_waiting,
                progress: self.state.progress(),
                pit_lane_recording: player_is_recording_pit,
            }));
        }

        None
    }
}

fn build_payload(track_id: i32, state: &TrackShapeState) -> TrackShapePayload {
    let pts = state.sorted_points();

    if pts.len() < 3 {
        return TrackShapePayload {
            track_id,
            svg_path: String::new(),
            view_box: "0 0 100 100".to_string(),
            points: pts,
            pit_in_pct: None,
            pit_exit_pct: None,
        };
    }

    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;

    for p in &pts {
        if p.x < min_x {
            min_x = p.x;
        }
        if p.y < min_y {
            min_y = p.y;
        }
        if p.x > max_x {
            max_x = p.x;
        }
        if p.y > max_y {
            max_y = p.y;
        }
    }

    let width = (max_x - min_x).max(1.0);
    let height = (max_y - min_y).max(1.0);
    let padding = width.max(height) * VIEWBOX_PADDING_FACTOR;

    let vb_x = min_x - padding;
    let vb_y = min_y - padding;
    let vb_w = width + padding * 2.0;
    let vb_h = height + padding * 2.0;

    let view_box = format!("{:.0} {:.0} {:.0} {:.0}", vb_x, vb_y, vb_w, vb_h);

    let mut d = format!("M {:.1} {:.1}", pts[0].x, pts[0].y);

    for p in &pts[1..] {
        d.push_str(&format!(" L {:.1} {:.1}", p.x, p.y));
    }

    d.push_str(" Z");

    TrackShapePayload {
        track_id,
        svg_path: d,
        view_box,
        points: pts,
        pit_in_pct: None,
        pit_exit_pct: None,
    }
}

/// Find interpolated (x, y) at the given lapDistPct along a sorted points slice.
#[allow(dead_code)]
fn get_point_at_pct(points: &[TrackPoint], pct: f32) -> (f32, f32) {
    if points.is_empty() {
        return (0.0, 0.0);
    }

    if points.len() == 1 {
        return (points[0].x, points[0].y);
    }

    let mut p = pct % 1.0;

    if p < 0.0 {
        p += 1.0;
    }

    let last_idx = points.len() - 1;

    // p is outside the stored pct range — wrap-around segment (last → first point).
    if p < points[0].pct || p > points[last_idx].pct {
        let a = &points[last_idx];
        let b = &points[0];
        let seg_len = b.pct - a.pct + 1.0;
        let mut t = (p - a.pct) / seg_len;

        if t < 0.0 {
            t += 1.0 / seg_len;
        }

        let t_clamped = t.clamp(0.0, 1.0);

        return (a.x + (b.x - a.x) * t_clamped, a.y + (b.y - a.y) * t_clamped);
    }

    let mut lo = 0usize;
    let mut hi = last_idx;

    while lo < hi.saturating_sub(1) {
        let mid = (lo + hi) / 2;

        if points[mid].pct <= p {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let a = &points[lo];
    let b = &points[hi];

    let seg_len = b.pct - a.pct;

    if seg_len <= 0.0 {
        return (a.x, a.y);
    }

    let t = ((p - a.pct) / seg_len).clamp(0.0, 1.0);

    (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use mt_model::sim::cars::{CarIdxFrame, PaceFormation, PacingFrame};

    static NO_PACING: PacingFrame = PacingFrame {
        formation: PaceFormation::NotPacing,
        car_idx_pace_line: Vec::new(),
    };
    use mt_model::sim::player::{CarDynamicsFrame, CarInputsFrame, CarStatusFrame, LapTimingFrame};
    use mt_model::sim::session::SessionSnapshot;

    fn make_processor() -> TrackShapeProcessor {
        TrackShapeProcessor::default()
    }

    fn make_dynamics(speed: f32, yaw: f32) -> CarDynamicsFrame {
        CarDynamicsFrame {
            speed,
            rpm: 3000.0,
            gear: 3,
            steering_wheel_angle: 0.0,
            velocity_x: None,
            velocity_y: None,
            velocity_z: None,
            lat_accel: None,
            long_accel: None,
            yaw: Some(yaw),
            yaw_rate: None,
            pitch: None,
            roll: None,
            shift_indicator_pct: None,
            shift_grind_rpm: None,
        }
    }

    fn make_car_inputs() -> CarInputsFrame {
        CarInputsFrame {
            throttle: 0.0,
            brake: 0.0,
            clutch: None,
            brake_abs_active: false,
        }
    }

    fn make_lap_timing(lap_dist_pct: f32) -> LapTimingFrame {
        LapTimingFrame {
            lap: None,
            lap_dist: None,
            lap_dist_pct: Some(lap_dist_pct),
            lap_current_lap_time: 30.0,
            lap_last_lap_time: None,
            lap_best_lap_time: None,
            player_car_position: None,
            player_car_class_position: None,
            lap_delta_to_session_best_live: None,
            lap_delta_to_session_optimal_live: None,
            lap_delta_to_driver_best_live: None,
            lap_delta_to_best_lap: None,
            lap_delta_to_best_lap_dd: None,
            lap_delta_to_best_lap_ok: None,
            lap_delta_to_optimal_lap: None,
            lap_delta_to_optimal_lap_dd: None,
            lap_delta_to_optimal_lap_ok: None,
            lap_delta_to_session_best_lap: None,
            lap_delta_to_session_best_lap_dd: None,
            lap_delta_to_session_best_lap_ok: None,
            lap_delta_to_session_lastl_lap: None,
            lap_delta_to_session_lastl_lap_dd: None,
            lap_delta_to_session_lastl_lap_ok: None,
            lap_delta_to_session_optimal_lap: None,
            lap_delta_to_session_optimal_lap_dd: None,
            lap_delta_to_session_optimal_lap_ok: None,
        }
    }

    fn make_car_status() -> CarStatusFrame {
        CarStatusFrame {
            fuel_level: 0.0,
            fuel_level_pct: None,
            fuel_use_per_hour: None,
            oil_temp: None,
            oil_press: None,
            water_temp: None,
            voltage: None,
            on_pit_road: Some(false),
            is_on_track: None,
            spotter: None,
            engine_warnings: None,
            player_car_sl_shift_rpm: vec![],
            player_car_sl_blink_rpm: vec![],
            flags: mt_model::sim::flags::RaceFlags::default(),
            dc_abs: None,
            dc_brake_bias: None,
            dc_traction_control: None,
            dc_throttle_shape: None,
            dc_traction_control_2: None,
            dc_engine_braking: None,
            dc_brake_bias_fine: None,
            dc_peak_brake_bias: None,
            dc_anti_roll_front: None,
            dc_anti_roll_rear: None,
            dc_brake_misc: None,
            dc_diff_entry: None,
            dc_diff_middle: None,
            dc_diff_exit: None,
            energy_ers_battery_pct: None,
            power_mgu_k: None,
            energy_battery_to_mgu_k_lap: None,
            dc_mguk_deploy_mode: None,
            drs: None,
            player_car_my_incident_count: None,
            player_car_team_incident_count: None,
        }
    }

    fn make_car_idx() -> CarIdxFrame {
        CarIdxFrame {
            car_idx_lap_dist_pct: vec![],
            car_idx_on_pit_road: vec![],
            car_idx_position: vec![],
            car_idx_class_position: vec![],
            car_idx_lap: vec![],
            car_idx_laps_completed: vec![],
            car_idx_last_lap_time: vec![],
            car_idx_best_lap_time: vec![],
            car_idx_f2_time: vec![],
            car_idx_est_time: vec![],
            car_idx_track_surface: vec![],
            car_idx_tire_compound: vec![],
            car_idx_session_flags: vec![],
            spotter: None,
        }
    }

    fn make_session(track_id: i32) -> SessionSnapshot {
        SessionSnapshot {
            track_id,
            ..SessionSnapshot::default()
        }
    }

    struct MakeCtxArgs<'a> {
        dynamics: &'a CarDynamicsFrame,
        lap_timing: &'a LapTimingFrame,
        car_status: &'a CarStatusFrame,
        session: &'a SessionSnapshot,
        car_idx: &'a CarIdxFrame,
        start_positions: &'a HashMap<i32, (i32, i32)>,
        car_inputs: &'a CarInputsFrame,
        chassis: &'a mt_model::sim::player::ChassisFrame,
        environment: &'a mt_model::sim::environment::EnvironmentFrame,
    }

    fn make_ctx(args: MakeCtxArgs) -> ComputeContext {
        ComputeContext {
            car_dynamics: args.dynamics,
            car_inputs: args.car_inputs,
            car_idx: args.car_idx,
            pacing: &NO_PACING,
            lap_timing: args.lap_timing,
            car_status: args.car_status,
            pit_service: Box::leak(Box::default()),
            chassis: args.chassis,
            environment: args.environment,
            session: args.session,
            track_length_m: 3700.0,
            car_length_m: 4.4,
            start_positions: args.start_positions,
            fuel_settings: crate::strategy::fuel::FuelSettings::default(),
            lap_delta_active: false,
            session_num: Some(0),
            session_time: None,
            session_time_remain: None,
            session_state: None,
            session_flags: None,
        }
    }

    #[test]
    fn native_geometry_integrates_simulation_time_only() {
        let mut processor = make_processor();
        let session = make_session(1);
        let dynamics = make_dynamics(20., 0.);
        let lap_timing = make_lap_timing(0.5);
        let car_status = make_car_status();
        let car_idx = make_car_idx();
        let start_positions = HashMap::new();
        let chassis = Default::default();
        let environment = Default::default();
        let car_inputs = make_car_inputs();
        let mut context = make_ctx(MakeCtxArgs {
            dynamics: &dynamics,
            lap_timing: &lap_timing,
            car_status: &car_status,
            session: &session,
            car_idx: &car_idx,
            start_positions: &start_positions,
            car_inputs: &car_inputs,
            chassis: &chassis,
            environment: &environment,
        });
        processor.command(&ProcessorCommand::ForceTrackStart);
        for time in [10., 10.02, 10.02, 10.02, 10.05] {
            context.session_time = Some(time);
            processor.compute_native(&context, true);
        }
        assert!((processor.state.y - 1.).abs() < 0.0001);
    }
    #[test]
    fn initial_state_is_idle() {
        let proc = make_processor();
        assert!(!proc.state.recording);
        assert!(!proc.state.complete);
        assert_eq!(proc.state.progress(), 0.0);
        assert!(proc.state.points.is_empty());
    }

    #[test]
    fn track_cached_flag_skips_recording() {
        let mut proc = TrackShapeProcessor::default();
        proc.command(&ProcessorCommand::TrackCached(1));
        let session = make_session(1);
        let dynamics = make_dynamics(10.0, 0.0);
        let lap_timing = make_lap_timing(0.5);
        let car_status = make_car_status();
        let car_idx = make_car_idx();
        let start_pos = HashMap::new();
        let chassis = mt_model::sim::player::ChassisFrame::default();
        let environment = mt_model::sim::environment::EnvironmentFrame::default();
        let car_inputs = make_car_inputs();

        let ctx = make_ctx(MakeCtxArgs {
            dynamics: &dynamics,
            lap_timing: &lap_timing,
            car_status: &car_status,
            session: &session,
            car_idx: &car_idx,
            start_positions: &start_pos,
            car_inputs: &car_inputs,
            chassis: &chassis,
            environment: &environment,
        });
        let _ = proc.compute(&ctx);

        assert!(
            proc.state.complete,
            "processor must be complete when track_cached was set"
        );
        assert!(
            !proc.state.recording,
            "processor must not start recording when track_cached was set"
        );
        assert_eq!(
            proc.track_cached, None,
            "track_cached must be cleared after being consumed"
        );
    }

    #[test]
    fn resets_on_track_id_change() {
        let mut proc = make_processor();
        let session2 = make_session(99);
        let dynamics = make_dynamics(10.0, 0.0);
        let lap_timing = make_lap_timing(0.5);
        let car_status = make_car_status();
        let car_idx = make_car_idx();
        let start_pos = HashMap::new();
        let chassis = mt_model::sim::player::ChassisFrame::default();
        let environment = mt_model::sim::environment::EnvironmentFrame::default();
        let car_inputs = make_car_inputs();

        proc.state.recording = true;
        proc.state.start_pct = 0.0;
        proc.last_track_id = Some(42);

        let ctx = make_ctx(MakeCtxArgs {
            dynamics: &dynamics,
            lap_timing: &lap_timing,
            car_status: &car_status,
            session: &session2,
            car_idx: &car_idx,
            start_positions: &start_pos,
            car_inputs: &car_inputs,
            chassis: &chassis,
            environment: &environment,
        });
        let _ = proc.compute(&ctx);

        assert_eq!(proc.last_track_id, Some(99));
        assert!(!proc.state.recording);
    }

    #[test]
    fn force_start_triggers_recording() {
        let mut proc = TrackShapeProcessor::default();
        proc.command(&ProcessorCommand::ForceTrackStart);

        let session = make_session(1);
        let dynamics = make_dynamics(10.0, 0.0);
        let lap_timing = make_lap_timing(0.5);
        let car_status = make_car_status();
        let car_idx = make_car_idx();
        let start_pos = HashMap::new();
        let chassis = mt_model::sim::player::ChassisFrame::default();
        let environment = mt_model::sim::environment::EnvironmentFrame::default();
        let car_inputs = make_car_inputs();

        let ctx = make_ctx(MakeCtxArgs {
            dynamics: &dynamics,
            lap_timing: &lap_timing,
            car_status: &car_status,
            session: &session,
            car_idx: &car_idx,
            start_positions: &start_pos,
            car_inputs: &car_inputs,
            chassis: &chassis,
            environment: &environment,
        });
        let _ = proc.compute(&ctx);

        assert!(proc.state.recording);
        assert!(!proc.force_start, "flag should be cleared after consume");
    }

    #[test]
    fn pit_exit_does_not_start_recording_until_clear_of_the_lane() {
        let mut proc = TrackShapeProcessor::default();

        let session = make_session(1);
        let dynamics = make_dynamics(30.0, 0.0);
        let car_idx = make_car_idx();
        let start_pos = HashMap::new();
        let chassis = mt_model::sim::player::ChassisFrame::default();
        let environment = mt_model::sim::environment::EnvironmentFrame::default();
        let car_inputs = make_car_inputs();

        let tick = |proc: &mut TrackShapeProcessor, pct: f32, on_pit_road: bool| {
            let lap_timing = make_lap_timing(pct);
            let mut car_status = make_car_status();
            car_status.on_pit_road = Some(on_pit_road);

            let ctx = make_ctx(MakeCtxArgs {
                dynamics: &dynamics,
                lap_timing: &lap_timing,
                car_status: &car_status,
                session: &session,
                car_idx: &car_idx,
                start_positions: &start_pos,
                car_inputs: &car_inputs,
                chassis: &chassis,
                environment: &environment,
            });
            let _ = proc.compute(&ctx);
        };

        // Rolling down the pit lane and out of the exit, crossing start/finish on the way.
        tick(&mut proc, 0.95, true);
        tick(&mut proc, 0.98, true);
        tick(&mut proc, 0.02, false);

        assert!(
            !proc.state.recording,
            "a start/finish crossing on the pit exit road must not start a recording"
        );

        // Once the player has been clear of the pit lane long enough, the next crossing counts.
        for _ in 0..PIT_EXIT_CLEARANCE_TICKS {
            tick(&mut proc, 0.5, false);
        }

        tick(&mut proc, 0.9, false);
        tick(&mut proc, 0.02, false);

        assert!(proc.state.recording);
    }

    #[test]
    fn pit_surfaces_gate_recording_even_when_on_pit_road_is_false() {
        for surface in [TrackSurface::InPitStall, TrackSurface::AproachingPits] {
            let mut proc = TrackShapeProcessor::default();

            let session = make_session(1);
            let dynamics = make_dynamics(30.0, 0.0);
            let start_pos = HashMap::new();
            let chassis = mt_model::sim::player::ChassisFrame::default();
            let environment = mt_model::sim::environment::EnvironmentFrame::default();
            let car_inputs = make_car_inputs();

            let tick = |proc: &mut TrackShapeProcessor, pct: f32, player_surface: TrackSurface| {
                let lap_timing = make_lap_timing(pct);
                let car_status = make_car_status();
                let mut car_idx = make_car_idx();
                car_idx.car_idx_track_surface = vec![player_surface];

                let ctx = make_ctx(MakeCtxArgs {
                    dynamics: &dynamics,
                    lap_timing: &lap_timing,
                    car_status: &car_status,
                    session: &session,
                    car_idx: &car_idx,
                    start_positions: &start_pos,
                    car_inputs: &car_inputs,
                    chassis: &chassis,
                    environment: &environment,
                });
                let _ = proc.compute(&ctx);
            };

            // on_pit_road stays false throughout — only the surface says we are in the pits.
            tick(&mut proc, 0.9, surface);
            tick(&mut proc, 0.02, surface);

            assert!(
                !proc.state.recording,
                "{surface:?} must block the automatic start at start/finish"
            );

            // Back on track, clear of the lane: the next crossing starts a recording.
            for _ in 0..PIT_EXIT_CLEARANCE_TICKS {
                tick(&mut proc, 0.5, TrackSurface::OnTrack);
            }

            tick(&mut proc, 0.9, TrackSurface::OnTrack);
            tick(&mut proc, 0.02, TrackSurface::OnTrack);

            assert!(proc.state.recording, "{surface:?}: clean lap must record");
            assert!(!proc.state.points.is_empty());

            tick(&mut proc, 0.1, surface);

            assert!(
                !proc.state.recording,
                "{surface:?} must discard the recording in progress"
            );
            assert!(proc.state.points.is_empty(), "{surface:?}: points cleared");
        }
    }

    #[test]
    fn entering_the_pit_lane_discards_the_recording_in_progress() {
        let mut proc = TrackShapeProcessor::default();
        proc.command(&ProcessorCommand::ForceTrackStart);

        let session = make_session(1);
        let dynamics = make_dynamics(30.0, 0.0);
        let car_idx = make_car_idx();
        let start_pos = HashMap::new();
        let chassis = mt_model::sim::player::ChassisFrame::default();
        let environment = mt_model::sim::environment::EnvironmentFrame::default();
        let car_inputs = make_car_inputs();

        let tick = |proc: &mut TrackShapeProcessor, pct: f32, on_pit_road: bool| {
            let lap_timing = make_lap_timing(pct);
            let mut car_status = make_car_status();
            car_status.on_pit_road = Some(on_pit_road);

            let ctx = make_ctx(MakeCtxArgs {
                dynamics: &dynamics,
                lap_timing: &lap_timing,
                car_status: &car_status,
                session: &session,
                car_idx: &car_idx,
                start_positions: &start_pos,
                car_inputs: &car_inputs,
                chassis: &chassis,
                environment: &environment,
            });
            let _ = proc.compute(&ctx);
        };

        tick(&mut proc, 0.5, false);
        assert!(proc.state.recording, "force start");

        tick(&mut proc, 0.9, true);

        assert!(
            !proc.state.recording,
            "the pit lane is not the track — the partial shape is dropped"
        );
        assert!(proc.state.points.is_empty());
    }

    #[test]
    fn records_and_completes_full_lap() {
        let mut state = TrackShapeState::default();
        state.start();

        state.tick_with_dt(10.0, 0.0, 0.0, 0.016);

        for i in 1..=110usize {
            let mut pct = i as f32 / 100.0;

            if pct > 1.0 {
                pct -= 1.0;
            }

            state.tick_with_dt(10.0, 0.5, pct, 0.016);
        }

        assert!(state.complete);
        assert!(!state.recording);

        let pts = state.sorted_points();
        assert!(!pts.is_empty());

        let start = &pts[0];
        let end = &pts[pts.len() - 1];

        assert!(
            (start.x - end.x).abs() < 0.01,
            "drift correction: start.x≈end.x"
        );
        assert!(
            (start.y - end.y).abs() < 0.01,
            "drift correction: start.y≈end.y"
        );

        for window in pts.windows(2) {
            assert!(
                window[0].pct <= window[1].pct,
                "points must be monotonically increasing by pct"
            );
        }
    }

    #[test]
    fn get_point_at_pct_interpolates_correctly() {
        let points = vec![
            TrackPoint {
                x: 0.0,
                y: 0.0,
                pct: 0.0,
            },
            TrackPoint {
                x: 10.0,
                y: 0.0,
                pct: 0.5,
            },
            TrackPoint {
                x: 20.0,
                y: 0.0,
                pct: 1.0,
            },
        ];

        let (x, _) = get_point_at_pct(&points, 0.25);
        assert!(
            (x - 5.0).abs() < 0.5,
            "midpoint between 0 and 10 should be ~5, got {x}"
        );

        let (x2, _) = get_point_at_pct(&points, 0.0);
        assert!((x2 - 0.0).abs() < 0.01);
    }
}
