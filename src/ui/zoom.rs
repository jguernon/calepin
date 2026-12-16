//! The size of the text in a note: one to start from (« Réglages »), and one
//! of its own for each note that was zoomed. Both stay on this device (a size
//! comfortable on a computer is not the one for a phone), so nothing is synced
//! and zooming never counts as editing the note.
//!
//! In a note: Ctrl + wheel, two fingers on a touchpad, Ctrl + « + », « - »
//! and « 0 » (⌘ on a Mac), or the A buttons at the top.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, ScrollDelta, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use calepin::i18n::tr;
use calepin::store::Store;

use super::super::theme::{radius, th};
use super::Calepin;

/// The size Calepin always had.
pub(super) const NORMAL: f32 = 16.;
const MIN: f32 = 12.;
const MAX: f32 = 40.;
const META_DEFAULT: &str = "taille";

/// The height of a line for a text size (25 px at 16, as before).
pub(super) fn line(size: f32) -> f32 {
    (size * 25. / 16.).round()
}

fn parse(v: Option<String>) -> Option<f32> {
    v?.parse::<f32>().ok().filter(|s| s.is_finite()).map(|s| s.round().clamp(MIN, MAX))
}

pub(super) fn default_size(store: &Store) -> f32 {
    parse(store.meta(META_DEFAULT)).unwrap_or(NORMAL)
}

impl Calepin {
    /// The open note's size: its own, or the one from the settings.
    pub(super) fn load_text_size(&mut self) {
        self.text_default = default_size(&self.store);
        let own = self.selected.as_ref().and_then(|id| parse(self.store.meta(&Store::text_size_key(id))));
        self.text_size = own.unwrap_or(self.text_default);
        self.text_zoom = 0.;
    }

    /// How much larger than usual the tasks are drawn (boxes, text, deadlines):
    /// the settings' size only, never the open note's zoom.
    pub(super) fn task_scale(&self) -> f32 {
        self.text_default / NORMAL
    }

    fn set_text_size(&mut self, size: f32, window: &mut Window, cx: &mut Context<Self>) {
        let size = size.round().clamp(MIN, MAX);
        let Some(id) = self.selected.clone() else { return };
        if size == self.text_size {
            return;
        }
        self.text_size = size;
        // Back at the starting size: the note follows the settings again.
        let own = if size == self.text_default { String::new() } else { size.to_string() };
        let _ = self.store.set_meta(&Store::text_size_key(&id), &own);
        if self.compact {
            self.toast(format!("{} {size}", tr("Taille du texte :", "Text size:")));
        }
        self.text_resized(window, cx);
    }

    /// Pictures get their room in lines of the new height, and what is drawn
    /// over the text (placed from the previous frame's layout) is drawn again.
    fn text_resized(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refit_pending = true;
        cx.on_next_frame(window, |_, _, cx| cx.notify());
        cx.notify();
    }

    pub(super) fn step_text_size(&mut self, by: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.text_zoom = 0.;
        self.set_text_size(self.text_size + by, window, cx);
    }

    pub(super) fn reset_text_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.text_zoom = 0.;
        self.set_text_size(self.text_default, window, cx);
    }

    /// The keyboard: only with a note on screen (None: back to the start size).
    pub(super) fn zoom_key(&mut self, by: Option<f32>, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != super::View::Notes || self.selected.is_none() || (self.compact && !self.phone_note) {
            return;
        }
        match by {
            Some(by) => self.step_text_size(by, window, cx),
            None => self.reset_text_size(window, cx),
        }
    }

    /// Wheel and fingers: whole sizes only, the rest is kept for the next event.
    pub(super) fn zoom_text(&mut self, by: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.text_zoom += by;
        let whole = self.text_zoom.trunc();
        if whole != 0. {
            self.text_zoom -= whole;
            self.set_text_size(self.text_size + whole, window, cx);
        }
    }

    fn set_default_size(&mut self, size: f32, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.store.set_meta(META_DEFAULT, &size.round().clamp(MIN, MAX).to_string());
        self.load_text_size();
        self.text_resized(window, cx);
    }

    /// « A  16  A » at the top of a note; the number goes back to the start size.
    pub(super) fn text_size_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let own = self.text_size != self.text_default;
        div()
            .flex_none()
            .ml(px(6.))
            .flex()
            .items_center()
            .child(letter("taille-moins", 11., tr("Texte plus petit (Ctrl -)", "Smaller text (Ctrl -)")).on_click(cx.listener(|this, _, w, cx| this.step_text_size(-1., w, cx))))
            .child(
                div()
                    .id("taille-depart")
                    .min_w(px(22.))
                    .py(px(3.))
                    .flex()
                    .justify_center()
                    .rounded(radius(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(th().hover))
                    .when(own, |d| d.text_color(th().accent))
                    .tooltip(tip(tr("Revenir à la taille de départ (Ctrl 0)", "Back to the starting size (Ctrl 0)")))
                    .child(self.text_size.to_string())
                    .on_click(cx.listener(|this, _, w, cx| this.reset_text_size(w, cx))),
            )
            .child(letter("taille-plus", 16., tr("Texte plus gros (Ctrl +)", "Larger text (Ctrl +)")).on_click(cx.listener(|this, _, w, cx| this.step_text_size(1., w, cx))))
            .into_any_element()
    }

    /// The settings' part: the starting size, with a sample.
    pub(super) fn text_size_setting(&self, cx: &mut Context<Self>) -> AnyElement {
        let size = self.text_default;
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(super::button("taille-d-moins", "A−", false).on_click(cx.listener(move |this, _, w, cx| this.set_default_size(size - 1., w, cx))))
                    .child(div().min_w(px(28.)).flex().justify_center().text_color(th().text_strong).child(size.to_string()))
                    .child(super::button("taille-d-plus", "A+", false).on_click(cx.listener(move |this, _, w, cx| this.set_default_size(size + 1., w, cx))))
                    .when(size != NORMAL, |d| {
                        d.child(super::button("taille-d-normale", tr("Normale", "Normal"), false).on_click(cx.listener(|this, _, w, cx| this.set_default_size(NORMAL, w, cx))))
                    }),
            )
            .child(
                div()
                    .text_size(px(size))
                    .line_height(px(line(size)))
                    .text_color(th().text)
                    .child(tr("Acheter du pain, appeler Julie demain.", "Buy bread, call Julie tomorrow.")),
            )
            // And a task, as it will be drawn.
            .children(
                calepin::analysis::tasks(tr("- [ ] Appeler Julie", "- [ ] Call Julie"))
                    .first()
                    .map(|t| super::task_row("taille-exemple", t, self.task_scale())),
            )
            .into_any_element()
    }
}

/// How much a wheel turn zooms: one size a notch, or every 40 px on a touchpad.
pub(super) fn wheel_steps(delta: &ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Lines(l) => l.y.signum() * if l.y == 0. { 0. } else { 1. },
        ScrollDelta::Pixels(p) => p.y.to_f64() as f32 / 40.,
    }
}

pub(super) fn tip(text: &'static str) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView {
    move |window, cx| gpui_component::tooltip::Tooltip::new(text).build(window, cx)
}

fn letter(id: &'static str, size: f32, help: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius(6.))
        .cursor_pointer()
        .hover(|s| s.bg(th().hover))
        .text_size(px(size))
        .text_color(th().icon)
        .tooltip(tip(help))
        .child(SharedString::from("A"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(line(NORMAL), 25.);
        assert_eq!(parse(Some("22".into())), Some(22.));
        assert_eq!(parse(Some("900".into())), Some(MAX));
        assert_eq!(parse(Some("".into())), None);
        assert_eq!(parse(Some("NaN".into())), None);
        assert_eq!(parse(None), None);
    }

    #[test]
    fn wheel() {
        assert_eq!(wheel_steps(&ScrollDelta::Lines(gpui::point(0., 3.))), 1.);
        assert_eq!(wheel_steps(&ScrollDelta::Lines(gpui::point(0., -3.))), -1.);
        assert_eq!(wheel_steps(&ScrollDelta::Lines(gpui::point(1., 0.))), 0.);
        assert_eq!(wheel_steps(&ScrollDelta::Pixels(gpui::point(px(0.), px(20.)))), 0.5);
    }
}
