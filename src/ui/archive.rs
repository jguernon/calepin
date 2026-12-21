//! Note actions shared by the window title bar and the compact editor.
use super::*;
use calepin::{
    archive::{DAY, suggest},
    store::now_ms,
};

impl Calepin {
    fn action_icon(
        id: &'static str,
        name: &'static str,
        help: &'static str,
        active: bool,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex_none()
            .p(px(6.))
            .rounded(radius(6.))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .hover(|s| s.bg(th().hover))
            .tooltip(zoom::tip(help))
            .when(active, |d| d.bg(th().selected))
            .child(icon(
                name,
                16.,
                if active { th().accent } else { th().icon },
            ))
    }

    pub(super) fn actions_toggle(&self, cx: &mut Context<Self>) -> AnyElement {
        Self::action_icon(
            "note-menu",
            "ellipsis",
            tr("Actions de la note", "Note actions"),
            self.more_tools,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.more_tools = !this.more_tools;
            this.archive_menu = false;
            this.confirm_delete = false;
            cx.notify();
        }))
        .into_any_element()
    }

    pub(super) fn note_tools(&self, manual: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(note) = self.current() else {
            return div().into_any_element();
        };
        let tool = Self::action_icon;
        let toggle = self.actions_toggle(cx);
        // Keep the toggle at the same right edge and the editor at the same height.
        if !manual && (self.compact || !self.more_tools) {
            let total = self.suggested_total(note);
            let bullets = self.suggested_bullets(note);
            let mut row = div().flex().items_center().gap(px(4.)).mr(px(12.));
            if let Some(list) = total {
                row = row.child(
                    tool(
                        "auto-total",
                        "sigma",
                        tr("Ajouter le total", "Add the total"),
                        false,
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.add_total(list, window, cx)),
                    ),
                );
            } else if let Some(run) = bullets {
                row = row.child(
                    tool(
                        "auto-list",
                        "list-checks",
                        tr("Transformer en tâches", "Make tasks"),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.convert_bullets(run.clone(), window, cx)
                    })),
                );
            }
            if self.split_shown(&note.id) {
                row = row.child(
                    tool(
                        "auto-split",
                        "scissors",
                        tr("Séparer en notes", "Split into notes"),
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.split_current(window, cx))),
                );
            }
            if self.suggested_archive(note, cx) {
                row = row.child(
                    tool(
                        "auto-archive",
                        "hourglass",
                        tr("Archivage de la note", "Archive settings"),
                        self.archive_menu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.more_tools = false;
                        this.archive_menu = !this.archive_menu;
                        this.confirm_delete = false;
                        cx.notify();
                    })),
                );
            }
            return row.child(toggle).into_any_element();
        }
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .mr(px(12.))
            .child(
                tool("share-note", "share-2", tr("Partager", "Share"), false).on_click(
                    cx.listener(|this, _, w, cx| {
                        this.share_screen(this.selected.clone(), None, w, cx)
                    }),
                ),
            )
            .child(
                tool(
                    "faire-total",
                    "sigma",
                    tr("Faire le total des montants", "Add up the amounts"),
                    false,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.more_tools = false;
                    this.total_button(window, cx);
                    cx.notify();
                })),
            )
            .child(
                tool(
                    "faire-liste",
                    "list-checks",
                    tr("En faire une liste de tâches", "Turn into a task list"),
                    false,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.more_tools = false;
                    this.list_button(window, cx);
                    cx.notify();
                })),
            )
            .child(
                tool(
                    "faire-separer",
                    "scissors",
                    tr(
                        "Séparer en notes (ou la sélection)",
                        "Split into notes (or the selection)",
                    ),
                    false,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.more_tools = false;
                    this.split_button(window, cx);
                    cx.notify();
                })),
            )
            .child(
                tool(
                    "archivage",
                    "hourglass",
                    tr("Archivage de la note", "Archive settings"),
                    self.archive_menu
                        || note.archive.starts_with("done")
                        || note.archive_deadline().is_some(),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.more_tools = false;
                    this.archive_menu = !this.archive_menu;
                    this.confirm_delete = false;
                    cx.notify();
                })),
            )
            .child(div().w(px(1.)).h(px(16.)).mx(px(6.)).bg(th().rule))
            .child(
                tool(
                    "epingler",
                    if note.pinned { "pin-off" } else { "pin" },
                    if note.pinned {
                        tr("Désépingler", "Unpin")
                    } else {
                        tr("Épingler", "Pin")
                    },
                    note.pinned,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.save_now(cx) {
                        return;
                    }
                    if let Some(id) = this.selected.clone()
                        && let Some(mut n) = this.store.note(&id).ok().flatten()
                    {
                        this.more_tools = false;
                        n.pinned = !n.pinned;
                        if !this.persist(&mut n, cx) {
                            return;
                        }
                        this.reload(cx);
                        this.kick_sync();
                    }
                })),
            )
            .child(
                tool(
                    "supprimer",
                    "trash",
                    tr("Mettre à la corbeille", "Move to trash"),
                    self.confirm_delete,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.more_tools = false;
                    this.confirm_delete = true;
                    this.archive_menu = false;
                    cx.notify();
                })),
            )
            .when(!manual, |row| row.child(toggle))
            .into_any_element()
    }

    pub(super) fn suggested_total(&self, note: &Note) -> Option<usize> {
        self.insights
            .total
            .filter(|_| self.store.meta(&Store::no_total_key(&note.id)).is_none())
    }

    pub(super) fn suggested_bullets(&self, note: &Note) -> Option<std::ops::Range<usize>> {
        self.insights
            .bullets
            .iter()
            .find(|r| !self.dismissed_bullets.contains(&(note.id.clone(), r.start)))
            .cloned()
    }

    fn suggested_archive(&self, note: &Note, cx: &App) -> bool {
        note.archive.is_empty()
            && !note.pinned
            && suggest(&self.title.read(cx).value(), &self.editor_body(cx))
    }

    fn schedule_archive(&mut self, rule: String, cx: &mut Context<Self>) {
        if !self.save_now(cx) {
            return;
        }
        let Some(mut n) = self.current().cloned() else {
            return;
        };
        if let Err(e) = self.store.set_archive(&mut n, rule) {
            self.save_error(e, cx);
            return;
        }
        self.archive_menu = false;
        self.more_tools = false;
        self.reload(cx);
        self.kick_sync();
        cx.notify();
    }

    pub(super) fn archive_banner(&self, n: &Note, cx: &mut Context<Self>) -> Option<AnyElement> {
        let now = now_ms();
        let body = || self.editor_body(cx);
        let choice = |id: &'static str, label: &'static str, rule: &'static str, primary: bool| {
            button(id, label, primary).on_click(cx.listener(move |this, _, _, cx| {
                let value = match rule {
                    "now" => format!("at:{}", now_ms()),
                    "day" => format!("at:{}", now_ms() + DAY),
                    "week" => format!("at:{}", now_ms() + 7 * DAY),
                    _ => rule.to_owned(),
                };
                this.schedule_archive(value, cx);
            }))
        };
        let status = if n.archived(now) {
            tr("Note archivée", "Archived note").into()
        } else if let Some(t) = n
            .archive_deadline()
            .and_then(chrono::DateTime::from_timestamp_millis)
        {
            format!(
                "{} {}",
                tr("Archivage prévu le", "Scheduled for"),
                t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M")
            )
        } else if n.archive == "done" {
            tr(
                "Archivage 24 h après la dernière case cochée",
                "Archive 24 hours after all tasks are done",
            )
            .into()
        } else if self.archive_menu {
            tr(
                "Quand archiver cette note?",
                "When should this note be archived?",
            )
            .into()
        } else if self.suggested_archive(n, cx) {
            tr(
                "Liste ponctuelle? Archiver 24 h après la dernière case cochée?",
                "One-time list? Archive 24 hours after all tasks are done?",
            )
            .into()
        } else {
            return None;
        };
        let bar = self.banner("archive-status", "hourglass", th().accent, status);
        let cancel = || {
            choice(
                "archive-off",
                tr("Annuler l’archivage", "Cancel schedule"),
                "off",
                false,
            )
        };
        let bar = if n.archived(now) {
            bar.child(choice(
                "archive-restore",
                tr("Restaurer", "Restore"),
                "off",
                true,
            ))
        } else if self.archive_menu {
            bar.child(choice(
                "archive-now",
                tr("Archiver maintenant", "Archive now"),
                "now",
                true,
            ))
            .child(choice(
                "archive-day",
                tr("Dans 24 h", "In 24 hours"),
                "day",
                false,
            ))
            .child(choice(
                "archive-week",
                tr("Dans 7 jours", "In 7 days"),
                "week",
                false,
            ))
            .when(
                !n.archive.starts_with("done") && !analysis::tasks(&body()).is_empty(),
                |b| {
                    b.child(choice(
                        "archive-done",
                        tr("24 h après les tâches", "24 h after completion"),
                        "done",
                        false,
                    ))
                },
            )
            .when(n.archive_deadline().is_some() || n.archive == "done", |b| {
                b.child(cancel())
            })
            .child(
                button("archive-close", tr("Fermer", "Close"), false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.archive_menu = false;
                        cx.notify();
                    },
                )),
            )
        } else if n.archive.is_empty() {
            bar.child(choice("archive-yes", tr("Oui", "Yes"), "done", true))
                .child(choice(
                    "archive-no",
                    tr("Non merci", "No thanks"),
                    "off",
                    false,
                ))
        } else {
            bar.child(cancel())
        };
        Some(bar.into_any_element())
    }
}
