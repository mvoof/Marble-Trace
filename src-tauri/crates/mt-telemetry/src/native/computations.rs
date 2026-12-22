use super::*;
use crate::{loop_state::LoopState, tick::processors::compute_context};
use mt_computations::{
    field::{driver_entries::DriverEntry, pace_car::PaceCarPitPhase},
    ComputedOutput, ProcessorCommand, ProcessorId,
};
use mt_model::{
    contract::capabilities::Capabilities,
    sim::session::{CarEntry, SessionSnapshot},
};
use std::collections::{HashMap, HashSet};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Products(u32);

impl Products {
    pub fn with(self, processor: ProcessorId) -> Self {
        Self(self.0 | (1 << processor as u32))
    }
    pub fn contains(self, processor: ProcessorId) -> bool {
        self.with(processor) == self
    }
    pub(super) fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Debug)]
pub struct Row {
    pub entry: Option<Entry>,
    pub car: Arc<CarEntry>,
    pub live: DriverEntry,
}

impl Row {
    pub fn speed(&self) -> Option<(MetresPerSecond, Origin)> {
        let speed = MetresPerSecond::new(f64::from(self.live.speed?))?;
        let origin = if self.live.is_player {
            Origin::Measured
        } else {
            Origin::Estimated
        };
        Some((speed, origin))
    }
}

#[derive(Debug, Default)]
pub struct Table {
    pub rows: Vec<Row>,
    pub player: Option<usize>,
    pub classes: usize,
    pub leader_lap: Option<i32>,
    pub best_lap_seconds: Option<f32>,
}

#[derive(Debug, Default)]
pub struct Results {
    pub positions: Option<Arc<mt_model::sim::cars::CarPositionsFrame>>,
    pub field: Option<Arc<Table>>,
    pub relative: Option<Arc<Table>>,
    pub pace_phases: HashMap<i32, PaceCarPitPhase>,
    pub pace_on_track: bool,
    pub outputs: Vec<(ProcessorId, Arc<ComputedOutput>)>,
}

impl Results {
    fn present(
        &mut self,
        live: &Live,
        session: &SessionSnapshot,
        frame: &SourceFrame,
        requested: Products,
    ) {
        use ProcessorId::*;
        if requested.contains(TrackShape) || requested.contains(Relative) {
            let mut positions = frame.car_positions.clone();
            for distance in &mut positions.car_idx_lap_dist_pct {
                if !distance.is_finite() {
                    *distance = -1.;
                }
            }
            self.positions = Some(Arc::new(positions));
        }
        let mut roster = HashMap::new();
        if requested.contains(DriverEntries) || requested.contains(Relative) {
            for car in &session.cars {
                roster.entry(car.car_idx).or_insert_with(|| {
                    let mut car = car.clone();
                    if car.lic_string.is_empty() {
                        car.lic_string = "R 0.00".into();
                    }
                    if car.lic_color.is_empty() {
                        car.lic_color = "000000".into();
                    }
                    Arc::new(car)
                });
            }
        }
        let table = |entries: &[DriverEntry]| {
            let rows: Vec<_> = entries
                .iter()
                .filter_map(|row| {
                    Some(Row {
                        entry: live.entry_for_slot(&row.car_idx.to_string()),
                        car: roster.get(&row.car_idx)?.clone(),
                        live: row.clone(),
                    })
                })
                .collect();
            Table {
                player: rows.iter().position(|row| row.live.is_player),
                classes: rows
                    .iter()
                    .map(|row| row.car.car_class_id)
                    .collect::<HashSet<_>>()
                    .len(),
                leader_lap: rows.iter().map(|row| row.live.lap).max(),
                best_lap_seconds: frame
                    .car_idx
                    .car_idx_best_lap_time
                    .iter()
                    .copied()
                    .filter(|time| time.is_finite() && *time > 0.)
                    .reduce(f32::min),
                rows,
            }
        };
        for (_, output) in &self.outputs {
            match output.as_ref() {
                ComputedOutput::DriverEntries(field) => {
                    self.field = Some(Arc::new(table(&field.entries)))
                }
                ComputedOutput::Relative(relative) => {
                    self.relative = Some(Arc::new(table(&relative.entries)))
                }
                ComputedOutput::PaceCar(pace) => {
                    for car in &pace.cars {
                        self.pace_phases.insert(car.car_idx, car.phase);
                        self.pace_on_track |= car.phase == PaceCarPitPhase::OnTrack;
                    }
                }
                _ => {}
            }
        }
    }

    pub fn output(&self, id: ProcessorId) -> Option<&ComputedOutput> {
        self.outputs
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, value)| value.as_ref())
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot(pub Arc<Results>);
impl Snapshot {
    pub(super) fn select(&self, demand: Products, union: Products) -> Option<Self> {
        use ProcessorId::*;
        if demand == Products::default() {
            return None;
        }
        if demand == union {
            return Some(self.clone());
        }
        let mut selected = Results::default();
        if demand.contains(TrackShape) || demand.contains(Relative) {
            selected.positions = self.0.positions.clone();
        }
        for (id, output) in &self.0.outputs {
            if demand.contains(*id) {
                selected.outputs.push((*id, output.clone()));
            }
        }
        if demand.contains(DriverEntries) {
            selected.field = self.0.field.clone();
        }
        if demand.contains(Relative) {
            selected.relative = self.0.relative.clone();
        }
        if demand.contains(PaceCar) {
            selected.pace_phases.clone_from(&self.0.pace_phases);
            selected.pace_on_track = self.0.pace_on_track;
        }
        Some(Self(Arc::new(selected)))
    }
}
impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub(super) struct Computations {
    state: LoopState,
    session: Session,
    target: Option<Target>,
    incident_step: Option<i64>,
    slots: HashMap<i32, Entry>,
    retained: Vec<(ProcessorId, Arc<ComputedOutput>)>,
}

impl Computations {
    pub(super) fn new(live: &Live) -> Self {
        Self {
            state: LoopState::new(Default::default()),
            session: live.session(),
            target: live.target(),
            incident_step: None,
            slots: HashMap::new(),
            retained: Vec::new(),
        }
    }

    fn prepare(&mut self, live: &Live, session: &SessionSnapshot) {
        use ProcessorId::*;
        if self.session != live.session() {
            *self = Self::new(live);
        }
        let state = &mut self.state;
        if self.target != live.target() {
            state.registry.reset_matching(|id| {
                matches!(
                    id,
                    Coach | CornerSpeeds | LapDelta | TrackShape | ReferenceLap | SafetyRating
                )
            });
            state.pending_reference = Some(state.references.active().cloned());
            self.target = live.target();
        }
        state.update_start_positions(session);
        for car in &session.cars {
            let slot = car.car_idx;
            if let Some(entry) = live.entry_for_slot(&slot.to_string()) {
                if self
                    .slots
                    .insert(slot, entry)
                    .is_some_and(|old| old != entry)
                {
                    state.registry.forget_slot(slot);
                    state.start_positions.remove(&slot);
                    self.incident_step = None;
                    if slot == session.player_car_idx {
                        state.registry.reset_matching(|id| {
                            matches!(
                                id,
                                Fuel | LapLog
                                    | PitStops
                                    | SafetyRating
                                    | Coach
                                    | CornerSpeeds
                                    | LapDelta
                                    | ReferenceLap
                                    | TrackShape
                            )
                        });
                        state.references = Default::default();
                        state.pending_reference = Some(None);
                        self.retained.retain(|(id, _)| *id != ReferenceLap);
                    }
                }
            }
        }
    }

    pub(super) fn advance(
        &mut self,
        live: &Live,
        frame: &SourceFrame,
        session: &SessionSnapshot,
        config: TelemetryConfig,
        requested: Products,
        capabilities: Capabilities,
    ) -> Option<Snapshot> {
        use ProcessorId::*;
        self.prepare(live, session);
        let state = &mut self.state;
        // The incident detector measures a ten-sample window at 100 ms per
        // sample. Repeated frames during a pause must not advance its timers.
        let step = frame
            .session
            .session_time
            .filter(|time| time.is_finite())
            .map(|time| (time * 10.).floor() as i64);
        let sample_incidents = step.is_some() && self.incident_step != step;
        self.incident_step = step;
        if step.is_none() {
            self.retained.retain(|(id, _)| *id != Incidents);
        }
        let car_name = session
            .cars
            .iter()
            .find(|car| car.car_idx == session.player_car_idx)
            .map_or("", |car| car.car_screen_name.as_str());
        let change = state.references.load(
            session.track_id,
            car_name,
            Default::default(),
            frame.environment.track_wetness,
        );
        state.note_reference(change);
        if let Some(reference) = state.pending_reference.take() {
            state
                .registry
                .command(ProcessorCommand::ActiveReference(reference));
        }
        let context = compute_context(
            frame,
            session,
            session.track_length_m,
            &state.start_positions,
            config,
            true,
        );
        let mut results = Results::default();
        let mut recorded = None;
        state.registry.run_native(
            capabilities,
            &context,
            |id| match id {
                Proximity => requested.contains(id),
                Incidents => sample_incidents,
                _ => true,
            },
            |id, output| {
                if let ComputedOutput::ReferenceLap(lap) = &output {
                    recorded = Some(lap.clone());
                }
                if matches!(
                    output,
                    ComputedOutput::Incidents(_)
                        | ComputedOutput::ReferenceLap(_)
                        | ComputedOutput::TrackShape(_)
                        | ComputedOutput::PitLanePct { .. }
                ) {
                    self.retained.retain(|(_, previous)| {
                        std::mem::discriminant(previous.as_ref()) != std::mem::discriminant(&output)
                    });
                    self.retained.push((id, Arc::new(output)));
                } else if requested.contains(id) {
                    results.outputs.push((id, Arc::new(output)));
                }
            },
        );
        if let Some(lap) = recorded {
            let change = state.references.record(lap);
            state.note_reference(change);
        }
        if requested == Products::default() {
            return None;
        }
        results.outputs.extend(
            self.retained
                .iter()
                .filter(|(id, _)| requested.contains(*id))
                .cloned(),
        );
        results.present(live, session, frame, requested);
        Some(Snapshot(Arc::new(results)))
    }
}
