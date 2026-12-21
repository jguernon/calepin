//! Calepin: notes and tasks.
//!
//! - `calepin`               the app (GPUI)
//! - `calepin mcp`           the MCP server on stdio (for Claude)
//! - `calepin import <path>` import notes from the command line
//! - `calepin sync`          one sync round from the command line
//! - `calepin code`          create a sync code; `calepin rejoindre <code>` join one
//! - `calepin exporter [f]`  export every note and picture to a .zip

// Windows: no console window for the release build (`calepin mcp` still talks
// over the pipes Claude gives it).
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod ui;
#[cfg(target_os = "macos")]
mod macos;

use gpui::{App, AppContext, Bounds, KeyBinding, WindowBounds, WindowOptions, px, size};
use gpui_component::Root;

struct Assets;

impl gpui::AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        // Jasette's sparkles, for the ✨ button.
        if path == "icons/calepin-etincelles.svg" {
            return Ok(Some(std::borrow::Cow::Borrowed(include_bytes!("../assets/icons/etincelles.svg"))));
        }
        gpui_kit_assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        gpui_kit_assets::AllAssets.list(path)
    }
}

fn cli() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("mcp") => Some(match calepin::mcp::serve_stdio() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("calepin mcp : {e}");
                1
            }
        }),
        Some("import") => {
            let store = match calepin::store::Store::open_default() {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("calepin : {e}");
                    return Some(1);
                }
            };
            let mut code = 0;
            for p in &args[1..] {
                match calepin::import::import_path(&store, std::path::Path::new(p)) {
                    Ok(r) => {
                        println!("{p}: {:?} — {} créées, {} mises à jour, {} ignorées", r.formats, r.created, r.updated, r.skipped);
                        for e in r.errors {
                            eprintln!("  {e}");
                        }
                    }
                    Err(e) => {
                        eprintln!("{p}: {e}");
                        code = 1;
                    }
                }
            }
            Some(code)
        }
        Some("sync") => {
            // One round with the hand-typed peers (and whoever answers on the network).
            let r = calepin::store::Store::open_default().and_then(|s| calepin::sync::sync_round(&s, &[]));
            match r {
                Ok(r) => {
                    println!("{} appareil(s) joint(s) sur {}, {} changement(s) reçu(s)", r.reached, r.peers, r.applied);
                    Some(0)
                }
                Err(e) => {
                    eprintln!("calepin sync : {e}");
                    Some(1)
                }
            }
        }
        // `calepin mode serveur|client`: the same choice as in the settings.
        Some("mode") => {
            let r = calepin::store::Store::open_default().and_then(|s| match args.get(1).map(String::as_str) {
                Some("serveur") => calepin::server_mode::become_server(&s).map(|_| format!("serveur : {}", calepin::server_mode::address())),
                Some("client") => calepin::server_mode::become_client(&s).map(|_| "client".to_string()),
                _ => Ok(if calepin::server_mode::is_server(&s) { "serveur" } else { "client" }.to_string()),
            });
            match r {
                Ok(m) => {
                    println!("{m}");
                    Some(0)
                }
                Err(e) => {
                    eprintln!("calepin mode : {e}");
                    Some(1)
                }
            }
        }
        // `calepin code`: create this device's sync code.
        // `calepin rejoindre <code>`: join another device's vault.
        Some("code") | Some("rejoindre") => {
            let store = match calepin::store::Store::open_default() {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("calepin : {e}");
                    return Some(1);
                }
            };
            let vault = if args[0] == "code" {
                Ok(calepin::sync::Vault::generate())
            } else {
                calepin::sync::Vault::parse(args.get(1).map(String::as_str).unwrap_or(""))
            };
            match vault.and_then(|v| calepin::sync::join(&store, &v).map(|_| v)) {
                Ok(v) => {
                    println!("{}", v.code());
                    Some(0)
                }
                Err(e) => {
                    eprintln!("calepin : {e}");
                    Some(1)
                }
            }
        }
        // `calepin exporter <fichier.zip>`: every note and picture.
        Some("exporter") | Some("export") => {
            let out = args.get(1).cloned().unwrap_or_else(|| format!("calepin-{}.zip", chrono::Local::now().format("%Y-%m-%d")));
            match calepin::store::Store::open_default().and_then(|s| calepin::sync::export(&s, std::path::Path::new(&out))) {
                Ok(n) => {
                    println!("{n} note(s) → {out}");
                    Some(0)
                }
                Err(e) => {
                    eprintln!("calepin exporter : {e}");
                    Some(1)
                }
            }
        }
        Some("--version") => {
            println!("calepin {}", env!("CARGO_PKG_VERSION"));
            Some(0)
        }
        _ => None,
    }
}

static INVITATION: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
fn main() {
    if let Some(code) = cli() {
        std::process::exit(code);
    }
    *INVITATION.lock().unwrap() = std::env::args().skip(1).find(|a| a.starts_with("calepin://shared/#"));
    let application = gpui_platform::application().with_assets(Assets);
    application.on_open_urls(|urls| {
        if let Some(link) = urls.into_iter().find(|s| s.starts_with("calepin://shared/#")) {
            *INVITATION.lock().unwrap() = Some(link);
        }
    });
    application.run(|cx: &mut App| {
        gpui_component::init(cx);
        // Dark until the window reads the « theme » setting (Calepin::new).
        ui::theme::apply_theme(ui::theme::Theme::Sombre, cx);
        cx.bind_keys([
            KeyBinding::new("ctrl-n", ui::app::NewNote, Some("Calepin")),
            KeyBinding::new("ctrl-f", ui::app::FocusSearch, Some("Calepin")),
            KeyBinding::new("ctrl-=", ui::app::TextLarger, Some("Calepin")),
            KeyBinding::new("ctrl-+", ui::app::TextLarger, Some("Calepin")),
            KeyBinding::new("ctrl-shift-=", ui::app::TextLarger, Some("Calepin")),
            KeyBinding::new("ctrl-shift-+", ui::app::TextLarger, Some("Calepin")),
            KeyBinding::new("ctrl--", ui::app::TextSmaller, Some("Calepin")),
            // The numeric keypad, as GPUI names its keys on Linux.
            KeyBinding::new("ctrl-add", ui::app::TextLarger, Some("Calepin")),
            KeyBinding::new("ctrl-subtract", ui::app::TextSmaller, Some("Calepin")),
            KeyBinding::new("ctrl-0", ui::app::TextReset, Some("Calepin")),
        ]);
        // macOS: the app menu, ⌘Q/⌘N/⌘F, quit with the window.
        #[cfg(target_os = "macos")]
        macos::install_menus(cx);
        // `CALEPIN_SIZE=420x860` opens at that size (e.g. to try the phone layout).
        let (w, h) = std::env::var("CALEPIN_SIZE")
            .ok()
            .and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
            .unwrap_or((1320., 840.));
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // Wayland: our own title bar (Jasette's) to move and resize.
                // X11: the window manager's (client frames redraw in a loop there).
                window_decorations: Some(if ui::client_frame() {
                    gpui::WindowDecorations::Client
                } else {
                    gpui::WindowDecorations::Server
                }),
                window_background: if ui::client_frame() {
                    gpui::WindowBackgroundAppearance::Transparent
                } else {
                    gpui::WindowBackgroundAppearance::Opaque
                },
                // In the snap: the name snapd gives the desktop file. In the Flatpak: the app's id.
                app_id: Some(
                    if calepin::snap::inside() {
                        "calepin_calepin"
                    } else if calepin::flatpak::inside() {
                        calepin::flatpak::APP_ID
                    } else {
                        "calepin"
                    }
                    .into(),
                ),
                ..gpui_component::TitleBar::window_options()
            },
            |window, cx| {
                window.set_window_title("Calepin");
                let view = cx.new(|cx| ui::app::Calepin::new(window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("window");
        cx.activate(true);
    });
}
