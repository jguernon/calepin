//! `calepin-serveur`: Calepin without a window, always on.
//!
//! It is one more device of the vault, never asleep: the phone and the
//! computers sync with it from anywhere (its Tailscale name in their
//! « appareils à joindre »), leaving their changes and picking up the
//! others'. Its notes stay on that machine, in `CALEPIN_DATA` (default:
//! `~/.local/share/calepin`).
//!
//! ```text
//! calepin-serveur rejoindre <code>   join the vault (once)
//! calepin-serveur                    serve (systemd keeps it running)
//! calepin-serveur etat               notes, code, devices seen
//! ```

use std::time::Duration;

use calepin::store::Store;
use calepin::sync;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let store = match Store::open_default() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("calepin-serveur : {e}");
            std::process::exit(1);
        }
    };
    match args.first().map(String::as_str) {
        Some("rejoindre") => match sync::Vault::parse(args.get(1).map(String::as_str).unwrap_or("")).and_then(|v| sync::join(&store, &v)) {
            Ok(()) => println!("Coffre rejoint. Lance maintenant : calepin-serveur"),
            Err(e) => {
                eprintln!("calepin-serveur : {e}");
                std::process::exit(1);
            }
        },
        Some("etat") => {
            let notes = store.notes().map(|n| n.len()).unwrap_or(0);
            println!("dossier : {}", store.dir().display());
            println!("notes : {notes}");
            println!("coffre : {}", if sync::current(&store).is_some() { "rejoint" } else { "aucun (calepin-serveur rejoindre <code>)" });
            println!("appareil : {}", sync::device_id(&store));
        }
        None => {
            if sync::current(&store).is_none() {
                eprintln!("calepin-serveur : aucun coffre. D'abord : calepin-serveur rejoindre <code>");
                std::process::exit(2);
            }
            let node = sync::Node::start(store.dir().to_path_buf());
            println!("calepin-serveur : en service sur le port {} ({})", node.port(), store.dir().display());
            let mut last = String::new();
            loop {
                std::thread::sleep(Duration::from_secs(30));
                let s = format!("{} · {} reçu(s)", node.status(), node.applied_total());
                if s != last {
                    println!("{s}");
                    last = s;
                }
            }
        }
        Some(other) => {
            eprintln!("calepin-serveur : commande inconnue « {other} » (rejoindre <code>, etat)");
            std::process::exit(2);
        }
    }
}
