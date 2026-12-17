//! « Boucles ouvertes »: what the notes promise, await or ask in their free
//! text (not checkboxes), still unsettled. A loop closes with a ✓ at the end
//! of its line (so it syncs like any edit); a later note that names the same
//! person and the same things is offered as its answer.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use calepin::analysis::{self, LoopKind, OpenLoop};
use calepin::i18n::{tr, trs};

use super::super::theme::{frame, icon, radius, th};
use super::{Calepin, button, local};

/// « Récentes »: loops in notes changed in the last 45 days.
pub(super) const RECENT_DAYS: i64 = 45;

/// One open loop, with its note and maybe a note that answers it.
#[derive(Clone)]
pub(super) struct LoopItem {
    pub note_id: String,
    pub title: String,
    pub modified: i64,
    pub lp: OpenLoop,
    /// (id, title) of a later note that seems to settle it.
    pub answer: Option<(String, String)>,
}

/// Every open loop of the notes, newest note first; answers are looked for
/// (in notes changed since) only for the recent ones.
pub(super) fn collect(notes: &[calepin::store::Note]) -> Vec<LoopItem> {
    let now = chrono::Utc::now().timestamp_millis();
    let recent = now - RECENT_DAYS * 86_400_000;
    let mut out: Vec<LoopItem> = Vec::new();
    for n in notes {
        for lp in analysis::open_loops(&n.body) {
            let answer = (n.modified >= recent)
                .then(|| {
                    notes
                        .iter()
                        .filter(|o| o.id != n.id && o.modified > n.created && o.modified >= recent)
                        .find(|o| analysis::answers_loop(&lp, &format!("{}\n{}", o.title, o.body)))
                        .map(|o| (o.id.clone(), o.display_title()))
                })
                .flatten();
            out.push(LoopItem { note_id: n.id.clone(), title: n.display_title(), modified: n.modified, lp, answer });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.lp.line.cmp(&b.lp.line)));
    out
}

/// How many recent loops are open (the rail's count).
pub(super) fn recent_count(items: &[LoopItem]) -> usize {
    let recent = chrono::Utc::now().timestamp_millis() - RECENT_DAYS * 86_400_000;
    items.iter().filter(|i| i.modified >= recent).count()
}

impl Calepin {
    /// Closes a loop: « ✓ » at the end of its line, in the open editor or the store.
    pub(super) fn close_loop(&mut self, note_id: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_deref() == Some(note_id) {
            let body = self.editor_body(cx);
            if !self.replace_body(analysis::close_loop(&body, line), window, cx) { return; }
        } else if let Some(mut n) = self.store.note(note_id).ok().flatten() {
            n.body = analysis::close_loop(&n.body, line);
            if !self.persist(&mut n, cx) { return; }
            self.kick_sync();
        }
        self.reload(cx);
        self.toast(tr("Boucle fermée", "Loop closed"));
        cx.notify();
    }

    pub(super) fn render_loops(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let all = self.loops_all;
        let recent = chrono::Utc::now().timestamp_millis() - RECENT_DAYS * 86_400_000;
        let items: Vec<LoopItem> = self.loops.iter().filter(|i| all || i.modified >= recent).cloned().collect();
        let compact = self.compact;
        let mut col = div().id("boucles").flex().flex_col().flex_1().min_h(px(0.)).overflow_y_scroll().gap(px(8.)).pb(px(super::UNDER_BAR));
        if items.is_empty() {
            col = col.child(div().text_color(th().text_pale).child(if all {
                tr("Aucune boucle ouverte. Tout est réglé!", "No open loops. All settled!")
            } else {
                tr("Aucune boucle ouverte ces 45 derniers jours.", "No open loops in the last 45 days.")
            }));
        }
        for (ix, it) in items.into_iter().enumerate() {
            let (kind_icon, kind_label) = match it.lp.kind {
                LoopKind::Promise => ("redo", tr("Promis", "Promised")),
                LoopKind::Waiting => ("hourglass", tr("En attente", "Waiting")),
                LoopKind::Question => ("message-circle-question-mark", tr("Question", "Question")),
            };
            let mut meta = vec![kind_label.to_string()];
            if let Some(p) = &it.lp.person {
                meta.push(p.clone());
            }
            meta.push(it.title.clone());
            meta.push(local(it.modified).format("%Y-%m-%d").to_string());
            let (open_id, close_id, ans_close_id) = (it.note_id.clone(), it.note_id.clone(), it.note_id.clone());
            let line = it.lp.line;
            let mut text_col = div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(px(15.)).text_color(th().text_strong).child(it.lp.text.clone()))
                .child(div().text_size(px(12.)).text_color(th().text_pale).truncate().child(meta.join(" · ")));
            if let Some((aid, atitle)) = it.answer.clone() {
                text_col = text_col.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .pt(px(4.))
                        .child(
                            div()
                                .id(("reponse", ix))
                                .text_size(px(13.))
                                .text_color(th().accent)
                                .cursor_pointer()
                                .child(trs(format!("Peut-être réglé dans « {atitle} »"), format!("Maybe settled in “{atitle}”")))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.view = super::View::Notes;
                                    this.open(&aid, window, cx);
                                })),
                        )
                        .child(button(("reponse-oui", ix), tr("Oui, fermer", "Yes, close it"), true).on_click(cx.listener(move |this, _, window, cx| {
                            this.close_loop(&ans_close_id, line, window, cx)
                        }))),
                );
            }
            col = col.child(
                div()
                    .id(("boucle", ix))
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .p(px(12.))
                    .rounded(radius(10.))
                    .bg(th().surface).shadow(frame(false))
                    .cursor_pointer()
                    .hover(|d| d.bg(th().hover))
                    .child(div().pt(px(2.)).child(icon(kind_icon, 16., th().tag)))
                    .child(text_col)
                    .child(
                        div()
                            .id(("fermer-boucle", ix))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(radius(8.))
                            .text_size(px(13.))
                            .text_color(th().text)
                            .bg(th().rail)
                            .hover(|d| d.bg(th().selected))
                            .child(icon("check", 14., th().success))
                            .child(tr("Réglé", "Settled"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close_loop(&close_id, line, window, cx)
                            })),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.view = super::View::Notes;
                        this.open(&open_id, window, cx);
                    })),
            );
        }
        let tab = |id: &'static str, label: &'static str, me: bool| {
            div()
                .id(id)
                .px(px(12.))
                .py(px(5.))
                .rounded(radius(8.))
                .cursor_pointer()
                .text_size(px(13.))
                .bg(if me { th().selected } else { th().surface })
                .when(!me, |d| d.shadow(frame(false)))
                .text_color(if me { th().text_strong } else { th().text })
                .child(label)
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .px(px(if compact { 14. } else { 32. }))
            .pt(px(if compact { 14. } else { 22. }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .when(!compact, |d| {
                        d.child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child(tr("Boucles ouvertes", "Open loops")))
                    })
                    .child(div().flex_1())
                    .child(tab("b-recentes", tr("Récentes", "Recent"), !all).on_click(cx.listener(|this, _, _, cx| {
                        this.loops_all = false;
                        cx.notify();
                    })))
                    .child(tab("b-toutes", tr("Toutes", "All"), all).on_click(cx.listener(|this, _, _, cx| {
                        this.loops_all = true;
                        cx.notify();
                    }))),
            )
            .child(div().text_size(px(13.)).text_color(th().text_pale).child(SharedString::from(tr(
                "Ce que tes notes promettent, attendent ou demandent, pas encore réglé. « Réglé » ajoute ✓ au bout de la ligne.",
                "What your notes promise, wait for or ask, not settled yet. « Settled » adds ✓ at the end of the line.",
            ))))
            .child(col)
            .into_any_element()
    }
}
