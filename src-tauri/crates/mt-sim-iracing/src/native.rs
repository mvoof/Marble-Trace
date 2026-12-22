use crate::frame_map::DeclaredVars;
use crate::pit_command::IracingPitCommander;
use crate::session_parse::{parse_with_ids, Identity};
use crate::source::IracingSource;
use kerb::iracing::IracingFrame;
use mt_model::sim::live::*;
use mt_source::{live::*, ParsedSession, SourceFrame};
use mt_source::{raw::RawVarMeta, PitCommander, SourceReadResult, TelemetrySource};
use std::collections::{HashMap, HashSet};
use std::env::var_os;
use std::mem::take;
use std::time::{Duration, Instant};

const SPEED: &str = "Speed";
const FUEL: &str = "FuelLevel";
const THROTTLE: &str = "Throttle";
const ENGINE_SPEED: &str = "RPM";

#[derive(Default, Clone, Copy)]
pub struct Context {
    pub camera: Option<i32>,
    pub driving: bool,
    pub replay: bool,
    pub replay_time: Option<Duration>,
    pub replay_session: Option<i32>,
}

#[derive(PartialEq, Eq)]
struct Seat {
    identity: Identity,
    model: i32,
    class: i32,
    number: String,
}

struct Roster {
    parsed: ParsedSession,
    identities: HashMap<i32, Identity>,
}

/// One projection per SDK connection. The owner keeps Live across connections.
pub struct Projection {
    channels: HashSet<String>,
    roster: Option<Roster>,
    entries: HashMap<i32, (Seat, Entry)>,
    dirty: bool,
    timeline: Option<(Option<i32>, Option<i32>, bool)>,
    last_time: Option<Duration>,
    generation: Option<Session>,
}

impl Projection {
    pub fn new<'name>(channels: impl IntoIterator<Item = &'name str>) -> Self {
        Self {
            channels: channels.into_iter().map(str::to_owned).collect(),
            roster: None,
            entries: HashMap::new(),
            dirty: false,
            timeline: None,
            last_time: None,
            generation: None,
        }
    }

    pub fn catalogue(&self) -> Catalogue {
        let mut catalogue = Catalogue::default();
        for (signal, name) in [
            (Signal::Speed, SPEED),
            (Signal::Fuel, FUEL),
            (Signal::EngineSpeed, ENGINE_SPEED),
            (Signal::Throttle, THROTTLE),
        ] {
            let support = if self.channels.is_empty() {
                Support::Unknown
            } else if self.channels.contains(name) {
                Support::Supported
            } else {
                Support::Unsupported
            };
            catalogue.declare(Game::IRacing, signal, support, false);
        }
        catalogue
    }

    pub fn session(&mut self, yaml: &str) -> bool {
        self.roster = parse_with_ids(yaml)
            .filter(|(parsed, _)| !parsed.snapshot.cars.is_empty())
            .map(|(parsed, identities)| Roster { parsed, identities });
        self.dirty = true;
        self.roster.is_some()
    }

    pub fn parsed(&self) -> Option<&ParsedSession> {
        self.roster.as_ref().map(|roster| &roster.parsed)
    }

    fn refresh(&mut self, live: &mut Live, target: Target) {
        let session = live.session();
        let mut previous = take(&mut self.entries);
        if let Some(roster) = &self.roster {
            let snapshot = &roster.parsed.snapshot;
            for car in &snapshot.cars {
                let slot = car.car_idx;
                if slot < 0 || car.is_spectator || car.is_pace_car {
                    continue;
                }
                let identity = roster.identities.get(&slot).copied().unwrap_or_default();
                let seat = Seat {
                    identity,
                    model: car.car_id,
                    class: car.car_class_id,
                    number: car.car_number.clone(),
                };
                let continuity = match previous.remove(&slot) {
                    Some((old, entry))
                        if old.model == seat.model
                            && old.class == seat.class
                            && old.number == seat.number
                            && old.identity.team == identity.team
                            && ((snapshot.team_racing && identity.team.is_some())
                                || (identity.driver.is_some()
                                    && identity.driver == old.identity.driver)) =>
                    {
                        Continuity::Confirmed(entry)
                    }
                    _ => Continuity::New,
                };
                let occupant = Occupant {
                    driver: identity.driver.map(|driver| Driver(session, driver)),
                    team: identity.team.map(|team| Team(session, team)),
                    model: u64::try_from(car.car_id)
                        .ok()
                        .map(|model| CarModel(session, model)),
                    class: u64::try_from(car.car_class_id)
                        .ok()
                        .map(|class| Class(session, class)),
                };
                if let Some(entry) = live.register(target, &slot.to_string(), occupant, continuity)
                {
                    self.entries.insert(slot, (seat, entry));
                }
            }
        }
        for (_, entry) in previous.into_values() {
            live.retire(target, entry);
        }
        self.dirty = false;
    }

    pub fn apply(
        &mut self,
        live: &mut Live,
        frame: &SourceFrame,
        context: Context,
        received: Duration,
    ) {
        if live.selected() != Some(Game::IRacing) {
            return;
        }
        let Some(mut target) = live.target() else {
            return;
        };
        let snapshot = self.parsed().map(|parsed| &parsed.snapshot);
        let event = snapshot.and_then(|snapshot| snapshot.sub_session_id);
        let player = snapshot.map(|snapshot| snapshot.player_car_idx);
        let (number, simulation) = if context.replay {
            (context.replay_session, context.replay_time)
        } else {
            (
                frame.session.session_num,
                frame
                    .session
                    .session_time
                    .and_then(|time| Duration::try_from_secs_f64(time).ok()),
            )
        };
        let timeline = (event, number, context.replay);
        if self.timeline != Some(timeline)
            || self.generation != Some(live.session())
            || simulation
                .zip(self.last_time)
                .is_some_and(|(current, last)| current < last)
        {
            let Some(fresh) = live.new_session(target) else {
                return;
            };
            target = fresh;
            self.entries.clear();
            self.dirty = true;
            self.timeline = Some(timeline);
            self.generation = Some(live.session());
            self.last_time = None;
        }
        self.last_time = simulation.or(self.last_time);
        let previous = live.roles().controlled;
        let driver = previous.and_then(|entry| live.roster().get(&entry)?.driver);
        if self.dirty {
            self.refresh(live, target);
        }
        let resolve = |slot| self.entries.get(&slot).map(|(_, entry)| *entry);
        let user_entry = player
            .filter(|slot| Some(*slot) == frame.session.player_car_idx)
            .and_then(resolve);
        let controlled = user_entry.filter(|_| context.driving && !context.replay);
        if let Some(entry) =
            previous.filter(|entry| Some(*entry) != controlled && live.roster().contains_key(entry))
        {
            live.apply(
                target,
                entry,
                self.update(
                    None,
                    Stamp {
                        received,
                        simulation,
                    },
                ),
            );
        }
        if previous != controlled
            || driver != controlled.and_then(|entry| live.roster().get(&entry)?.driver)
        {
            let Some(fresh) = live.revoke(target) else {
                return;
            };
            target = fresh;
        }
        live.set_roles(
            target,
            Roles {
                user_entry,
                controlled,
                observed: context.camera.and_then(resolve),
                ..Default::default()
            },
        );
        let Some(entry) = controlled else { return };
        live.apply(
            target,
            entry,
            self.update(
                Some(frame),
                Stamp {
                    received,
                    simulation,
                },
            ),
        );
    }

    fn update(&self, frame: Option<&SourceFrame>, stamp: Stamp) -> Update {
        let mut update = Update::stamp(stamp);
        update.speed = self.sample(
            SPEED,
            frame.map(|frame| frame.car_dynamics.speed),
            MetresPerSecond::new,
        );
        update.fuel = self.sample(
            FUEL,
            frame.map(|frame| frame.car_status.fuel_level),
            Litres::new,
        );
        update.throttle = self.sample(
            THROTTLE,
            frame.map(|frame| frame.car_inputs.throttle),
            PedalFraction::new,
        );
        update.engine_speed = self.sample(
            ENGINE_SPEED,
            frame.map(|frame| frame.car_dynamics.rpm),
            RevolutionsPerMinute::new,
        );
        update
    }

    fn sample<Value>(
        &self,
        name: &str,
        value: Option<f32>,
        unit: fn(f64) -> Option<Value>,
    ) -> Change<Value> {
        if self.channels.is_empty() {
            return Change::Unchanged;
        }
        if !self.channels.contains(name) {
            return Change::Unsupported;
        }
        Change::Set(
            value
                .map(f64::from)
                .and_then(unit)
                .map_or(Reading::Missing, |value| {
                    Reading::Current(value, Origin::Measured)
                }),
        )
    }
}

impl Context {
    pub(crate) fn from_frame(frame: &IracingFrame, vars: &DeclaredVars) -> Self {
        Self {
            camera: vars.contains("CamCarIdx").then_some(frame.cam_car_idx),
            driving: vars.contains("IsOnTrack")
                && vars.contains("PlayerCarIdx")
                && vars.contains("IsReplayPlaying")
                && frame.is_on_track,
            replay: vars.contains("IsReplayPlaying") && frame.is_replay_playing,
            replay_time: vars
                .contains("ReplaySessionTime")
                .then(|| Duration::try_from_secs_f64(frame.replay_session_time).ok())
                .flatten(),
            replay_session: vars
                .contains("ReplaySessionNum")
                .then_some(frame.replay_session_num),
        }
    }
}

/// Open only after selecting iRacing. Drop before scanning for another game.
/// Reuse the owner's monotonic epoch and Live on every connection.
pub struct Native<'owner> {
    source: IracingSource,
    live: &'owner mut Live,
    projection: Projection,
    clock: Instant,
    retry_session: bool,
    disconnected: bool,
}

impl<'owner> Native<'owner> {
    pub fn connect(live: &'owner mut Live, clock: Instant) -> Option<Self> {
        if live.selected().is_some_and(|game| game != Game::IRacing)
            || var_os("MARBLE_TRACE_REPLAY").is_some()
        {
            return None;
        }
        let source = IracingSource::try_connect()?;
        let projection = Projection::new(source.raw_var_meta().iter().map(|var| var.name.as_str()));
        live.scan(
            Mode::Manual(Game::IRacing),
            &[(Game::IRacing, Presence::Loading)],
        );
        Some(Self {
            source,
            live,
            projection,
            clock,
            retry_session: true,
            disconnected: false,
        })
    }

    pub fn live(&self) -> &Live {
        self.live
    }
    pub fn parsed(&self) -> Option<&ParsedSession> {
        self.projection.parsed()
    }
    pub fn capabilities(&self) -> mt_model::contract::capabilities::Capabilities {
        self.source.capabilities()
    }
    pub fn variables(&self) -> Vec<RawVarMeta> {
        self.source.raw_var_meta()
    }
    pub fn catalogue(&self) -> Catalogue {
        self.projection.catalogue()
    }

    fn presence(&mut self, presence: Presence) {
        self.live
            .scan(Mode::Manual(Game::IRacing), &[(Game::IRacing, presence)]);
    }

    pub fn read_frame(&mut self, timeout_ms: u32) -> SourceReadResult<SourceFrame> {
        if self.disconnected {
            return SourceReadResult::Disconnected;
        }
        let result = self.source.read_frame(timeout_ms);
        match &result {
            SourceReadResult::Frame(frame) => {
                let received = self.clock.elapsed();
                if self.retry_session || self.source.session_changed() {
                    self.retry_session = !self
                        .source
                        .poll_session()
                        .is_some_and(|yaml| self.projection.session(&yaml));
                }
                if self.retry_session || self.source.session_changed() {
                    self.presence(Presence::Loading);
                    return SourceReadResult::NotReady;
                }
                self.presence(Presence::Ready);
                self.projection
                    .apply(self.live, frame, self.source.context, received);
            }
            SourceReadResult::NotReady => self.presence(Presence::Interrupted),
            SourceReadResult::Disconnected => {
                self.disconnected = true;
                self.live.detach(Game::IRacing);
            }
        }
        result
    }

    /// Check the queued target on the owner thread immediately before broadcast.
    pub fn dispatch(
        &mut self,
        target: Target,
        send: impl FnOnce(&dyn PitCommander) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut result = Err("inactive iRacing driver".to_owned());
        if self.live.roles().controlled.is_some() && !self.source.session_changed() {
            self.live
                .dispatch(target, |_| result = send(&IracingPitCommander));
        }
        result
    }
}

impl Drop for Native<'_> {
    fn drop(&mut self) {
        if !self.disconnected {
            self.live.detach(Game::IRacing);
        }
    }
}
