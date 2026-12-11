//! Reading a pasted image (screenshot, image copied from a browser).
//!
//! On X11, gpui only sees the text flavour when an image also offers text,
//! so the clipboard is read with `xclip` first (not on Wayland, where
//! `wl-paste` would steal focus on GNOME). Otherwise gpui's own clipboard.

use gpui::{App, ClipboardEntry};

const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/gif"];

/// The bytes of an image in the clipboard, if any.
pub fn image(cx: &App) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    if let Some(b) = xclip_image() {
        return Some(b);
    }
    let item = cx.read_from_clipboard()?;
    item.entries().iter().find_map(|e| match e {
        ClipboardEntry::Image(img) => Some(img.bytes().to_vec()),
        ClipboardEntry::ExternalPaths(p) => p
            .paths()
            .iter()
            .find(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif"))
            })
            .and_then(|p| std::fs::read(p).ok()),
        _ => None,
    })
}

#[cfg(target_os = "linux")]
fn xclip_image() -> Option<Vec<u8>> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_none() {
        return None;
    }
    let targets = run("xclip", &["-selection", "clipboard", "-t", "TARGETS", "-o"])?;
    let targets = String::from_utf8_lossy(&targets).to_string();
    let offered: Vec<&str> = targets.lines().map(str::trim).collect();
    IMAGE_TYPES
        .iter()
        .find(|t| offered.contains(t))
        .and_then(|t| run("xclip", &["-selection", "clipboard", "-t", t, "-o"]))
        .filter(|b| !b.is_empty())
}

/// A command's output, with a 2 s limit (a clipboard owner that hangs must
/// not freeze the window).
#[cfg(target_os = "linux")]
fn run(cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = out.read_to_end(&mut v);
        v
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let v = reader.join().ok()?;
                return status.success().then_some(v);
            }
            Ok(None) if start.elapsed() < Duration::from_secs(2) => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}
