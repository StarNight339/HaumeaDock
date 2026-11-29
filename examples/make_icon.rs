//! Regenerates `assets/icon.ico` from the code-drawn logo.
//! Run: `cargo run --example make_icon`

use haumea_dock::icon_art::{DEFAULT_ACCENT, encode_ico, render};

fn main() -> std::io::Result<()> {
    let sizes = [16, 20, 24, 32, 40, 48, 64, 256];
    let images: Vec<_> = sizes
        .iter()
        .map(|&s| (s, render(s, DEFAULT_ACCENT)))
        .collect();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.ico");
    std::fs::write(path, encode_ico(&images))?;
    println!("wrote {path} ({} sizes)", sizes.len());
    Ok(())
}
