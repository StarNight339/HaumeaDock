//! Filter tests (filled in during phase 2). For now: check that the fake data
//! the filter will be tested against is well-formed.

use std::collections::HashSet;

use haumea_dock::platform::{Platform, fake::FakePlatform};

#[test]
fn fake_window_ids_are_unique() {
    let windows = FakePlatform::new().list_windows();
    let ids: HashSet<_> = windows.iter().map(|w| w.id).collect();
    assert_eq!(ids.len(), windows.len());
}
