//! What a click does (plan.md §6.7). Pure: decided here, executed by the platform.

use std::path::PathBuf;

use super::model::{AppKey, DockItem, WindowId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Launch(PathBuf),
    /// Start a Store app by its AppUserModelID.
    LaunchStore(String),
    Activate(WindowId),
    Minimize(WindowId),
    Close(WindowId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Primary,
    Middle,
}

/// How to start (another instance of) this app, if we know.
pub fn launch(item: &DockItem) -> Option<Command> {
    match &item.key {
        AppKey::Exe(path) => Some(Command::Launch(path.clone())),
        AppKey::Aumid(id) => Some(Command::LaunchStore(id.clone())),
        AppKey::Unknown(_) => None,
    }
}

/// | App state                   | Primary click              |
/// |-----------------------------|----------------------------|
/// | not running (pinned only)   | `Launch` / `LaunchStore`   |
/// | 1 window, not active        | `Activate`                 |
/// | 1 window, active            | `Minimize`                 |
/// | n windows, not active       | `Activate(front-most)`     |
/// | n windows, active           | `Activate(next)` (cycles)  |
///
/// Middle click always launches a new instance.
///
/// "Next" uses a stable order (by window id), not z-order: z-order changes as
/// soon as a window is activated, which would make the cycle bounce between two.
pub fn on_click(item: &DockItem, click: Click, foreground: Option<WindowId>) -> Option<Command> {
    if click == Click::Middle {
        return launch(item);
    }

    let active = foreground.filter(|f| item.windows.contains(f));
    match (item.windows.as_slice(), active) {
        ([], _) => launch(item),
        ([only], Some(_)) => Some(Command::Minimize(*only)),
        ([only], None) => Some(Command::Activate(*only)),
        ([front, ..], None) => Some(Command::Activate(*front)),
        (windows, Some(current)) => {
            let mut stable = windows.to_vec();
            stable.sort();
            let i = stable.iter().position(|&w| w == current).unwrap_or(0);
            Some(Command::Activate(stable[(i + 1) % stable.len()]))
        }
    }
}

/// Commands for "close all windows" in the context menu.
pub fn close_all(item: &DockItem) -> Vec<Command> {
    item.windows.iter().map(|&w| Command::Close(w)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"c:\apps\app.exe";

    fn item(windows: &[isize]) -> DockItem {
        DockItem {
            key: AppKey::Exe(EXE.into()),
            name: "App".into(),
            pinned: true,
            windows: windows.iter().map(|&w| WindowId(w)).collect(),
            is_active: false,
        }
    }

    fn primary(windows: &[isize], fg: Option<isize>) -> Option<Command> {
        on_click(&item(windows), Click::Primary, fg.map(WindowId))
    }

    #[test]
    fn not_running_launches() {
        assert_eq!(primary(&[], None), Some(Command::Launch(EXE.into())));
    }

    #[test]
    fn not_running_store_app_launches_by_id() {
        let mut it = item(&[]);
        it.key = AppKey::Aumid("Microsoft.WindowsCalculator".into());
        assert_eq!(
            on_click(&it, Click::Primary, None),
            Some(Command::LaunchStore("Microsoft.WindowsCalculator".into()))
        );
        it.key = AppKey::Unknown(WindowId(1));
        assert_eq!(on_click(&it, Click::Primary, None), None);
    }

    #[test]
    fn single_window_activates_then_minimizes() {
        assert_eq!(primary(&[5], Some(9)), Some(Command::Activate(WindowId(5))));
        assert_eq!(primary(&[5], None), Some(Command::Activate(WindowId(5))));
        assert_eq!(primary(&[5], Some(5)), Some(Command::Minimize(WindowId(5))));
    }

    #[test]
    fn many_windows_inactive_activates_front_most() {
        assert_eq!(
            primary(&[7, 3, 5], None),
            Some(Command::Activate(WindowId(7)))
        );
    }

    #[test]
    fn many_windows_active_cycles_in_stable_order() {
        // Stable order is 3, 5, 7 regardless of z-order.
        assert_eq!(
            primary(&[3, 7, 5], Some(3)),
            Some(Command::Activate(WindowId(5)))
        );
        assert_eq!(
            primary(&[5, 3, 7], Some(5)),
            Some(Command::Activate(WindowId(7)))
        );
        assert_eq!(
            primary(&[7, 5, 3], Some(7)),
            Some(Command::Activate(WindowId(3)))
        );
    }

    #[test]
    fn middle_click_launches_new_instance() {
        assert_eq!(
            on_click(&item(&[1, 2]), Click::Middle, Some(WindowId(1))),
            Some(Command::Launch(EXE.into()))
        );
    }

    #[test]
    fn close_all_closes_every_window() {
        assert_eq!(
            close_all(&item(&[1, 2])),
            vec![Command::Close(WindowId(1)), Command::Close(WindowId(2))]
        );
    }
}
