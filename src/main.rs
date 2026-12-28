// En builds de release para Windows no abrir la ventana de consola.
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod app;
mod app_data;
mod blocker;
mod data;
mod engine;
mod favicons;
mod pages;
mod pages_internal;
mod profile;
mod session;
mod settings;
mod shortcuts;
mod style;
mod system;
mod tabs;
mod ui;
mod updates;
mod urls;

use app::ChrustApp;
use eframe::egui;
use std::sync::Arc;
use style::app_icon;

/// La de `Cargo.toml`: es el único sitio donde se cambia.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const REPOSITORY: &str = "https://github.com/Jokeeer1312/chrust";
pub(crate) const START_URL: &str = "chrust://inicio";

fn main() -> eframe::Result<()> {
    // Lo primero: atiende las llamadas del instalador (que terminan aquí) y
    // aplica una actualización ya descargada.
    velopack::VelopackApp::build().run();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Chrust Browser")
            .with_icon(Arc::new(app_icon()))
            .with_inner_size([1180.0, 720.0])
            .with_min_inner_size([860.0, 520.0])
            // Sin la barra de título de Windows: los botones los pinta `ui/window.rs`.
            .with_decorations(false),
        centered: true,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "Chrust Browser",
        options,
        Box::new(|cc| Ok(Box::new(ChrustApp::new(cc)))),
    )
}
