//! The HaumeaDock logo, drawn in code at any size: the dark capsule with three
//! dots, the middle one in the accent colour. Used for the tray icon and to
//! generate `assets/icon.ico` (`cargo run --example make_icon`).

/// Accent of the shipped icon (matches the default `accent` in config).
pub const DEFAULT_ACCENT: [u8; 3] = [0xf5, 0xb5, 0x4a];
const CAPSULE: [u8; 3] = [0x17, 0x17, 0x1a];
const DOT: [u8; 3] = [0x78, 0x71, 0x6c];
const BORDER: [u8; 3] = [0x3f, 0x3f, 0x46];

/// Straight (non-premultiplied) RGBA, `size`×`size`, rows top to bottom.
pub fn render(size: u32, accent: [u8; 3]) -> Vec<u8> {
    let s = size as f32;
    let margin = (s / 16.0).max(1.0);
    let half_h = s * 0.22;
    let cy = s / 2.0;
    let (left, right) = (margin + half_h, s - margin - half_h);
    let dot_r = s * 0.078;
    let spacing = s * 0.25;
    let dots = [
        (s / 2.0 - spacing, DOT),
        (s / 2.0, accent),
        (s / 2.0 + spacing, DOT),
    ];
    // A hairline border helps the dark capsule on dark taskbars (only when large enough).
    let border = if size >= 24 { (s / 32.0).max(1.0) } else { 0.0 };

    let mut px = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Signed distance to the capsule edge (negative inside).
            let nearest_x = fx.clamp(left, right);
            let d = ((fx - nearest_x).powi(2) + (fy - cy).powi(2)).sqrt() - half_h;
            let coverage = (0.5 - d).clamp(0.0, 1.0);
            if coverage == 0.0 {
                continue;
            }
            let blend = |base: [u8; 3], top: [u8; 3], t: f32| {
                let mut out = base;
                for c in 0..3 {
                    out[c] = (f32::from(base[c]) * (1.0 - t) + f32::from(top[c]) * t).round() as u8;
                }
                out
            };
            let mut rgb = CAPSULE;
            if border > 0.0 {
                let t = (d + border + 0.5).clamp(0.0, 1.0);
                rgb = blend(rgb, BORDER, t);
            }
            for &(dx, color) in &dots {
                let dd = ((fx - dx).powi(2) + (fy - cy).powi(2)).sqrt() - dot_r;
                rgb = blend(rgb, color, (0.5 - dd).clamp(0.0, 1.0));
            }
            let i = ((y * size + x) * 4) as usize;
            px[i..i + 3].copy_from_slice(&rgb);
            px[i + 3] = (coverage * 255.0).round() as u8;
        }
    }
    px
}

/// Packs square RGBA images into a `.ico` file (32-bit BMP entries).
pub fn encode_ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut entries = Vec::new();
    let mut data = Vec::new();
    let header_len = 6 + 16 * images.len();

    for (size, rgba) in images {
        let size = *size;
        let mut bmp = Vec::new();
        // BITMAPINFOHEADER; height is doubled (XOR image + AND mask).
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&(size as i32).to_le_bytes());
        bmp.extend_from_slice(&((size * 2) as i32).to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes()); // planes
        bmp.extend_from_slice(&32u16.to_le_bytes()); // bpp
        bmp.extend_from_slice(&[0u8; 24]); // compression, sizes, resolution, colours
        // Pixels: BGRA, bottom-up.
        for y in (0..size).rev() {
            for x in 0..size {
                let i = ((y * size + x) * 4) as usize;
                bmp.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        // AND mask: 1 bpp, rows padded to 4 bytes; all zero (alpha does the work).
        let mask_row = (size as usize).div_ceil(32) * 4;
        bmp.extend(std::iter::repeat_n(0u8, mask_row * size as usize));

        let dim = if size >= 256 { 0 } else { size as u8 };
        entries.extend_from_slice(&[dim, dim, 0, 0]);
        entries.extend_from_slice(&1u16.to_le_bytes());
        entries.extend_from_slice(&32u16.to_le_bytes());
        entries.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        entries.extend_from_slice(&((header_len + data.len()) as u32).to_le_bytes());
        data.extend_from_slice(&bmp);
    }

    let mut out = Vec::with_capacity(header_len + data.len());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    out.extend_from_slice(&entries);
    out.extend_from_slice(&data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_transparent_centre_is_accent() {
        for size in [16, 32, 256] {
            let px = render(size, DEFAULT_ACCENT);
            assert_eq!(px[3], 0, "corner alpha at {size}");
            let c = (((size / 2) * size + size / 2) * 4) as usize;
            assert_eq!(px[c + 3], 255);
            assert_eq!(&px[c..c + 3], &DEFAULT_ACCENT, "centre colour at {size}");
        }
    }

    #[test]
    fn ico_layout() {
        let ico = encode_ico(&[
            (16, render(16, DEFAULT_ACCENT)),
            (256, render(256, DEFAULT_ACCENT)),
        ]);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 2, 0]);
        // First entry: 16x16, data right after the 2 directory entries.
        assert_eq!(ico[6], 16);
        let offset = u32::from_le_bytes(ico[18..22].try_into().unwrap());
        assert_eq!(offset, 6 + 32);
        // Second entry: 256 is stored as 0.
        assert_eq!(ico[22], 0);
    }
}
