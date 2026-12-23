use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::field::car_speed::CarSpeedTracker;
use crate::field::driver_entries::{self, DriverEntriesState, DriverEntry};
use crate::field::pit_timing::PitTimingTracker;
use crate::{ComputeContext, ComputedOutput, Processor, ProcessorId, TickRate};
use mt_model::contract::capabilities::Capabilities;

/// Relative frame — emitted at 10 Hz in `TelemetryBundle.relative`.
///
/// Entries are sorted by `relative_lap_dist` descending so that cars ahead
/// of the player appear first (positive values), the player is in the middle,
/// and cars behind (negative values) appear last.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "dev", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RelativeFrame {
    /// Entries sorted by `relative_lap_dist` descending.
    pub entries: Vec<DriverEntry>,
    /// The `car_idx` of the player's car.
    pub player_car_idx: i32,
}

/// Computes the relative entry list from already-computed standings entries.
///
/// The player's `relative_lap_dist` is 0.0. Entries ahead have a positive
/// value; entries behind have a negative value. Sorted descending so that
/// the furthest-ahead car is first and the furthest-behind car is last.
///
/// Wrap-around near the 0/1 lap boundary is handled in `driver_entries` when
/// `relative_lap_dist` is computed. Example: player at 0.98, car at 0.02 →
/// raw diff = 0.02 - 0.98 = -0.96, then -0.96 + 1.0 = 0.04 (car is 4%
/// ahead, not 96% behind).
pub fn compute(entries: &[DriverEntry], player_car_idx: i32) -> RelativeFrame {
    let mut sorted: Vec<DriverEntry> = entries
        .iter()
        .filter(|entry| entry.is_player || entry.relative_lap_dist.is_some())
        .cloned()
        .collect();

    sorted.sort_by(|a, b| {
        b.relative_lap_dist
            .partial_cmp(&a.relative_lap_dist)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    RelativeFrame {
        entries: sorted,
        player_car_idx,
    }
}

/// Processor that derives the relative list from the standings output.
///
/// Runs at 10 Hz — same cadence as standings so the data is always fresh.
/// Required capability: `RELATIVE` (already set by `IracingSource`).
pub struct RelativeProcessor {
    state: Mutex<DriverEntriesState>,
    speeds: CarSpeedTracker,
    pit_timing: PitTimingTracker,
}

impl Default for RelativeProcessor {
    fn default() -> Self {
        Self {
            state: Mutex::new(DriverEntriesState::default()),
            speeds: CarSpeedTracker::default(),
            pit_timing: PitTimingTracker::default(),
        }
    }
}

impl Processor for RelativeProcessor {
    fn forget_slot(&mut self, slot: i32) {
        mt_model::utils::lock_or_recover(&self.state).forget_slot(slot);
        self.speeds.forget_slot(slot);
        self.pit_timing.forget_slot(slot);
    }

    fn id(&self) -> ProcessorId {
        ProcessorId::Relative
    }

    fn required(&self) -> Capabilities {
        Capabilities::RELATIVE
    }

    fn rate(&self) -> TickRate {
        TickRate::Hz10
    }

    fn compute(&mut self, ctx: &ComputeContext) -> Option<ComputedOutput> {
        let player_car_idx = ctx.session.player_car_idx;
        let drivers = &ctx.session.cars;

        if drivers.is_empty() {
            return None;
        }

        let mut standings_frame = driver_entries::compute(
            ctx.car_idx,
            ctx.session,
            ctx.start_positions,
            false,
            ctx.session_state,
            &self.state,
        );

        self.speeds.apply(
            &mut standings_frame.entries,
            ctx.session_time,
            ctx.track_length_m,
            ctx.car_dynamics.speed,
        );

        // The relative table carries the same pit timing as the standings; the
        // lane loss travels on the standings frame alone.
        self.pit_timing.apply(
            &mut standings_frame.entries,
            ctx.session_time,
            ctx.session_num,
        );

        let frame = compute(&standings_frame.entries, player_car_idx);

        Some(ComputedOutput::Relative(frame))
    }

    fn reset(&mut self) {
        if let Ok(mut locked) = self.state.lock() {
            *locked = DriverEntriesState::default();
        }

        self.speeds.reset();
        self.pit_timing.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::driver_entries::DriverEntry;
    use mt_model::sim::enums::{PitState, TrackSurface};

    fn make_entry(car_idx: i32, lap_dist_pct: f32, is_player: bool) -> DriverEntry {
        let player_lap_dist = 0.0_f32; // placeholder; relative_lap_dist set manually below
        DriverEntry {
            car_idx,
            car_class_id: 0,
            tire_compound: String::new(),
            position: 0,
            class_position: 0,
            live_position: 0,
            live_class_position: 0,
            start_pos_overall: None,
            start_pos_class: None,
            lap: 0,
            lap_dist_pct: (lap_dist_pct >= 0.0).then_some(lap_dist_pct),
            last_lap_time: None,
            best_lap_time: None,
            qualify_time: None,
            f2_time: 0.0,
            est_time: 0.0,
            track_surface: TrackSurface::OnTrack,
            i_rating: 0,
            is_player,
            on_pit_road: false,
            estimated_ir_delta_live: None,
            estimated_ir_delta_official: None,
            player_ir_delta_live: None,
            player_ir_delta_official: None,
            relative_lap_dist: Some({
                // Compute relative_lap_dist relative to player_lap_dist=0.0
                let mut diff = lap_dist_pct - player_lap_dist;
                if diff < -0.5 {
                    diff += 1.0;
                }
                if diff > 0.5 {
                    diff -= 1.0;
                }
                diff
            }),
            class_est_lap_time: 0.0,
            raw_flags: 0,
            results_position_lap: None,
            results_position_time: None,
            is_retired: false,
            is_finished: false,
            is_towed: false,
            pit_state: PitState::None,
            speed: None,
            pit_lap: None,
            pit_elapsed_s: None,
            last_pit_s: None,
        }
    }

    #[test]
    fn test_sorting_descending_by_relative_lap_dist() {
        let entries = vec![
            make_entry(0, 0.0, true),  // player, relative = 0.0
            make_entry(1, 0.1, false), // ahead by 0.1
            make_entry(2, 0.9, false), // relative = 0.9 - 1.0 = -0.1 (behind)
        ];

        let frame = compute(&entries, 0);

        assert_eq!(frame.entries[0].car_idx, 1); // +0.1 (most ahead)
        assert_eq!(frame.entries[1].car_idx, 0); // 0.0 (player)
        assert_eq!(frame.entries[2].car_idx, 2); // -0.1 (behind)
    }

    #[test]
    fn test_relative_lap_dist_wraparound_near_start_finish() {
        // Player at 0.98, car at 0.02 → car is 4% ahead, not 96% behind
        let player_lap_dist = 0.98_f32;
        let car_lap_dist = 0.02_f32;

        let mut diff = car_lap_dist - player_lap_dist;
        if diff < -0.5 {
            diff += 1.0;
        }
        if diff > 0.5 {
            diff -= 1.0;
        }

        // diff = 0.02 - 0.98 = -0.96 → +1.0 = 0.04
        assert!((diff - 0.04).abs() < 1e-5, "expected 0.04, got {diff}");
    }

    #[test]
    fn test_relative_lap_dist_wraparound_player_ahead_of_zero() {
        // Player at 0.02, car at 0.98 → car is 4% behind
        let player_lap_dist = 0.02_f32;
        let car_lap_dist = 0.98_f32;

        let mut diff = car_lap_dist - player_lap_dist;
        if diff < -0.5 {
            diff += 1.0;
        }
        if diff > 0.5 {
            diff -= 1.0;
        }

        // diff = 0.98 - 0.02 = 0.96 → -1.0 = -0.04
        assert!((diff - (-0.04)).abs() < 1e-5, "expected -0.04, got {diff}");
    }

    #[test]
    fn test_correct_fields_in_output() {
        let entry = make_entry(5, 0.25, false);

        let frame = compute(&[entry], 0);

        assert_eq!(frame.player_car_idx, 0);
        assert_eq!(frame.entries.len(), 1);
        assert_eq!(frame.entries[0].car_idx, 5);
        assert_eq!(frame.entries[0].lap_dist_pct, Some(0.25));
    }

    #[test]
    fn test_empty_entries() {
        let frame = compute(&[], 0);

        assert!(frame.entries.is_empty());
        assert_eq!(frame.player_car_idx, 0);
    }
}
