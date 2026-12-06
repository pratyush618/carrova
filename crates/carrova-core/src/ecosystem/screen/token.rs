//! The desktop portal's restore token ("Remember this selection"), so a
//! session started under "Always allow viewing" skips the OS picker. In the
//! state directory as `screen/portal-token`, `600`, written atomically;
//! kept only while some device has `screen` on. Never logged.

use std::path::PathBuf;

use carrova_platform::Platform;

use crate::error::Result;
use crate::fsx;
use crate::store::{ensure_dir, read_file, write_atomic};

/// Directory under the state directory.
const DIR: &str = "screen";
/// Token file name in [`DIR`].
const TOKEN_FILE: &str = "portal-token";

fn dir(platform: &dyn Platform) -> Result<PathBuf> {
    Ok(platform.state_dir()?.join(DIR))
}

/// The saved token; `None` if there is none or it cannot be read (the
/// OS then shows its picker).
pub(crate) fn load(platform: &dyn Platform) -> Option<String> {
    let path = dir(platform).ok()?.join(TOKEN_FILE);
    match read_file(platform, &path) {
        Ok(bytes) => bytes.and_then(|b| String::from_utf8(b).ok()),
        Err(e) => {
            tracing::debug!(error = %e, "portal token unreadable");
            None
        }
    }
}

/// Save `token` for the next capture.
pub(crate) fn save(platform: &dyn Platform, token: &str) -> Result<()> {
    let dir = dir(platform)?;
    ensure_dir(platform, &dir, 0o700)?;
    write_atomic(platform, &dir, TOKEN_FILE, token.as_bytes())
}

/// Delete the token unless it is still `needed` (some device has
/// `screen` on); a failure is logged.
pub(crate) fn clear_unless(platform: &dyn Platform, needed: bool) {
    if needed {
        return;
    }
    let cleared = dir(platform).and_then(|dir| {
        let path = dir.join(TOKEN_FILE);
        if fsx::lstat(platform, &path)?.is_some() {
            platform.remove_file(&path)?;
        }
        Ok(())
    });
    if let Err(e) = cleared {
        tracing::warn!(error = %e, "could not delete the portal token");
    }
}

#[cfg(test)]
#[path = "../../../tests/ecosystem/screen/token/unit.rs"]
mod tests;
