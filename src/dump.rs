//! `--dump-windows`: a table of every top-level window and the filter verdict
//! (plan.md §9.2). Used to answer "why doesn't app X show up?".

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::core::filter::{FilterResult, should_show};
use crate::core::model::RawWindow;

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn format_table(windows: &[RawWindow], self_pid: u32) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<10} {:>6} {:<15} {:<10} {:<28} {:<36} EXE",
        "HWND", "PID", "RESULT", "EX_STYLE", "CLASS", "TITLE"
    );

    let mut hidden: BTreeMap<&str, usize> = BTreeMap::new();
    let mut shown = 0;
    for w in windows {
        let result = match should_show(w, self_pid) {
            FilterResult::Show => {
                shown += 1;
                "SHOW".to_string()
            }
            FilterResult::Hide(reason) => {
                *hidden.entry(reason).or_default() += 1;
                format!("hide: {reason}")
            }
        };
        let exe = w
            .exe_path
            .as_ref()
            .map_or_else(|| "-".to_string(), |p| p.display().to_string());
        let _ = writeln!(
            out,
            "{:<10} {:>6} {:<15} {:<10} {:<28} {:<36} {}",
            format!("{:#x}", w.id.0),
            w.pid,
            result,
            format!("{:#010x}", w.ex_style),
            clip(&w.class_name, 28),
            clip(&w.title, 36),
            exe
        );
    }

    let _ = writeln!(out, "\n{} windows, {shown} shown", windows.len());
    for (reason, count) in hidden {
        let _ = writeln!(out, "  hidden ({reason}): {count}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{Platform, fake::FakePlatform};

    #[test]
    fn table_lists_every_window_with_verdict() {
        let windows = FakePlatform::new().list_windows();
        let table = format_table(&windows, 0);
        assert_eq!(table.lines().filter(|l| l.starts_with("0x")).count(), 5);
        assert!(table.contains("hide: tool window"));
        assert!(table.contains("5 windows, 4 shown"));
    }

    #[test]
    fn long_text_is_clipped() {
        assert_eq!(clip("abcdef", 4), "abc…");
        assert_eq!(clip("abc", 4), "abc");
    }
}
