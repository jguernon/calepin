use super::*;
use gpui_component::input::{Textarea, TextareaState};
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
    active: Option<usize>,
    #[serde(default)]
    used: usize,
    #[serde(default)]
    seats: usize,
    #[serde(default)]
    first_used: bool,
}
pub(super) struct Sharing {
    links: Vec<Link>,
    current: Option<Link>,
    source: Option<String>,
    page: Option<Page>,
    name: Entity<InputState>,
    url: Entity<InputState>,
    draft: Entity<TextareaState>,
    busy: bool,
    last: Instant,
    error: String,
    session: String,
    author: String,
    saved_name: String,
    dirty: bool,
    return_to_list: bool,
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
            TextareaState::new(window, cx)
                .auto_grow(5, 80)
                .placeholder(tr("Écris ici…", "Write here…"))
        });
        cx.subscribe_in(
            &draft,
            window,
            |this: &mut Calepin, draft, event: &InputEvent, _, cx| {
                let s = &mut this.sharing;
                if matches!(event, InputEvent::Change)
                    && s.page.as_ref().is_some_and(|p| p.mine || p.mode == "write")
                    && let Some(link) = &s.current
                {
                    s.dirty = true;
                    let text = draft.read(cx).value().to_string();
                    let _ = this.store.set_meta(
                        &format!("share_draft:{}", link.invite),
                        &json!([s.session, text]).to_string(),
                    );
                    cx.notify();
                }
            },
        )
        .detach();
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
            session: String::new(),
            dirty: false,
            return_to_list: false,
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

// Use GPUI's modal focus and response handling, with Calepin's palette and type.
struct StopSharing {
    focus: gpui::FocusHandle,
    confirm: bool,
}

impl gpui::EventEmitter<gpui::PromptResponse> for StopSharing {}

impl gpui::Focusable for StopSharing {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.focus.clone()
    }
}

impl Render for StopSharing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let compact = viewport.width < px(400.);
        let width = (viewport.width - px(32.)).min(px(438.)).max(px(0.));
        let red = if th().light { 0xc42b35 } else { 0xcf3542 };
        let action = |index: usize, label| {
            let destructive = index == 1;
            div()
                .id(("stop-action", index))
                .flex()
                .items_center()
                .justify_center()
                .when(compact, |d| d.w_full())
                .px(px(16.))
                .py(px(10.))
                .rounded(radius(9.))
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .bg(if destructive {
                    crate::ui::theme::c(red)
                } else {
                    th().selected
                })
                .text_color(if destructive {
                    gpui::white()
                } else {
                    th().text_strong
                })
                .border_1()
                .border_color(if self.confirm == destructive {
                    th().accent
                } else {
                    gpui::transparent_black()
                })
                .hover(|s| s.opacity(0.85))
                .child(label)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(gpui::PromptResponse(index));
                }))
        };
        let actions = div()
            .flex()
            .w_full()
            .gap_2()
            .justify_end()
            .when(compact, |d| d.flex_col())
            .child(action(0, tr("Annuler", "Cancel")))
            .child(action(1, tr("Arrêter le partage", "Stop sharing")));
        let card = div().id("stop-card").w(width).max_h((viewport.height-px(32.)).max(px(0.)))
            .overflow_y_scroll().bg(th().menu).rounded(radius(16.)).shadow(shadow_lg())
            .border_1().border_color(th().rule).cursor_default()
            .font_family(crate::ui::theme::font()).text_color(th().text).whitespace_normal()
            .p(px(if compact {16.} else {24.}))
            .child(div().flex().items_center().gap_3().mb_4()
                .child(div().flex_none().size(px(38.)).flex().items_center().justify_center()
                    .rounded(radius(11.)).bg(alpha(th().danger,0.12))
                    .child(icon("unlink",20.,th().danger)))
                .child(div().flex_1().min_w(px(0.)).font_weight(FontWeight::SEMIBOLD)
                    .text_color(th().text_strong).text_size(px(19.))
                    .child(tr("Arrêter le partage ?","Stop sharing?"))))
            .child(div().w_full().text_size(px(15.)).line_height(px(22.)).mb_2()
                .child(tr("Tous les liens seront désactivés. La copie partagée et les contributions seront supprimées.",
                    "All links will stop working. The shared copy and all contributions will be deleted.")))
            .child(div().w_full().text_size(px(15.)).line_height(px(22.)).mb_6()
                .text_color(th().text_strong).font_weight(FontWeight::MEDIUM)
                .child(tr("Ta note originale restera intacte.","Your original note will stay intact.")))
            .child(actions);
        div()
            .id("stop-overlay")
            .size_full()
            .occlude()
            .track_focus(&self.focus)
            .flex()
            .items_center()
            .justify_center()
            .bg(alpha(gpui::black(), if th().light { 0.32 } else { 0.58 }))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                cx.stop_propagation();
                match event.keystroke.key.as_str() {
                    "escape" => cx.emit(gpui::PromptResponse(0)),
                    "tab" | "left" | "right" => {
                        this.confirm = !this.confirm;
                        cx.notify();
                    }
                    "enter" | "space" => cx.emit(gpui::PromptResponse(usize::from(this.confirm))),
                    _ => {}
                }
            }))
            .child(card)
    }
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
        if let Some(sync) = &self.sync {
            sync.sync_now();
        }
        self.sharing.return_to_list = false;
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
        self.sharing.last = Instant::now();
        self.drawer = false;
        self.more_tools = false;
        let s = &mut self.sharing;
        s.current = link;
        s.page = None;
        s.source = source;
        s.error.clear();
        let pending = s
            .current
            .as_ref()
            .and_then(|l| self.store.meta(&format!("share_draft:{}", l.invite)))
            .and_then(|v| serde_json::from_str::<(String, String)>(&v).ok());
        s.dirty = pending.is_some();
        let (session, text) =
            pending.unwrap_or_else(|| (uuid::Uuid::new_v4().to_string(), String::new()));
        s.session = session;
        s.draft.update(cx, |d, cx| d.set_value(text, window, cx));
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
                s.name
                    .update(cx, |input, cx| input.set_value(name.clone(), window, cx));
                if self.view == View::Shared
                    && s.current.is_some()
                    && s.page.is_none()
                    && !name.is_empty()
                    && !s.busy
                    && s.error.is_empty()
                {
                    self.share_request("read", json!({}), cx);
                }
            }
        }
        if !self.sharing.busy
            && let Some(url) = crate::INVITATION.lock().unwrap().take()
        {
            self.open_share(&url, window, cx);
        }
        if self.view == View::Shared
            && self.sharing.current.is_none()
            && self.sharing.source.is_none()
            && self.sharing.last.elapsed().as_secs() >= 5
        {
            self.sharing.last = Instant::now();
            if let Some(sync) = &self.sync {
                sync.sync_now();
            }
            self.sharing.refresh(&self.store);
        }
        let s = &self.sharing;
        if s.dirty
            && !s.busy
            && s.page.as_ref().is_some_and(|p| p.mine || p.mode == "write")
            && (s.error.is_empty() || s.last.elapsed().as_secs() >= 6)
        {
            self.share_request("write", json!({}), cx);
        } else if self.view == View::Shared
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
        if (op != "read" || s.page.is_none()) && self.store.save_share_name(&name).is_err()
            || self.store.set_meta("share_author", &s.author).is_err()
        {
            self.toast("Erreur de sauvegarde");
            cx.notify();
            return;
        }
        req["name"] = json!(name);
        req["op"] = json!(op);
        if let Some(link) = &mut s.current {
            if link.source.is_empty() {
                if link.key == link.invite {
                    let id = format!("seat:{}", link.invite);
                    let proof = self.store.meta(&id).unwrap_or_else(|| {
                        format!(
                            "{}{}",
                            uuid::Uuid::new_v4().simple(),
                            uuid::Uuid::new_v4().simple()
                        )[..43]
                            .to_string()
                    });
                    if self.store.set_meta(&id, &proof).is_err() {
                        return;
                    }
                    link.key = proof;
                }
                req["key"] = json!(link.invite);
                req["proof"] = json!(link.key);
            } else {
                req["key"] = json!(link.key);
            }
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
        if matches!(op, "read" | "write") {
            req["session"] = json!(s.session);
            req["author"] = json!(s.author);
        }
        if op == "write" {
            req["text"] = json!(s.draft.read(cx).value().to_string());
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
                        if let Some(sync) = &this.sync { sync.sync_now(); }
                        this.share_request("read", json!({}), cx);
                    }
                    Ok((data,_)) if op == "invite" => {
                        if let Some(code) = data["invite"].as_str() {
                            cx.write_to_clipboard(ClipboardItem::new_string(format!("{BASE}{code}")));
                            if let Some(p) = &mut s.page { p.seats += 1; }
                            this.toast(tr("Nouvelle invitation copiée · 1 place", "New invitation copied · 1 seat"));
                        }
                    }
                    Ok(_) if op == "revoke" => {
                        let link = s.current.take().unwrap();
                        let _ = this.store.forget_share(&link.invite);
                        if let Some(sync) = &this.sync { sync.sync_now(); }
                        s.links = Sharing::load(&this.store);
                        s.dirty = false;
                        s.page = None;
                    }
                    Ok((data, req)) => {
                        if let Ok(page) = serde_json::from_value::<Page>(data) {
                            if op == "write"
                                && Some(s.draft.read(cx).value().as_ref()) == req["text"].as_str()
                            {
                                s.dirty = false;
                                if let Some(l) = &s.current {
                                    let _ = this
                                        .store
                                        .set_meta(&format!("share_draft:{}", l.invite), "");
                                }
                            }
                            let link = s.current.as_mut().unwrap();
                            if link.name != page.name || link.title != page.title || !s.links.iter().any(|l| l.key==link.key) {
                                link.name = page.name.clone();
                                link.title = page.title.clone();
                                let changed = link.clone();
                                s.links.retain(|l| l.invite != changed.invite);
                                s.links.insert(0, changed);
                                s.remember(&this.store);
                        if let Some(sync) = &this.sync { sync.sync_now(); }
                            }
                            s.page = Some(page);
                        }
                    }
                    Err(409) => {
                        s.page = None;
                        s.error = tr("Cette invitation est déjà utilisée. Demande un nouveau lien au propriétaire.",
                            "This invitation has already been used. Ask the owner for a new link.").into();
                    }
                    Err(404) => {
                        if let Some(old) = s.current.take() {
                            let _ = this.store.forget_share(&old.invite);
                            s.links = Sharing::load(&this.store);
                        }
                        s.dirty = false;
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
                let s = &this.sharing;
                if s.return_to_list && !s.dirty && s.error.is_empty() && this.view == View::Shared {
                    this.share_screen(None, None, window, cx);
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
                        if value.chars().count() <= 40 && this.store.save_share_name(&value).is_ok()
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
        let nav = button("share-list", tr("Notes partagées", "Shared notes"), false).on_click(
            cx.listener(|this, _, w, cx| {
                if this.sharing.dirty && this.sharing.error.is_empty() {
                    this.sharing.return_to_list = true;
                    this.share_request("write", json!({}), cx);
                } else {
                    this.share_screen(None, None, w, cx);
                }
            }),
        );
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
                .child(tr("Une copie du titre et du texte sera hébergée sur calepinnote.net. Une place par lien, attribuée à la première personne qui l’ouvre. Les photos restent privées.","A copy of the title and text will be hosted on calepinnote.net. Each link admits the first person who opens it. Photos stay private."));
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
                if page.mine {
                    let url = format!("{BASE}{}", link.invite);
                    let target = link.invite.clone();
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .when(!page.first_used, |row| {
                                row.child(
                                    button(
                                        "share-copy",
                                        tr("Copier le premier lien", "Copy first link"),
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                url.clone(),
                                            ));
                                            this.toast(tr("Lien copié", "Link copied"));
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .child(
                                button(
                                    "share-more",
                                    tr("Inviter une personne", "Invite one person"),
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| this.share_request("invite", json!({}), cx),
                                )),
                            )
                            .child(
                                button("revoke", tr("Arrêter le partage", "Stop sharing"), false)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if this.sharing.busy {
                                            this.toast(tr("Enregistrement en cours", "Saving"));
                                            return;
                                        }
                                        let target = target.clone();
                                        cx.set_prompt_builder(|_, _, _, _, handle, window, cx| {
                                            let view = cx.new(|cx| StopSharing {
                                                focus: cx.focus_handle(),
                                                confirm: false,
                                            });
                                            handle.with_view(view, window, cx)
                                        });
                                        let answer = window.prompt(
                                            gpui::PromptLevel::Warning,
                                            tr("Arrêter le partage ?", "Stop sharing?"),
                                            None,
                                            &[
                                                tr("Annuler", "Cancel"),
                                                tr("Arrêter le partage", "Stop sharing"),
                                            ],
                                            cx,
                                        );
                                        cx.reset_prompt_builder();
                                        cx.spawn(async move |this, cx| {
                                            if answer.await == Ok(1) {
                                                let _ = this.update(cx, |this, cx| {
                                                    if this
                                                        .sharing
                                                        .current
                                                        .as_ref()
                                                        .is_some_and(|l| l.invite == target)
                                                    {
                                                        this.share_request("revoke", json!({}), cx);
                                                    }
                                                });
                                            }
                                        })
                                        .detach();
                                    })),
                            ),
                    );
                    panel = panel.child(div().text_sm().text_color(th().text_pale).child(format!(
                        "{} / {} {}",
                        page.used,
                        page.seats,
                        tr(
                            "places occupées · un lien par personne",
                            "seats used · one link per person"
                        )
                    )));
                }
                panel = panel.child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .child(page.title.clone()),
                );
                if !page.mine && page.mode == "read" {
                    panel = panel.child(tr("Lecture seule", "Read only"));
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
                if s.dirty {
                    legend = legend.child(
                        div()
                            .text_color(th().text_pale)
                            .child(tr("Enregistrement…", "Saving…")),
                    );
                }
                panel = panel
                    .child(legend)
                    .child(div().text_color(color(0)).child(page.body.clone()));
                let mut editing = false;
                let editor = |index| {
                    Textarea::new(&s.draft)
                        .appearance(false)
                        .bordered(false)
                        .w_full()
                        .p_0()
                        .text_color(color(index))
                };
                for p in &page.posts {
                    if Some(p.id) == page.active {
                        editing = true;
                        panel = panel.child(editor(p.color));
                    } else {
                        panel = panel.child(div().text_color(color(p.color)).child(p.text.clone()));
                    }
                }
                if !editing && (page.mine || page.mode == "write") {
                    panel = panel.child(editor(if page.mine { 0 } else { seen.len() }));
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
