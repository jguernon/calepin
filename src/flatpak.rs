//! Calepin inside its Flatpak (Calepin's own repository): the same limits as the
//! snap (see `snap.rs`), and « Ouvrir au démarrage » goes through a portal.
//! Outside a Flatpak nothing changes.

/// The Flatpak's app id, also its window's and its desktop file's name.
pub const APP_ID: &str = "net.jonathanguernon.Calepin";

/// The MCP server as another program starts it.
pub const MCP_COMMAND: &str = "flatpak run net.jonathanguernon.Calepin mcp";

/// Running from Calepin's own Flatpak?
pub fn inside() -> bool {
    std::env::var("FLATPAK_ID").as_deref() == Ok(APP_ID)
}

/// Asks the XDG Background portal to start Calepin at login, or to stop: it
/// writes the launcher on the host, out of the sandbox's reach. Blocks until it
/// answers (it may show a dialog), 2 minutes at most. Ok(false): refused.
#[cfg(target_os = "linux")]
pub fn request_autostart(on: bool) -> Result<bool, String> {
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedValue, Value};

    const BUS: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    // The Request object's path is known in advance (sender + token): subscribe
    // to its Response before calling, so the answer can't be missed.
    let sender = conn.unique_name().ok_or("D-Bus: no unique name")?.trim_start_matches(':').replace('.', "_");
    let token = format!("calepin_{}", uuid::Uuid::new_v4().simple());
    let request = format!("{PATH}/request/{sender}/{token}");
    let proxy = zbus::blocking::Proxy::new(&conn, BUS, request.as_str(), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
    let mut answers = proxy.receive_signal("Response").map_err(|e| e.to_string())?;

    let reason = crate::i18n::tr("Calepin s'ouvre à l'ouverture de session.", "Calepin opens when you log in.");
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("reason", Value::from(reason));
    options.insert("autostart", Value::from(on));
    options.insert("commandline", Value::from(vec!["calepin"]));
    options.insert("dbus-activatable", Value::from(false));
    conn.call_method(Some(BUS), PATH, Some("org.freedesktop.portal.Background"), "RequestBackground", &("", options))
        .map_err(|e| e.to_string())?;

    // The blocking iterator has no timeout: wait for it in a helper thread.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(answers.next());
    });
    let Ok(Some(msg)) = rx.recv_timeout(std::time::Duration::from_secs(120)) else {
        return Err(crate::i18n::tr("Le bureau n'a pas répondu", "The desktop didn't answer").into());
    };
    let (code, results): (u32, HashMap<String, OwnedValue>) = msg.body().deserialize().map_err(|e| e.to_string())?;
    let granted = results.get("autostart").and_then(|v| bool::try_from(v).ok()).unwrap_or(on);
    Ok(code == 0 && granted == on)
}
