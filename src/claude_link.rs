//! Registers Calepin's MCP server (`calepin mcp`) with Claude Desktop and
//! Claude Code, so Claude can read and edit notes without any setup.
//!
//! Only the `calepin` entry is ever written; other servers are untouched.

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use serde_json::{Value, json};

pub const SERVER_NAME: &str = "calepin";

fn exe() -> Result<String> {
    Ok(std::env::current_exe()?.to_string_lossy().to_string())
}

fn desktop_config() -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        dirs::home_dir()?.join("Library/Application Support")
    } else {
        dirs::config_dir()?
    };
    Some(base.join("Claude").join("claude_desktop_config.json"))
}

fn code_config() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(".claude.json"))
}

fn read_json(p: &PathBuf) -> Value {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}))
}

/// Whether the `calepin` entry of a config points to this executable.
fn entry_ok(cfg: &Value, exe: &str) -> bool {
    cfg["mcpServers"][SERVER_NAME]["command"].as_str() == Some(exe)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Status {
    pub desktop: bool,
    pub code: bool,
}

pub fn status() -> Status {
    let Ok(exe) = exe() else { return Status::default() };
    Status {
        desktop: desktop_config().is_some_and(|p| entry_ok(&read_json(&p), &exe)),
        code: code_config().is_some_and(|p| entry_ok(&read_json(&p), &exe)),
    }
}

/// Adds (or repoints) the `calepin` entry in Claude Desktop's config, when
/// Claude Desktop is installed (its config folder exists).
pub fn link_desktop() -> Result<bool> {
    let p = desktop_config().context("no config dir")?;
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Ok(false);
    }
    let exe = exe()?;
    let mut cfg = read_json(&p);
    if entry_ok(&cfg, &exe) {
        return Ok(true);
    }
    if !cfg["mcpServers"].is_object() {
        cfg["mcpServers"] = json!({});
    }
    cfg["mcpServers"][SERVER_NAME] = json!({"command": exe, "args": ["mcp"]});
    let tmp = p.with_extension("json.calepin-tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&cfg)?)?;
    std::fs::rename(&tmp, &p)?;
    Ok(true)
}

/// Adds the server to Claude Code (user scope) through its own CLI, which
/// knows how to update `~/.claude.json` safely while sessions run.
pub fn link_code() -> Result<bool> {
    let exe = exe()?;
    if code_config().is_some_and(|p| entry_ok(&read_json(&p), &exe)) {
        return Ok(true);
    }
    let claude = which("claude").context("claude CLI not found")?;
    // A stale entry (moved executable) must be removed first.
    let _ = std::process::Command::new(&claude)
        .args(["mcp", "remove", "--scope", "user", SERVER_NAME])
        .output();
    let out = std::process::Command::new(&claude)
        .args(["mcp", "add", "--scope", "user", SERVER_NAME, "--", &exe, "mcp"])
        .output()?;
    if !out.status.success() {
        anyhow::bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(true)
}

fn which(cmd: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = dirs::home_dir() {
        dirs.push(h.join(".local/bin"));
        dirs.push(h.join(".claude/local"));
    }
    // macOS: an app opened from Finder only has /usr/bin:/bin:/usr/sbin:/sbin.
    #[cfg(target_os = "macos")]
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    // Windows: claude.exe (native installer) or claude.cmd (npm, %APPDATA%\npm).
    #[cfg(target_os = "windows")]
    let names = {
        dirs.extend(dirs::config_dir().map(|d| d.join("npm")));
        [format!("{cmd}.exe"), format!("{cmd}.cmd")]
    };
    #[cfg(not(target_os = "windows"))]
    let names = [cmd.to_string()];
    dirs.into_iter().flat_map(|d| names.clone().map(|n| d.join(n))).find(|p| p.is_file())
}

/// Links both; returns human-readable results (bilingual).
pub fn link_all() -> Vec<String> {
    use crate::i18n::trs;
    let mut msgs = Vec::new();
    match link_desktop() {
        Ok(true) => msgs.push(trs("Claude Desktop : branché".into(), "Claude Desktop: connected".into())),
        Ok(false) => msgs.push(trs("Claude Desktop : pas installé".into(), "Claude Desktop: not installed".into())),
        Err(e) => msgs.push(trs(format!("Claude Desktop : {e}"), format!("Claude Desktop: {e}"))),
    }
    match link_code() {
        Ok(_) => msgs.push(trs("Claude Code : branché".into(), "Claude Code: connected".into())),
        Err(e) => msgs.push(trs(format!("Claude Code : {e}"), format!("Claude Code: {e}"))),
    }
    msgs
}
