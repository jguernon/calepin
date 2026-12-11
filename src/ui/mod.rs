pub mod app;
pub mod clipboard;
pub mod scribble;
pub mod tags;
pub mod theme;

/// Whether Calepin draws its own window frame (Wayland; and macOS, where the
/// title bar is transparent and ours sits under the traffic lights, as Jasette).
pub fn client_frame() -> bool {
    cfg!(target_os = "macos") || (cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some())
}
