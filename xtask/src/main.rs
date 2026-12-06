//! `cargo xtask <cmd>`: developer tooling that must never ship in the
//! end-user binaries (recipe bundle keys and signing, third-party notices).

use clap::Parser;

mod bundle;
mod notices;

/// Carrova developer tasks.
#[derive(Debug, Parser)]
#[command(name = "xtask")]
enum Cmd {
    /// Recipe bundle tooling: keys, certificates, build, sign, verify.
    #[command(subcommand)]
    Bundle(bundle::BundleCmd),
    /// Write (or `--check`) THIRD_PARTY_NOTICES.md for the desktop app.
    Notices(notices::NoticesCmd),
}

fn main() -> anyhow::Result<()> {
    match Cmd::parse() {
        Cmd::Bundle(cmd) => cmd.run(),
        Cmd::Notices(cmd) => cmd.run(),
    }
}
