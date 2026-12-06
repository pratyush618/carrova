//! `cargo xtask <cmd>`: developer tooling that must never ship in the
//! end-user binaries (recipe bundle keys and signing, third-party notices,
//! e2e probes).

use clap::Parser;

mod bundle;
mod notices;
#[cfg(feature = "screen-probe")]
mod screen_probe;

/// Carrova developer tasks.
#[derive(Debug, Parser)]
#[command(name = "xtask")]
enum Cmd {
    /// Recipe bundle tooling: keys, certificates, build, sign, verify.
    #[command(subcommand)]
    Bundle(bundle::BundleCmd),
    /// Write (or `--check`) THIRD_PARTY_NOTICES.md for the desktop app.
    Notices(notices::NoticesCmd),
    /// The two ends of `just e2e --screen` (feature `screen-probe`).
    #[cfg(feature = "screen-probe")]
    #[command(subcommand)]
    ScreenProbe(screen_probe::ScreenProbeCmd),
}

fn main() -> anyhow::Result<()> {
    match Cmd::parse() {
        Cmd::Bundle(cmd) => cmd.run(),
        Cmd::Notices(cmd) => cmd.run(),
        #[cfg(feature = "screen-probe")]
        Cmd::ScreenProbe(cmd) => cmd.run(),
    }
}
