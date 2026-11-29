use haumea_dock::core::filter::{
    FilterResult, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, should_show, visible_windows,
};
use haumea_dock::core::model::{RawWindow, WindowId};
use haumea_dock::platform::{Platform, fake::FakePlatform};

fn normal() -> RawWindow {
    RawWindow {
        id: WindowId(10),
        title: "Untitled - Notepad".into(),
        class_name: "Notepad".into(),
        visible: true,
        ..Default::default()
    }
}

fn check(w: RawWindow, expected: FilterResult) {
    assert_eq!(should_show(&w, Some(WindowId(1))), expected, "{w:?}");
}

#[test]
fn normal_window_is_shown() {
    check(normal(), FilterResult::Show);
}

#[test]
fn own_window_is_hidden() {
    check(
        RawWindow {
            id: WindowId(1),
            ..normal()
        },
        FilterResult::Hide("self"),
    );
}

#[test]
fn invisible_and_cloaked_are_hidden() {
    check(
        RawWindow {
            visible: false,
            ..normal()
        },
        FilterResult::Hide("invisible"),
    );
    check(
        RawWindow {
            cloaked: true,
            ..normal()
        },
        FilterResult::Hide("cloaked"),
    );
}

#[test]
fn owned_and_tool_windows_are_hidden() {
    check(
        RawWindow {
            has_owner: true,
            ..normal()
        },
        FilterResult::Hide("has owner"),
    );
    check(
        RawWindow {
            ex_style: WS_EX_TOOLWINDOW,
            ..normal()
        },
        FilterResult::Hide("tool window"),
    );
    check(
        RawWindow {
            ex_style: WS_EX_NOACTIVATE,
            ..normal()
        },
        FilterResult::Hide("noactivate"),
    );
}

#[test]
fn appwindow_overrides_owner_and_toolwindow() {
    check(
        RawWindow {
            has_owner: true,
            ex_style: WS_EX_APPWINDOW | WS_EX_TOOLWINDOW,
            ..normal()
        },
        FilterResult::Show,
    );
}

#[test]
fn appwindow_does_not_override_cloaked() {
    check(
        RawWindow {
            cloaked: true,
            ex_style: WS_EX_APPWINDOW,
            ..normal()
        },
        FilterResult::Hide("cloaked"),
    );
}

#[test]
fn untitled_and_shell_windows_are_hidden() {
    check(
        RawWindow {
            title: String::new(),
            ..normal()
        },
        FilterResult::Hide("no title"),
    );
    check(
        RawWindow {
            class_name: "Shell_TrayWnd".into(),
            ..normal()
        },
        FilterResult::Hide("ignored class"),
    );
}

#[test]
fn fake_data_hides_only_the_tool_window() {
    let shown = visible_windows(&FakePlatform::new().list_windows(), None);
    assert_eq!(shown.len(), 4);
    assert!(shown.iter().all(|w| w.class_name != "ToolPalette"));
}
