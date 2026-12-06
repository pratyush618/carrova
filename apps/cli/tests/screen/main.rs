//! `carrova screen stop`, end to end through the binary (HOME and
//! Carrova's state dir in a temp dir). Linux only (returns early
//! elsewhere). With no other process hosting the supervisor, none of its
//! sessions run: the command says so.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[expect(dead_code, reason = "shared test helpers; this test uses a subset")]
#[path = "../support/mod.rs"]
mod support;

use serde_json::json;

use support::User;

#[test]
fn screen_stop_ends_sessions() {
    let Some(user) = User::new() else { return };

    assert_eq!(
        user.ok(&["screen", "stop"]).trim(),
        "No screen sessions ran."
    );
    assert_eq!(user.json(&["screen", "stop"]), json!({ "ended": 0 }));
}
