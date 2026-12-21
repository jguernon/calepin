use super::*;
use serde::Deserialize;
use serde_json::{Value, json};

const BASE: &str = "https://calepinnote.net/n/#";
fn parse(url: &str) -> Option<String> {
    let key = url
        .strip_prefix(BASE)
        .or_else(|| url.strip_prefix("calepin://shared/#"))?;
    (key.len() == 43
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| key.into())
}

pub(super) use calepin::share_sync::Link;
#[derive(Deserialize)]
struct Post {
    id: usize,
    color: usize,
    name: String,
    text: String,
}
#[derive(Deserialize)]
struct Page {
    name: String,
    title: String,
    body: String,
    mine: bool,
    mode: String,
    posts: Vec<Post>,
}
pub(super) struct Sharing {
    links: Vec<Link>,
    current: Option<Link>,
    source: Option<String>,
    page: Option<Page>,
    name: Entity<InputState>,
    url: Entity<InputState>,
    draft: Entity<InputState>,
    busy: bool,
    last: Instant,
    error: String,
    confirm: bool,
    author: String,
    saved_name: String,
    pending: Option<(String, String)>,
}
impl Sharing {
    pub(super) fn new(store: &Store, window: &mut Window, cx: &mut Context<Calepin>) -> Self {
        let links = Self::load(store);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Ton nom", "Your name")));
        name.update(cx, |s, cx| {
            s.set_value(store.meta("share_name").unwrap_or_default(), window, cx)
        });
        let url =
            cx.new(|cx| InputState::new(window, cx).placeholder("https://calepinnote.net/n/#…"));
        let draft = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr("Écris un ajout…", "Add to the note…"))
        });
        let author = store
            .meta("share_author")
            .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
        Self {
            links,
            name,
            url,
            draft,
            author,
            saved_name: store.meta("share_name").unwrap_or_default(),
            current: None,
            source: None,
            page: None,
            busy: false,
            last: Instant::now(),
            error: String::new(),
            confirm: false,
            pending: None,
        }
    }
    pub(super) fn count(&self) -> usize {
        self.links.len()
    }

    pub(super) fn for_note(&self, id: &str) -> Option<&Link> {
        self.links
            .iter()
            .find(|link| !link.source.is_empty() && link.source == id)
    }

    pub(super) fn refresh(&mut self, store: &Store) {
        self.links = Self::load(store);
    }

    fn load(store: &Store) -> Vec<Link> {
        store
            .shared_links()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|s| serde_json::from_str(&s).ok())
            .collect()
    }

    fn remember(&mut self, store: &Store) {
        let link = self.current.as_ref().unwrap();
        if store.save_share(link, true).is_err() {
            self.error = tr("Échec de sauvegarde des liens", "Could not save links").into();
        }
    }
}

fn color(index: usize) -> gpui::Hsla {
    let colors = if th().light {
        [0x1656a6, 0xa2400d, 0x156559, 0x73369d, 0x805700, 0x963566]
    } else {
        [0x9bccff, 0xffbd8b, 0x91e6cc, 0xd6b2ff, 0xffd66a, 0xffaccb]
    };
    crate::ui::theme::c(colors[if index == 0 { 0 } else { 1 + (index - 1) % 5 }])
}

impl Calepin {
    pub(super) fn share_screen(
        &mut self,
        source: Option<String>,
        mut link: Option<Link>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.sharing.busy || !self.save_now(cx) {
            return;
        }
        self.sharing.links = Sharing::load(&self.store);
        if let Some(target) = &link {
            link = self
                .sharing
                .links
                .iter()
                .find(|l| l.invite == target.invite)
                .cloned()
                .or(link);
        }
        self.view = View::Shared;
        self.drawer = false;
        self.more_tools = false;
        let s = &mut self.sharing;
        s.current = link;
        s.page = None;
        s.source = source;
        s.error.clear();
        s.confirm = false;
        s.pending = None;
        s.draft.update(cx, |d, cx| d.set_value("", window, cx));
        if s.current.is_some() && !s.name.read(cx).value().trim().is_empty() {
            self.share_request("read", json!({}), cx);
        }
        cx.notify();
    }
    pub(super) fn open_share(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(invite) = parse(url.trim()) {
            self.share_screen(
                None,
                Some(Link {
                    key: invite.clone(),
                    invite,
                    source: String::new(),
                    name: String::new(),
                    title: String::new(),
                }),
                window,
                cx,
            )
        } else {
            self.toast(tr("Lien invalide", "Invalid link"));
            cx.notify();
        }
    }
    pub(super) fn poll_share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.store.meta("share_name").unwrap_or_default();
        let s = &mut self.sharing;
        if name != s.saved_name {
            let untouched = s.name.read(cx).value().trim() == s.saved_name;
            s.saved_name = name.clone();
            if untouched {
                s.name.update(cx, |input,cx| input.set_value(name.clone(),window,cx));
                if self.view == View::Shared && s.current.is_some() && s.page.is_none()
                    && !name.is_empty() && !s.busy && s.error.is_empty() {
                    self.share_request("read", json!({}), cx);
                }
            }
        }
        if !self.sharing.busy
            && let Some(url) = crate::INVITATION.lock().unwrap().take()
        {
            self.open_share(&url, window, cx);
        }
        let s = &self.sharing;
        if self.view == View::Shared
            && s.page.is_some()
            && !s.busy
            && s.last.elapsed().as_secs() >= 6
        {
            self.share_request("read", json!({}), cx);
        }
    }
    fn share_request(&mut self, op: &'static str, mut req: Value, cx: &mut Context<Self>) {
        let s = &mut self.sharing;
        if s.busy {
            return;
        }
        let name = s.name.read(cx).value().trim().to_string();
        if name.is_empty() || name.chars().count() > 40 {
            s.error = tr(
                "Indique ton nom (40 caractères max.)",
                "Enter your name (up to 40 characters)",
            )
            .into();
            cx.notify();
            return;
        }
        if (op != "read" || s.page.is_none())
            && self.store.save_share_name(&name).is_err()
            || self.store.set_meta("share_author", &s.author).is_err()
        {
            self.toast("Erreur de sauvegarde");
            cx.notify();
            return;
        }
        if op != "read" {
            req["name"] = json!(name);
        }
        req["op"] = json!(op);
        if let Some(link) = &s.current {
            req["key"] = json!(link.key);
        }
        if op == "create" || op == "update" {
            let source = s
                .source
                .as_ref()
                .or_else(|| s.current.as_ref().map(|l| &l.source));
            let Some(n) = self
                .notes
                .iter()
                .chain(&self.archived)
                .find(|n| Some(&n.id) == source)
            else {
                self.toast("Note introuvable");
                cx.notify();
                return;
            };
            if secrets::detect(&n.body).iter().any(|c| {
                c.kind == Kind::Password && n.secrets.yes.contains(&secrets::fingerprint(&c.value))
            }) {
                self.toast(tr(
                    "Retire les mots de passe avant de partager",
                    "Remove passwords before sharing",
                ));
                cx.notify();
                return;
            }
            req["title"] = json!(n.title);
            req["body"] = json!(n.body);
        }
        if op == "append" {
            let text = s.draft.read(cx).value().to_string();
            if text.trim().is_empty() {
                return;
            }
            if !s.pending.as_ref().is_some_and(|p| p.0 == text) {
                s.pending = Some((text.clone(), uuid::Uuid::new_v4().to_string()))
            }
            req["nonce"] = json!(s.pending.as_ref().unwrap().1);
            req["text"] = json!(text);
            req["author"] = json!(s.author);
        }
        s.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let agent = ureq::AgentBuilder::new()
                        .redirects(0)
                        .timeout(Duration::from_secs(15))
                        .build();
                    let request = |body: Value| -> Result<Value, u16> {
                        agent
                            .post("https://calepinnote.net/api")
                            .send_json(body)
                            .map_err(|e| match e {
                                ureq::Error::Status(s, _) => s,
                                _ => 0,
                            })?
                            .into_json()
                            .map_err(|_| 500u16)
                    };
                    let reply = request(req.clone())?;
                    Ok::<_, u16>((reply, req))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let s = &mut this.sharing;
                s.busy = false;
                s.last = Instant::now();
                s.error.clear();
                match answer {
                    Ok((data, req)) if op == "create" => {
                        let link = Link {
                            key: data["key"].as_str().unwrap_or_default().into(),
                            invite: data["invite"].as_str().unwrap_or_default().into(),
                            source: s.source.take().unwrap_or_default(),
                            name,
                            title: req["title"].as_str().unwrap_or_default().into(),
                        };
                        s.links.insert(0, link.clone());
                        s.current = Some(link);
                        s.remember(&this.store);
                        this.share_request("read", json!({}), cx);
                    }
                    Ok(_) if op == "revoke" => {
                        let link = s.current.take().unwrap();
                        let _ = this.store.forget_share(&link.invite);
                        s.links = Sharing::load(&this.store);
                        s.page = None;
                    }
                    Ok((data, req)) => {
                        if let Ok(page) = serde_json::from_value::<Page>(data) {
                            if op == "append" {
                                if Some(s.draft.read(cx).value().as_ref()) == req["text"].as_str() {
                                    s.draft.update(cx, |d, cx| d.set_value("", window, cx));
                                }
                                s.pending = None;
                            }
                            let link = s.current.as_mut().unwrap();
                            if link.name != page.name || link.title != page.title {
                                link.name = page.name.clone();
                                link.title = page.title.clone();
                                let changed = link.clone();
                                s.links.retain(|l| l.key != changed.key);
                                s.links.insert(0, changed);
                                s.remember(&this.store);
                            }
                            s.page = Some(page);
                        }
                    }
                    Err(404) => {
                        if let Some(old) = s.current.take() {
                            let _ = this.store.forget_share(&old.invite);
                            s.links = Sharing::load(&this.store);
                        }
                        s.page = None;
                        s.error = tr(
                            "Partage arrêté ou lien invalide",
                            "Sharing stopped or invalid link",
                        )
                        .into()
                    }
                    Err(400 | 413) => {
                        s.error = tr(
                            "Vérifie le nom et la longueur du texte.",
                            "Check your name and text length.",
                        )
                        .into()
                    }
                    Err(_) => {
                        s.error = tr(
                            "Échec de la demande. Réessaie.",
                            "Request failed. Try again.",
                        )
                        .into()
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn sharing_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(tr("Nom de partage", "Sharing name"))
            .child(field().child(Input::new(&self.sharing.name).appearance(false)))
            .child(
                button("share-save", tr("Enregistrer", "Save"), false).on_click(cx.listener(
                    |this, _, _, cx| {
                        let value = this.sharing.name.read(cx).value().trim().to_string();
                        if value.chars().count() <= 40
                            && this.store.save_share_name(&value).is_ok()
                        {
                            this.toast(tr("Nom enregistré", "Name saved"))
                        } else {
                            this.toast(tr("Nom invalide", "Invalid name"))
                        }
                        cx.notify();
                    },
                )),
            )
    }
    pub(super) fn render_sharing(&self, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.sharing;
        let mut panel = div()
            .id("shares")
            .size_full()
            .overflow_y_scroll()
            .bg(th().main)
            .p_6()
            .pb(px(110.))
            .flex()
            .flex_col()
            .gap_3()
            .text_color(th().text);
        let nav = button("share-list", tr("Notes partagées", "Shared notes"), false)
            .on_click(cx.listener(|this, _, w, cx| this.share_screen(None, None, w, cx)));
        panel = panel.child(div().flex().gap_3().child(nav).child(
            button("share-close", tr("Mes notes", "My notes"), false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.view = View::Notes;
                    cx.notify()
                },
            )),
        ));
        if s.busy && s.page.is_none() {
            panel = panel.child(tr("Connexion…", "Connecting…"));
        }
        if !s.error.is_empty() {
            panel = panel.child(div().text_color(th().danger).child(s.error.clone()));
        }
        if s.page.is_none() && (s.source.is_some() || s.current.is_some()) {
            panel = panel
                .child(tr("Ton nom dans la note", "Your name in the note"))
                .child(field().child(Input::new(&s.name)));
        }
        if let Some(id) = &s.source {
            if let Some(n) = self
                .notes
                .iter()
                .chain(&self.archived)
                .find(|n| &n.id == id)
            {
                panel=panel.child(div().text_xl().child(n.display_title()))
                .child(tr("Une copie du titre et du texte sera hébergée sur calepinnote.net. Toute personne ayant le lien pourra la lire. Les photos restent privées.","A copy of the title and text will be hosted on calepinnote.net. Anyone with the link can read it. Photos stay private."));
                for (mode, label) in [
                    ("read", tr("Visionner", "View")),
                    (
                        "write",
                        tr(
                            "Collaborer · ajouter sans effacer",
                            "Collaborate · add without deleting",
                        ),
                    ),
                ] {
                    panel = panel.child(button(mode, label, mode == "write").on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.share_request("create", json!({"mode":mode}), cx)
                        }),
                    ));
                }
            }
        } else if let Some(link) = &s.current {
            if let Some(page) = &s.page {
                let url = format!("{BASE}{}", link.invite);
                panel = panel
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(page.title.clone()),
                    )
                    .child(div().text_sm().text_color(th().text_pale).child(
                        if page.mode == "read" {
                            tr("Lecture seule", "Read only")
                        } else {
                            tr("Collaboration", "Collaboration")
                        },
                    ));
                if page.mine {
                    panel = panel.child(div().text_sm().child(url.clone())).child(
                        button("share-copy", tr("Copier le lien", "Copy link"), false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                                this.toast(tr("Lien copié", "Link copied"));
                                cx.notify()
                            }),
                        ),
                    );
                }
                let mut legend = div().flex().flex_wrap().gap_3().child(
                    div().text_color(color(0)).child(format!(
                        "● {} · {}",
                        page.name,
                        tr("propriétaire", "owner")
                    )),
                );
                let mut seen = HashSet::from([0]);
                for p in &page.posts {
                    if seen.insert(p.color) {
                        legend = legend.child(
                            div()
                                .text_color(color(p.color))
                                .child(format!("● {}", p.name)),
                        )
                    }
                }
                panel = panel
                    .child(legend)
                    .child(div().text_color(color(0)).child(page.body.clone()));
                for p in &page.posts {
                    let id = p.id;
                    panel = panel.child(
                        div()
                            .text_color(color(p.color))
                            .child(format!("{}\n{}", p.name, p.text)),
                    );
                    if page.mine {
                        panel = panel.child(
                            button(
                                ("remove-post", id),
                                tr("Retirer cet ajout", "Remove contribution"),
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.share_request("remove", json!({"id":id}), cx)
                                },
                            )),
                        )
                    }
                }
                if page.mine || page.mode == "write" {
                    panel = panel.child(field().child(Input::new(&s.draft))).child(
                        button("append", tr("Ajouter", "Add"), true).on_click(cx.listener(
                            |this, _, _, cx| this.share_request("append", json!({}), cx),
                        )),
                    );
                }
                if page.mine {
                    panel = panel
                        .child(
                            button(
                                "share-update",
                                tr("Actualiser depuis ma note", "Update from my note"),
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.share_request("update", json!({}), cx)
                            })),
                        )
                        .child(
                            button(
                                "revoke",
                                if s.confirm {
                                    tr(
                                        "Confirmer la suppression de la copie",
                                        "Confirm deleting the copy",
                                    )
                                } else {
                                    tr("Arrêter le partage", "Stop sharing")
                                },
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.sharing.confirm {
                                    this.share_request("revoke", json!({}), cx)
                                } else {
                                    this.sharing.confirm = true;
                                    cx.notify()
                                }
                            })),
                        );
                }
            } else {
                panel = panel.child(
                    button("share-join", tr("Ouvrir la note", "Open note"), true).on_click(
                        cx.listener(|this, _, _, cx| this.share_request("read", json!({}), cx)),
                    ),
                );
            }
        } else {
            panel = panel.child(field().child(Input::new(&s.url))).child(
                button("share-open", tr("Ouvrir le lien", "Open link"), false).on_click(
                    cx.listener(|this, _, w, cx| {
                        let url = this.sharing.url.read(cx).value().to_string();
                        this.open_share(&url, w, cx)
                    }),
                ),
            );
            if s.links.is_empty() {
                panel = panel.child(tr(
                    "Partage une note depuis son menu « … ».",
                    "Share a note from its “…” menu.",
                ));
            }
            for (i, l) in s.links.iter().enumerate() {
                let link = l.clone();
                let by = if l.source.is_empty() {
                    l.name.clone()
                } else {
                    tr("moi", "me").to_string()
                };
                let title = if l.title.is_empty() {
                    tr("Sans titre", "Untitled")
                } else {
                    &l.title
                };
                panel = panel.child(
                    button(
                        ("share", i),
                        format!("{title} · {} {by}", tr("par", "by")),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.share_screen(None, Some(link.clone()), w, cx)
                    })),
                );
            }
        }
        panel.into_any_element()
    }
}

#[test]
fn invitation() {
    let key = "a".repeat(43);
    assert_eq!(parse(&format!("{BASE}{key}")).as_ref(), Some(&key));
    assert_eq!(
        parse(&format!("calepin://shared/#{key}")).as_ref(),
        Some(&key)
    );
    assert!(parse(&format!("https://example.org/n/#{key}")).is_none());
    assert!(parse(&format!("{BASE}{key}/")).is_none());
}

#[test]
fn linked_copies_survive_reopening_and_disappear_on_revocation() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    {
        let store = Store::open(&dir).unwrap();
        let other = Store::open(&dir).unwrap();
        for (invite, source) in [("mine", "original"), ("received", "")] {
            let link = json!({"key":"key","invite":invite,"source":source,"name":"Bob","title":"Same title"});
            store
                .set_meta(&format!("share_link:{invite}"), &link.to_string())
                .unwrap();
        }
        let links = Sharing::load(&other);
        assert_eq!(links.len(), 2);
        assert_eq!(links.iter().filter(|l| l.source == "original").count(), 1);
        store.forget_share("mine").unwrap();
        let remaining = Sharing::load(&other);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].invite, "received");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
