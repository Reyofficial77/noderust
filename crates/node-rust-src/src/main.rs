#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use node_rust_src::app::SrcApp;
use node_rust_src::manager::ServerManager;
use node_rust_src::{load_embedded_window_icon, APP_VERSION};
use std::path::PathBuf;

fn parse_args() -> Option<Option<PathBuf>> {
    let mut args = std::env::args().skip(1);
    let mut config_path: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "Node Rust Server Resource Control (SRC) v{APP_VERSION}\nUsage: node-rust-src [--config <servers.json>] [--version]"
                );
                return None;
            }
            "-V" | "--version" => {
                println!("Node Rust SRC v{APP_VERSION}");
                return None;
            }
            "--config" => {
                if let Some(val) = args.next() {
                    config_path = Some(PathBuf::from(val));
                } else {
                    eprintln!("Error: --config requires a file path");
                    return None;
                }
            }
            other if other.starts_with("--config=") => {
                config_path = Some(PathBuf::from(&other["--config=".len()..]));
            }
            _ => {}
        }
    }
    Some(config_path)
}

fn main() -> eframe::Result<()> {
    let Some(config_path) = parse_args() else {
        return Ok(());
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("Node Rust — Server Resource Control v{APP_VERSION}"))
        .with_inner_size([792.0, 496.0])
        .with_min_inner_size([720.0, 420.0]);
    if let Some(icon) = load_embedded_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let manager = ServerManager::new(config_path);

    eframe::run_native(
        "Node Rust SRC",
        options,
        Box::new(move |cc| Ok(Box::new(SrcApp::new(cc, manager)))),
    )
}
