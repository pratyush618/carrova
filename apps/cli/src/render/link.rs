//! `carrova link status` and `carrova devices features` text. Device
//! names are peer-provided or typed: escaped with [`safe`].

use std::io::{self, Write};

use carrova_core::ecosystem::Role;
use carrova_view::ecosystem::FeatureRowView;
use serde::Serialize;

use super::text::safe;
use crate::link::StatusRow;

/// `carrova link status`: one line per known device, its screen
/// sessions (timed to `now_ms`, ms since the Unix epoch), then its
/// features.
pub fn status(out: &mut impl Write, rows: &[StatusRow], now_ms: u64) -> io::Result<()> {
    if rows.is_empty() {
        return writeln!(out, "No known devices.");
    }
    for row in rows {
        let d = &row.device;
        let ping = row
            .ping_ms
            .map(|ms| format!("  {ms} ms"))
            .unwrap_or_default();
        let name = safe(&d.name);
        writeln!(
            out,
            "{}  {name}  {}  {}{ping}",
            d.fingerprint,
            d.os,
            word(d.state)
        )?;
        for s in &row.screen {
            let what = match s.role {
                Role::Viewer => format!("viewing {name}"),
                Role::Sharer => format!("{name} is viewing this screen"),
            };
            let long = span(now_ms.saturating_sub(s.since_ms) / 1000);
            let paused = if s.paused { " (paused)" } else { "" };
            writeln!(out, "  screen: {what} {long}{paused}")?;
        }
        features(out, &d.features)?;
    }
    Ok(())
}

/// `secs` as `12s`, `4m` or `1h 2m` (rounded down).
fn span(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m", secs / 60),
        _ => format!("{}h {}m", secs / 3600, secs % 3600 / 60),
    }
}

/// A device's features: this side's setting, the other side's (once its
/// policy arrived) and what actually flows.
pub fn features(out: &mut impl Write, rows: &[FeatureRowView]) -> io::Result<()> {
    for r in rows {
        let remote = r.remote.map_or_else(|| "unknown".to_owned(), word);
        writeln!(
            out,
            "  {:<9}  here {:<3}  there {:<7}  in effect {}",
            word(r.feature),
            word(r.local),
            remote,
            word(r.effective)
        )?;
    }
    Ok(())
}

/// A unit variant's serialized name (`clipboard`, `ask`, `away`).
fn word(value: impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/render/link/unit.rs"]
mod tests;
