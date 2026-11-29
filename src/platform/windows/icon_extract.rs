//! `HICON` → RGBA (plan.md §6.5).
//!
//! Lookup order:
//! 1. `SHDefExtractIconW` from the exe at the exact pixel size (sharpest: Windows
//!    picks the best image in the .ico and resamples it).
//! 2. `SHGetFileInfoW(SHGFI_ICON | SHGFI_LARGEICON)` — the shell's icon, which
//!    also covers exes without an icon resource (generic exe icon).
//! 3. The window's own icon: `WM_GETICON` (50 ms timeout), then the class icon.
//!
//! Every handle we own goes through `handles.rs`; icons we don't own
//! (`WM_GETICON`, class icon) are copied with `CopyIcon` before wrapping.

use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM, S_OK, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    GdiFlush, SelectObject,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Shell::{
    SHDefExtractIconW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CopyIcon, DI_FLAGS, DI_MASK, DI_NORMAL, DrawIconEx, GCLP_HICON, GetClassLongPtrW, HICON,
    ICON_BIG, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW, WM_GETICON,
};
use windows::core::PCWSTR;

use super::enumerate::hwnd;
use super::handles::{OwnedBitmap, OwnedDC, OwnedIcon};
use crate::platform::{IconImage, IconRequest};

const WM_GETICON_TIMEOUT_MS: u32 = 50;

fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Icon for an exe, sized `size`×`size` where the file allows it.
pub fn icon_from_exe(exe: &Path, size: u32) -> Option<OwnedIcon> {
    let path = wide(exe);

    let mut large = HICON::default();
    // SAFETY: `path` is NUL-terminated and outlives the call; `large` receives
    // an icon we then own. LOWORD of the size is the large icon's edge length.
    let hr = unsafe {
        SHDefExtractIconW(
            PCWSTR(path.as_ptr()),
            0,
            0,
            Some(&raw mut large),
            None,
            size & 0xFFFF,
        )
    };
    if hr == S_OK && !large.is_invalid() {
        return Some(OwnedIcon(large));
    }

    let mut info = SHFILEINFOW::default();
    // SAFETY: `info` is a properly sized SHFILEINFOW; on success `hIcon` is an
    // icon owned by the caller.
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(path.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&raw mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    (ok != 0 && !info.hIcon.is_invalid()).then(|| OwnedIcon(info.hIcon))
}

/// Icon from a window (for apps whose exe we can't read). Returns a copy we own.
pub fn icon_from_window(window: HWND) -> Option<OwnedIcon> {
    let mut result = 0usize;
    // SAFETY: WM_GETICON has no pointer arguments; SMTO_ABORTIFHUNG plus the
    // timeout keep a hung target from blocking us.
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            WM_GETICON,
            WPARAM(ICON_BIG as usize),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            WM_GETICON_TIMEOUT_MS,
            Some(&raw mut result),
        )
    };
    let mut borrowed = if sent.0 != 0 { result } else { 0 };
    if borrowed == 0 {
        // SAFETY: plain query on a window handle.
        borrowed = unsafe { GetClassLongPtrW(window, GCLP_HICON) };
    }
    if borrowed == 0 {
        return None;
    }
    // SAFETY: `borrowed` is an icon owned by the other window; CopyIcon gives
    // us an independent copy that we may destroy.
    unsafe { CopyIcon(HICON(borrowed as *mut _)) }
        .ok()
        .map(OwnedIcon)
}

/// Draws `icon` into a fresh 32-bit top-down DIB and returns its BGRA bytes.
fn draw(dc: &OwnedDC, icon: &OwnedIcon, size: u32, flags: DI_FLAGS) -> Option<Vec<u8>> {
    let len = (size as usize) * (size as usize) * 4;
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // negative = top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: `bmi` describes a valid 32-bpp DIB; `bits` receives a pointer to
    // `len` bytes owned by the returned bitmap.
    let bitmap = OwnedBitmap(
        unsafe {
            CreateDIBSection(
                Some(dc.0),
                &raw const bmi,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        }
        .ok()?,
    );
    if bits.is_null() {
        return None;
    }

    // SAFETY: `bits` points to `len` writable bytes for as long as `bitmap` lives.
    // The bitmap is selected into our own DC only for the draw, then the previous
    // object is restored so `bitmap` can be deleted safely when dropped.
    unsafe {
        std::ptr::write_bytes(bits.cast::<u8>(), 0, len);
        let previous = SelectObject(dc.0, bitmap.0.into());
        let drawn = DrawIconEx(dc.0, 0, 0, icon.0, size as i32, size as i32, 0, None, flags);
        let _ = GdiFlush();
        SelectObject(dc.0, previous);
        drawn.ok()?;
        Some(std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec())
    }
}

/// Renders an icon to premultiplied RGBA. Icons without an alpha channel (old
/// style) get alpha from their AND mask.
pub fn render(icon: &OwnedIcon, size: u32) -> Option<IconImage> {
    if size == 0 {
        return None;
    }
    // SAFETY: creates a memory DC compatible with the screen; wrapped immediately.
    let dc = OwnedDC(unsafe { CreateCompatibleDC(None) });
    if dc.0.is_invalid() {
        return None;
    }

    let mut px = draw(&dc, icon, size, DI_NORMAL)?;
    if px.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        // No alpha channel: the mask is black where opaque, white where transparent.
        let mask = draw(&dc, icon, size, DI_MASK)?;
        for (p, m) in px
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask.as_chunks::<4>().0)
        {
            if m[0] == 0 {
                p[3] = 255;
            } else {
                *p = [0; 4];
            }
        }
    }
    // BGRA → RGBA (colour from DrawIconEx is already premultiplied by alpha).
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    Some(IconImage {
        size,
        rgba_premultiplied: px,
    })
}

/// Icon of a Store/UWP app, via its item in the shell's Apps folder
/// (`shell:AppsFolder\<AUMID>`). Needs COM on the calling thread.
pub fn icon_from_aumid(aumid: &str, size: u32) -> Option<IconImage> {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{BITMAP, GetDIBits, GetObjectW};
    use windows::Win32::UI::Shell::{
        FOLDERID_AppsFolder, IShellItemImageFactory, KF_FLAG_DEFAULT, SHCreateItemInKnownFolder,
        SIIGBF_ICONONLY,
    };

    let name: Vec<u16> = aumid.encode_utf16().chain([0]).collect();
    // SAFETY: COM is initialised on the icon thread; `name` is NUL-terminated.
    // The returned HBITMAP is ours and wrapped immediately. GetDIBits writes at
    // most `width*height*4` bytes into `px`, which is exactly that size.
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, PCWSTR(name.as_ptr()))
                .ok()?;
        let side = size as i32;
        let bitmap = OwnedBitmap(
            factory
                .GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)
                .ok()?,
        );

        let mut info = BITMAP::default();
        let got = GetObjectW(
            bitmap.0.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut info).cast()),
        );
        if got == 0 || info.bmWidth != side || info.bmHeight != side || info.bmBitsPixel != 32 {
            log::debug!(
                "AUMID icon for {aumid}: unexpected bitmap {}x{} @{}bpp",
                info.bmWidth,
                info.bmHeight,
                info.bmBitsPixel
            );
            return None;
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (size as usize) * (size as usize) * 4];
        let dc = OwnedDC(CreateCompatibleDC(None));
        let lines = GetDIBits(
            dc.0,
            bitmap.0,
            0,
            size,
            Some(px.as_mut_ptr().cast()),
            &raw mut bmi,
            DIB_RGB_COLORS,
        );
        if lines != side {
            return None;
        }
        // Shell thumbnails are premultiplied BGRA.
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        Some(IconImage {
            size,
            rgba_premultiplied: px,
        })
    }
}

/// Full lookup for one request: Store app id, then exe, then the window.
pub fn extract(req: &IconRequest) -> Option<IconImage> {
    if let Some(image) = req
        .aumid
        .as_deref()
        .and_then(|id| icon_from_aumid(id, req.size))
    {
        return Some(image);
    }
    let icon = req
        .exe
        .as_deref()
        .and_then(|exe| icon_from_exe(exe, req.size))
        .or_else(|| req.window.and_then(|w| icon_from_window(hwnd(w))))?;
    render(&icon, req.size)
}
