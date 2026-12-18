//! The assistant in Calepin: the ✨ button on a note with things to remember (the
//! very same button as Jasette's conversation-continuity one: smoked glass,
//! a shine band on top, a pop when it appears, a slow glow while unseen),
//! its list, and the « Échéances » tab gathering everything due.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, BoxShadow, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, hsla, linear_color_stop, linear_gradient,
    point, prelude::FluentBuilder, px,
};

use calepin::i18n::{is_english, tr, trs};
use calepin::remember::{self, DueItem, Origin};

use super::super::theme::{alpha, frame, icon, radius, shadow, th};
use super::{Calepin, ListTab, View};

/// Re-analysis waits for this much quiet after the last edit.
const AI_DELAY: Duration = Duration::from_secs(4);
/// « Plus tard »: the point comes back after this long (as in Jasette).
const LATER: Duration = Duration::from_secs(3 * 3600);

/// Jasette's pop: rises to 1.25, drops to 0.95, settles at 1.
fn pop_scale(t: f32) -> f32 {
    let smooth = |x: f32| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    if t < 0.45 {
        let x = t / 0.45;
        1.25 * (1. - (1. - x) * (1. - x))
    } else if t < 0.72 {
        1.25 + (0.95 - 1.25) * smooth((t - 0.45) / 0.27)
    } else {
        0.95 + (1. - 0.95) * smooth((t - 0.72) / 0.28)
    }
}

fn sparkles(size: f32, color: gpui::Hsla) -> gpui::Svg {
    icon("calepin-etincelles", size, color)
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "rendez_vous" => tr("📌 Rendez-vous :", "📌 Appointment:"),
        "a_retenir" => tr("💡 À retenir :", "💡 Keep in mind:"),
        "suivi" => tr("⏳ Suivi :", "⏳ Follow-up:"),
        _ => tr("✅ À faire :", "✅ To do:"),
    }
}

// A refresh may be a cache hit. Only results can make the button appear.
fn points_signature(note_id: &str, points: &[remember::Point]) -> Option<String> {
    if points.is_empty() {
        return None;
    }
    let texts: Vec<_> = points.iter().map(|p| p.text.as_str()).collect();
    Some(format!("{note_id}|{}", calepin::secrets::fingerprint(&texts.join("\n"))))
}

impl Calepin {
    pub(super) fn api_key(&self) -> Option<String> {
        self.store
            .meta("ia_api_key")
            .filter(|k| !k.trim().is_empty())
            .or_else(|| self.store.meta("claude_api_key").filter(|k| !k.trim().is_empty()))
    }

    /// One of `remember::SERVICES`, from the saved choice (else the key's prefix).
    pub(super) fn ia_service(&self) -> String {
        calepin::remember::service_of(self.store.meta("ia_service").as_deref(), self.api_key().as_deref()).to_string()
    }

    pub(super) fn assistant_name(&self) -> &'static str {
        calepin::remember::name_of(&self.ia_service())
    }

    /// The open note's points not done and not put off.
    fn visible_points(&self, note_id: &str) -> Vec<remember::Point> {
        let marks = self.store.point_marks().unwrap_or_default();
        let now = calepin::store::now_ms();
        self.points
            .get(note_id)
            .into_iter()
            .flatten()
            .filter(|p| match marks.get(&remember::point_key(note_id, &p.text)).map(String::as_str) {
                None => true,
                Some("fait") => false,
                Some(m) => m.strip_prefix("plus_tard:").and_then(|t| t.parse::<i64>().ok()).is_none_or(|t| t <= now),
            })
            .cloned()
            .collect()
    }

    /// After a save or on open: ask the assistant again once the note is quiet.
    pub(super) fn schedule_ai(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.api_key() else { return };
        let service = self.ia_service();
        let Some(id) = self.selected.clone() else { return };
        self.ai_seq += 1;
        let seq = self.ai_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AI_DELAY).await;
            let go = this.update(cx, |this, _| this.ai_seq == seq && !this.dirty && !this.ai_busy.contains(&id)).unwrap_or(false);
            if !go {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                this.ai_busy.insert(id.clone());
                cx.notify();
            });
            let note_id = id.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let store = calepin::store::Store::open_default()?;
                    let note = store.note(&note_id)?.ok_or_else(|| anyhow::anyhow!("note"))?;
                    remember::refresh_note(&store, &service, &key, &note)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.ai_busy.remove(&id);
                match result {
                    Ok(_) => {
                        this.ai_error = None;
                        this.points.insert(id.clone(), this.store.points_of(&id).unwrap_or_default());
                    }
                    Err(e) => this.ai_error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Analyses the most recent notes not analysed yet (from the Échéances tab).
    pub(super) fn analyse_recent(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.api_key() else { return };
        let service = self.ia_service();
        let ids: Vec<String> = self.notes.iter().take(30).map(|n| n.id.clone()).collect();
        self.ai_busy.insert("*".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let store = calepin::store::Store::open_default()?;
                    let mut n = 0;
                    for id in ids {
                        if let Some(note) = store.note(&id)?
                            && remember::refresh_note(&store, &service, &key, &note)?
                        {
                            n += 1;
                        }
                    }
                    anyhow::Ok(n)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.ai_busy.remove("*");
                match result {
                    Ok(n) => this.toast(trs(format!("{n} note(s) analysée(s)"), format!("{n} note(s) analysed"))),
                    Err(e) => this.ai_error = Some(e.to_string()),
                }
                this.reload(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn mark_point(&mut self, key: &str, state: Option<&str>, cx: &mut Context<Self>) {
        let state = state.map(|s| {
            if s == "plus_tard" {
                format!("plus_tard:{}", calepin::store::now_ms() + LATER.as_millis() as i64)
            } else {
                s.to_string()
            }
        });
        let _ = self.store.set_point_mark(key, state.as_deref());
        cx.notify();
    }

    // ------------------------------------------------------------ the ✨ button

    /// The button, floating at the top right of the note; None when the note
    /// has nothing to remember.
    pub(super) fn sparkle_button(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.selected.clone()?;
        let sig = points_signature(&id, &self.visible_points(&id))?;
        let busy = self.ai_busy.contains(&id);
        let new = !self.seen_points.contains(&sig) && !busy;
        let open = self.ai_open;
        let r = 16.;
        let mut button = div()
            .id("contexte-bouton")
            .relative()
            .size(px(46.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius(r))
            .cursor_pointer()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                window.blur(cx);
                this.ai_open = !this.ai_open;
                this.seen_points.insert(sig.clone());
                cx.notify();
            }))
            // Liquid glass without blur: a darker veil, a light rim, a soft shadow.
            .bg(if open { alpha(th().accent_fill, 0.6) } else { hsla(0., 0., 0.16, 0.72) })
            .border_1()
            .border_color(hsla(0., 0., 1., 0.35))
            .shadow(shadow(vec![BoxShadow {
                color: hsla(0., 0., 0., 0.35),
                offset: point(px(0.), px(4.)),
                blur_radius: px(14.),
                spread_radius: px(0.),
                inset: false,
            }], 3.))
            .hover(|s| s.bg(hsla(0., 0., 0.24, 0.78)))
            // The highlight: a band at the top, fading toward the middle.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(20.))
                    .rounded_t(radius(r))
                    .bg(linear_gradient(180., linear_color_stop(hsla(0., 0., 1., 0.28), 0.), linear_color_stop(hsla(0., 0., 1., 0.), 1.))),
            );
        let star = move |o: f32| div().flex().items_center().justify_center().opacity(o).child(sparkles(22., hsla(0., 0., 1., 1.)));
        button = if new {
            // Shines while not looked at: only the intensity changes.
            let rhythm = || Animation::new(Duration::from_millis(1600)).repeat();
            let wave = |t: f32| (t * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            button
                .child(div().absolute().top_0().left_0().size_full().rounded(radius(r)).with_animation("contexte-halo", rhythm(), move |d, t| {
                    let v = wave(t);
                    d.shadow(vec![BoxShadow {
                        color: hsla(0., 0., 1., 0.10 + 0.35 * v),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(6. + 12. * v),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                }))
                .child(star(1.).with_animation("contexte-brille", rhythm(), move |d, t| d.opacity(0.45 + 0.55 * wave(t))))
        } else if busy {
            button.child(star(1.).with_animation(
                "contexte-occupe",
                Animation::new(Duration::from_millis(900)).repeat(),
                |d, t| d.opacity(0.35 + 0.4 * ((t * std::f32::consts::TAU).sin() * 0.5 + 0.5)),
            ))
        } else {
            button.child(star(0.95))
        };
        // It pops in; the space is reserved.
        Some(
            div()
                .size(px(46.))
                .flex()
                .items_center()
                .justify_center()
                .child(button.with_animation(SharedString::from(format!("pop-{id}")), Animation::new(Duration::from_millis(420)), |d, t| {
                    d.size(px(46. * pop_scale(t)))
                }))
                .into_any_element(),
        )
    }

    /// The list under the ✨ button, once opened.
    pub(super) fn sparkle_box(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.ai_open {
            return None;
        }
        let id = self.selected.clone()?;
        let points = self.visible_points(&id);
        let today = chrono::Local::now().date_naive();
        let now = chrono::Local::now().naive_local();
        let mut boxed = div().flex().flex_col().gap(px(6.)).child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(sparkles(14., th().accent))
                .child(div().flex_1().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(th().accent).child(tr("À retenir", "Worth remembering")))
                .child(
                    div()
                        .id("contexte-fermer")
                        .cursor_pointer()
                        .rounded(radius(6.))
                        .hover(|s| s.bg(th().hover))
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("x", 18., th().text_pale))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.ai_open = false;
                            cx.notify();
                        })),
                ),
        );
        if points.is_empty() {
            boxed = boxed.child(div().text_size(px(13.)).text_color(th().text_pale).child(tr("Analyse en cours…", "Analysing…")));
        }
        let action = |id_el: String, ic: &'static str, help: &'static str| {
            div()
                .id(SharedString::from(id_el))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .py(px(3.))
                .rounded(radius(999.))
                .cursor_pointer()
                .hover(|s| s.bg(th().hover))
                .child(icon(ic, 15., th().text_pale))
                .child(div().text_size(px(12.)).text_color(th().text_pale).child(help))
        };
        for (i, p) in points.iter().enumerate() {
            let chip = (!p.due.is_empty()).then(|| due_chip(&p.due, today, now, 1.)).flatten();
            let (k1, k2) = (remember::point_key(&id, &p.text), remember::point_key(&id, &p.text));
            boxed = boxed.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .px(px(6.))
                            .py(px(3.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .text_color(th().text_strong)
                                    .child(format!("{} {}", kind_label(&p.kind), p.text)),
                            )
                            .children(chip),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(px(2.))
                            .child(action(format!("contexte-fait-{i}"), "check", tr("Fait", "Done")).on_click(cx.listener(
                                move |this, _, _, cx| this.mark_point(&k1, Some("fait"), cx),
                            )))
                            .child(action(format!("contexte-tard-{i}"), "clock", tr("Plus tard", "Later")).on_click(cx.listener(
                                move |this, _, _, cx| this.mark_point(&k2, Some("plus_tard"), cx),
                            ))),
                    ),
            );
        }
        Some(
            div()
                .id("contexte-boite")
                .occlude()
                .w(px(460.))
                .max_h(px(420.))
                .overflow_y_scroll()
                .px(px(12.))
                .py(px(10.))
                .rounded(radius(14.))
                .bg(th().menu)
                .border_1()
                .border_color(th().rule)
                .shadow(shadow(vec![BoxShadow {
                    color: hsla(0., 0., 0., 0.45),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                    inset: false,
                }], 6.))
                .child(boxed)
                .into_any_element(),
        )
    }

    // ------------------------------------------------------------ « Échéances »

    pub(super) fn render_due(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let today = chrono::Local::now().date_naive();
        let now = chrono::Local::now().naive_local();
        let items = remember::due_items(&self.store, &self.notes, today);
        let week_end = today + chrono::Duration::days(7);
        let bucket = |it: &DueItem| -> usize {
            if it.done {
                return 6;
            }
            match it.due.as_deref().and_then(remember::parse_due) {
                None => 5,
                Some(_) if remember::is_overdue(it.due.as_deref().unwrap_or(""), now) => 0,
                Some((d, _)) if d == today => 1,
                Some((d, _)) if d == today.succ_opt().unwrap_or(today) => 2,
                Some((d, _)) if d <= week_end => 3,
                Some(_) => 4,
            }
        };
        let titles = [
            (tr("En retard", "Overdue"), th().danger),
            (tr("Aujourd'hui", "Today"), th().warn),
            (tr("Demain", "Tomorrow"), th().accent),
            (tr("Cette semaine", "This week"), th().accent),
            (tr("Plus tard", "Later"), th().text_pale),
            (tr("Sans date", "No date"), th().text_pale),
            (tr("Fait", "Done"), th().success),
        ];
        let mut groups: Vec<Vec<DueItem>> = vec![Vec::new(); 7];
        for it in items {
            groups[bucket(&it)].push(it);
        }
        let mut col = div().id("echeances").flex().flex_col().flex_1().min_h(px(0.)).overflow_y_scroll().px(px(14.)).pb(px(super::UNDER_BAR)).gap(px(2.));
        let mut row_ix = 0usize;
        for (g, list) in groups.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let (title, color) = titles[g];
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(title.to_uppercase())
                    .child(div().text_color(th().text_pale).child(list.len().to_string())),
            );
            for it in list.iter().take(if g == 6 { 30 } else { 500 }) {
                col = col.child(self.due_row(row_ix, it, today, now, cx));
                row_ix += 1;
            }
        }
        if row_ix == 0 {
            col = col.child(div().p(px(16.)).text_size(px(13.)).text_color(th().text_pale).child(tr(
                "Rien d'échu. Les tâches - [ ] avec une date (« demain », « vendredi 17 h », « 15 déc ») apparaissent ici.",
                "Nothing due. Tasks - [ ] with a date (“tomorrow”, “friday 5pm”, “Dec 15”) show up here.",
            )));
        }
        let busy_all = self.ai_busy.contains("*");
        let has_key = self.api_key().is_some();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .when(has_key, |d| {
                d.child(
                    div().px(px(14.)).pb(px(6.)).child(
                        div()
                            .id("analyser-tout")
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(radius(8.))
                            .cursor_pointer()
                            .bg(th().surface).shadow(frame(false))
                            .hover(|s| s.bg(th().hover))
                            .text_size(px(12.))
                            .text_color(th().text)
                            .child(sparkles(13., th().accent))
                            .child(if busy_all {
                                let name = self.assistant_name();
                                trs(format!("{name} lit tes notes…"), format!("{name} is reading your notes…"))
                            } else {
                                tr("Chercher les échéances dans mes notes récentes", "Find deadlines in my recent notes").to_string()
                            })
                            .when(!busy_all, |d| d.on_click(cx.listener(|this, _, _, cx| this.analyse_recent(cx)))),
                    ),
                )
            })
            .child(col)
            .into_any_element()
    }

    fn due_row(&mut self, ix: usize, it: &DueItem, today: chrono::NaiveDate, now: chrono::NaiveDateTime, cx: &mut Context<Self>) -> AnyElement {
        let k = self.task_scale();
        let chip = it.due.as_deref().and_then(|d| due_chip(d, today, now, k));
        let from_claude = matches!(it.origin, Origin::Point { .. });
        let (note_id, origin, done) = (it.note_id.clone(), it.origin.clone(), it.done);
        let open_id = it.note_id.clone();
        let sliding = super::swipe::on();
        let check = move |this: &mut Self, window: &mut gpui::Window, cx: &mut Context<Self>| match &origin {
            Origin::Task { line } => this.toggle_task(&note_id, *line, window, cx),
            Origin::Point { key, .. } => this.mark_point(key, if done { None } else { Some("fait") }, cx),
        };
        let check = std::rc::Rc::new(check);
        let slide = check.clone();
        let row = div()
            .id(("echeance", ix))
            .flex()
            .items_start()
            .gap(px(10.))
            .px(px(8.))
            .py(px(6.))
            .rounded(radius(8.))
            .cursor_pointer()
            .hover(|s| s.bg(th().hover))
            .child(
                div()
                    .id(("echeance-case", ix))
                    .flex_none()
                    .h(px(super::TASK_LINE * k))
                    .pt(px(k))
                    .flex()
                    .items_center()
                    .child(super::swipe::task_mark(done, k))
                    .when(!sliding, |d| {
                        d.on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            check(this, window, cx);
                        }))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(6.))
                            .when(from_claude, |d| d.child(super::first_line(k).child(sparkles(12. * k, th().accent))))
                            .child(
                                // Long tasks wrap, aligned under their first line.
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(px(14. * k))
                                    .line_height(px(super::TASK_LINE * k))
                                    .text_color(if done { th().text_pale } else { th().text_strong })
                                    .when(done, |d| d.line_through())
                                    .child(it.text.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .children(chip)
                            .child(div().text_size(px(11. * k)).text_color(th().text_pale).child(it.note_title.clone())),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.list_tab = ListTab::Due;
                this.open(&open_id, window, cx);
                this.view = View::Notes;
            }));
        if !sliding {
            return row.into_any_element();
        }
        // Sorted by date here: no bottom to send a task to.
        self.slide_row(format!("echeance-{ix}"), done, false, row, std::rc::Rc::new(move |this, _, window, cx| slide(this, window, cx)), cx)
    }
}

/// Jasette's deadline chip: accent, a softer red once past; `k` times the usual size.
pub(super) fn due_chip(due: &str, today: chrono::NaiveDate, now: chrono::NaiveDateTime, k: f32) -> Option<AnyElement> {
    let text = remember::due_label(due, today, is_english())?;
    let color = if remember::is_overdue(due, now) { hsla(0., 0.93, 0.71, 1.) } else { th().accent };
    Some(
        div()
            .flex()
            .child(
                div()
                    .px(px(8.))
                    .py(px(1.))
                    .rounded(radius(999.))
                    .bg(alpha(color, 0.12))
                    .border_1()
                    .border_color(alpha(color, 0.35))
                    .text_size(px(12. * k))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(text),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assistant_button_requires_visible_results() {
        assert!(points_signature("note", &[]).is_none());
        let points = [remember::Point {
            text: "Rappeler demain".into(),
            due: String::new(),
            kind: "suivi".into(),
        }];
        let signature = points_signature("note", &points).unwrap();
        assert_eq!(points_signature("note", &points).unwrap(), signature);
        assert_ne!(points_signature("autre", &points).unwrap(), signature);
    }
}
