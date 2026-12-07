//! Kartalia — juego de cartas por turnos, 100 % Rust nativo (egui/eframe) para Android.
//!
//! Capas: `cards` y `game` (dominio puro) → `ai` (decisiones) → `store` (persistencia)
//! → `ui` y `battle_ui` (dibujo y toques). Nada de HTML, WebView ni Chromium.

pub mod ai;
pub mod battle_ui;
pub mod cards;
pub mod game;
pub mod lan_ui;
pub mod net;
pub mod store;
pub mod ui;

/// Arranca la aplicación (compartido por Android y escritorio).
pub fn run(options: eframe::NativeOptions, dir: Option<std::path::PathBuf>) -> eframe::Result {
    eframe::run_native("Kartalia", options, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, dir)))))
}

/// Punto de entrada de Android (NativeActivity).
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("kartalia"));
    let dir = app.internal_data_path();
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    if let Err(e) = run(options, dir) {
        log::error!("Kartalia terminó con error: {e}");
    }
}
