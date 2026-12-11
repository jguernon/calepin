//! Bilingual UI (Québec French / English).
//!
//! Every user-facing string goes through [`tr`] with both versions side by
//! side, so a missing translation is impossible by construction.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Picks the UI language: "fr", "en", or "auto" (from `LANG` / `LC_ALL`).
pub fn set_language(choice: &str) {
    let english = match choice {
        "en" => true,
        "fr" => false,
        _ => {
            let lang = std::env::var("LC_ALL")
                .ok()
                .filter(|v| !v.is_empty())
                .or_else(|| std::env::var("LANG").ok())
                .unwrap_or_default();
            !lang.to_lowercase().starts_with("fr")
        }
    };
    ENGLISH.store(english, Ordering::Relaxed);
}

pub fn is_english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// The French or English version of a UI string.
pub fn tr(fr: &'static str, en: &'static str) -> &'static str {
    if is_english() { en } else { fr }
}

/// Same as [`tr`] for formatted strings.
pub fn trs(fr: String, en: String) -> String {
    if is_english() { en } else { fr }
}
