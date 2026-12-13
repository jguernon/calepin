//! The three color themes, Jasette's:
//! - « Sombre » (dark, the default): flat, opaque, Beeper-style, the same
//!   values as `Palette::sombre()` in Jasette's `src/main.rs`;
//! - « Clair » (light): Jasette's glass colors (lavender tint: `FOND`,
//!   `TEXTE_FORT`, `TEXTE`, `TEXTE_PALE`, `ACCENT`, `ACCENT_2`…), with its
//!   translucent whites laid flat on the lavender background, since Calepin's
//!   panels are opaque;
//! - « EGA »: Jasette's `Palette::ega()`: everything on black, the 16 EGA
//!   colors, square corners, hard drop shadows, the IBM VGA font if installed.
//!
//! Only colors (and, in EGA, corners, shadows and font) change: every
//! measurement stays the same in all three.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui::{App, BoxShadow, Hsla, Pixels, Styled, Svg, point, px, rgb, svg};

/// The text font (Sombre and Clair).
pub const FONT: &str = "Adwaita Sans";

// The exact EGA palette (IBM EGA adapter, as in ega-theme.css and Jasette).
pub const EGA_NOIR: u32 = 0x000000;
pub const EGA_BLEU: u32 = 0x0000aa;
pub const EGA_GRIS_CLAIR: u32 = 0xaaaaaa;
pub const EGA_GRIS: u32 = 0x555555;
pub const EGA_CYAN_VIF: u32 = 0x55ffff;
pub const EGA_VERT_VIF: u32 = 0x55ff55;
pub const EGA_ROUGE_VIF: u32 = 0xff5555;
pub const EGA_JAUNE: u32 = 0xffff55;
pub const EGA_BLANC: u32 = 0xffffff;

/// The EGA fonts, in Jasette's order of preference (`POLICES_EGA`).
const POLICES_EGA: [&str; 8] = [
    "Px437 IBM VGA 8x16",
    "PxPlus IBM VGA 8x16",
    "Mx437 IBM VGA 8x16",
    "Px437 IBM EGA 8x14",
    "PxPlus IBM EGA 8x14",
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "JetBrains Mono",
];
static POLICE_EGA: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn alpha(mut h: Hsla, a: f32) -> Hsla {
    h.a = a;
    h
}

/// The themes, kept in the « theme » setting by their id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Sombre = 0,
    Clair = 1,
    Ega = 2,
}

impl Theme {
    pub fn id(self) -> &'static str {
        match self {
            Theme::Sombre => "sombre",
            Theme::Clair => "clair",
            Theme::Ega => "ega",
        }
    }
    /// The theme for a settings id; dark by default.
    pub fn from_id(id: &str) -> Self {
        match id {
            "clair" => Theme::Clair,
            "ega" => Theme::Ega,
            _ => Theme::Sombre,
        }
    }
}

static THEME: AtomicU8 = AtomicU8::new(Theme::Sombre as u8);

pub fn theme() -> Theme {
    match THEME.load(Ordering::Relaxed) {
        1 => Theme::Clair,
        2 => Theme::Ega,
        _ => Theme::Sombre,
    }
}

pub struct Palette {
    /// Light theme (dark text on light panels).
    pub light: bool,
    /// EGA: square corners, hard shadows, framed cards.
    pub ega: bool,
    pub bg: Hsla,
    pub rail: Hsla,
    pub list: Hsla,
    pub main: Hsla,
    pub surface: Hsla,
    pub field: Hsla,
    pub selected: Hsla,
    pub hover: Hsla,
    pub rule: Hsla,
    pub menu: Hsla,
    pub text_strong: Hsla,
    pub text: Hsla,
    pub text_pale: Hsla,
    pub preview: Hsla,
    pub icon: Hsla,
    /// Icons, check marks, links, small marks.
    pub accent: Hsla,
    /// A filled button or badge under `on_accent` text (EGA blue in EGA).
    pub accent_fill: Hsla,
    pub on_accent: Hsla,
    /// Jasette's group sender color: used for hashtags.
    pub tag: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub warn: Hsla,
}

impl Palette {
    fn sombre() -> Self {
        Palette {
            light: false,
            ega: false,
            bg: c(0x1c1c1e),
            rail: c(0x1c1c1e),
            list: c(0x252527),
            main: c(0x000000),
            surface: c(0x2c2c2e),
            field: c(0x333336),
            selected: c(0x3a3a3c),
            hover: c(0x2e2e30),
            rule: c(0x333335),
            menu: c(0x2c2c2e),
            text_strong: c(0xffffff),
            text: c(0xc7c7cc),
            text_pale: c(0x8e8e93),
            preview: c(0xa0a0a5),
            icon: c(0xa0a0a5),
            accent: c(0x2f6bff),
            accent_fill: c(0x2f6bff),
            on_accent: c(0xffffff),
            tag: c(0xf08a6c),
            danger: c(0xff453a),
            success: c(0x30d158),
            warn: c(0xff9f0a),
        }
    }

    /// Jasette's glass (lavender tint), flattened: its whites (rail and list
    /// white at 50 %, fields at 70 %…) laid on its background #ebe9f5, the
    /// thread white; its text, accent, sender, danger and success colors as is.
    fn clair() -> Self {
        Palette {
            light: true,
            ega: false,
            bg: c(0xebe9f5),
            rail: c(0xebe9f5),
            list: c(0xf5f4fa),
            main: c(0xffffff),
            surface: c(0xf2f1f8),
            field: c(0xe4e2ee),
            selected: c(0xdcd9ec),
            hover: c(0xe6e4f1),
            rule: c(0xdddbe8),
            menu: c(0xffffff),
            text_strong: c(0x262628),
            text: c(0x6a6a72),
            text_pale: c(0x9a9a9d),
            preview: c(0x6a6a72),
            icon: c(0x6a6a72),
            accent: c(0x3b82f6),
            accent_fill: c(0x3b82f6),
            on_accent: c(0xffffff),
            tag: c(0x8b5cf6),
            danger: c(0xdc2626),
            success: c(0x16a34a),
            warn: c(0xd97706),
        }
    }

    /// Claude Desktop's EGA (ega-theme.css), as Jasette's `Palette::ega()`:
    /// everything on black, light gray text, selection white on blue, lines
    /// gray (#555555), bright cyan accent, hashtags in yellow.
    fn ega() -> Self {
        Palette {
            light: false,
            ega: true,
            bg: c(EGA_NOIR),
            rail: c(EGA_NOIR),
            list: c(EGA_NOIR),
            main: c(EGA_NOIR),
            surface: c(EGA_NOIR),
            field: c(EGA_NOIR),
            selected: c(EGA_BLEU),
            hover: c(EGA_GRIS),
            rule: c(EGA_GRIS),
            menu: c(EGA_NOIR),
            text_strong: c(EGA_BLANC),
            text: c(EGA_GRIS_CLAIR),
            text_pale: c(EGA_GRIS_CLAIR),
            preview: c(EGA_GRIS_CLAIR),
            icon: c(EGA_GRIS_CLAIR),
            accent: c(EGA_CYAN_VIF),
            accent_fill: c(EGA_BLEU),
            on_accent: c(EGA_BLANC),
            tag: c(EGA_JAUNE),
            danger: c(EGA_ROUGE_VIF),
            success: c(EGA_VERT_VIF),
            warn: c(EGA_JAUNE),
        }
    }
}

/// The current theme's palette.
pub fn th() -> &'static Palette {
    static SOMBRE: std::sync::LazyLock<Palette> = std::sync::LazyLock::new(Palette::sombre);
    static CLAIR: std::sync::LazyLock<Palette> = std::sync::LazyLock::new(Palette::clair);
    static EGA: std::sync::LazyLock<Palette> = std::sync::LazyLock::new(Palette::ega);
    match theme() {
        Theme::Sombre => &SOMBRE,
        Theme::Clair => &CLAIR,
        Theme::Ega => &EGA,
    }
}

/// The text font: Adwaita Sans, or the IBM font of the EGA theme (if one
/// of Jasette's EGA fonts is installed).
pub fn font() -> &'static str {
    if th().ega { POLICE_EGA.get().copied().unwrap_or(FONT) } else { FONT }
}

/// Switches theme, including gpui-component's colors (fields, menus,
/// caret, selection) and font.
pub fn apply_theme(choice: Theme, cx: &mut App) {
    THEME.store(choice as u8, Ordering::Relaxed);
    if choice == Theme::Ega {
        POLICE_EGA.get_or_init(|| {
            let dispo = cx.text_system().all_font_names();
            POLICES_EGA.into_iter().find(|p| dispo.iter().any(|d| d == p)).unwrap_or(FONT)
        });
    }
    let p = th();
    gpui_component::Theme::update(cx, |t| {
        t.font_family = font().into();
        t.font_size = px(15.);
        t.radius = px(if p.ega { 0. } else { 10. });
        t.focus_ring = false;
        t.input = p.field;
        t.foreground = p.text_strong;
        t.muted_foreground = p.text_pale;
        t.background = p.main;
        t.popover = p.menu;
        t.popover_foreground = p.text_strong;
        t.border = p.rule;
        t.caret = p.accent;
        t.selection = alpha(p.accent, if p.light { 0.25 } else { 0.35 });
        t.accent = p.selected;
        t.accent_foreground = p.text_strong;
        t.list_active = p.selected;
        t.list_hover = p.hover;
        t.window_border = p.rail;
        if p.ega {
            // As in ega-theme.css: yellow cursor, selection white on blue,
            // placeholder text in dark gray.
            t.caret = c(EGA_JAUNE);
            t.selection = c(EGA_BLEU);
            t.muted_foreground = c(EGA_GRIS);
        }
    });
    cx.refresh_windows();
}

/// A corner radius: the one requested, or a square corner in EGA.
pub fn radius(r: f32) -> Pixels {
    if th().ega { px(0.) } else { px(r) }
}

/// A full round (pill, dot): square in EGA.
pub fn round() -> Pixels {
    radius(9999.)
}

/// The EGA drop shadow: an offset gray block, no blur.
pub fn hard_shadow(offset: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: c(EGA_GRIS),
        offset: point(px(offset), px(offset)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// A shadow: the soft one given, or in EGA a hard drop shadow of `offset`.
pub fn shadow(soft: Vec<BoxShadow>, offset: f32) -> Vec<BoxShadow> {
    if th().ega { hard_shadow(offset) } else { soft }
}

/// gpui's `shadow_lg()`, or the EGA hard drop shadow of dialogs and menus.
pub fn shadow_lg() -> Vec<BoxShadow> {
    let s = |y: f32, blur: f32, spread: f32| BoxShadow {
        color: gpui::hsla(0., 0., 0., 0.1),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };
    shadow(vec![s(10., 15., -3.), s(4., 6., -4.)], 6.)
}

/// In EGA, black cards on black: a 1 px line drawn just outside (a shadow,
/// so nothing moves), gray (`strong`: light gray, for the big panels), as
/// Jasette's `verre()` and `panneau()`. No line in the other themes.
pub fn frame(strong: bool) -> Vec<BoxShadow> {
    if !th().ega {
        return Vec::new();
    }
    vec![BoxShadow {
        color: c(if strong { EGA_GRIS_CLAIR } else { EGA_GRIS }),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }]
}

/// In EGA, the black list pane next to the black note: a 1 px gray line on
/// its right edge, drawn inside (an inset shadow, so nothing moves).
pub fn pane_rule() -> Vec<BoxShadow> {
    if !th().ega {
        return Vec::new();
    }
    vec![BoxShadow {
        color: c(EGA_GRIS),
        offset: point(px(-1.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: true,
    }]
}

/// A Lucide icon from gpui-kit-assets.
pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_ids_round_trip() {
        for t in [Theme::Sombre, Theme::Clair, Theme::Ega] {
            assert_eq!(Theme::from_id(t.id()), t);
        }
        assert_eq!(Theme::from_id(""), Theme::Sombre);
        assert_eq!(Theme::from_id("verre"), Theme::Sombre);
    }
}
