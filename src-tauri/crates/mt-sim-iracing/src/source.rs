//! Owns the kerb connection. !Send — lives entirely on the telemetry thread.

#[cfg(feature = "dev")]
use crate::observations::Capture;
use kerb::iracing::IRsdkConnection;
use kerb::ReadResult;
use kerb::{Connection, SimConnection, SimType as KerbSimType, TelemetryValue};
use tracing::{debug, warn};

use super::frame_map::{DeclaredVars, FromIracing};
use super::pit_command::IracingPitCommander;
use super::session_parse;
use mt_model::contract::capabilities::Capabilities;
use mt_model::sim::enums::SimType;
use mt_source::raw::{RawValue, RawValues, RawVarMeta, SessionTreeParser};
use mt_source::{PitCommander, SessionParser, SourceFrame, SourceReadResult, TelemetrySource};

pub struct IracingSource {
    #[cfg(feature = "dev")]
    capture: Option<Capture>,
    pub(crate) context: crate::native::Context,
    connection: Box<IRsdkConnection>,
    last_session_version: i32,
    /// What this car declares. Read once — the sim fixes the variable list for
    /// the session when the connection opens.
    declared: DeclaredVars,
    /// The same list as the sim describes it, for the inspector.
    var_meta: Vec<RawVarMeta>,
}

impl IracingSource {
    /// Single connection attempt. Returns `Some` on success, `None` on any failure.
    /// The retry loop with sleep + running check lives in runtime.
    pub fn try_connect() -> Option<Self> {
        match SimConnection::connect_to(KerbSimType::IRacing) {
            Ok(Connection::IRacing(conn)) => {
                let vars = conn.var_list_snapshot();

                // What this car publishes, and what the car itself calls it.
                //
                // The `dc*` variables are generic rotary slots, not fixed
                // controls: iRacing hangs whatever that car's wheel actually
                // adjusts on them, so `dcABS` carries brake bias migration on a
                // GTP car and ABS on a GT3. The slot name is therefore not the
                // label — the description is, and it is the only place the
                // car's own wording exists. Logged once per connection, because
                // the telemetry inspector can only show fields the adapter
                // already maps and a slot nothing reads yet is invisible
                // everywhere else.
                let mut adjustments: Vec<String> = vars
                    .iter()
                    .filter(|var| {
                        var.name.starts_with("dc")
                            || var.name.starts_with("Energy")
                            || var.name.starts_with("Power")
                            || var.name.starts_with("Torque")
                            || var.name.contains("DRS")
                            || var.name.contains("PushToPass")
                    })
                    .map(|var| format!("{} = {:?} [{}]", var.name, var.desc, var.unit))
                    .collect();

                adjustments.sort();

                for line in &adjustments {
                    debug!("iRacing adjustment var: {line}");
                }

                let mut var_meta: Vec<RawVarMeta> = vars
                    .iter()
                    .map(|var| RawVarMeta {
                        name: var.name.clone(),
                        type_name: var.type_name.to_string(),
                        unit: var.unit.clone(),
                        desc: var.desc.clone(),
                        count: var.count,
                    })
                    .collect();

                var_meta.sort_by(|left, right| left.name.cmp(&right.name));

                let mut names: Vec<String> = vars.into_iter().map(|var| var.name).collect();
                names.sort();

                debug!(
                    count = names.len(),
                    "iRacing declared vars: {}",
                    names.join(" ")
                );

                let declared = DeclaredVars::new(names);

                Some(Self {
                    #[cfg(feature = "dev")]
                    capture: Capture::requested(),
                    context: Default::default(),
                    connection: conn,
                    last_session_version: -1,
                    declared,
                    var_meta,
                })
            }
            Ok(_) => {
                warn!("connect_to(IRacing) returned a non-iRacing connection");

                None
            }
            Err(e) => {
                debug!("iRacing connect failed: {e}");

                None
            }
        }
    }
}

impl TelemetrySource for IracingSource {
    fn sim_type(&self) -> SimType {
        SimType::IRacing
    }

    fn pit_commander(&self) -> Option<Box<dyn PitCommander>> {
        Some(Box::new(IracingPitCommander))
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::all()
    }

    /// Reads a single frame blocking up to `timeout_ms`.
    fn read_frame(&mut self, timeout_ms: u32) -> SourceReadResult<SourceFrame> {
        let read = self.connection.read_frame(timeout_ms);
        #[cfg(feature = "dev")]
        if let Some(capture) = &mut self.capture {
            capture.record(&read, &self.var_meta);
        }

        match read {
            ReadResult::Frame(raw_frame) => {
                self.context = crate::native::Context::from_frame(&raw_frame, &self.declared);
                let mut frame = SourceFrame::from_iracing(&raw_frame);
                self.declared.mask_car_status(&mut frame.car_status);
                self.declared.mask_radio(&mut frame.radio);

                SourceReadResult::Frame(frame)
            }
            ReadResult::NotReady => SourceReadResult::NotReady,
            ReadResult::Disconnected => SourceReadResult::Disconnected,
        }
    }

    /// Cheap version-counter check. Does NOT advance `last_session_version`.
    fn session_changed(&mut self) -> bool {
        self.connection.session_info_update() != self.last_session_version
    }

    /// Copies the current session YAML out of shared memory and advances
    /// `last_session_version`. `None` when the sim has no YAML to give.
    fn poll_session(&mut self) -> Option<String> {
        let current_version = self.connection.session_info_update();

        debug!(
            "Session version change: {} -> {}",
            self.last_session_version, current_version
        );

        let Some(raw_yaml) = self.connection.session_yaml() else {
            warn!("session_yaml() returned None (version {})", current_version);

            return None;
        };

        debug!("Fetched session YAML ({} bytes)", raw_yaml.len());

        self.last_session_version = current_version;
        Some(raw_yaml)
    }

    fn session_parser(&self) -> SessionParser {
        session_parse::parse_session
    }

    fn session_tree_parser(&self) -> SessionTreeParser {
        session_parse::session_tree
    }

    fn raw_var_meta(&self) -> Vec<RawVarMeta> {
        self.var_meta.clone()
    }

    fn read_number(&self, name: &str) -> Option<f64> {
        let value = self.connection.read_variable(name)?;
        let index = if name.starts_with(PER_CAR_PREFIX) {
            Some(self.player_car_index()?)
        } else {
            None
        };

        number_of(value, index)
    }

    fn raw_values(&self) -> Option<RawValues> {
        Some(
            self.connection
                .telemetry_snapshot()
                .into_iter()
                .map(|(name, value)| (name, raw_value(value)))
                .collect(),
        )
    }
}

/// A per-car array: one entry per car index, the player's at `PlayerCarIdx`.
const PER_CAR_PREFIX: &str = "CarIdx";
const PLAYER_CAR_INDEX: &str = "PlayerCarIdx";

impl IracingSource {
    fn player_car_index(&self) -> Option<usize> {
        match self.connection.read_variable(PLAYER_CAR_INDEX)? {
            TelemetryValue::Int(index) => usize::try_from(index).ok(),
            _ => None,
        }
    }
}

/// A scalar as a number; an array's entry at `index`, when one is given.
fn number_of(value: TelemetryValue, index: Option<usize>) -> Option<f64> {
    let number = match (value, index) {
        (TelemetryValue::Bool(flag), None) => f64::from(u8::from(flag)),
        (TelemetryValue::Char(byte), None) => f64::from(byte),
        (TelemetryValue::Int(number), None) => f64::from(number),
        (TelemetryValue::BitField(bits), None) => f64::from(bits),
        (TelemetryValue::Float(number), None) => f64::from(number),
        (TelemetryValue::Double(number), None) => number,
        (TelemetryValue::BoolArray(items), Some(index)) => f64::from(u8::from(*items.get(index)?)),
        (TelemetryValue::IntArray(items), Some(index)) => f64::from(*items.get(index)?),
        (TelemetryValue::FloatArray(items), Some(index)) => f64::from(*items.get(index)?),
        (TelemetryValue::DoubleArray(items), Some(index)) => *items.get(index)?,
        _ => return None,
    };

    number.is_finite().then_some(number)
}

/// A one-to-one copy of kerb's value, which does not serialize itself. A single
/// `char` is a byte, not a letter, and goes out as its number.
fn raw_value(value: TelemetryValue) -> RawValue {
    match value {
        TelemetryValue::Char(byte) => RawValue::Int(i32::from(byte)),
        TelemetryValue::String(text) | TelemetryValue::Text(text) => RawValue::Text(text),
        TelemetryValue::Bool(flag) => RawValue::Bool(flag),
        TelemetryValue::Int(number) => RawValue::Int(number),
        TelemetryValue::BitField(bits) => RawValue::BitField(bits),
        TelemetryValue::Float(number) => RawValue::Float(number),
        TelemetryValue::Double(number) => RawValue::Double(number),
        TelemetryValue::BoolArray(items) => RawValue::BoolArray(items),
        TelemetryValue::IntArray(items) => RawValue::IntArray(items),
        TelemetryValue::FloatArray(items) => RawValue::FloatArray(items),
        TelemetryValue::DoubleArray(items) => RawValue::DoubleArray(items),
    }
}
