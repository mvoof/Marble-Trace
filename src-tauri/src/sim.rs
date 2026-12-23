//! The sims this build connects to. The telemetry runtime knows none of them:
//! it is handed `connect_source` and calls it until a sim answers.

#[cfg(feature = "dev")]
use mt_model::sim::enums::SimType;
use mt_sim_iracing::source::IracingSource;
#[cfg(feature = "dev")]
use mt_sim_iracing::SESSION_PARSERS as IRACING_SESSION_PARSERS;
#[cfg(feature = "dev")]
use mt_source::replay::{record_if_requested, replay_from_env, REPLAY_ENV};
#[cfg(feature = "dev")]
use mt_source::SessionParsers;
use mt_source::TelemetrySource;
#[cfg(feature = "dev")]
use std::env;

/// The running sim's source, `None` while no sim is running. In a dev build a
/// tape named by `MARBLE_TRACE_REPLAY` stands in for the sim, and
/// `MARBLE_TRACE_RECORD` records the live one.
pub fn connect_source() -> Option<Box<dyn TelemetrySource>> {
    #[cfg(feature = "dev")]
    if env::var_os(REPLAY_ENV).is_some() {
        return replay_from_env(session_parsers);
    }

    let live =
        IracingSource::try_connect().map(|source| Box::new(source) as Box<dyn TelemetrySource>);

    #[cfg(feature = "dev")]
    let live = live.map(record_if_requested);

    live
}

/// The session parsers of the sim a tape was recorded from.
#[cfg(feature = "dev")]
fn session_parsers(sim: SimType) -> SessionParsers {
    match sim {
        SimType::IRacing => IRACING_SESSION_PARSERS,
    }
}
