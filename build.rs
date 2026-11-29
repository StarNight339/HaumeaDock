//! Embeds the Windows manifest (PerMonitorV2 DPI awareness) and app icon.

fn main() {
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_manifest_file("assets/app.manifest");
    if std::path::Path::new("assets/icon.ico").exists() {
        res.set_icon("assets/icon.ico");
    }
    if let Err(e) = res.compile() {
        panic!("failed to embed Windows resources: {e}");
    }
}
