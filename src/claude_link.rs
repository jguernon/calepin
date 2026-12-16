//! Registers Calepin's MCP server (`calepin mcp`) with Claude Desktop,
//! Claude Code, the Grok command line, Codex (ChatGPT's command line), the
//! Gemini command line and Antigravity, so they can read and edit notes
//! without any setup.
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
    pub grok: bool,
    pub codex: bool,
    pub gemini: bool,
}

pub fn status() -> Status {
    let Ok(exe) = exe() else { return Status::default() };
    Status {
        desktop: desktop_config().is_some_and(|p| entry_ok(&read_json(&p), &exe)),
        code: code_config().is_some_and(|p| entry_ok(&read_json(&p), &exe)),
        grok: grok_config().is_some_and(|p| grok_entry_ok(&read_text(&p), &exe)),
        codex: codex_config().is_some_and(|p| grok_entry_ok(&read_text(&p), &exe)),
        gemini: [gemini_config(), antigravity_config()].into_iter().flatten().any(|p| entry_ok(&read_json(&p), &exe)),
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

fn grok_config() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(".grok").join("config.toml"))
}

fn read_text(p: &PathBuf) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

/// Whether `[mcp_servers.calepin]` in Grok's config points at this executable.
fn grok_entry_ok(text: &str, exe: &str) -> bool {
    let mut in_section = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_section = t == "[mcp_servers.calepin]" || t == "[mcp_servers.\"calepin\"]";
            continue;
        }
        if !in_section {
            continue;
        }
        let Some(rest) = t.strip_prefix("command") else { continue };
        return toml_string(rest) == exe;
    }
    false
}

fn toml_string(rest: &str) -> &str {
    let rest = rest.trim().trim_start_matches('=').trim();
    if let Some(s) = rest.strip_prefix('"') {
        s.split('"').next().unwrap_or("")
    } else if let Some(s) = rest.strip_prefix('\'') {
        s.split('\'').next().unwrap_or("")
    } else {
        rest.split_whitespace().next().unwrap_or("")
    }
}

/// Adds the server to the Grok command line (`~/.grok/config.toml`) through
/// its CLI. `Ok(false)` when the `grok` command is not installed.
pub fn link_grok() -> Result<bool> {
    let exe = exe()?;
    if grok_config().is_some_and(|p| grok_entry_ok(&read_text(&p), &exe)) {
        return Ok(true);
    }
    let Some(grok) = which("grok") else { return Ok(false) };
    let _ = std::process::Command::new(&grok).args(["mcp", "remove", SERVER_NAME]).output();
    let out = std::process::Command::new(&grok)
        .args(["mcp", "add", "--scope", "user", SERVER_NAME, "--", &exe, "mcp"])
        .output()?;
    if !out.status.success() {
        anyhow::bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(true)
}

fn codex_config() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(".codex").join("config.toml"))
}

fn gemini_config() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(".gemini").join("settings.json"))
}

/// Antigravity (Google's app, which took over from the Gemini CLI for many).
fn antigravity_config() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(".gemini").join("antigravity").join("mcp_config.json"))
}

/// Adds the server to Codex (`~/.codex/config.toml`, same table as Grok's)
/// through its CLI. `Ok(false)` when `codex` is not installed.
pub fn link_codex() -> Result<bool> {
    let exe = exe()?;
    if codex_config().is_some_and(|p| grok_entry_ok(&read_text(&p), &exe)) {
        return Ok(true);
    }
    let Some(codex) = which("codex") else { return Ok(false) };
    let _ = std::process::Command::new(&codex).args(["mcp", "remove", SERVER_NAME]).output();
    let out = std::process::Command::new(&codex)
        .args(["mcp", "add", SERVER_NAME, "--", &exe, "mcp"])
        .output()?;
    if !out.status.success() {
        anyhow::bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(true)
}

/// Adds the server to the Gemini CLI (through its CLI, user scope) and to
/// Antigravity (its `mcp_config.json`, written like Claude Desktop's).
/// `Ok(false)` when neither is installed.
pub fn link_gemini() -> Result<bool> {
    let exe = exe()?;
    let mut done = false;
    if let Some(p) = antigravity_config().filter(|p| p.parent().is_some_and(|d| d.is_dir())) {
        let mut cfg = read_json(&p);
        if !entry_ok(&cfg, &exe) {
            if !cfg.is_object() {
                cfg = json!({});
            }
            if !cfg["mcpServers"].is_object() {
                cfg["mcpServers"] = json!({});
            }
            cfg["mcpServers"][SERVER_NAME] = json!({"command": exe, "args": ["mcp"]});
            let tmp = p.with_extension("json.calepin-tmp");
            std::fs::write(&tmp, serde_json::to_string_pretty(&cfg)?)?;
            std::fs::rename(&tmp, &p)?;
        }
        done = true;
    }
    if gemini_config().is_some_and(|p| entry_ok(&read_json(&p), &exe)) {
        return Ok(true);
    }
    let Some(gemini) = which("gemini") else { return Ok(done) };
    let _ = std::process::Command::new(&gemini).args(["mcp", "remove", "--scope", "user", SERVER_NAME]).output();
    let out = std::process::Command::new(&gemini)
        .args(["mcp", "add", "--scope", "user", SERVER_NAME, &exe, "mcp"])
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
        // npm installs under nvm (the Gemini CLI, Codex), not on an app's PATH.
        if let Ok(rd) = std::fs::read_dir(h.join(".nvm/versions/node")) {
            dirs.extend(rd.flatten().map(|e| e.path().join("bin")));
        }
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

/// Links every assistant found; returns human-readable results (bilingual).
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
    match link_grok() {
        Ok(true) => msgs.push(trs("Grok : branché".into(), "Grok: connected".into())),
        Ok(false) => msgs.push(trs("Grok : pas installé".into(), "Grok: not installed".into())),
        Err(e) => msgs.push(trs(format!("Grok : {e}"), format!("Grok: {e}"))),
    }
    match link_codex() {
        Ok(true) => msgs.push(trs("Codex (ChatGPT) : branché".into(), "Codex (ChatGPT): connected".into())),
        Ok(false) => msgs.push(trs("Codex (ChatGPT) : pas installé".into(), "Codex (ChatGPT): not installed".into())),
        Err(e) => msgs.push(trs(format!("Codex : {e}"), format!("Codex: {e}"))),
    }
    match link_gemini() {
        Ok(true) => msgs.push(trs("Gemini : branché".into(), "Gemini: connected".into())),
        Ok(false) => msgs.push(trs("Gemini : pas installé".into(), "Gemini: not installed".into())),
        Err(e) => msgs.push(trs(format!("Gemini : {e}"), format!("Gemini: {e}"))),
    }
    msgs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grok_config_points_at_exe() {
        let text = "\n[mcp_servers.other]\ncommand = \"/bin/other\"\n\n[mcp_servers.calepin]\ncommand = \"/usr/bin/calepin\"\nargs = [\"mcp\"]\n\n[mcp_servers.later]\ncommand = \"/bin/later\"\n";
        assert!(grok_entry_ok(text, "/usr/bin/calepin"));
        assert!(!grok_entry_ok(text, "/bin/other"));
        assert!(grok_entry_ok("[mcp_servers.\"calepin\"]\ncommand = '/opt/calepin'\n", "/opt/calepin"));
    }
}
