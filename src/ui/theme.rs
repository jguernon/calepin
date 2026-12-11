//! Jasette's "Sombre" (dark) theme: flat, opaque, Beeper-style.
//! Same values as `Palette::sombre()` in Jasette's `src/main.rs`.

use gpui::{Hsla, Svg, px, rgb, svg, Styled};

pub const FONT: &str = "Adwaita Sans";

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn alpha(mut h: Hsla, a: f32) -> Hsla {
    h.a = a;
    h
}

pub struct Palette {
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
    pub accent: Hsla,
    /// Jasette's group sender color: used for hashtags.
    pub tag: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub warn: Hsla,
}

pub fn th() -> &'static Palette {
    static P: std::sync::LazyLock<Palette> = std::sync::LazyLock::new(|| Palette {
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
        tag: c(0xf08a6c),
        danger: c(0xff453a),
        success: c(0x30d158),
        warn: c(0xff9f0a),
    });
    &P
}

/// A Lucide icon from gpui-kit-assets.
pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(color)
}
