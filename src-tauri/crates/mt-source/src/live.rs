//! Run scans, updates and final command dispatch on the source owner thread.
use mt_model::sim::live::*;
use std::collections::HashMap;

pub enum Continuity {
    New,
    Confirmed(Entry),
}

#[derive(Default)]
struct State {
    slots: HashMap<String, Entry>,
    roster: HashMap<Entry, Occupant>,
    serial: u64,
    data: HashMap<Entry, Dynamics>,
    last: Option<Stamp>,
    roles: Roles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Manual(Game),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Ready,
    Paused,
    Loading,
    Interrupted,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Idle,
    Choose,
    Waiting(Game),
    Selected(Game, Presence),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    game: Game,
    epoch: u64,
}

#[derive(Default)]
pub struct Live {
    state: State,
    generation: u64,
    connection: u64,
    connected: bool,
    selected: Option<Game>,
    ready: bool,
    epoch: u64,
}

impl Live {
    pub fn selected(&self) -> Option<Game> {
        self.selected
    }

    /// One snapshot of probes. A missing probe never confirms process exit.
    pub fn scan(&mut self, mode: Mode, probes: &[(Game, Presence)]) -> Selection {
        let presence = |game| {
            probes
                .iter()
                .find(|probe| probe.0 == game)
                .map_or(Presence::Interrupted, |probe| probe.1)
        };
        let mut available = [Game::IRacing, Game::Lmu, Game::AcEvo]
            .into_iter()
            .filter(|game| presence(*game).available());
        let next = match mode {
            Mode::Manual(game) => Some(game),
            Mode::Auto => self
                .selected
                .filter(|game| self.connected && presence(*game) != Presence::Closed)
                .or_else(|| {
                    let single = available.next()?;
                    available.next().is_none().then_some(single)
                }),
        };
        let ready = next.is_some_and(|game| presence(game) == Presence::Ready);
        if self.selected != next || self.ready != ready {
            self.epoch += 1;
        }
        if self.selected != next
            || next.is_some_and(|game| presence(game) == Presence::Closed && self.connected)
        {
            self.connection += 1;
            self.reset();
        }
        self.connected = next.is_some_and(|game| match presence(game) {
            Presence::Closed => false,
            Presence::Interrupted => self.selected == next && self.connected,
            _ => true,
        });
        self.selected = next;
        self.ready = ready;
        match next {
            None if probes.iter().any(|probe| probe.1.available()) => Selection::Choose,
            None => Selection::Idle,
            Some(game) if matches!(presence(game), Presence::Interrupted | Presence::Closed) => {
                Selection::Waiting(game)
            }
            Some(game) => Selection::Selected(game, presence(game)),
        }
    }

    pub fn target(&self) -> Option<Target> {
        self.selected.filter(|_| self.ready).map(|game| Target {
            game,
            epoch: self.epoch,
        })
    }

    pub fn dispatch(&self, target: Target, send: impl FnOnce(Game)) -> bool {
        if self.target() != Some(target) {
            return false;
        }
        send(target.game);
        true
    }
}

impl Live {
    fn reset(&mut self) {
        self.generation += 1;
        self.epoch += 1;
        self.state = State::default();
    }

    /// The SDK handle was discarded. Preserve selection until process exit
    /// is confirmed, but never let a replacement handle inherit its state.
    pub fn detach(&mut self, game: Game) {
        if self.selected == Some(game) && self.connected {
            self.ready = false;
            self.connection += 1;
            self.reset();
        }
    }

    pub fn connection(&self) -> Option<Connection> {
        self.connected.then_some(Connection(self.connection))
    }
    pub fn session(&self) -> Session {
        Session(self.generation)
    }
    pub fn new_session(&mut self, target: Target) -> Option<Target> {
        if self.target() != Some(target) {
            return None;
        }
        self.reset();
        self.target()
    }

    pub fn roles(&self) -> &Roles {
        &self.state.roles
    }
    pub fn set_roles(&mut self, target: Target, mut roles: Roles) -> bool {
        if self.target() != Some(target)
            || roles.user.is_some_and(|driver| driver.0 != self.session())
            || roles
                .entries_mut()
                .into_iter()
                .filter_map(|role| *role)
                .any(|entry| !self.state.roster.contains_key(&entry))
        {
            return false;
        }
        self.state.roles = roles;
        true
    }

    pub fn roster(&self) -> &HashMap<Entry, Occupant> {
        &self.state.roster
    }

    pub fn entry_for_slot(&self, slot: &str) -> Option<Entry> {
        self.state.slots.get(slot).copied()
    }
    /// Revoke queued actions when control moves without changing sessions.
    pub fn revoke(&mut self, target: Target) -> Option<Target> {
        if self.target() != Some(target) {
            return None;
        }
        self.epoch += 1;
        self.target()
    }

    pub fn retire(&mut self, target: Target, entry: Entry) -> bool {
        if self.target() != Some(target) || self.state.roster.remove(&entry).is_none() {
            return false;
        }
        self.state.slots.retain(|_, current| *current != entry);
        self.state.data.remove(&entry);
        for role in self.state.roles.entries_mut() {
            if *role == Some(entry) {
                *role = None;
            }
        }
        true
    }

    pub fn register(
        &mut self,
        target: Target,
        slot: &str,
        occupant: Occupant,
        continuity: Continuity,
    ) -> Option<Entry> {
        if self.target() != Some(target) {
            return None;
        }
        if [
            occupant.driver.map(|driver| driver.0),
            occupant.team.map(|team| team.0),
            occupant.model.map(|model| model.0),
            occupant.class.map(|class| class.0),
        ]
        .into_iter()
        .flatten()
        .any(|session| session != self.session())
        {
            return None;
        }
        let current = self.state.slots.get(slot).copied();
        let entry = match continuity {
            Continuity::Confirmed(entry) if Some(entry) == current => entry,
            Continuity::Confirmed(_) => return None,
            Continuity::New => {
                if let Some(previous) = current {
                    self.state.roster.remove(&previous);
                    self.state.data.remove(&previous);
                    for role in self.state.roles.entries_mut() {
                        if *role == Some(previous) {
                            *role = None;
                        }
                    }
                }
                self.state.serial += 1;
                let entry = Entry {
                    session: self.session(),
                    serial: self.state.serial,
                };
                self.state.slots.insert(slot.to_owned(), entry);
                entry
            }
        };
        self.state.roster.insert(entry, occupant);
        Some(entry)
    }
}

impl Live {
    pub fn data(&self, entry: Entry) -> Option<&Dynamics> {
        self.state.data.get(&entry)
    }
    /// Submit groups in receipt order. A rewind rejects the crossing group.
    /// Register the roster again before resubmitting it with the fresh target.
    pub fn apply(&mut self, target: Target, entry: Entry, update: Update) -> bool {
        if self.target() != Some(target) || !self.state.roster.contains_key(&entry) {
            return false;
        }
        let mut stamp = update.stamp;
        if let Some(last) = self.state.last {
            if stamp.received < last.received {
                return false;
            }
            if stamp
                .simulation
                .zip(last.simulation)
                .is_some_and(|(current, previous)| current < previous)
            {
                // The roster may now refer to a future driver or slot occupant.
                self.reset();
                return false;
            }
            stamp.simulation = stamp.simulation.or(last.simulation);
        }
        self.state.last = Some(stamp);
        self.state.data.entry(entry).or_default().merge(update);
        true
    }
}

impl Presence {
    fn available(self) -> bool {
        matches!(self, Self::Ready | Self::Paused | Self::Loading)
    }
}
