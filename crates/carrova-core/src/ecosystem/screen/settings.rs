//! The user's screen settings (Settings › Screen), local to this device:
//! never part of a policy, never sent. In the state directory as
//! `screen/settings.json`, `600`, written atomically.

use std::path::PathBuf;

use carrova_link::FeatureState;
use carrova_platform::Platform;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Corruption, EncodeError, Result};
use crate::store::{ensure_dir, read_file, write_atomic};

/// Directory under the state directory.
const DIR: &str = "screen";
/// Settings file name in [`DIR`].
const SETTINGS_FILE: &str = "settings.json";
/// Format version written to the file.
const VERSION: u32 = 1;

/// Who may ask to see this device's screen ("Who can ask to see this
/// screen").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum WhoCanAsk {
    /// Any linked device whose policy lets it.
    #[default]
    Linked,
    /// Nobody: view requests are declined without asking.
    NoOne,
}

/// The user's screen settings. Missing fields read as the defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(default)]
pub struct ScreenSettings {
    /// Who may ask to see this screen.
    pub who_can_ask: WhoCanAsk,
    /// The `screen` setting a newly linked computer starts with ("Newly
    /// linked devices").
    pub new_links: FeatureState,
}

impl Default for ScreenSettings {
    fn default() -> Self {
        Self {
            who_can_ask: WhoCanAsk::Linked,
            new_links: FeatureState::Ask,
        }
    }
}

/// The file's shape: the settings and their format version.
#[derive(Serialize, Deserialize)]
struct File {
    #[serde(default)]
    version: u32,
    #[serde(flatten)]
    settings: ScreenSettings,
}

fn dir(platform: &dyn Platform) -> Result<PathBuf> {
    Ok(platform.state_dir()?.join(DIR))
}

/// The saved settings; the defaults if none were saved.
pub(crate) fn load(platform: &dyn Platform) -> Result<ScreenSettings> {
    let path = dir(platform)?.join(SETTINGS_FILE);
    match read_file(platform, &path)? {
        Some(bytes) => serde_json::from_slice::<File>(&bytes)
            .map(|f| f.settings)
            .map_err(|e| CoreError::CorruptFile {
                file: SETTINGS_FILE.to_owned(),
                reason: Corruption::from(e),
            }),
        None => Ok(ScreenSettings::default()),
    }
}

pub(crate) fn save(platform: &dyn Platform, settings: &ScreenSettings) -> Result<()> {
    let file = File {
        version: VERSION,
        settings: *settings,
    };
    let bytes = serde_json::to_vec_pretty(&file).map_err(|e| CoreError::Encode {
        what: "screen settings".to_owned(),
        source: EncodeError::from(e),
    })?;
    let dir = dir(platform)?;
    ensure_dir(platform, &dir, 0o700)?;
    write_atomic(platform, &dir, SETTINGS_FILE, &bytes)
}
