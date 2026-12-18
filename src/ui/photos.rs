//! « Photos »: every picture of every note, newest first, grouped by day
//! like Google Photos; a viewer with its note, scribbling and its words.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, hsla, img, prelude::FluentBuilder, px,
};
use gpui_component::input::Input;

use calepin::i18n::{tr, trs};
use calepin::store::ImageInfo;

use super::super::theme::{frame, icon, radius, round, th};
use super::{Calepin, View, day_label, field, local};

/// Thumbnail row height.
const ROW_H: f32 = 190.;

impl Calepin {
    /// Live photos (their note not in the trash), newest first, filtered by
    /// the search: words, note title, note text.
    fn photos(&self, cx: &gpui::App) -> Vec<(ImageInfo, String)> {
        let q = self.photo_search.read(cx).value().trim().trim_start_matches('#').to_lowercase();
        let mut v: Vec<(ImageInfo, String)> = self
            .images
            .values()
            .flatten()
            .filter_map(|i| {
                let n = self.notes.iter().find(|n| n.id == i.note_id)?;
                let hit = q.is_empty()
                    || i.words.iter().any(|w| w.contains(&q))
                    || n.title.to_lowercase().contains(&q)
                    || n.body.to_lowercase().contains(&q);
                hit.then(|| (i.clone(), n.display_title()))
            })
            .collect();
        v.sort_by_key(|(i, _)| std::cmp::Reverse(i.created));
        v
    }

    pub(super) fn open_photo(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.photo_open = Some(id.to_string());
        self.photo_word_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn add_photo_word(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.photo_open.clone() else { return };
        let raw = self.photo_word_input.read(cx).value().to_string();
        let Ok(Some(info)) = self.store.image(&id) else { return };
        let mut words = info.words.clone();
        words.extend(raw.split([',', ' ']).map(str::to_string));
        if self.store.set_image_words(&id, &words).is_ok() {
            self.photo_word_input.update(cx, |s, cx| s.set_value("", window, cx));
            self.reload(cx);
            self.kick_sync();
        }
        cx.notify();
    }

    /// ✨ on a photo: the assistant looks at it and adds search words.
    pub(super) fn analyse_photo(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(key) = self.api_key() else {
            self.toast(tr("Ajoute ta clé API dans Réglages", "Add your API key in Settings"));
            cx.notify();
            return;
        };
        let service = self.ia_service();
        let name = self.assistant_name();
        let busy = format!("photo:{id}");
        if !self.ai_busy.insert(busy.clone()) {
            return;
        }
        let (id, path) = (id.to_string(), self.store.image_original_path(id));
        let title = self.store.image(&id).ok().flatten().and_then(|i| self.notes.iter().chain(&self.archived).find(|n| n.id == i.note_id).map(|n| n.display_title())).unwrap_or_default();
        let lang = if calepin::i18n::is_english() { "en" } else { "fr" };
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { calepin::remember::describe_image(&service, &key, &std::fs::read(path)?, &title, lang) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.ai_busy.remove(&busy);
                match result {
                    Ok(new) if !new.is_empty() => {
                        if let Ok(Some(info)) = this.store.image(&id) {
                            let mut words = info.words.clone();
                            words.extend(new);
                            let _ = this.store.set_image_words(&id, &words);
                            this.reload(cx);
                            this.kick_sync();
                        }
                    }
                    Ok(_) => this.toast(trs(format!("{name} n'a rien trouvé à dire"), format!("{name} found nothing to add"))),
                    Err(e) => this.toast(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_photo_word(&mut self, id: &str, word: &str, cx: &mut Context<Self>) {
        let Ok(Some(info)) = self.store.image(id) else { return };
        let words: Vec<String> = info.words.into_iter().filter(|w| w != word).collect();
        let _ = self.store.set_image_words(id, &words);
        self.reload(cx);
        self.kick_sync();
        cx.notify();
    }

    pub(super) fn render_photos(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let photos = self.photos(cx);
        let mut col = div().id("photos").flex().flex_col().flex_1().min_h(px(0.)).overflow_y_scroll().px(px(28.)).pb(px(super::UNDER_BAR)).gap(px(6.));
        let mut day: Option<chrono::NaiveDate> = None;
        let mut row = div().flex().flex_wrap().gap(px(4.));
        let mut row_has = false;
        for (ix, (info, title)) in photos.iter().enumerate() {
            let d = local(info.created).date_naive();
            if day != Some(d) {
                if row_has {
                    col = col.child(row);
                    row = div().flex().flex_wrap().gap(px(4.));
                    row_has = false;
                }
                day = Some(d);
                col = col.child(
                    div().pt(px(18.)).pb(px(6.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(th().text_strong).child(day_label(d)),
                );
            }
            let Some(handle) = self.image_handle(info) else { continue };
            let (w, h) = self.img_dims.get(&info.id).copied().or_else(|| image::image_dimensions(self.store.image_path(&info.id)).ok()).unwrap_or((4, 3));
            self.img_dims.insert(info.id.clone(), (w, h));
            let tw = (ROW_H * w as f32 / h.max(1) as f32).clamp(110., 420.);
            let id = info.id.clone();
            let title = title.clone();
            let words = info.words.clone();
            row = row.child(
                div()
                    .id(("vignette", ix))
                    .relative()
                    .w(px(tw))
                    .h(px(ROW_H))
                    .overflow_hidden()
                    .rounded(radius(6.))
                    .bg(th().surface).shadow(frame(false))
                    .cursor_pointer()
                    .group("vignette")
                    .child(img(handle).size_full().object_fit(ObjectFit::Cover))
                    // Its note (and words) on hover.
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .px(px(8.))
                            .py(px(6.))
                            .bg(hsla(0., 0., 0., 0.6))
                            .invisible()
                            .group_hover("vignette", |s| s.visible())
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(th().text_strong).truncate().child(title))
                            .when(!words.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(th().tag)
                                        .truncate()
                                        .child(words.iter().map(|w| format!("#{w}")).collect::<Vec<_>>().join(" ")),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| this.open_photo(&id, window, cx))),
            );
            row_has = true;
        }
        if row_has {
            col = col.child(row);
        }
        if photos.is_empty() {
            col = col.child(div().pt(px(30.)).text_color(th().text_pale).child(tr(
                "Aucune photo. Colle une capture d'écran dans une note (Ctrl+V).",
                "No photos. Paste a screenshot into a note (Ctrl+V).",
            )));
        }
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .px(px(28.))
                    .pt(px(22.))
                    .pb(px(6.))
                    .child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child(tr("Photos", "Photos")))
                    .child(div().text_size(px(13.)).text_color(th().text_pale).child(trs(
                        format!("{} photo(s)", photos.len()),
                        format!("{} photo(s)", photos.len()),
                    )))
                    .child(div().flex_1())
                    .child(
                        field()
                            .w(px(280.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon("search", 14., th().text_pale))
                            .child(div().flex_1().child(Input::new(&self.photo_search).appearance(false))),
                    ),
            )
            .child(col)
            .into_any_element()
    }

    /// The photo viewer, over the whole main area.
    pub(super) fn render_photo_viewer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.photo_open.clone()?;
        let info = self.store.image(&id).ok().flatten()?;
        let handle = self.image_handle(&info)?;
        let note = self.notes.iter().chain(&self.archived).find(|n| n.id == info.note_id).cloned();
        let when = local(info.created).format("%Y-%m-%d %H:%M").to_string();
        let (note_id, id_g, id_ai) = (info.note_id.clone(), id.clone(), id.clone());
        let busy = self.ai_busy.contains(&format!("photo:{id}"));
        let mut words = div().flex().flex_wrap().gap(px(6.));
        for (k, w) in info.words.iter().enumerate() {
            let (id2, w2) = (id.clone(), w.clone());
            words = words.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .pl(px(9.))
                    .pr(px(4.))
                    .py(px(2.))
                    .rounded(radius(999.))
                    .bg(th().selected)
                    .text_size(px(13.))
                    .text_color(th().tag)
                    .child(format!("#{w}"))
                    .child(
                        div()
                            .id(("mot-x", k))
                            .cursor_pointer()
                            .rounded(round())
                            .hover(|s| s.bg(th().hover))
                            .child(icon("x", 12., th().text_pale))
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_photo_word(&id2, &w2, cx))),
                    ),
            );
        }
        let panel = div()
            .w(px(300.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(18.))
            .bg(th().list)
            .shadow(super::super::theme::pane_rule())
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(div().flex_1().text_size(px(12.)).text_color(th().text_pale).child(when))
                    .child(
                        div()
                            .id("photo-fermer")
                            .p(px(5.))
                            .rounded(radius(6.))
                            .cursor_pointer()
                            .hover(|s| s.bg(th().hover))
                            .child(icon("x", 18., th().text_pale))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.photo_open = None;
                                cx.notify();
                            })),
                    ),
            )
            .when_some(note, |d, n| {
                d.child(
                    div()
                        .id("photo-note")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .p(px(10.))
                        .rounded(radius(8.))
                        .cursor_pointer()
                        .bg(th().surface).shadow(frame(false))
                        .hover(|s| s.bg(th().hover))
                        .child(icon("notebook", 15., th().accent))
                        .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(14.)).text_color(th().text_strong).child(n.display_title()))
                        .child(icon("arrow-right", 14., th().text_pale))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.photo_open = None;
                            this.open(&note_id, window, cx);
                            this.view = View::Notes;
                        })),
                )
            })
            .child(
                div()
                    .id("photo-gribouiller")
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .p(px(10.))
                    .rounded(radius(8.))
                    .cursor_pointer()
                    .bg(th().surface).shadow(frame(false))
                    .hover(|s| s.bg(th().hover))
                    .child(icon("pencil", 15., th().text))
                    .child(div().text_size(px(14.)).child(tr("Gribouiller dessus", "Scribble on it")))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_scribble(&id_g, cx))),
            )
            .child(
                div()
                    .pt(px(6.))
                    .flex()
                    .items_center()
                    .child(div().flex_1().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(th().text_pale).child(tr(
                        "MOTS POUR LA RETROUVER",
                        "WORDS TO FIND IT",
                    )))
                    .child(ai_chip("photo-ia", busy, self.assistant_name(), cx.listener(move |this, _, _, cx| this.analyse_photo(&id_ai, cx)))),
            )
            .child(words)
            .child(field().child(Input::new(&self.photo_word_input).appearance(false)))
            .child(div().text_size(px(12.)).text_color(th().text_pale).child(tr(
                "Entrée pour ajouter. Ces mots se cherchent dans Photos.",
                "Enter to add. Search Photos for these words.",
            )));
        Some(
            div()
                .id("visionneuse")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .bg(hsla(0., 0., 0., 0.94))
                .child(div().flex_1().min_w(px(0.)).h_full().p(px(24.)).child(img(handle).size_full().object_fit(ObjectFit::Contain)))
                .child(panel)
                .into_any_element(),
        )
    }
}

/// The small ✨ that asks the assistant for words; it pulses while it looks.
pub(super) fn ai_chip(
    id: impl Into<gpui::ElementId>,
    busy: bool,
    name: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    use gpui::{Animation, AnimationExt};
    let star = icon("calepin-etincelles", 13., th().text_strong);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.))
        .px(px(9.))
        .py(px(3.))
        .rounded(radius(999.))
        .cursor_pointer()
        .bg(hsla(0., 0., 0.16, 0.85))
        .border_1()
        .border_color(hsla(0., 0., 1., 0.3))
        .hover(|s| s.bg(hsla(0., 0., 0.26, 0.9)))
        .child(if busy {
            div()
                .child(star)
                .with_animation("photo-ia-anim", Animation::new(std::time::Duration::from_millis(900)).repeat(), |d, t| {
                    d.opacity(0.35 + 0.65 * ((t * std::f32::consts::TAU).sin() * 0.5 + 0.5))
                })
                .into_any_element()
        } else {
            star.into_any_element()
        })
        .child(div().text_size(px(12.)).text_color(th().text_strong).child(if busy {
            trs(format!("{name} regarde…"), format!("{name} is looking…"))
        } else {
            trs(format!("Mots par {name}"), format!("Words by {name}"))
        }))
        .when(!busy, |d| d.on_click(on_click))
}
