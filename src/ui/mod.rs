pub mod app;
pub mod clipboard;
pub mod scribble;
pub mod tags;
pub mod theme;

/// Whether Calepin draws its own window frame (Wayland only).
pub fn client_frame() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some()
}
