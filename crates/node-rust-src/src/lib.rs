pub mod app;
pub mod config;
pub mod manager;
pub mod net;

/// Serializes tests that bind or probe ephemeral TCP ports so parallel tests cannot collide.
#[cfg(test)]
pub(crate) static TEST_PORT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EMBEDDED_LOGO_PNG: &[u8] = include_bytes!("../../../assets/node-rust@1.5x.png");
pub const EMBEDDED_NODELANG_LOGO_PNG: &[u8] = include_bytes!("../../../assets/node-lang.png");

pub fn load_embedded_window_icon() -> Option<eframe::egui::IconData> {
    let img = image::load_from_memory(EMBEDDED_LOGO_PNG).ok()?;
    let resized = img.resize_exact(64, 64, image::imageops::FilterType::Lanczos3);
    let rgba = resized.to_rgba8();
    Some(eframe::egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_logo_decodes_to_valid_rgba() {
        let img = image::load_from_memory(EMBEDDED_LOGO_PNG).expect("embedded png must decode");
        let rgba = img.to_rgba8();
        assert!(rgba.width() > 0 && rgba.height() > 0);
        let opaque = rgba.pixels().filter(|p| p[3] > 20).count();
        assert!(opaque > 100, "embedded logo must have visible pixels");

        let icon = load_embedded_window_icon().expect("icon data");
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
    }
}
