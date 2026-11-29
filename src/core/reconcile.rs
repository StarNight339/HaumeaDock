//! Merges running windows and pinned apps into dock items (plan.md §5.2).
//!
//! Ordering rules:
//! 1. Pinned apps, always in config order.
//! 2. Running, unpinned apps in their previous order (`prev_order`); new ones appended.
//! 3. Unpinned apps with no windows left disappear.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::model::{AppKey, DockItem, PinnedApp, RawWindow, WindowId};

/// Normalises an exe path for use as a key: lowercase, `\` separators.
pub fn normalize_exe(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase().replace('/', "\\"))
}

pub fn key_for_window(w: &RawWindow) -> AppKey {
    match (&w.aumid, &w.exe_path) {
        (Some(id), _) => AppKey::Aumid(id.clone()),
        (None, Some(p)) => AppKey::Exe(normalize_exe(p)),
        (None, None) => AppKey::Unknown(w.id),
    }
}

/// Display name from an exe path: file name without extension.
/// (Phase 2 replaces this with the exe's FileDescription where available.)
pub fn name_from_exe(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    let file = normalized.rsplit('/').next().unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `windows` must already be filtered and in z-order (front-most first).
pub fn reconcile(
    pinned: &[PinnedApp],
    windows: &[RawWindow],
    foreground: Option<WindowId>,
    prev_order: &[AppKey],
) -> Vec<DockItem> {
    // Group windows by app, remembering first-seen order.
    let mut groups: HashMap<AppKey, Vec<&RawWindow>> = HashMap::new();
    let mut seen_order: Vec<AppKey> = Vec::new();
    for w in windows {
        let key = key_for_window(w);
        groups
            .entry(key.clone())
            .or_insert_with(|| {
                seen_order.push(key);
                Vec::new()
            })
            .push(w);
    }

    let make_item = |key: AppKey, name: String, pinned: bool, ws: &[&RawWindow]| {
        let ids: Vec<WindowId> = ws.iter().map(|w| w.id).collect();
        let is_active = foreground.is_some_and(|f| ids.contains(&f));
        DockItem {
            key,
            name,
            pinned,
            windows: ids,
            is_active,
        }
    };

    let mut items = Vec::new();

    for p in pinned {
        let Some(key) = p.key() else {
            continue; // neither path nor aumid
        };
        if items.iter().any(|i: &DockItem| i.key == key) {
            continue; // pinned twice in config
        }
        let ws = groups.remove(&key).unwrap_or_default();
        let name = p
            .name
            .clone()
            .or_else(|| ws.iter().find_map(|w| w.app_name.clone()))
            .or_else(|| {
                // Store apps: the window title is the app name.
                matches!(key, AppKey::Aumid(_))
                    .then(|| ws.first().map(|w| w.title.clone()))
                    .flatten()
            })
            .or_else(|| p.path.as_deref().map(name_from_exe))
            .or_else(|| p.aumid.clone())
            .unwrap_or_default();
        items.push(make_item(key, name, true, &ws));
    }

    let running_order = prev_order
        .iter()
        .chain(seen_order.iter())
        .filter(|k| groups.contains_key(k));
    let mut ordered: Vec<AppKey> = Vec::new();
    for key in running_order {
        if !ordered.contains(key) {
            ordered.push(key.clone());
        }
    }

    for key in ordered {
        let Some(ws) = groups.remove(&key) else {
            continue;
        };
        let name = match (&key, &ws[0].app_name) {
            (_, Some(app_name)) => app_name.clone(),
            (AppKey::Exe(p), None) => ws[0]
                .exe_path
                .as_deref()
                .map_or_else(|| name_from_exe(p), name_from_exe),
            (AppKey::Aumid(_) | AppKey::Unknown(_), None) => ws[0].title.clone(),
        };
        items.push(make_item(key, name, false, &ws));
    }

    items
}
