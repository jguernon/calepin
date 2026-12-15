//! macOS only: the app menu (Hide, Quit), the ⌘ shortcuts, and quitting when
//! the window closes (as Jasette's src/macos.rs).

use gpui::{App, KeyBinding, Menu, MenuItem};

gpui::actions!(calepin_macos, [Quit, Hide, HideOthers]);

pub fn install_menus(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-n", crate::ui::app::NewNote, Some("Calepin")),
        KeyBinding::new("cmd-f", crate::ui::app::FocusSearch, Some("Calepin")),
        KeyBinding::new("cmd-=", crate::ui::app::TextLarger, Some("Calepin")),
        KeyBinding::new("cmd-+", crate::ui::app::TextLarger, Some("Calepin")),
        KeyBinding::new("cmd-shift-=", crate::ui::app::TextLarger, Some("Calepin")),
        KeyBinding::new("cmd-shift-+", crate::ui::app::TextLarger, Some("Calepin")),
        KeyBinding::new("cmd--", crate::ui::app::TextSmaller, Some("Calepin")),
        KeyBinding::new("cmd-0", crate::ui::app::TextReset, Some("Calepin")),
    ]);
    let en = calepin::i18n::is_english();
    cx.set_menus(vec![Menu::new("Calepin").items([
        MenuItem::action(if en { "Hide Calepin" } else { "Masquer Calepin" }, Hide),
        MenuItem::action(if en { "Hide Others" } else { "Masquer les autres" }, HideOthers),
        MenuItem::separator(),
        MenuItem::action(if en { "Quit Calepin" } else { "Quitter Calepin" }, Quit),
    ])]);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}
