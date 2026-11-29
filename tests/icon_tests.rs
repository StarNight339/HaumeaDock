//! Icon extraction integration tests (plan.md §10.2). Windows only.
#![cfg(windows)]

use std::path::Path;

use haumea_dock::core::model::AppKey;
use haumea_dock::platform::IconRequest;
use haumea_dock::platform::windows::handles::gui_resource_counts;
use haumea_dock::platform::windows::icon_extract::{extract, icon_from_exe, render};

const EXPLORER: &str = r"C:\Windows\explorer.exe";

/// GDI counts are per process, so tests that create GDI objects must not
/// overlap with the leak test.
static GDI: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gdi_lock() -> std::sync::MutexGuard<'static, ()> {
    GDI.lock().unwrap_or_else(|e| e.into_inner())
}

fn request(exe: &str, size: u32) -> IconRequest {
    IconRequest {
        key: AppKey::Exe(exe.into()),
        aumid: None,
        exe: Some(exe.into()),
        window: None,
        size,
    }
}

#[test]
fn explorer_icon_has_right_size_and_real_alpha() {
    let _gdi = gdi_lock();
    for size in [28, 35, 42, 48] {
        let image = extract(&request(EXPLORER, size)).expect("explorer.exe has an icon");
        assert_eq!(image.size, size);
        assert_eq!(image.rgba_premultiplied.len(), (size * size * 4) as usize);

        let alphas: Vec<u8> = image
            .rgba_premultiplied
            .iter()
            .skip(3)
            .step_by(4)
            .copied()
            .collect();
        assert!(alphas.iter().any(|&a| a > 0), "icon is fully transparent");
        assert!(
            alphas.iter().any(|&a| a < 255),
            "icon has no transparency at all"
        );
    }
}

#[test]
fn colours_are_premultiplied() {
    let _gdi = gdi_lock();
    let image = extract(&request(EXPLORER, 48)).unwrap();
    for px in image.rgba_premultiplied.as_chunks::<4>().0 {
        let a = px[3];
        assert!(
            px[0] <= a && px[1] <= a && px[2] <= a,
            "pixel {px:?} not premultiplied"
        );
    }
}

#[test]
fn missing_file_gives_shell_fallback_or_none_without_crashing() {
    let _gdi = gdi_lock();
    // SHGetFileInfoW may still return a generic icon for a non-existent path; either is fine.
    let _ = extract(&request(r"C:\definitely\not\here.exe", 32));
}

#[test]
fn repeated_extraction_does_not_leak_gdi_objects() {
    let _gdi = gdi_lock();
    let exe = Path::new(EXPLORER);
    // Warm up: first calls may allocate caches inside the shell/GDI.
    for _ in 0..20 {
        let icon = icon_from_exe(exe, 35).unwrap();
        render(&icon, 35).unwrap();
    }
    let (gdi_before, user_before) = gui_resource_counts();
    for _ in 0..1000 {
        let icon = icon_from_exe(exe, 35).unwrap();
        render(&icon, 35).unwrap();
    }
    let (gdi_after, user_after) = gui_resource_counts();
    assert!(
        gdi_after <= gdi_before + 5,
        "GDI objects grew from {gdi_before} to {gdi_after}"
    );
    assert!(
        user_after <= user_before + 5,
        "USER objects grew from {user_before} to {user_after}"
    );
}

#[test]
fn store_app_icon_from_aumid() {
    let _gdi = gdi_lock();
    use haumea_dock::platform::windows::icon_extract::icon_from_aumid;
    // Calculator ships with Windows 10/11. COM must be initialised on this thread.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
    }
    let image = icon_from_aumid("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", 35)
        .expect("Calculator icon");
    assert_eq!(image.size, 35);
    let alphas = image.rgba_premultiplied.iter().skip(3).step_by(4);
    assert!(alphas.clone().any(|&a| a > 0));
    assert!(
        alphas.clone().any(|&a| a < 255),
        "expected transparent corners"
    );
}
