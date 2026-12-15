//! Calepin inside its snap (Snap Store): strictly confined, so a few things
//! work differently. Outside a snap nothing changes.
//!
//! - the notes live in `~/snap/calepin/common/calepin` (not copied at every update);
//! - no server mode: a snap can't install a systemd user service;
//! - Claude's config files are out of reach: the settings give the command to type;
//! - the app icon comes from the package.

use std::path::PathBuf;

/// The MCP server as another program starts it (the snap's `mcp` app).
pub const MCP_COMMAND: &str = "/snap/bin/calepin.mcp";

/// Running from Calepin's own snap? (`SNAP_NAME` is inherited by what a
/// snapped terminal or editor starts, so the name is checked.)
pub fn inside() -> bool {
    std::env::var("SNAP_NAME").as_deref() == Ok("calepin") && std::env::var_os("SNAP").is_some()
}

/// The folder kept across the snap's updates.
pub fn data_dir() -> Option<PathBuf> {
    if !inside() {
        return None;
    }
    std::env::var_os("SNAP_USER_COMMON").map(|d| PathBuf::from(d).join("calepin"))
}
