use std::path::PathBuf;

use haumea_dock::core::model::{AppKey, PinnedApp, RawWindow, WindowId};
use haumea_dock::core::reconcile::{name_from_exe, normalize_exe, reconcile};

fn win(id: isize, exe: Option<&str>) -> RawWindow {
    RawWindow {
        id: WindowId(id),
        title: format!("window {id}"),
        exe_path: exe.map(PathBuf::from),
        visible: true,
        ..Default::default()
    }
}

fn pin(path: &str) -> PinnedApp {
    PinnedApp::exe(path)
}

fn exe_key(path: &str) -> AppKey {
    AppKey::Exe(normalize_exe(&PathBuf::from(path)))
}

const NOTEPAD: &str = r"C:\Windows\notepad.exe";
const CHROME: &str = r"C:\Chrome\chrome.exe";
const CALC: &str = r"C:\Windows\calc.exe";

#[test]
fn pinned_without_windows_is_kept() {
    let items = reconcile(&[pin(CALC)], &[], None, &[]);
    assert_eq!(items.len(), 1);
    assert!(items[0].pinned);
    assert!(items[0].windows.is_empty());
    assert_eq!(items[0].name, "Calc");
}

#[test]
fn windows_of_same_exe_group_into_one_item() {
    let ws = [
        win(1, Some(CHROME)),
        win(2, Some(NOTEPAD)),
        win(3, Some(CHROME)),
    ];
    let items = reconcile(&[], &ws, None, &[]);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].windows, vec![WindowId(1), WindowId(3)]);
}

#[test]
fn path_case_and_slashes_do_not_split_an_app() {
    let ws = [
        win(1, Some(r"C:\Chrome\chrome.exe")),
        win(2, Some("c:/chrome/CHROME.EXE")),
    ];
    assert_eq!(reconcile(&[], &ws, None, &[]).len(), 1);
}

#[test]
fn running_pinned_app_merges_into_pinned_item() {
    let ws = [win(1, Some(r"c:\windows\NOTEPAD.exe"))];
    let items = reconcile(&[pin(NOTEPAD)], &ws, None, &[]);
    assert_eq!(items.len(), 1);
    assert!(items[0].pinned);
    assert_eq!(items[0].windows, vec![WindowId(1)]);
}

#[test]
fn pinned_first_then_running() {
    let ws = [win(1, Some(CHROME)), win(2, Some(NOTEPAD))];
    let items = reconcile(&[pin(NOTEPAD), pin(CALC)], &ws, None, &[]);
    let keys: Vec<_> = items.iter().map(|i| i.key.clone()).collect();
    assert_eq!(keys, vec![exe_key(NOTEPAD), exe_key(CALC), exe_key(CHROME)]);
}

#[test]
fn previous_order_is_kept_and_new_apps_go_last() {
    // Z-order changed (notepad now in front), but the dock order must not jump.
    let ws = [
        win(2, Some(NOTEPAD)),
        win(3, Some(CALC)),
        win(1, Some(CHROME)),
    ];
    let prev = [exe_key(CHROME), exe_key(NOTEPAD)];
    let items = reconcile(&[], &ws, None, &prev);
    let keys: Vec<_> = items.iter().map(|i| i.key.clone()).collect();
    assert_eq!(keys, vec![exe_key(CHROME), exe_key(NOTEPAD), exe_key(CALC)]);
}

#[test]
fn closed_unpinned_app_disappears() {
    let prev = [exe_key(CHROME), exe_key(NOTEPAD)];
    let items = reconcile(&[], &[win(2, Some(NOTEPAD))], None, &prev);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].key, exe_key(NOTEPAD));
}

#[test]
fn active_item_follows_foreground() {
    let ws = [
        win(1, Some(CHROME)),
        win(2, Some(NOTEPAD)),
        win(3, Some(CHROME)),
    ];
    let items = reconcile(&[], &ws, Some(WindowId(3)), &[]);
    assert!(items[0].is_active);
    assert!(!items[1].is_active);
}

#[test]
fn unknown_exe_gets_one_item_per_window() {
    let ws = [win(1, None), win(2, None)];
    let items = reconcile(&[], &ws, None, &[]);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].key, AppKey::Unknown(WindowId(1)));
    assert_eq!(items[0].name, "window 1");
}

#[test]
fn custom_pinned_name_is_used() {
    let p = PinnedApp {
        path: Some(PathBuf::from(NOTEPAD)),
        name: Some("โน้ต".into()),
        ..Default::default()
    };
    assert_eq!(reconcile(&[p], &[], None, &[])[0].name, "โน้ต");
}

#[test]
fn duplicate_pins_are_ignored() {
    assert_eq!(
        reconcile(&[pin(NOTEPAD), pin(NOTEPAD)], &[], None, &[]).len(),
        1
    );
}

#[test]
fn names_from_exe() {
    assert_eq!(name_from_exe(&PathBuf::from(r"C:\x\chrome.exe")), "Chrome");
    assert_eq!(name_from_exe(&PathBuf::from("c:/x/my.app.exe")), "My.app");
    assert_eq!(name_from_exe(&PathBuf::from("noext")), "Noext");
}

#[test]
fn platform_app_name_is_preferred() {
    let mut w = win(1, Some(CHROME));
    w.app_name = Some("Google Chrome".into());
    assert_eq!(
        reconcile(&[], &[w.clone()], None, &[])[0].name,
        "Google Chrome"
    );
    // Pinned without a config name also picks it up while running.
    assert_eq!(
        reconcile(&[pin(CHROME)], &[w], None, &[])[0].name,
        "Google Chrome"
    );
}

#[test]
fn store_apps_split_by_aumid_despite_shared_host_exe() {
    const HOST: &str = r"C:\Windows\System32\ApplicationFrameHost.exe";
    let mut calc = win(1, Some(HOST));
    calc.aumid = Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into());
    calc.title = "Calculator".into();
    let mut settings = win(2, Some(HOST));
    settings.aumid = Some(
        "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"
            .into(),
    );
    settings.title = "Settings".into();

    let items = reconcile(&[], &[calc, settings], None, &[]);
    assert_eq!(items.len(), 2);
    assert!(matches!(items[0].key, AppKey::Aumid(_)));
    assert_eq!(items[0].name, "Calculator");
    assert_eq!(items[1].name, "Settings");
}

#[test]
fn store_app_can_be_pinned_by_aumid() {
    const HOST: &str = r"C:\Windows\System32\ApplicationFrameHost.exe";
    const CALC_ID: &str = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
    let pinned = [PinnedApp::store(CALC_ID, None)];

    // Not running: name falls back to the id until it runs.
    let items = reconcile(&pinned, &[], None, &[]);
    assert_eq!(items[0].key, AppKey::Aumid(CALC_ID.into()));

    // Running: merges with its window and takes the window title as name.
    let mut w = win(1, Some(HOST));
    w.aumid = Some(CALC_ID.into());
    w.title = "Calculator".into();
    let items = reconcile(&pinned, &[w], None, &[]);
    assert_eq!(items.len(), 1);
    assert!(items[0].pinned);
    assert_eq!(items[0].name, "Calculator");
}

#[test]
fn pin_without_path_or_aumid_is_skipped() {
    assert!(reconcile(&[PinnedApp::default()], &[], None, &[]).is_empty());
}
