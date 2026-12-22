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
    active: Option<usize>,
    #[serde(default)]
    used: usize,
    #[serde(default)]
    seats: usize,
}
pub(super) struct Sharing {
    links: Vec<Link>,
    previews: HashMap<String, String>,
    current: Option<Link>,
    source: Option<String>,
    page: Option<Page>,
    name: Entity<InputState>,
    url: Entity<InputState>,
    search: Entity<InputState>,
    show_link: bool,
    pub(super) tasks: bool,
    draft: Entity<EditorState>,
    selection: Option<(usize, Entity<EditorState>)>,
    busy: bool,
    last: Instant,
    error: String,
    session: String,
    author: String,
    saved_name: String,
    dirty: bool,
    next_screen: Option<(Option<String>, Option<Link>)>,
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
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr("Rechercher", "Search")));
        cx.subscribe_in(
            &search,
            window,
            |_: &mut Calepin, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &url,
            window,
            |this: &mut Calepin, url, ev: &InputEvent, w, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) && this.sharing.show_link {
                    this.open_share(&url.read(cx).value().to_string(), w, cx);
                }
            },
        )
        .detach();
        let draft = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .folding(false)
                .soft_wrap(true)
                .placeholder(tr("Écris ici…", "Write here…"))
        });
        cx.subscribe_in(
            &draft,
            window,
            |this: &mut Calepin, draft, event: &InputEvent, window, cx| {
                let s = &mut this.sharing;
                if matches!(event, InputEvent::Change)
                    && s.page.as_ref().is_some_and(|p| p.mine || p.mode == "write")
                    && let Some(link) = &s.current
                {
                    Calepin::continue_tasks(&draft, window, cx);
                    let text = draft.read(cx).value().to_string();
                    if !s.dirty
                        && s.page.as_ref().is_some_and(|p| {
                            p.posts
                                .iter()
                                .any(|post| Some(post.id) == p.active && post.text == text)
                        })
                    {
                        return;
                    }
                    s.dirty = true;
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
            previews: HashMap::new(),
            name,
            url,
            search,
            show_link: false,
            tasks: false,
            draft,
            selection: None,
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
            next_screen: None,
        }
    }
    pub(super) fn has_detail(&self) -> bool {
        self.current.is_some() || self.source.is_some()
    }

    pub(super) fn is_owner(&self) -> bool {
        self.page.as_ref().is_some_and(|page| page.mine)
    }

    pub(super) fn is_open(&self, link: &Link) -> bool {
        self.current
            .as_ref()
            .is_some_and(|l| l.invite == link.invite)
    }

    pub(super) fn count(&self) -> usize {
        self.links.len()
    }

    pub(super) fn preview_body(&self, note: &Note, shared: Option<&Link>) -> Option<&str> {
        let link = shared.or_else(|| self.for_note(&note.id))?;
        self.previews.get(&link.invite).map(String::as_str)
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
struct SharePrompt {
    focus: gpui::FocusHandle,
    confirm: bool,
    link: Option<String>,
}

impl gpui::EventEmitter<gpui::PromptResponse> for SharePrompt {}

impl gpui::Focusable for SharePrompt {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.focus.clone()
    }
}

impl Render for SharePrompt {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let compact = viewport.width < px(400.);
        let width = (viewport.width - px(32.)).min(px(438.)).max(px(0.));
        let invite = self.link.is_some();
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
                    if invite {
                        th().accent
                    } else {
                        crate::ui::theme::c(red)
                    }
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
            .child(action(
                0,
                if invite {
                    tr("Fermer", "Close")
                } else {
                    tr("Annuler", "Cancel")
                },
            ))
            .child(action(
                1,
                if invite {
                    tr("Copier", "Copy")
                } else {
                    tr("Arrêter le partage", "Stop sharing")
                },
            ));
        let card = div().id("stop-card").w(width).max_h((viewport.height-px(32.)).max(px(0.)))
            .overflow_y_scroll().bg(th().menu).rounded(radius(16.)).shadow(shadow_lg())
            .border_1().border_color(th().rule).cursor_default()
            .font_family(crate::ui::theme::font()).text_color(th().text).whitespace_normal()
            .p(px(if compact {16.} else {24.}))
            .when_some(self.link.clone(), |card, url| {
                let width = if compact { 17 } else { 26 };
                card.child(div().text_xl().mb_3().text_color(th().text_strong).child(tr("Lien d’invitation","Invitation link")))
                    .child(tr("Une place pour la première personne qui ouvre ce lien.","One seat for the first person to open this link."))
                    .child(div().my_4().p_3().rounded(radius(8.)).bg(th().selected).text_color(th().accent).text_sm()
                        .children(url.as_bytes().chunks(width).map(|part| div().child(String::from_utf8_lossy(part).into_owned()))))
            })
            .when(!invite, |card| card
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
            )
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
    fn show_invitation(code: &str, window: &mut Window, cx: &mut Context<Self>) {
        let url = format!("{BASE}{code}");
        let link = url.clone();
        cx.set_prompt_builder(move |_, _, _, _, handle, window, cx| {
            let view = cx.new(|cx| SharePrompt {
                focus: cx.focus_handle(),
                confirm: true,
                link: Some(link.clone()),
            });
            handle.with_view(view, window, cx)
        });
        let answer = window.prompt(
            gpui::PromptLevel::Info,
            tr("Invitation", "Invitation"),
            None,
            &[tr("Fermer", "Close"), tr("Copier", "Copy")],
            cx,
        );
        cx.reset_prompt_builder();
        cx.spawn(async move |this, cx| {
            if answer.await == Ok(1) {
                let _ = this.update(cx, |this, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(url));
                    this.toast(tr("Lien copié", "Link copied"));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn share_screen(
        &mut self,
        source: Option<String>,
        mut link: Option<Link>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A click in the adjacent list can arrive while the last keystrokes
        // are still being saved, or during an automatic refresh.
        if self.view == View::Shared
            && self.sharing.page.is_some()
            && (self.sharing.busy || self.sharing.dirty && self.sharing.error.is_empty())
        {
            self.sharing.next_screen = Some((source, link));
            if !self.sharing.busy {
                self.share_request("write", json!({}), cx);
            }
            return;
        }
        if self.sharing.busy || !self.save_now(cx) {
            return;
        }
        if let Some(sync) = &self.sync {
            sync.sync_now();
        }
        self.sharing.next_screen = None;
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
        s.show_link = false;
        s.tasks = false;
        s.selection = None;
        s.url.update(cx, |u, cx| u.set_value("", window, cx));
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
        if op == "invite" {
            req["first"] = json!(s.current.as_ref().map(|l| &l.invite));
            req["expected"] = json!(s.page.as_ref().map(|p| p.seats));
        }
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
        if matches!(op, "read" | "write" | "task" | "erase") {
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
                        Self::show_invitation(&link.invite,window,cx);
                        s.links.insert(0, link.clone());
                        s.current = Some(link);
                        s.remember(&this.store);
                        if let Some(sync) = &this.sync { sync.sync_now(); }
                        this.share_request("read", json!({}), cx);
                    }
                    Ok((data,_)) if op == "invite" => {
                        if let Some(code) = data["invite"].as_str() {
                            if let Some(p) = &mut s.page {
                                p.seats = data["seats"].as_u64().unwrap_or(p.seats as u64) as usize;
                                p.used = data["used"].as_u64().unwrap_or(p.used as u64) as usize;
                            }
                            Self::show_invitation(code,window,cx);
                        }
                    }
                    Ok(_) if op == "revoke" => {
                        let link = s.current.take().unwrap();
                        s.previews.remove(&link.invite);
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
                            if op == "erase" {
                                s.selection = None;
                            }
                            if !s.dirty && s.page.as_ref().and_then(|p| p.active).is_some() && page.active.is_none() {
                                s.draft.update(cx, |d, cx| d.set_value("", window, cx));
                            }
                            if !s.dirty && let Some(post) = page.posts.iter().find(|p| Some(p.id)==page.active)
                                && post.text != s.draft.read(cx).value().as_ref() {
                                s.draft.update(cx, |d,cx| d.set_value(post.text.clone(),window,cx));
                            }
                            if let Some(link) = &s.current {
                                let mut preview = page.body.clone();
                                for post in &page.posts {
                                    preview.push('\n');
                                    preview.push_str(&post.text);
                                }
                                s.previews.insert(link.invite.clone(), preview);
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
                            s.previews.remove(&old.invite);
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
                    Err(412) => {
                        s.selection = None;
                        s.error = tr("Le texte a changé. Sélectionne-le à nouveau.",
                                     "Text changed. Select it again.").into();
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
                let s = &mut this.sharing;
                if !s.error.is_empty() || this.view != View::Shared {
                    s.next_screen = None;
                } else if !s.dirty && let Some((source, link)) = s.next_screen.take() {
                    this.share_screen(source, link, window, cx);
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
    fn shared_list(&mut self, split: bool, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.sharing;
        let query = s.search.read(cx).value().trim().to_lowercase();
        let mut header = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(14.))
            .pt(px(14.))
            .pb(px(10.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .when(!self.compact, |row| {
                        row.child(
                            div()
                                .pl(px(12.))
                                .text_size(px(17.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(th().text_strong)
                                .child(tr("Notes partagées", "Shared notes")),
                        )
                    })
                    .child(
                        div()
                            .id("share-link-toggle")
                            .cursor_pointer()
                            .rounded(radius(8.))
                            .px_2()
                            .py_1()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_color(th().accent)
                            .text_size(px(13.))
                            .hover(|d| d.bg(th().hover))
                            .child(icon(
                                if s.show_link { "x" } else { "link-2" },
                                15.,
                                th().accent,
                            ))
                            .child(if s.show_link {
                                tr("Annuler", "Cancel")
                            } else {
                                tr("Ouvrir un lien", "Open link")
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                let s = &mut this.sharing;
                                s.show_link = !s.show_link;
                                if s.show_link {
                                    s.url.update(cx, |input, cx| input.focus(window, cx));
                                }
                                cx.notify();
                            })),
                    ),
            );
        if s.show_link {
            header =
                header.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            field()
                                .flex_1()
                                .min_w(px(0.))
                                .child(Input::new(&s.url).appearance(false)),
                        )
                        .child(button("open-link", tr("Ouvrir", "Open"), true).on_click(
                            cx.listener(|this, _, w, cx| {
                                let url = this.sharing.url.read(cx).value().to_string();
                                this.open_share(&url, w, cx);
                            }),
                        )),
                );
        } else {
            header = header.child(
                field()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon("search", 14., th().text_pale))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&s.search).appearance(false)),
                    ),
            );
        }
        let links = s.links.clone();
        let mut rows = div()
            .id("shared-cards")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .px(px(14.))
            .pb(px(UNDER_BAR));
        let mut count = 0;
        self.row_rects.borrow_mut().clear();
        for (i, link) in links.into_iter().enumerate() {
            let note = self
                .notes
                .iter()
                .chain(&self.archived)
                .find(|n| n.id == link.source)
                .cloned()
                .unwrap_or_else(|| Note {
                    title: link.title.clone(),
                    ..Default::default()
                });
            if !query.is_empty()
                && !self.sharing.show_link
                && ![&note.title, &note.body, &link.name]
                    .into_iter()
                    .any(|part| part.to_lowercase().contains(&query))
            {
                continue;
            }
            count += 1;
            rows = rows.child(self.note_row(i, &note, 0., Some(link), cx));
        }
        if count == 0 {
            rows = rows.child(
                div()
                    .p_3()
                    .text_size(px(13.))
                    .text_color(th().text_pale)
                    .child(if self.sharing.links.is_empty() {
                        tr(
                            "Partage une note depuis son menu « … ».",
                            "Share a note from its “…” menu.",
                        )
                    } else {
                        tr("Aucune note", "No notes")
                    }),
            );
        }
        div()
            .flex()
            .flex_col()
            .h_full()
            .bg(th().main)
            .map(|d| {
                if split {
                    d.w(px(330.))
                        .flex_none()
                        .shadow(crate::ui::theme::pane_rule())
                } else {
                    d.w_full()
                }
            })
            .child(header)
            .child(rows)
            .into_any_element()
    }

    pub(super) fn render_sharing(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let split = window.viewport_size().width >= px(910.) && self.sharing.source.is_none();
        let list_only = !self.sharing.has_detail();
        if !split && list_only {
            return self.shared_list(false, cx);
        }
        let mut layout = div().size_full().flex();
        if split {
            layout = layout.child(self.shared_list(true, cx));
        }
        let detail = if list_only {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(th().text_pale)
                .child(tr("Choisis une note partagée", "Choose a shared note"))
                .into_any_element()
        } else {
            let detail = self.shared_detail(split, cx);
            if self.compact
                && self.more_tools
                && self.sharing.is_owner()
                && let Some(link) = &self.sharing.current
            {
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .bg(th().main)
                    .child(
                        self.owner_actions(link, cx)
                            .flex_none()
                            .px(px(16.))
                            .pt(px(12.)),
                    )
                    .child(div().flex_1().min_h(px(0.)).child(detail))
                    .into_any_element()
            } else {
                detail
            }
        };
        layout
            .child(div().flex_1().min_w(px(0.)).h_full().child(detail))
            .into_any_element()
    }

    fn share_tool(
        id: &'static str,
        glyph: &'static str,
        label: &'static str,
        tint: gpui::Hsla,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .px_2()
            .py_1()
            .text_size(px(13.))
            .text_color(tint)
            .cursor_pointer()
            .rounded(radius(7.))
            .hover(|d| d.bg(th().hover))
            .child(icon(glyph, 15., tint))
            .child(label)
    }

    fn owner_actions(&self, link: &Link, cx: &mut Context<Self>) -> gpui::Div {
        let original = link.source.clone();
        let target = link.invite.clone();
        div()
            .flex()
            .flex_wrap()
            .gap_3()
            .when(!original.is_empty(), |row| {
                row.child(
                    Self::share_tool(
                        "private",
                        "notebook",
                        tr("Original privé", "Private original"),
                        th().text,
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.open(&original, window, cx)),
                    ),
                )
            })
            .child(
                Self::share_tool(
                    "share-more",
                    "user-plus",
                    tr("Inviter", "Invite"),
                    th().accent,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.share_request("invite", json!({}), cx)),
                ),
            )
            .child(
                Self::share_tool(
                    "revoke",
                    "unlink",
                    tr("Arrêter le partage", "Stop sharing"),
                    th().danger,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.sharing.busy {
                        this.toast(tr("Enregistrement en cours", "Saving"));
                        return;
                    }
                    let target = target.clone();
                    cx.set_prompt_builder(|_, _, _, _, handle, window, cx| {
                        let view = cx.new(|cx| SharePrompt {
                            focus: cx.focus_handle(),
                            confirm: false,
                            link: None,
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
            )
    }

    fn shared_detail(&self, split: bool, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.sharing;
        let mut panel = div()
            .id("shares")
            .size_full()
            .overflow_y_scroll()
            .bg(th().main)
            .px(px(if self.compact { 16. } else { 28. }))
            .pt(px(if self.compact { 12. } else { 18. }))
            .pb(px(110.))
            .flex()
            .flex_col()
            .gap_3()
            .text_color(th().text);
        if !split && !self.compact {
            panel = panel.child(
                div().flex().child(
                    div()
                        .id("share-back")
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .text_color(th().accent)
                        .text_size(px(14.))
                        .child(icon("chevron-left", 17., th().accent))
                        .child(tr("Notes partagées", "Shared notes"))
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.share_screen(None, None, w, cx);
                        })),
                ),
            );
        }
        if s.busy && s.page.is_none() {
            return panel
                .child(tr("Connexion…", "Connecting…"))
                .into_any_element();
        }
        if !s.error.is_empty() {
            panel = panel.child(div().text_color(th().danger).child(s.error.clone()));
        }
        if s.page.is_none()
            && (s.saved_name.is_empty() || !s.error.is_empty())
            && (s.source.is_some() || s.current.is_some())
        {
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
                    if !self.compact {
                        panel = panel.child(self.owner_actions(link, cx));
                    }
                    panel = panel.child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .text_sm()
                            .text_color(th().text_pale)
                            .pb(px(14.))
                            .mb(px(5.))
                            .border_b_1()
                            .border_color(th().rule)
                            .child(format!(
                                "{} / {} {}",
                                page.used,
                                page.seats,
                                if page.seats == 1 {
                                    tr(
                                        "place occupée · un lien par personne",
                                        "seat used · one link per person",
                                    )
                                } else {
                                    tr(
                                        "places occupées · un lien par personne",
                                        "seats used · one link per person",
                                    )
                                }
                            ))
                            .when(
                                page.seats > page.used && (!self.compact || self.more_tools),
                                |row| {
                                    row.child(
                                        Self::share_tool(
                                            "new-seat",
                                            "user-plus",
                                            tr("Nouvelle place", "New seat"),
                                            th().text,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.share_request(
                                                    "invite",
                                                    json!({"additional":true}),
                                                    cx,
                                                )
                                            }),
                                        ),
                                    )
                                },
                            ),
                    );
                }
                panel = panel.child(
                    div()
                        .text_size(px(26.))
                        .line_height(px(36.))
                        .text_color(th().text_strong)
                        .font_weight(FontWeight::BOLD)
                        .child(page.title.clone()),
                );
                if !page.mine && page.mode == "read" {
                    panel = panel.child(tr("Lecture seule", "Read only"));
                }
                let mut legend = div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .text_size(px(13.))
                    .pb_3()
                    .border_b_1()
                    .border_color(th().rule)
                    .child(div().text_color(color(0)).child(format!(
                        "● {} · {}",
                        page.name,
                        tr("propriétaire", "owner")
                    )));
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
                panel = panel.child(legend);
                let draft = s.draft.read(cx).value().to_string();
                let mut tasks = Vec::new();
                let mut collect = |id, index, text: &str| {
                    tasks.extend(
                        analysis::tasks(text)
                            .into_iter()
                            .map(|task| (id, index, task)),
                    );
                };
                collect(0, 0, &page.body);
                for p in &page.posts {
                    collect(
                        p.id,
                        p.color,
                        if Some(p.id) == page.active {
                            &draft
                        } else {
                            &p.text
                        },
                    );
                }
                if page.active.is_none() {
                    collect(usize::MAX, seen.len(), &draft);
                }
                if !tasks.is_empty() {
                    let done = tasks.iter().filter(|(_, _, t)| t.done).count();
                    panel = panel.child(self.note_switch((done, tasks.len()), cx));
                    if s.tasks {
                        for (i, (post, index, t)) in tasks.into_iter().enumerate() {
                            let row = task_row(("shared-task", i), &t, self.task_scale());
                            let req =
                                json!({"post":post,"line":t.line,"done":!t.done,"label":t.text});
                            let row = row.when(
                                (page.mine || page.mode == "write") && !s.dirty && !s.busy,
                                |r| {
                                    r.on_click(cx.listener(move |this, _, _, cx| {
                                        this.share_request("task", req.clone(), cx)
                                    }))
                                },
                            );
                            // Keep the author stripe independent of the row’s hover radius.
                            panel = panel
                                .child(div().border_l_2().border_color(color(index)).child(row));
                        }
                        return panel.into_any_element();
                    }
                }
                let block = |id: usize, index, text: String| -> AnyElement {
                    let content = div()
                        .text_color(color(index))
                        .text_size(px(self.text_size))
                        .line_height(px(zoom::line(self.text_size)));
                    if !page.mine || text.is_empty() {
                        return content.child(text).into_any_element();
                    }
                    if let Some((post, state)) = &s.selection
                        && *post == id && state.read(cx).value().as_ref() == text
                    {
                        let editor = Editor::new(state).readonly(true).appearance(false)
                            .gutter_style(gpui_component::input::GutterStyle::default().with_gap(px(0.)))
                            .font_family(crate::ui::theme::font())
                            .text_size(px(self.text_size)).text_color(color(index))
                            .line_height(px(zoom::line(self.text_size)))
                            .h(px(160.)).w_full();
                        let tools = div().flex().gap_3()
                            .child(Self::share_tool("erase-selection", "trash-2",
                                tr("Effacer la sélection", "Erase selection"), th().danger)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let Some((post, state)) = &this.sharing.selection else { return };
                                    if *post != id || this.sharing.busy { return; }
                                    let range = state.read(cx).selected_range();
                                    let before = state.read(cx).value().to_string();
                                    if range.is_empty() {
                                        this.toast(tr("Sélectionne le texte à effacer", "Select the text to erase"));
                                        cx.notify();
                                        return;
                                    }
                                    let mut after = before.clone();
                                    after.replace_range(range, "");
                                    this.share_request("erase", json!({"post":id,"before":before,"text":after}), cx);
                                })))
                            .child(Self::share_tool("cancel-selection", "x", tr("Annuler", "Cancel"), th().text)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sharing.selection = None;
                                    cx.notify();
                                })));
                        return content.child(div().ml(px(-6.)).child(editor)).child(tools).into_any_element();
                    }
                    content.id(("shared-block", id)).cursor_text().child(text.clone())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let state = cx.new(|cx| EditorState::new(window, cx)
                                .line_number(false).folding(false).soft_wrap(true));
                            state.update(cx, |e, cx| e.set_value(text.clone(), window, cx));
                            this.sharing.selection = Some((id, state));
                            cx.notify();
                        })).into_any_element()
                };
                panel = panel.child(block(0, 0, page.body.clone()));
                let mut editing = false;
                let editor = |index| {
                    // GPUI 0.11 adds a 6 px inner inset even with the gutter disabled.
                    // Offset the whole input so caret, selection and text share one origin.
                    div().ml(px(-6.)).child(
                        Editor::new(&s.draft)
                            .gutter_style(
                                gpui_component::input::GutterStyle::default().with_gap(px(0.)),
                            )
                            .appearance(false)
                            .font_family(crate::ui::theme::font())
                            .h(px(260.))
                            .w_full()
                            .text_size(px(self.text_size))
                            .line_height(px(zoom::line(self.text_size)))
                            .text_color(color(index)),
                    )
                };
                for p in &page.posts {
                    if Some(p.id) == page.active {
                        editing = true;
                        panel = panel.child(editor(p.color));
                    } else {
                        panel = panel.child(block(p.id, p.color, p.text.clone()));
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
