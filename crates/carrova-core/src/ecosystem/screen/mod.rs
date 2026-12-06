//! Screen sessions (ADR 0005): the user's screen settings.

mod settings;

pub use settings::{ScreenSettings, WhoCanAsk};
pub(crate) use settings::{load, save};
