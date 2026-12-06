//! `carrova screen stop`: the terminal's escape hatch that ends every
//! screen session of the user's link supervisor. Viewing itself is a UI
//! job.

use std::io::Write;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Args, Subcommand};
use serde_json::json;

use crate::devices::finish;
use crate::link::{engine, host};
use crate::output::OutputFormat;

/// `carrova screen`
#[derive(Debug, Args)]
pub struct ScreenArgs {
    #[command(subcommand)]
    command: ScreenCommand,
    /// Output JSON on stdout.
    #[arg(long, global = true)]
    json: bool,
}

#[derive(Debug, Subcommand)]
enum ScreenCommand {
    /// End every screen session and withdraw every request.
    Stop,
}

/// `carrova screen stop`
pub fn screen(out: &mut impl Write, a: &ScreenArgs) -> Result<ExitCode> {
    let format = OutputFormat::from_json_flag(a.json);
    let ScreenCommand::Stop = a.command;
    let handle = host(&engine(format)?)?;
    let ended = handle.screen_sessions()?.len();
    handle.stop_all_screens()?;
    let text = match ended {
        0 => "No screen sessions ran.".to_owned(),
        1 => "Ended 1 screen session.".to_owned(),
        n => format!("Ended {n} screen sessions."),
    };
    finish(out, format, &json!({ "ended": ended }), &text)
}
