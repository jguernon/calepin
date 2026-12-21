//! Calepin's core, shared by the GPUI app, the MCP server (`calepin mcp`)
//! and the headless sync server (`calepin-serveur`).

pub mod analysis;
pub mod archive;
pub mod claude_link;
pub mod flatpak;
pub mod i18n;
pub mod import;
pub mod mcp;
pub mod remember;
pub mod scribble;
pub mod secrets;
pub mod server_mode;
pub mod snap;
pub mod store;
pub mod sync;
pub mod share_sync;
pub mod totals;
