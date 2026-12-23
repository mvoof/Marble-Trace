//! Native telemetry, independent of the legacy serialized SimType.
use std::collections::HashMap;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Game {
    IRacing,
    Lmu,
    AcEvo,
}

macro_rules! local_ids {
    ($($name:ident),*) => {$(
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub struct $name(pub Session, pub u64);
    )*};
}
// Interpret local keys only inside their enclosing Session.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Connection(pub u64);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Session(pub u64);
local_ids!(Event, Driver, Team, CarModel, Class, Track, Layout);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Entry {
    pub session: Session,
    pub serial: u64,
}

/// Only for confirmed cross-session identifiers, never slot numbers.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct External<Key> {
    pub game: Game,
    pub key: Key,
}

#[derive(Default, Debug)]
pub struct Occupant {
    pub driver: Option<Driver>,
    pub team: Option<Team>,
    pub model: Option<CarModel>,
    pub class: Option<Class>,
}

#[derive(Default, Debug)]
pub struct Roles {
    pub user: Option<Driver>,
    pub user_entry: Option<Entry>,
    pub controlled: Option<Entry>,
    pub observed: Option<Entry>,
    pub reference: Option<Entry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Support {
    #[default]
    Unknown,
    Unsupported,
    Supported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Measured,
    Computed,
    Estimated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub received: Duration,
    pub simulation: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Reading<Value> {
    #[default]
    Missing,
    Current(Value, Origin),
    Stale(Value, Origin),
}

#[derive(Clone, Copy, Debug, Default)]
pub enum Change<Value> {
    #[default]
    Unchanged,
    Unsupported,
    Set(Reading<Value>),
}

#[derive(Clone, Copy, Debug)]
pub struct Sample<Value> {
    pub support: Support,
    pub reading: Reading<Value>,
    pub stamp: Option<Stamp>,
}

impl<Value> Default for Sample<Value> {
    fn default() -> Self {
        Self {
            support: Support::Unknown,
            reading: Reading::Missing,
            stamp: None,
        }
    }
}

impl<Value: Copy> Sample<Value> {
    pub fn value(&self) -> Option<Value> {
        match self.reading {
            Reading::Current(value, _) => Some(value),
            _ => None,
        }
    }
    fn update(&mut self, change: Change<Value>, stamp: Stamp) {
        let (support, reading) = match change {
            Change::Unchanged => return,
            Change::Unsupported => (Support::Unsupported, Reading::Missing),
            Change::Set(reading) => (Support::Supported, reading),
        };
        *self = Self {
            support,
            reading,
            stamp: Some(stamp),
        };
    }
}

/// A capability can be known from the adapter before any sample arrives.
/// Test evidence belongs to a specific game and configuration.
#[derive(Clone, Copy, Debug)]
pub struct Capability {
    pub signal: Signal,
    pub name: &'static str,
    pub unit: &'static str,
    pub support: Support,
    pub verified: bool,
}

macro_rules! signals {
    ($($signal:ident, $field:ident: $unit:ident => $symbol:literal),+ $(,)?) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq)]
            pub struct $unit(f64);

            impl $unit {
                pub fn new(value: f64) -> Option<Self> {
                    value.is_finite().then_some(Self(value))
                }

                pub fn get(self) -> f64 {
                    self.0
                }
            }
        )*

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Signal { $($signal),* }

        #[derive(Default, Debug)]
        pub struct Dynamics {
            $(pub $field: Sample<$unit>),*
        }

        #[derive(Debug)]
        pub struct Update {
            pub stamp: Stamp,
            $(pub $field: Change<$unit>),*
        }

        impl Update {
            pub fn stamp(stamp: Stamp) -> Self {
                Self { stamp, $($field: Change::Unchanged),* }
            }
        }

        impl Dynamics {
            pub fn merge(&mut self, update: Update) {
                $(self.$field.update(update.$field, update.stamp);)*
            }

            pub fn support(&self, signal: Signal) -> Support {
                match signal { $(Signal::$signal => self.$field.support),* }
            }

        }

        impl Signal {
            pub const ALL: &[Self] = &[$(Self::$signal),*];

            fn describe(self, support: Support, verified: bool) -> Capability {
                let (name, unit) = match self {
                    $(Self::$signal => (stringify!($field), $symbol)),*
                };
                Capability { signal: self, name, unit, support, verified }
            }
        }
    };
}

signals! {
    Speed, speed: MetresPerSecond => "m/s",
    Fuel, fuel: Litres => "L",
    Throttle, throttle: PedalFraction => "1",
    EngineSpeed, engine_speed: RevolutionsPerMinute => "rev/min",
}

impl Dynamics {
    /// Pass the dependencies of the currently configured feature.
    pub fn requires(&self, signals: &[Signal]) -> Support {
        let mut result = Support::Supported;
        for signal in signals {
            match self.support(*signal) {
                Support::Unsupported => return Support::Unsupported,
                Support::Unknown => result = Support::Unknown,
                Support::Supported => {}
            }
        }
        result
    }
}

/// One matrix per adapter configuration. Entries survive seeks and session resets.
#[derive(Default)]
pub struct Catalogue {
    evidence: HashMap<(Game, Signal), (Support, bool)>,
}

impl Catalogue {
    pub fn declare(&mut self, game: Game, signal: Signal, support: Support, verified: bool) {
        self.evidence.insert((game, signal), (support, verified));
    }

    pub fn map(&self, game: Game) -> impl Iterator<Item = Capability> + '_ {
        Signal::ALL.iter().map(move |signal| {
            let (support, verified) = self
                .evidence
                .get(&(game, *signal))
                .copied()
                .unwrap_or_default();
            signal.describe(support, verified)
        })
    }
}

impl Roles {
    pub fn entries_mut(&mut self) -> [&mut Option<Entry>; 4] {
        [
            &mut self.user_entry,
            &mut self.controlled,
            &mut self.observed,
            &mut self.reference,
        ]
    }
}
