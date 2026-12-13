//! « Corbeille »: deleted notes, to restore or delete for good, and a
//! button to empty it. Every final delete asks first.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use calepin::i18n::{tr, trs};

use super::super::theme::{frame, icon, radius, th};
use super::{Calepin, button, local};

impl Calepin {
    pub(super) fn render_trash(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let notes = self.store.trash().unwrap_or_default();
        let n = notes.len();
        let confirm_all = self.confirm_empty;
        let mut col = div().id("corbeille").flex().flex_col().flex_1().min_h(px(0.)).overflow_y_scroll().px(px(28.)).pb(px(super::UNDER_BAR)).gap(px(8.));
        for (ix, note) in notes.iter().enumerate() {
            let (id_r, id_p, id_c) = (note.id.clone(), note.id.clone(), note.id.clone());
            let asking = self.confirm_purge.as_deref() == Some(note.id.as_str());
            let preview: String = note.body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .p(px(14.))
                    .rounded(radius(10.))
                    .bg(th().surface).shadow(frame(false))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(th().text_strong).child(note.display_title()))
                            .child(div().text_size(px(13.)).text_color(th().text_pale).truncate().child(preview))
                            .child(div().text_size(px(11.)).text_color(th().text_pale).child(trs(
                                format!("supprimée {}", local(note.modified).format("%Y-%m-%d %H:%M")),
                                format!("deleted {}", local(note.modified).format("%Y-%m-%d %H:%M")),
                            ))),
                    )
                    .when(!asking, |d| {
                        d.child(button(("restaurer", ix), tr("Restaurer", "Restore"), true).on_click(cx.listener(move |this, _, _, cx| {
                            let _ = this.store.restore_note(&id_r);
                            this.reload(cx);
                            this.kick_sync();
                            this.toast(tr("Note restaurée", "Note restored"));
                            cx.notify();
                        })))
                        .child(
                            div()
                                .id(("purger", ix))
                                .p(px(7.))
                                .rounded(radius(8.))
                                .cursor_pointer()
                                .hover(|s| s.bg(th().hover))
                                .child(icon("trash-2", 16., th().danger))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.confirm_purge = Some(id_p.clone());
                                    cx.notify();
                                })),
                        )
                    })
                    .when(asking, |d| {
                        d.child(div().text_size(px(13.)).text_color(th().danger).child(tr("Supprimer pour toujours?", "Delete forever?")))
                            .child(button(("purger-oui", ix), tr("Supprimer", "Delete"), false).text_color(th().danger).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let _ = this.store.purge_note(&id_c);
                                    this.confirm_purge = None;
                                    this.reload(cx);
                                    this.kick_sync();
                                    cx.notify();
                                },
                            )))
                            .child(button(("purger-non", ix), tr("Annuler", "Cancel"), false).on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_purge = None;
                                cx.notify();
                            })))
                    }),
            );
        }
        if n == 0 {
            col = col.child(
                div()
                    .pt(px(60.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .child(icon("trash", 40., th().text_pale))
                    .child(div().text_color(th().text_pale).child(tr("La corbeille est vide.", "The trash is empty."))),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(28.))
                    .pt(px(22.))
                    .pb(px(14.))
                    .child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child(tr("Corbeille", "Trash")))
                    .child(div().text_size(px(13.)).text_color(th().text_pale).child(trs(format!("{n} note(s)"), format!("{n} note(s)"))))
                    .child(div().flex_1())
                    .when(n > 0 && !confirm_all, |d| {
                        d.child(button("vider", tr("Vider la corbeille", "Empty trash"), false).on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_empty = true;
                            cx.notify();
                        })))
                    })
                    .when(n > 0 && confirm_all, |d| {
                        d.child(div().text_size(px(13.)).text_color(th().danger).child(trs(
                            format!("Supprimer {n} note(s) pour toujours?"),
                            format!("Delete {n} note(s) forever?"),
                        )))
                        .child(button("vider-oui", tr("Vider", "Empty"), false).text_color(th().danger).on_click(cx.listener(|this, _, _, cx| {
                            let k = this.store.empty_trash().unwrap_or(0);
                            this.confirm_empty = false;
                            this.reload(cx);
                            this.kick_sync();
                            this.toast(trs(format!("{k} note(s) supprimée(s)"), format!("{k} note(s) deleted")));
                            cx.notify();
                        })))
                        .child(button("vider-non", tr("Annuler", "Cancel"), false).on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_empty = false;
                            cx.notify();
                        })))
                    }),
            )
            .child(col)
            .into_any_element()
    }
}
