//! The portal restore token file: missing reads as none, saved `600`,
//! cleared whether or not it exists.

#![allow(clippy::unwrap_used)]

use carrova_platform::fake::FakePlatform;
use carrova_platform::{PermissionModel, Platform};

use super::*;

#[test]
fn token_roundtrip_0600_and_clear() {
    let tmp = tempfile::tempdir().unwrap();
    let p = FakePlatform::with_home(tmp.path()).with_state_dir(tmp.path().join("state"));
    assert_eq!(load(&p), None);

    save(&p, "restore-me").unwrap();

    assert_eq!(load(&p).as_deref(), Some("restore-me"));
    let path = p.state_dir().unwrap().join("screen/portal-token");
    // Only Unix has modes; elsewhere the file carries none to check.
    if p.permission_model() == PermissionModel::Unix {
        assert_eq!(p.metadata(&path).unwrap().mode, Some(0o600));
    }
    clear_unless(&p, true);
    assert_eq!(load(&p).as_deref(), Some("restore-me"), "still needed");
    clear_unless(&p, false);
    assert_eq!(load(&p), None);
    clear_unless(&p, false);
}
