//! Native telemetry, independent of the legacy serialized SimType.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Game {
    IRacing,
    Lmu,
    AcEvo,
}

macro_rules! local_ids {
    ($($name:ident),*) => {$(
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub struct $name(pub u64);
    )*};
}
// Interpret local keys only inside their enclosing Session.
local_ids!(Connection, Event, Session, Driver, Team, CarModel, Class, Track, Layout);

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
    pub own: Option<Entry>,
    pub controlled: Option<Entry>,
    pub observed: Option<Entry>,
    pub reference: Option<Entry>,
}

use std::time::Duration;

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
    pub at: Option<Stamp>,
}

impl<Value> Default for Sample<Value> {
    fn default() -> Self {
        Self {
            support: Support::Unknown,
            reading: Reading::Missing,
            at: None,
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
    fn update(&mut self, change: Change<Value>, at: Stamp) {
        let (support, reading) = match change {
            Change::Unchanged => return,
            Change::Unsupported => (Support::Unsupported, Reading::Missing),
            Change::Set(reading) => (Support::Supported, reading),
        };
        *self = Self {
            support,
            reading,
            at: Some(at),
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

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Signal { $($signal),* }

        #[derive(Default, Debug)]
        pub struct Dynamics {
            $(pub $field: Sample<$unit>),*
        }

        #[derive(Debug)]
        pub struct Update {
            pub at: Stamp,
            $(pub $field: Change<$unit>),*
        }

        impl Update {
            pub fn at(at: Stamp) -> Self {
                Self { at, $($field: Change::Unchanged),* }
            }
        }

        impl Dynamics {
            pub fn merge(&mut self, update: Update) {
                $(self.$field.update(update.$field, update.at);)*
            }

            pub fn support(&self, signal: Signal) -> Support {
                match signal { $(Signal::$signal => self.$field.support),* }
            }

            pub fn catalogue(&self, verified: &[Signal]) -> impl Iterator<Item = Capability> {
                [$(
                    Capability {
                        signal: Signal::$signal,
                        name: stringify!($field),
                        unit: $symbol,
                        support: self.$field.support,
                        verified: verified.contains(&Signal::$signal),
                    }
                ),*].into_iter()
            }
        }
    };
}

signals! {
    Speed, speed: MetresPerSecond => "m/s",
    Fuel, fuel: Litres => "L",
    Throttle, throttle: PedalFraction => "1",
    EngineSpeed, rpm: RevolutionsPerMinute => "rev/min",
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
