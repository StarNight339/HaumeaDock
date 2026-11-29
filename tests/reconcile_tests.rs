//! Reconcile tests (filled in during phase 2).

use std::collections::HashSet;
use std::path::PathBuf;

use haumea_dock::core::model::{AppKey, WindowId};

#[test]
fn app_keys_group_by_exe() {
    let a = AppKey::Exe(PathBuf::from(r"c:\windows\notepad.exe"));
    let b = AppKey::Exe(PathBuf::from(r"c:\windows\notepad.exe"));
    let c = AppKey::Unknown(WindowId(1));
    let set: HashSet<_> = [a, b, c].into_iter().collect();
    assert_eq!(set.len(), 2);
}
