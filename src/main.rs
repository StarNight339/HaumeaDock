#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use eframe::egui;
use haumea_dock::{app::DockApp, cli, dump, logging, platform};

const APP_TITLE: &str = "HaumeaDock";

fn main() -> ExitCode {
    logging::mark_start();
    // Release builds have no console of their own; borrow the terminal's so
    // --help, CLI errors and --dump-windows are visible. No-op when launched
    // from Explorer (no parent console).
    #[cfg(windows)]
    if std::env::args().len() > 1 {
        platform::windows::console::attach_parent();
    }

    let cli = match cli::parse(std::env::args().skip(1)) {
        Ok(cli) => cli,
        Err(e) => {
            eprintln!("haumea-dock: {e}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    if cli.help {
        println!("{}", cli::USAGE);
        return ExitCode::SUCCESS;
    }

    if let Err(e) = logging::init() {
        eprintln!("haumea-dock: failed to initialise logging: {e:#}");
    }
    logging::install_panic_hook();
    log::info!(
        "HaumeaDock {} starting ({cli:?})",
        env!("CARGO_PKG_VERSION")
    );

    let platform = platform::create(cli.fake);

    if cli.dump_windows {
        let windows = platform.list_windows();
        print!("{}", dump::format_table(&windows, std::process::id()));
        return ExitCode::SUCCESS;
    }

    // Held until main returns; a second dock exits right away.
    let Some(_instance) = platform::acquire_single_instance() else {
        log::info!("another HaumeaDock is already running; exiting");
        return ExitCode::SUCCESS;
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_TITLE)
            .with_inner_size([400.0, 58.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top(),
        ..Default::default()
    };

    let result = eframe::run_native(
        APP_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(DockApp::new(cc, platform, cli)))),
    );

    match result {
        Ok(()) => {
            log::info!("HaumeaDock exited");
            ExitCode::SUCCESS
        }
        Err(e) => {
            log::error!("event loop failed: {e}");
            ExitCode::FAILURE
        }
    }
}
