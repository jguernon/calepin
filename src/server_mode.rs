//! « Serveur Calepin » mode of a computer: `calepin-serveur` runs as a
//! systemd user service, always on, even with nobody logged in (linger).
//! The other devices (« Client ») sync through it from anywhere, by its
//! Tailscale name. A phone is always a client, and so are Windows and macOS
//! for now (the service is a systemd one: Linux only, see [`supported`]).

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};

use crate::store::Store;

const UNIT: &str = "calepin-serveur.service";
const META_MODE: &str = "sync_mode";

/// Can this computer be the server? (systemd: Linux, and not from the snap or the Flatpak)
pub fn supported() -> bool {
    cfg!(target_os = "linux") && !crate::snap::inside() && !crate::flatpak::inside()
}

/// Is this computer the server? (chosen in the settings)
pub fn is_server(store: &Store) -> bool {
    supported() && store.meta(META_MODE).as_deref() == Some("serveur")
}

fn unit_path() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("systemd/user").join(UNIT))
}

fn systemctl(args: &[&str]) -> Result<String> {
    let out = Command::new("systemctl").arg("--user").args(args).output().context("systemctl")?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Is the service running right now?
pub fn running() -> bool {
    systemctl(&["is-active", UNIT]).is_ok_and(|s| s == "active")
}

/// `calepin-serveur`, next to this program.
fn server_binary() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let bin = exe.with_file_name("calepin-serveur");
    if !bin.exists() {
        bail!("calepin-serveur introuvable à côté de {} / not found", exe.display());
    }
    Ok(bin)
}

/// Makes this computer the server: installs and starts the service.
pub fn become_server(store: &Store) -> Result<()> {
    if !supported() {
        bail!("le mode serveur demande Linux, avec le .deb ou le .tar.gz / server mode needs Linux, from the .deb or .tar.gz");
    }
    let bin = server_binary()?;
    let unit = unit_path().context("config")?;
    std::fs::create_dir_all(unit.parent().unwrap())?;
    std::fs::write(&unit, unit_text(&bin, store.dir()))?;
    systemctl(&["daemon-reload"])?;
    let out = Command::new("systemctl").args(["--user", "enable", "--now", UNIT]).output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    // Keep it running after logout (allowed for one's own user on most systems).
    let _ = Command::new("loginctl").arg("enable-linger").output();
    store.set_meta(META_MODE, "serveur")?;
    Ok(())
}

/// Back to a client: stops and removes the service.
pub fn become_client(store: &Store) -> Result<()> {
    let _ = Command::new("systemctl").args(["--user", "disable", "--now", UNIT]).output();
    if let Some(u) = unit_path() {
        let _ = std::fs::remove_file(u);
    }
    let _ = systemctl(&["daemon-reload"]);
    store.set_meta(META_MODE, "client")?;
    Ok(())
}

fn unit_text(bin: &Path, data: &Path) -> String {
    format!(
        "[Unit]\nDescription=Calepin, serveur de synchro (les autres appareils s'y synchronisent par Tailscale)\nAfter=network-online.target\n\n\
         [Service]\nEnvironment=\"CALEPIN_DATA={}\"\nExecStart=\"{}\"\nRestart=always\nRestartSec=5\n\n\
         [Install]\nWantedBy=default.target\n",
        data.display(),
        bin.display()
    )
}

/// The name the other devices type: the Tailscale name when there is one,
/// else the machine's name.
pub fn address() -> String {
    if let Ok(out) = Command::new("tailscale").args(["status", "--json"]).output()
        && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
        && let Some(name) = v["Self"]["DNSName"].as_str().map(|s| s.trim_end_matches('.')).filter(|s| !s.is_empty())
    {
        return name.to_string();
    }
    std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).unwrap_or_default()
}
