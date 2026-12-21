//! The main window: rail (navigation, folders, hashtags), note list,
//! editor with its smart banners, tasks, settings, and the score
//! bar at the bottom.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AnimationExt, 
    AnyElement, App, AppContext, ClipboardItem, Context, Entity, FontWeight, HighlightStyle, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, PathPromptOptions, Render, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, prelude::FluentBuilder, px,
};
use gpui_component::input::{Editor, EditorState, Input, InputEvent, InputState, TextDecoration, TextDecorationCollection};

use calepin::analysis;
use calepin::i18n::{is_english, tr, trs};
use calepin::secrets::{self, Kind};
use calepin::store::{ImageInfo, Note, Store};
use calepin::totals;

#[path = "archive.rs"]
mod archive;
#[path = "sharing.rs"]
mod sharing;
#[path = "ai.rs"]
mod ai;
#[path = "inline.rs"]
mod inline;
#[path = "photos.rs"]
mod photos;
#[path = "trash.rs"]
mod trash;
#[path = "loops.rs"]
mod loops;
#[path = "zoom.rs"]
mod zoom;
#[path = "swipe.rs"]
mod swipe;

use super::scribble::{Scribble, ScribbleEvent};
use super::tags::{TagCompletion, TagList};
use super::theme::{Theme, alpha, apply_theme, frame, icon, radius, round, shadow, shadow_lg, th};

/// After this long with a note open, a multi-topic note gets the "split"
/// banner (its cut lines and scissors show right away).
const SPLIT_AFTER: Duration = Duration::from_secs(20);
const SAVE_DELAY: Duration = Duration::from_millis(500);
/// How long a clicked password stays visible.
const REVEAL_FOR: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Shared,
    Notes,
    Tasks,
    Loops,
    Photos,
    Trash,
    Settings,
}

/// The two tabs at the top of the list column.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListTab {
    Notes,
    /// Everything due across all notes.
    Due,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Filter {
    Archive,
    All,
    Tag(String),
    Folder(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskFilter {
    Todo,
    Done,
    All,
}

/// The animated counters of the bottom bar.
struct Score {
    words: usize,
    shown: f64,
    done: usize,
    total: usize,
    /// The last word gain, shown as "+N" for a moment.
    gain: Option<(i64, Instant)>,
    animating: bool,
}

/// What the analysis found in the open note (recomputed on each change).
#[derive(Default)]
struct Insights {
    bullets: Vec<std::ops::Range<usize>>,
    split: Option<Vec<analysis::Section>>,
    creds: Vec<secrets::Credential>,
    /// A list of amounts worth a total (its first line).
    total: Option<usize>,
}

pub struct Calepin {
    sharing: sharing::Sharing,
    store: Store,
    data_version: i64,
    notes: Vec<Note>,
    archived: Vec<Note>,
    archive_menu: bool,
    more_tools: bool,
    images: HashMap<String, Vec<ImageInfo>>,
    tags: TagList,
    folders: Vec<(String, usize)>,

    view: View,
    filter: Filter,
    task_filter: TaskFilter,
    /// Open loops of every note (« Boucles ouvertes »), and whether the older ones show.
    loops: Vec<loops::LoopItem>,
    loops_all: bool,
    selected: Option<String>,
    editor_base: Option<Note>,
    opened_at: Instant,

    title: Entity<InputState>,
    editor: Entity<EditorState>,
    search: Entity<InputState>,
    new_task: Entity<InputState>,
    relay_input: Entity<InputState>,
    join_input: Entity<InputState>,
    decorations: Option<TextDecorationCollection>,
    /// Holds the focus when no field does, so the shortcuts always work.
    idle_focus: gpui::FocusHandle,
    /// Text size: the settings' one, the open note's, and a zoom under way.
    text_default: f32,
    /// The task row being slid, and the settings' tasks to try it on (src/ui/swipe.rs).
    slide: Option<swipe::Slide>,
    slide_sample: String,
    text_size: f32,
    text_zoom: f32,
    /// True while the app itself sets the editor's text (no autosave).
    loading: bool,
    dirty: bool,
    save_seq: u64,

    insights: Insights,
    dismissed_bullets: HashSet<(String, usize)>,
    dismissed_split: HashSet<String>,
    revealed: HashMap<String, Instant>,
    pasted_image: Option<String>,

    score: Score,
    scribble: Option<Entity<Scribble>>,
    image_cache: HashMap<(String, i64), Arc<gpui::Image>>,
    toast: Option<(String, Instant)>,
    /// The notes list, drawn as a virtual list: its ids and a key to rebuild.
    list_state: gpui::ListState,
    list_ids: std::rc::Rc<Vec<String>>,
    list_key: u64,
    /// The clock toggle: the list as a timeline (a blue line, the days), and
    /// when it was last flipped (its slide in or out is drawn from that).
    timeline_on: bool,
    timeline_flips: usize,
    /// The timeline (the old Timeline view, now behind the clock): month
    /// headers, the days, the cards, as a virtual list; and its scrubber.
    timeline_list: gpui::ListState,
    timeline_rows: std::rc::Rc<Vec<TimelineRow>>,
    timeline_key: u64,
    timeline_scrub: std::rc::Rc<std::cell::Cell<gpui::Bounds<Pixels>>>,
    timeline_drag: Option<f32>,
    /// Serving, announcing and pulling (src/sync.rs); started once.
    sync: Option<calepin::sync::Node>,
    sync_applied: usize,
    claude: calepin::claude_link::Status,
    lang: String,

    // Assistant (src/ui/ai.rs): one of remember::SERVICES, chosen before the key is saved.
    api_key_input: Entity<InputState>,
    ia_choice: String,
    points: HashMap<String, Vec<calepin::remember::Point>>,
    /// Point lists already looked at: the ✨ stops shining.
    seen_points: HashSet<String>,
    ai_open: bool,
    /// Phone layout (narrow window): one column, the rail in a drawer.
    compact: bool,
    drawer: bool,
    /// Phone layout: the open note is shown instead of the list.
    phone_note: bool,
    /// Phone layout, in a note: its tasks instead of its text.
    phone_tasks: bool,
    /// The note's width changed: re-measure the room under its pictures.
    refit_pending: bool,
    /// The note was edited: its totals are checked at the next frame.
    totals_pending: bool,
    /// The text before its totals were last updated: an undo back to it stands.
    totals_before: String,
    ai_busy: HashSet<String>,
    ai_error: Option<String>,
    ai_seq: u64,
    list_tab: ListTab,

    // Inline pictures and credentials (src/ui/inline.rs)
    img_dims: HashMap<String, (u32, u32)>,
    hover_secret: Option<String>,
    /// « Modifier les codes »: the open note's passwords shown and editable
    /// (no pills over them) until « Cacher » or another note.
    reveal_secrets: bool,
    // Photos (src/ui/photos.rs)
    photo_open: Option<String>,
    photo_search: Entity<InputState>,
    photo_word_input: Entity<InputState>,
    // Confirmations
    confirm_delete: bool,
    confirm_empty: bool,
    confirm_purge: Option<String>,
    editor_scroll: gpui::Pixels,
    /// Window bounds of the editor's wrapper (for the inline overlay).
    editor_frame: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    /// Where the list's notes were drawn last frame (window coords, active?),
    /// for the frosted copy under the phone drawer.
    row_rects: std::rc::Rc<std::cell::RefCell<Vec<(gpui::Bounds<gpui::Pixels>, bool)>>>,
    drawer_frame: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
}

fn fmt_int(n: usize) -> String {
    let s = n.to_string();
    let sep = if is_english() { ',' } else { '\u{202f}' };
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

/// Room left at the bottom of scrolling views for the floating words /
/// tasks / sync bar (68 high, 8 from the edge, plus a little air).
pub(super) const UNDER_BAR: f32 = 88.;

fn local(ms: i64) -> chrono::DateTime<chrono::Local> {
    chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default().with_timezone(&chrono::Local)
}

const MOIS: [&str; 12] =
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const JOURS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

fn month_label(y: i32, m: u32) -> String {
    if is_english() { format!("{} {y}", MONTHS[m as usize - 1]) } else { format!("{} {y}", MOIS[m as usize - 1]) }
}

fn day_label(d: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let today = chrono::Local::now().date_naive();
    if d == today {
        return tr("Aujourd'hui", "Today").into();
    }
    if Some(d) == today.pred_opt() {
        return tr("Hier", "Yesterday").into();
    }
    let wd = d.weekday().num_days_from_monday() as usize;
    if is_english() {
        format!("{}, {} {}", DAYS[wd], MONTHS[d.month0() as usize], d.day())
    } else {
        format!("{} {} {}", JOURS[wd], d.day(), MOIS[d.month0() as usize])
    }
}

fn short_date(ms: i64) -> String {
    let d = local(ms);
    let today = chrono::Local::now().date_naive();
    if d.date_naive() == today {
        d.format("%H:%M").to_string()
    } else {
        use chrono::Datelike;
        if is_english() {
            format!("{} {}", &MONTHS[d.month0() as usize][..3], d.day())
        } else {
            format!("{} {}", d.day(), &MOIS[d.month0() as usize].chars().take(4).collect::<String>())
        }
    }
}

/// A small text button.
fn button(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, primary: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .py(px(5.))
        .rounded(radius(8.))
        .cursor_pointer()
        .text_size(px(13.))
        // EGA: blue for the chosen one, a black framed button otherwise.
        .bg(if primary { th().accent_fill } else if th().ega { th().surface } else { th().selected })
        .when(!primary, |d| d.shadow(frame(false)))
        .text_color(if primary { th().on_accent } else { th().text_strong })
        .hover(|s| s.opacity(0.85))
        .child(label.into())
}

fn field() -> gpui::Div {
    div().bg(th().field).shadow(frame(false)).rounded(radius(8.)).px(px(10.)).py(px(2.))
}

impl Calepin {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            app.update(cx, |this, cx| this.save_now(cx)).unwrap_or(true)
        });
        cx.on_app_quit(|this, cx| {
            let _ = this.save_now(cx);
            async {}
        }).detach();
        let store = Store::open_default().expect("database");
        let lang = store.meta("lang").unwrap_or_else(|| "auto".into());
        calepin::i18n::set_language(&lang);
        let text_default = zoom::default_size(&store);
        swipe::load(&store);
        let theme = Theme::from_id(&store.meta("theme").unwrap_or_default());
        apply_theme(theme, cx);

        let tags: TagList = Rc::new(std::cell::RefCell::new(Vec::new()));
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Titre", "Title")));
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .soft_wrap(true)
                .placeholder(tr("Écris… #hashtag pour classer, - pour une liste", "Write… #hashtag to file, - for a list"))
        });
        let provider = Rc::new(TagCompletion { tags: tags.clone() });
        editor.update(cx, |e, cx| {
            e.lsp_mut().completion_provider = Some(provider);
            cx.notify();
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Rechercher", "Search")));
        let new_task = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Nouvelle tâche…", "New task…")));
        let peers = calepin::sync::manual_peers(&store).join(", ");
        let relay_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr("ex. : mon-serveur.tail1234.ts.net", "e.g. mon-serveur.tail1234.ts.net"))
        });
        relay_input.update(cx, |s, cx| s.set_value(peers, window, cx));
        let join_input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Code à 6 chiffres", "6-digit code")));
        let api_key_input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Clé API", "API key")).masked(true));
        let ia_choice = calepin::remember::service_of(
            store.meta("ia_service").as_deref(),
            store.meta("ia_api_key").or_else(|| store.meta("claude_api_key")).as_deref(),
        )
        .to_string();
        let photo_search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Chercher (mots, note…)", "Search (words, note…)")));
        let photo_word_input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Ajouter un mot…", "Add a word…")));
        cx.subscribe_in(&photo_search, window, |_: &mut Self, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&photo_word_input, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.add_photo_word(window, cx);
            }
        })
        .detach();

        cx.subscribe_in(&editor, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::Change) && !this.loading {
                Self::continue_tasks(&this.editor, window, cx);
                this.edited(cx);
            }
        })
        .detach();
        // The cut lines are drawn over the editor: follow its scrolling.
        // Only on a real scroll: the editor notifies on every frame it paints.
        cx.observe(&editor, |this: &mut Self, editor, cx| {
            let y = editor.read(cx).scroll_offset().y;
            if this.editor_scroll != y {
                if std::env::var_os("CALEPIN_DEBUG_RENDERS").is_some() {
                    eprintln!("scroll {:?} -> {:?}", this.editor_scroll, y);
                }
                this.editor_scroll = y;
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&title, window, |this: &mut Self, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) && !this.loading {
                this.edited(cx);
            }
        })
        .detach();
        cx.subscribe_in(&search, window, |this: &mut Self, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                if this.view != View::Notes {
                    this.view = View::Notes;
                }
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&new_task, window, |this: &mut Self, state, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                let text = state.read(cx).value().trim().to_string();
                if !text.is_empty() && this.add_task(&text, window, cx) {
                    state.update(cx, |s, cx| s.set_value("", window, cx));
                }
            }
        })
        .detach();

        let mut this = Calepin {
            sharing: sharing::Sharing::new(&store, window, cx),
            data_version: store.data_version(),
            store,
            notes: vec![],
            archived: vec![],
            archive_menu: false,
            more_tools: false,
            images: HashMap::new(),
            tags,
            folders: vec![],
            view: View::Notes,
            filter: Filter::All,
            task_filter: TaskFilter::Todo,
            loops: Vec::new(),
            loops_all: false,
            selected: None,
            editor_base: None,
            opened_at: Instant::now(),
            title,
            editor,
            search,
            new_task,
            relay_input,
            join_input,
            decorations: None,
            idle_focus: cx.focus_handle(),
            text_default,
            slide: None,
            slide_sample: swipe::sample(),
            text_size: text_default,
            text_zoom: 0.,
            loading: false,
            dirty: false,
            save_seq: 0,
            insights: Insights::default(),
            dismissed_bullets: HashSet::new(),
            dismissed_split: HashSet::new(),
            revealed: HashMap::new(),
            pasted_image: None,
            score: Score { words: 0, shown: 0., done: 0, total: 0, gain: None, animating: false },
            scribble: None,
            image_cache: HashMap::new(),
            toast: None,
            list_state: gpui::ListState::new(0, gpui::ListAlignment::Top, px(600.)),
            list_ids: Default::default(),
            list_key: 0,
            timeline_on: false,
            timeline_flips: 0,
            timeline_list: gpui::ListState::new(0, gpui::ListAlignment::Top, px(600.)),
            timeline_rows: Default::default(),
            timeline_key: 0,
            timeline_scrub: Default::default(),
            timeline_drag: None,
            sync: None,
            sync_applied: 0,
            claude: calepin::claude_link::status(),
            lang,
            api_key_input,
            ia_choice,
            points: HashMap::new(),
            seen_points: HashSet::new(),
            ai_open: false,
            compact: false,
            drawer: false,
            phone_note: false,
            phone_tasks: false,
            refit_pending: false,
            totals_pending: false,
            totals_before: String::new(),
            ai_busy: HashSet::new(),
            ai_error: None,
            ai_seq: 0,
            list_tab: ListTab::Notes,
            img_dims: HashMap::new(),
            hover_secret: None,
            reveal_secrets: false,
            photo_open: None,
            photo_search,
            photo_word_input,
            confirm_delete: false,
            confirm_empty: false,
            confirm_purge: None,
            editor_scroll: px(0.),
            editor_frame: Default::default(),
            row_rects: Default::default(),
            drawer_frame: Default::default(),
        };
        this.reload(cx);
        this.score.shown = this.score.words as f64;
        if this.notes.is_empty() && this.archived.is_empty() {
            this.welcome(window, cx);
        }
        // On a phone, start on the list (not on the note selected for the desktop).
        this.phone_note = false;
        ICON_IS_WHITE.store(this.store.meta("icone").as_deref() == Some("blanche"), std::sync::atomic::Ordering::Relaxed);
        this.test_state(window, cx);
        this.first_run_link();
        this.start_watch(cx);
        this.start_sync();
        this
    }

    // ------------------------------------------------------------ data

    /// Reloads everything from the database (after an import, a sync or an
    /// edit made through MCP).
    fn reload(&mut self, cx: &mut Context<Self>) {
        let reload_started = std::time::Instant::now();
        self.notes = self.store.notes().unwrap_or_default();
        self.notes.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.modified.cmp(&a.modified)));
        let now = calepin::store::now_ms();
        (self.archived, self.notes) = std::mem::take(&mut self.notes).into_iter().partition(|n| n.archived(now));
        self.images.clear();
        for i in self.store.all_images().unwrap_or_default() {
            self.images.entry(i.note_id.clone()).or_default().push(i);
        }
        *self.tags.borrow_mut() = self.store.hashtag_counts().unwrap_or_default();
        // Every folder with its notes (subfolders included), and the parent
        // folders that only hold subfolders, so the tree shows whole.
        let mut f: BTreeMap<String, usize> = BTreeMap::new();
        for n in &self.notes {
            let parts: Vec<&str> = n.folder.split('/').filter(|p| !p.is_empty()).collect();
            for k in 1..=parts.len() {
                *f.entry(parts[..k].join("/")).or_default() += 1;
            }
        }
        self.folders = f.into_iter().collect();
        self.points = self.notes.iter().map(|n| (n.id.clone(), self.store.points_of(&n.id).unwrap_or_default())).collect();
        self.loops = loops::collect(&self.notes);
        self.data_version = self.store.data_version();
        if std::env::var_os("CALEPIN_DEBUG_RENDERS").is_some() {
            eprintln!("reload in {:?}", reload_started.elapsed());
        }
        self.update_score(cx);
    }

    fn update_score(&mut self, cx: &mut Context<Self>) {
        let words: usize = self.notes.iter().map(|n| analysis::word_count(&n.title) + analysis::word_count(&n.body)).sum();
        let tasks: Vec<analysis::Task> = self.notes.iter().flat_map(|n| analysis::tasks(&n.body)).collect();
        self.score.done = tasks.iter().filter(|t| t.done).count();
        self.score.total = tasks.len();
        if words != self.score.words {
            let delta = words as i64 - self.score.words as i64;
            if self.score.words > 0 && delta > 0 {
                self.score.gain = Some((delta, Instant::now()));
            }
            self.score.words = words;
            self.animate_score(cx);
        }
    }

    /// Rolls the displayed word count toward the real one, like an odometer.
    fn animate_score(&mut self, cx: &mut Context<Self>) {
        if self.score.animating {
            return;
        }
        self.score.animating = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let done = this
                    .update(cx, |this, cx| {
                        let target = this.score.words as f64;
                        let diff = target - this.score.shown;
                        if diff.abs() < 0.5 {
                            this.score.shown = target;
                            this.score.animating = false;
                        } else {
                            this.score.shown += diff * 0.12 + diff.signum() * 0.4;
                            if (target - this.score.shown).signum() != diff.signum() {
                                this.score.shown = target;
                            }
                        }
                        cx.notify();
                        !this.score.animating
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    /// Polls for outside changes (MCP server, sync thread), expires toasts
    /// and revealed passwords, and wakes the split suggestion.
    fn start_watch(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(1000)).await;
                let alive = this
                    .update_in(cx, |this, window, cx| {
                        this.poll_share(window, cx);
                        let applied = this.sync.as_ref().map_or(0, |n| n.applied_total());
                        let now = calepin::store::now_ms();
                        let external_change = this.store.data_version() != this.data_version;
                        if external_change {
                            this.sharing.refresh(&this.store);
                        }
                        if external_change || applied != this.sync_applied
                            || this.notes.iter().any(|n| n.archived(now)) {
                            this.sync_applied = applied;
                            this.reload(cx);
                            this.refresh_open_note(window, cx);
                        }
                        this.revealed.retain(|_, t| t.elapsed() < REVEAL_FOR);
                        if this.toast.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(4)) {
                            this.toast = None;
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_sync(&mut self) {
        // Server mode: the always-on service syncs; the window just shows the notes.
        if calepin::server_mode::is_server(&self.store) {
            return;
        }
        if self.sync.is_none() {
            self.sync = Some(calepin::sync::Node::start(self.store.dir().to_path_buf()));
        }
    }

    /// A local change: peers on the network pull it right away.
    fn kick_sync(&self) {
        if let Some(n) = &self.sync {
            n.changed(&self.store);
        }
    }

    /// The sync line of the bottom bar.
    fn sync_status(&self) -> String {
        let Some(n) = &self.sync else { return String::new() };
        if calepin::sync::current(&self.store).is_none() {
            return String::new();
        }
        let st = n.status();
        let mut parts = st.splitn(4, ' ');
        match parts.next() {
            Some("ok") => {
                let (reached, peers, at) = (parts.next().unwrap_or("0"), parts.next().unwrap_or("0"), parts.next().unwrap_or(""));
                trs(format!("Synchro {at} · {reached}/{peers} appareil(s)"), format!("Synced {at} · {reached}/{peers} device(s)"))
            }
            Some("err") => trs(format!("Synchro : {}", &st[4..]), format!("Sync: {}", &st[4..])),
            _ => tr("Synchro : cherche tes appareils…", "Sync: looking for your devices…").into(),
        }
    }

    /// The very first launch: connect the MCP server to every assistant found.
    fn first_run_link(&mut self) {
        // CALEPIN_NO_LINK: test runs must not register a build-folder path.
        if self.store.meta("claude_linked").is_none() && std::env::var_os("CALEPIN_NO_LINK").is_none() && sandbox_mcp().is_none() {
            let msgs = calepin::claude_link::link_all();
            eprintln!("calepin : {}", msgs.join(" ; "));
            let _ = self.store.set_meta("claude_linked", "1");
            self.claude = calepin::claude_link::status();
        }
    }

    /// « Ouvrir au démarrage » from the Flatpak: the desktop's portal does it, and may ask first.
    fn portal_autostart(&mut self, on: bool, cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { calepin::flatpak::request_autostart(on) }).await;
            let _ = this.update(cx, |this, cx| {
                let done = match answer {
                    Ok(true) => set_autostart(on),
                    Ok(false) => Err(tr("Refusé par le bureau", "Refused by the desktop").into()),
                    Err(e) => Err(e),
                };
                if let Err(e) = done {
                    this.toast(e);
                }
                cx.notify();
            });
        })
        .detach();
        #[cfg(not(target_os = "linux"))]
        let _ = (on, cx);
    }

    fn welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = if is_english() {
            "Welcome to Calepin! #welcome\n\nWhat it does on its own:\n- type # and your hashtags autocomplete\n- write a list any way you like and it offers to turn it into tasks\n- paste a screenshot and scribble on it\n- a password in a note? It asks, then hides it\n\n- [ ] Import my Standard Notes (Settings)\n- [ ] Connect another device with a code\n"
        } else {
            "Bienvenue dans Calepin! #bienvenue\n\nCe qu'il fait tout seul :\n- tape # et tes hashtags se complètent\n- écris une liste n'importe comment et il propose d'en faire des tâches\n- colle une capture d'écran et gribouille dessus\n- un mot de passe dans une note? Il te demande, puis le cache\n\n- [ ] Importer mes notes Standard Notes (Réglages)\n- [ ] Brancher un autre appareil avec un code\n"
        };
        let mut n = Note::new("Calepin", body, "");
        if !self.persist(&mut n, cx) { return; }
        self.reload(cx);
        self.open(&n.id, window, cx);
        self.view = View::Notes;
    }

    /// Development screenshots: CALEPIN_OPEN=<title>, CALEPIN_VIEW=tasks|settings,
    /// CALEPIN_TAB=due, CALEPIN_AI_OPEN=1, CALEPIN_SPLIT_NOW=1.
    fn test_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(t) = std::env::var("CALEPIN_OPEN")
            && let Some(id) = self.notes.iter().find(|n| n.title.starts_with(&t)).map(|n| n.id.clone())
        {
            self.open(&id, window, cx);
        }
        match std::env::var("CALEPIN_VIEW").as_deref() {
            Ok("tasks") => self.view = View::Tasks,
            Ok("loops") => self.view = View::Loops,
            Ok("settings") => self.view = View::Settings,
            Ok("notes") => self.view = View::Notes,
            Ok("photos") => self.view = View::Photos,
            Ok("trash") => self.view = View::Trash,
            _ => {}
        }
        if std::env::var("CALEPIN_TIMELINE").as_deref() == Ok("1") {
            self.timeline_on = true;
            cx.notify();
        }
        if std::env::var("CALEPIN_TAB").as_deref() == Ok("due") {
            self.list_tab = ListTab::Due;
            self.view = View::Notes;
        }
        if std::env::var_os("CALEPIN_PHONE_TASKS").is_some() {
            self.phone_tasks = true;
        }
        if std::env::var_os("CALEPIN_AI_OPEN").is_some() {
            self.ai_open = true;
        }
        if std::env::var_os("CALEPIN_SPLIT_NOW").is_some() {
            self.opened_at = Instant::now() - SPLIT_AFTER;
        }
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    // ---------------------------------------------------------- notes

    fn current(&self) -> Option<&Note> {
        self.selected.as_ref().and_then(|id| self.notes.iter().chain(&self.archived).find(|n| &n.id == id))
    }

    fn open(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_now(cx) { return; }
        let Some(n) = self.notes.iter().chain(&self.archived).find(|n| n.id == id).cloned() else { return };
        self.archive_menu = false;
        self.more_tools = false;
        self.confirm_delete = false;
        self.selected = Some(n.id.clone());
        self.reveal_secrets = false;
        self.opened_at = Instant::now();
        self.pasted_image = None;
        self.ai_open = false;
        self.phone_note = true;
        self.phone_tasks = false;
        self.set_editor(&n.title, &n.body, window, cx);
        self.schedule_ai(cx);
        if self.view != View::Notes {
            self.view = View::Notes;
        }
        cx.notify();
    }

    fn set_editor(&mut self, title: &str, body: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.editor_base = self.current().cloned().map(|mut n| {
            n.title = title.into();
            n.body = body.into();
            n
        });
        self.load_text_size();
        self.loading = true;
        self.title.update(cx, |s, cx| s.set_value(title.to_string(), window, cx));
        let text = self.to_editor(body);
        self.editor.update(cx, |s, cx| s.set_value(text, window, cx));
        self.loading = false;
        self.analyze(cx);
    }

    /// After an outside change: the open note follows, unless it is being edited.
    fn refresh_open_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dirty {
            return;
        }
        let Some(n) = self.current().cloned() else {
            self.selected = None;
            return;
        };
        let body = self.editor_body(cx);
        let title = self.title.read(cx).value().to_string();
        if body != n.body || title != n.title {
            self.set_editor(&n.title, &n.body, window, cx);
        }
    }

    fn new_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_now(cx) { return; }
        if self.filter == Filter::Archive { self.filter = Filter::All; }
        let folder = match &self.filter {
            Filter::Folder(f) => f.clone(),
            _ => String::new(),
        };
        let body = match &self.filter {
            Filter::Tag(t) => format!("\n\n#{t}"),
            _ => String::new(),
        };
        let mut n = Note::new("", &body, &folder);
        if !self.persist(&mut n, cx) { return; }
        self.reload(cx);
        self.open(&n.id, window, cx);
        self.editor.update(cx, |s, cx| s.focus(window, cx));
    }

    fn delete_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_now(cx) { return; }
        if let Some(id) = self.selected.clone() {
            if let Err(e) = self.store.delete_note(&id) {
                self.save_error(e, cx);
                return;
            }
            self.selected = None;
            self.reload(cx);
            self.set_editor("", "", window, cx);
            self.toast(tr("Note mise à la corbeille", "Note moved to trash"));
            self.kick_sync();
        }
    }

    /// Called on every keystroke: schedule a save, re-run the analysis.
    fn edited(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_none() { return; }
        self.dirty = true;
        self.analyze(cx);
        self.schedule_save(SAVE_DELAY, cx);
        cx.notify();
    }

    fn schedule_save(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.save_seq += 1;
        let seq = self.save_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |this, cx| {
                if this.save_seq == seq && this.save_now(cx) {
                    this.totals_pending = true;
                    cx.notify();
                }
            });
        }).detach();
    }

    fn save_error(&mut self, e: anyhow::Error, cx: &mut Context<Self>) {
        eprintln!("Calepin: {e:#}");
        self.toast(tr("Échec de l’enregistrement", "Could not save changes"));
        cx.notify();
    }

    fn persist(&mut self, n: &mut Note, cx: &mut Context<Self>) -> bool {
        if let Err(e) = self.store.save_note(n) {
            self.save_error(e, cx);
            return false;
        }
        true
    }

    fn save_now(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.dirty {
            return true;
        }
        let Some(id) = self.selected.clone() else { return false };
        let title = self.title.read(cx).value().to_string();
        let Some(base) = self.editor_base.as_ref().filter(|n| n.id == id) else {
            self.save_error(anyhow::anyhow!("missing editor state"), cx);
            return false;
        };
        let n = match self.store.save_editor(base, title, self.editor_body(cx)) {
            Ok(n) => n,
            Err(e) => {
                self.save_error(e, cx);
                self.schedule_save(Duration::from_secs(3), cx);
                return false;
            }
        };
        self.dirty = false;
        self.editor_base = Some(n.clone());
        if n.id != id {
            self.selected = Some(n.id);
            self.reload(cx);
            self.toast(tr("Note modifiée ailleurs. Brouillon enregistré dans une copie.", "Note changed elsewhere. Draft saved as a copy."));
            self.kick_sync();
            cx.notify();
            // Cancel the pending action (e.g. delete) on the new copy.
            return false;
        }
        if self.archived.iter().any(|x| x.id == id) {
            self.reload(cx);
        } else if let Some(slot) = self.notes.iter_mut().find(|x| x.id == id) {
            *slot = n;
        }
        *self.tags.borrow_mut() = self.store.hashtag_counts().unwrap_or_default();
        self.data_version = self.store.data_version();
        self.update_score(cx);
        self.kick_sync();
        self.schedule_ai(cx);
        true
    }

    /// Hashtag colors, hidden passwords, and the suggestions.
    fn analyze(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        let body = inline::to_body(&text);
        let marks = self.current().map(|n| n.secrets.clone()).unwrap_or_default();
        self.insights = Insights {
            bullets: analysis::bullet_runs(&body).into_iter().filter(|r| !r.clone().any(|l| totals::counted(&body, l))).collect(),
            split: analysis::split_suggestion(&body),
            creds: secrets::detect(&body),
            total: totals::offer(&body),
        };
        let mut decos: Vec<TextDecoration> = analysis::tag_matches(&text)
            .into_iter()
            .map(|m| {
                TextDecoration::new(m.range, HighlightStyle { color: Some(th().tag), font_weight: Some(FontWeight::MEDIUM), ..Default::default() })
            })
            .collect();
        // A picture's own line is covered by the picture: hide its text.
        // A total stands out.
        let mut off = 0;
        for line in text.split_inclusive('\n') {
            if totals::is_total(line) {
                let r = off..off + line.trim_end_matches('\n').len();
                decos.push(TextDecoration::new(r, HighlightStyle { color: Some(th().accent), font_weight: Some(FontWeight::BOLD), ..Default::default() }));
            }
            if inline::picture_id(line).is_some() {
                let r = off..off + line.trim_end_matches('\n').len();
                decos.push(TextDecoration::new(r, HighlightStyle { color: Some(th().main), ..Default::default() }));
            }
            off += line.len();
        }
        let _ = &marks;
        match &self.decorations {
            Some(coll) => coll.set(decos, cx),
            None => {
                let coll = self.editor.update(cx, |e, cx| e.create_decorations_collection(decos, cx));
                self.decorations = Some(coll);
            }
        }
    }

    /// Replaces the open note's body (task toggles, conversions, splits).
    /// Enter at the end of a "- item" line typed under a task: that line
    /// becomes "- [ ] item" too (see `analysis::continue_tasks`). The edit
    /// is one undo step, and the cursor stays at the start of the new line.
    fn continue_tasks(editor: &Entity<EditorState>, window: &mut Window, cx: &mut Context<Self>) {
        let (text, cur) = {
            let e = editor.read(cx);
            (e.value().to_string(), e.cursor())
        };
        if cur == 0 || cur > text.len() || text.as_bytes()[cur - 1] != b'\n' {
            return;
        }
        let end = cur - 1;
        let start = text[..end].rfind('\n').map_or(0, |i| i + 1);
        if start == 0 {
            return;
        }
        let prev_start = text[..start - 1].rfind('\n').map_or(0, |i| i + 1);
        let Some(new) = analysis::continue_tasks(&text[prev_start..start - 1], &text[start..end]) else { return };
        let after = cur - (end - start) + new.len();
        editor.update(cx, |s, cx| {
            s.set_selected_range(start..end, cx);
            s.replace(new, window, cx);
            s.set_selected_range(after..after, cx);
        });
    }

    fn replace_body(&mut self, body: String, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.loading = true;
        let text = self.to_editor(&body);
        self.editor.update(cx, |s, cx| s.set_value(text, window, cx));
        self.loading = false;
        self.edited(cx);
        self.save_now(cx)
    }

    /// Brings the open note's totals up to date once typing pauses, changing
    /// only what differs: the cursor stays where it was.
    fn refresh_totals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        if text == self.totals_before {
            return;
        }
        let Some(body) = totals::refresh(&inline::to_body(&text), is_english()) else { return };
        self.totals_before = text;
        self.edit_body(&body, window, cx);
    }

    /// Changes the body where it differs, as one edit that Ctrl+Z takes back:
    /// the cursor stays where it was.
    fn edit_body(&mut self, body: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (text, cur) = {
            let e = self.editor.read(cx);
            (e.value().to_string(), e.cursor())
        };
        let new = self.to_editor(body);
        let mut start = text.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        while !text.is_char_boundary(start) || !new.is_char_boundary(start) {
            start -= 1;
        }
        let most = text.len().min(new.len()) - start;
        let mut tail = text.bytes().rev().zip(new.bytes().rev()).take(most).take_while(|(a, b)| a == b).count();
        while !text.is_char_boundary(text.len() - tail) || !new.is_char_boundary(new.len() - tail) {
            tail -= 1;
        }
        let end = text.len() - tail;
        let after = if cur <= start { cur } else if cur >= end { new.len() - (text.len() - cur) } else { start };
        let piece = new[start..new.len() - tail].to_string();
        self.editor.update(cx, |s, cx| {
            s.set_selected_range(start..end, cx);
            s.replace(piece, window, cx);
            s.set_selected_range(after..after, cx);
        });
    }

    /// « Oui »: the total goes under the amounts, the cursor on the empty
    /// line between them.
    fn add_total(&mut self, list: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((body, line)) = totals::add(&self.editor_body(cx), list, is_english()) else { return };
        self.edit_body(&body, window, cx);
        self.cursor_to_line_end(line, window, cx);
    }

    /// The text takes the keyboard, the cursor at the end of a line of the body.
    fn cursor_to_line_end(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        // The line's place in the editor, which has spacer lines of its own.
        let (mut off, mut left) = (0, line);
        for l in text.split_inclusive('\n') {
            let own = l.trim_end_matches('\n');
            if !inline::is_spacer(own) {
                if left == 0 {
                    off += own.len();
                    break;
                }
                left -= 1;
            }
            off += l.len();
        }
        self.editor.update(cx, |s, cx| {
            s.set_selected_range(off..off, cx);
            s.focus(window, cx);
        });
    }

    /// The body's lines under the cursor or the selection (first, last), and
    /// whether something is selected.
    fn selected_lines(&self, cx: &App) -> (usize, usize, bool) {
        let e = self.editor.read(cx);
        let (text, sel) = (e.value().to_string(), e.selected_range());
        let line = |at: usize| text[..at.min(text.len())].split('\n').filter(|l| !inline::is_spacer(l)).count().saturating_sub(1);
        let selected = !sel.is_empty();
        // A selection that stops at the start of a line doesn't take that line.
        let end = if selected && text[..sel.end].ends_with('\n') { sel.end - 1 } else { sel.end };
        let first = line(sel.start);
        (first, line(end).max(first), selected)
    }

    /// The Σ button: a total under the amounts, even after a « Non merci ».
    fn total_button(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = self.editor_body(cx);
        match totals::to_add(&body, self.selected_lines(cx).0) {
            Some(list) => self.add_total(list, window, cx),
            None if body.lines().any(totals::is_total) => {
                self.toast(tr("Le total est déjà là : il se met à jour tout seul", "The total is already there: it updates by itself"))
            }
            None => self.toast(tr("Aucun montant à additionner", "No amounts to add up")),
        }
        cx.notify();
    }

    /// The list button: the selection, the bullets or the paragraph become tasks.
    fn list_button(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (first, last, selected) = self.selected_lines(cx);
        match analysis::make_tasks(&self.editor_body(cx), first, last, selected) {
            Some((body, at)) => {
                self.edit_body(&body, window, cx);
                match at {
                    Some(line) => self.cursor_to_line_end(line, window, cx),
                    None => self.toast(tr("Transformé en tâches", "Turned into tasks")),
                }
            }
            None => self.toast(tr("Rien à mettre en liste", "Nothing to turn into a list")),
        }
        cx.notify();
    }

    /// The scissors button: the selection becomes a note of its own;
    /// without one, the note is split by topic, even after a « Plus tard ».
    fn split_button(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (first, last, selected) = self.selected_lines(cx);
        if selected {
            match analysis::cut_out(&self.editor_body(cx), first, last) {
                Some(sec) => self.cut_section(sec, window, cx),
                None => self.toast(tr("Sélectionne une partie de la note, pas toute la note", "Select part of the note, not all of it")),
            }
        } else if self.insights.split.is_some() {
            self.split_current(window, cx);
        } else {
            self.toast(tr(
                "Un seul sujet : sélectionne le passage à séparer",
                "One topic only: select the passage to split off",
            ));
        }
        cx.notify();
    }

    fn set_secret_answer(&mut self, value: &str, is_password: bool, cx: &mut Context<Self>) {
        if !self.save_now(cx) { return; }
        let Some(id) = self.selected.clone() else { return };
        let Some(mut n) = self.store.note(&id).ok().flatten() else { return };
        let fp = secrets::fingerprint(value);
        n.secrets.yes.retain(|f| f != &fp);
        n.secrets.no.retain(|f| f != &fp);
        if is_password { n.secrets.yes.push(fp) } else { n.secrets.no.push(fp) }
        if !self.persist(&mut n, cx) { return; }
        if self.archived.iter().any(|x| x.id == id) {
            self.reload(cx);
        } else if let Some(slot) = self.notes.iter_mut().find(|x| x.id == id) {
            *slot = n;
        }
        self.data_version = self.store.data_version();
        self.analyze(cx);
        self.kick_sync();
        cx.notify();
    }

    fn copy(&mut self, value: &str, what: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
        self.toast(trs(format!("{what} copié"), format!("{what} copied")));
        cx.notify();
    }

    fn commit_split(&mut self, cur: &Note, body: String, additions: &[Note], window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Err(e) = self.store.split_note(cur, body.clone(), additions) {
            self.save_error(e, cx);
            return false;
        }
        self.reload(cx);
        self.set_editor(&cur.title, &body, window, cx);
        self.totals_pending = true;
        self.kick_sync();
        self.schedule_ai(cx);
        true
    }

    /// Splits the open note by topic: the first section stays, the others
    /// become new notes filed where notes with the same hashtags live.
    fn split_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sections) = self.insights.split.clone() else { return };
        if !self.save_now(cx) { return; }
        let Some(cur) = self.current().cloned() else { return };
        let body = cur.body.clone();
        let index: Vec<(String, Vec<String>)> =
            self.notes.iter().filter(|n| n.id != cur.id).map(|n| (n.folder.clone(), analysis::hashtags(&n.body))).collect();
        let mut additions = Vec::new();
        for s in sections.iter().skip(1) {
            let text = analysis::section_text(&body, &s.lines);
            let folder = analysis::folder_for_tags(&index, &s.tags).unwrap_or_else(|| cur.folder.clone());
            let mut n = Note::new(&s.title, &text, &folder);
            n.secrets = cur.secrets.clone();
            additions.push(n);
        }
        let first = analysis::section_text(&body, &sections[0].lines);
        let created = additions.len();
        if !self.commit_split(&cur, first, &additions, window, cx) { return; }
        self.toast(trs(format!("{created} nouvelle(s) note(s) créée(s) et classée(s)"), format!("{created} new note(s) created and filed")));
        cx.notify();
    }

    /// The scissors of one cut line: the topic that starts there becomes a
    /// note of its own (filed like the others), the rest stays.
    pub(super) fn split_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sections) = self.insights.split.clone() else { return };
        let Some(sec) = sections.get(index).cloned() else { return };
        self.cut_section(sec, window, cx);
    }

    /// One section leaves the open note for a note of its own, filed where
    /// notes with its hashtags live.
    fn cut_section(&mut self, sec: analysis::Section, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_now(cx) { return; }
        let Some(cur) = self.current().cloned() else { return };
        let body = cur.body.clone();
        let index_notes: Vec<(String, Vec<String>)> =
            self.notes.iter().filter(|n| n.id != cur.id).map(|n| (n.folder.clone(), analysis::hashtags(&n.body))).collect();
        let text = analysis::section_text(&body, &sec.lines);
        let folder = analysis::folder_for_tags(&index_notes, &sec.tags).unwrap_or_else(|| cur.folder.clone());
        let mut n = Note::new(&sec.title, &text, &folder);
        n.secrets = cur.secrets.clone();
        let rest: Vec<&str> = body.lines().enumerate().filter(|(i, _)| !sec.lines.contains(i)).map(|(_, l)| l).collect();
        if !self.commit_split(&cur, rest.join("\n").trim_end().to_string(), &[n], window, cx) { return; }
        let place = if folder.is_empty() { String::new() } else { format!(" ({folder})") };
        self.toast(trs(format!("« {} » est maintenant une note{place}", sec.title), format!("“{}” is now a note of its own{place}", sec.title)));
        cx.notify();
    }

    fn convert_bullets(&mut self, run: std::ops::Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let body = self.editor_body(cx);
        if !self.replace_body(analysis::bullets_to_tasks(&body, run), window, cx) { return; }
        self.toast(tr("Transformé en tâches", "Turned into tasks"));
    }

    fn toggle_task(&mut self, note_id: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_deref() == Some(note_id) {
            let body = self.editor_body(cx);
            if !self.replace_body(analysis::toggle_task(&body, line), window, cx) { return; }
        } else if let Some(mut n) = self.store.note(note_id).ok().flatten() {
            n.body = analysis::toggle_task(&n.body, line);
            if !self.persist(&mut n, cx) { return; }
            self.kick_sync();
        }
        self.reload(cx);
        cx.notify();
    }

    /// Sends a task to the bottom of its list.
    fn task_to_bottom(&mut self, note_id: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_deref() == Some(note_id) {
            let body = self.editor_body(cx);
            let moved = analysis::task_to_bottom(&body, line);
            if moved == body {
                return;
            }
            if !self.replace_body(moved, window, cx) { return; }
        } else if let Some(mut n) = self.store.note(note_id).ok().flatten() {
            let moved = analysis::task_to_bottom(&n.body, line);
            if moved == n.body {
                return;
            }
            n.body = moved;
            if !self.persist(&mut n, cx) { return; }
            self.kick_sync();
        }
        self.reload(cx);
        cx.notify();
    }

    /// Marks every task of a note as done.
    fn check_all_tasks(&mut self, note_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let all_done = |body: &str| {
            analysis::tasks(body).iter().filter(|t| !t.done).fold(body.to_string(), |b, t| analysis::set_task(&b, t.line, Some(true)))
        };
        if self.selected.as_deref() == Some(note_id) {
            let body = self.editor_body(cx);
            if !self.replace_body(all_done(&body), window, cx) { return; }
        } else if let Some(mut n) = self.store.note(note_id).ok().flatten() {
            n.body = all_done(&n.body);
            if !self.persist(&mut n, cx) { return; }
            self.kick_sync();
        }
        self.toast(tr("Toutes les tâches sont faites", "All tasks done"));
        self.reload(cx);
        cx.notify();
    }

    fn add_task(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.save_now(cx) { return false; }
        let mut n = match calepin::mcp::tasks_note(&self.store) {
            Ok(n) => n,
            Err(e) => {
                self.save_error(e, cx);
                return false;
            }
        };
        if !n.body.is_empty() && !n.body.ends_with('\n') {
            n.body.push('\n');
        }
        n.body.push_str(&format!("- [ ] {text}"));
        if !self.persist(&mut n, cx) { return false; }
        self.reload(cx);
        if self.selected.as_deref() == Some(n.id.as_str()) {
            self.set_editor(&n.title, &n.body, window, cx);
        }
        self.kick_sync();
        true
    }

    // ---------------------------------------------------------- images

    /// Ctrl+V with an image: store it, reference it in the note, and offer
    /// to scribble on it. Returns false when there is no image (text paste).
    fn paste_image(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(bytes) = super::clipboard::image(cx) else { return false };
        if self.selected.is_none() {
            self.new_note(window, cx);
        }
        let Some(id) = self.selected.clone() else { return false };
        match self.store.add_image(&id, &bytes) {
            Ok(info) => {
                // Room for the picture under its line (see inline.rs).
                let room = format!("{}\n", inline::SPACER).repeat(self.spacers_for(&info.id));
                self.editor.update(cx, |s, cx| s.insert(format!("\n![capture](calepin:{})\n{room}", info.id), window, cx));
                self.pasted_image = Some(info.id.clone());
                self.reload(cx);
                self.kick_sync();
                cx.notify();
                true
            }
            Err(e) => {
                self.toast(trs(format!("Image illisible : {e}"), format!("Unreadable image: {e}")));
                false
            }
        }
    }

    fn image_handle(&mut self, info: &ImageInfo) -> Option<Arc<gpui::Image>> {
        let key = (info.id.clone(), info.modified);
        if let Some(h) = self.image_cache.get(&key) {
            return Some(h.clone());
        }
        let bytes = std::fs::read(self.store.image_path(&info.id)).ok()?;
        let h = Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes));
        self.image_cache.retain(|(id, _), _| id != &info.id);
        self.image_cache.insert(key, h.clone());
        Some(h)
    }

    fn open_scribble(&mut self, image_id: &str, cx: &mut Context<Self>) {
        let Ok(Some(info)) = self.store.image(image_id) else { return };
        let Ok(orig) = std::fs::read(self.store.image_original_path(image_id)) else { return };
        let view = cx.new(|_| Scribble::new(image_id.to_string(), orig, info.strokes));
        cx.subscribe(&view, |this, view, ev: &ScribbleEvent, cx| {
            if let ScribbleEvent::Done(strokes) = ev {
                let id = view.read(cx).image_id.clone();
                if let Err(e) = this.store.save_strokes(&id, strokes.clone()) {
                    this.toast(e.to_string());
                }
                this.reload(cx);
                this.kick_sync();
            }
            this.scribble = None;
            this.pasted_image = None;
            cx.notify();
        })
        .detach();
        self.scribble = Some(view);
        cx.notify();
    }

    // ---------------------------------------------------------- settings actions

    fn import(&mut self, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some(tr("Importer", "Import").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = choice.await {
                let _ = this.update(cx, |this, cx| {
                    let mut msgs = Vec::new();
                    for p in paths {
                        match calepin::import::import_path(&this.store, &p) {
                            Ok(r) => {
                                msgs.push(trs(
                                    format!("{} : {} créées, {} mises à jour", r.formats.join(", "), r.created, r.updated),
                                    format!("{}: {} created, {} updated", r.formats.join(", "), r.created, r.updated),
                                ));
                                msgs.extend(r.errors.into_iter().take(3));
                            }
                            Err(e) => msgs.push(e.to_string()),
                        }
                    }
                    this.reload(cx);
                    this.kick_sync();
                    this.toast(msgs.join(" · "));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// « Sombre », « Clair » or « EGA »: saved with the other settings.
    fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        let _ = self.store.set_meta("theme", theme.id());
        apply_theme(theme, cx);
        cx.notify();
    }

    fn set_lang(&mut self, lang: &str, cx: &mut Context<Self>) {
        self.lang = lang.into();
        let _ = self.store.set_meta("lang", lang);
        calepin::i18n::set_language(lang);
        self.slide_sample = swipe::sample();
        cx.notify();
    }

    /// « Client » or « Serveur » (computers only).
    fn set_server_mode(&mut self, server: bool, cx: &mut Context<Self>) {
        let r = if server {
            // The window's own sync steps aside for the service.
            self.sync = None;
            if calepin::sync::current(&self.store).is_none() {
                let _ = calepin::sync::join(&self.store, &calepin::sync::Vault::generate());
            }
            calepin::server_mode::become_server(&self.store)
        } else {
            calepin::server_mode::become_client(&self.store)
        };
        match r {
            Ok(()) => self.toast(if server { tr("Cet ordinateur est le serveur Calepin", "This computer is the Calepin server") } else { tr("Cet ordinateur est un client", "This computer is a client") }),
            Err(e) => self.toast(e.to_string()),
        }
        if !server {
            self.start_sync();
        }
        cx.notify();
    }



    /// Client: pairs with the server (its address and 6-digit code), as in Jasette.
    fn join_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let addr = self.relay_input.read(cx).value().trim().to_string();
        let code = self.join_input.read(cx).value().to_string();
        if addr.is_empty() {
            self.toast(tr("Écris d'abord l'adresse du serveur", "Type the server's address first"));
            return;
        }
        self.join_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.toast(tr("Jumelage…", "Pairing…"));
        let dir = self.store.dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { calepin::store::Store::open(&dir).and_then(|s| calepin::sync::pair_with(&s, &addr, &code)) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match r {
                    Ok(()) => {
                        this.start_sync();
                        if let Some(n) = &this.sync {
                            n.sync_now();
                        }
                        this.toast(tr("Jumelé : synchro en cours", "Paired: syncing"));
                    }
                    Err(e) => this.toast(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Client: leaves the server (the notes stay here).
    fn unpair(&mut self, cx: &mut Context<Self>) {
        let _ = calepin::sync::leave(&self.store);
        let _ = calepin::sync::set_manual_peers(&self.store, &[]);
        cx.notify();
    }

    fn export(&mut self, cx: &mut Context<Self>) {
        let dir = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default();
        let name = format!("calepin-{}.zip", chrono::Local::now().format("%Y-%m-%d"));
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                match calepin::sync::export(&this.store, &path) {
                    Ok(n) => this.toast(trs(format!("{n} note(s) exportée(s) : {}", path.display()), format!("{n} note(s) exported: {}", path.display()))),
                    Err(e) => this.toast(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------------------------------------------------------- render: rail

    fn nav_item(
        &self,
        id: &'static str,
        icon_name: &str,
        label: String,
        count: Option<usize>,
        active: bool,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(6.))
            .rounded(radius(8.))
            .cursor_pointer()
            .when(active, |d| d.bg(th().selected))
            .when(!active, |d| d.hover(|s| s.bg(th().hover)))
            .child(icon(icon_name, 16., if active { th().text_strong } else { th().icon }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(px(14.))
                    .text_color(if active { th().text_strong } else { th().text })
                    .child(label),
            )
            .when_some(count, |d, n| d.child(div().text_size(px(12.)).text_color(th().text_pale).child(n.to_string())))
    }

    /// Frosted glass under the phone drawer, as in Jasette's header and
    /// footer: GPUI has no backdrop blur, so the notes under the drawer are
    /// redrawn as soft color blobs at their exact places, under a frost.
    fn frosted_copy(&self) -> AnyElement {
        let origin = self.drawer_frame.get().map(|b| b.origin).unwrap_or_default();
        let blob = |x: gpui::Pixels, y: gpui::Pixels, w: gpui::Pixels, h: gpui::Pixels, color: gpui::Hsla, r: f32| {
            div().absolute().left(x).top(y).w(w).h(h).shadow(vec![gpui::BoxShadow {
                color,
                offset: gpui::point(px(0.), px(0.)),
                blur_radius: px(r),
                spread_radius: px(-2.),
                inset: false,
            }])
        };
        let mut layer = div().absolute().inset_0().bg(th().main);
        if self.view == View::Notes && !self.phone_note {
            for (b, active) in self.row_rects.borrow().iter() {
                let (x, y) = (b.origin.x - origin.x, b.origin.y - origin.y);
                // Each note is a card now.
                let c = if *active { super::theme::alpha(th().selected, 0.9) } else { th().list };
                layer = layer.child(blob(x, y, b.size.width, b.size.height, c, 16.));
                layer = layer
                    .child(blob(x + px(12.), y + px(10.), (b.size.width - px(24.)).min(px(150.)), px(14.), super::theme::alpha(th().text_strong, 0.45), 14.))
                    .child(blob(x + px(12.), y + px(34.), b.size.width - px(24.), px(12.), super::theme::alpha(th().text, 0.25), 14.));
            }
        }
        div()
            .absolute()
            .inset_0()
            .child(layer)
            // The frost over the blobs.
            .child(div().absolute().inset_0().bg(super::theme::alpha(th().rail, 0.78)))
            .into_any_element()
    }

    /// Phone layout: ☰ (or ‹ back from a note), where you are, and +.
    fn render_phone_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let in_note = self.view == View::Notes && self.phone_note && self.selected.is_some();
        let title: SharedString = match self.view {
            View::Tasks => tr("Tâches", "Tasks").into(),
            View::Loops => tr("Boucles ouvertes", "Open loops").into(),
            View::Photos => tr("Photos", "Photos").into(),
            View::Trash => tr("Corbeille", "Trash").into(),
            View::Shared => tr("Notes partagées", "Shared notes").into(),
            View::Settings => tr("Réglages", "Settings").into(),
            View::Notes => match &self.filter {
                Filter::All => "Calepin".into(),
                Filter::Archive => "Archive".into(),
                Filter::Tag(t) => format!("#{t}").into(),
                Filter::Folder(f) => f.clone().into(),
            },
        };
        let square = |id: &'static str, name: &'static str| {
            div()
                .id(id)
                .size(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius(10.))
                .cursor_pointer()
                .hover(|s| s.bg(th().hover))
                .child(icon(name, 20., th().icon))
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(52.))
            .px(px(8.))
            .id("phone-header")
            .map(|bar| if self.view == View::Shared {
                bar.occlude().absolute().top_0().left_0().right_0()
                    .bg(gpui::linear_gradient(180.,
                        gpui::linear_color_stop(alpha(th().surface, 0.97), 0.),
                        gpui::linear_color_stop(alpha(th().surface, 0.86), 1.)))
                    .child(div().absolute().top(px(52.)).left(px(-8.)).right(px(-8.)).h(px(12.))
                        .bg(gpui::linear_gradient(180.,
                            gpui::linear_color_stop(alpha(th().surface, 0.80), 0.),
                            gpui::linear_color_stop(alpha(th().surface, 0.), 1.))))
                    .shadow(shadow_lg())
            } else {
                bar.bg(th().rail).border_b_1().border_color(th().rule)
            })
            .child(if in_note {
                square("retour", "chevron-left")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.save_now(cx) { return; }
                        this.phone_note = false;
                        cx.notify();
                    }))
                    .into_any_element()
            } else {
                square("menu", "menu")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.drawer = !this.drawer;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(th().text_strong)
                    .child(if in_note { tr("Notes", "Notes").into() } else { title }),
            )
            .when(in_note, |d| d.child(self.note_tools(false, cx)))
            .into_any_element()
    }

    /// Phone layout: Jasette's « new » button, floating at the bottom right
    /// (Android's BoutonNouveau): clear liquid glass tinted with the accent,
    /// a highlight on the top half, a light rim, a soft shadow, a white +.
    fn render_glass_plus(&self, cx: &mut Context<Self>) -> AnyElement {
        let r = radius(16.);
        let white = |a: f32| gpui::hsla(0., 0., 1., a);
        div()
            .id("nouvelle-verre")
            .absolute()
            .right(px(16.))
            .bottom(px(UNDER_BAR + 8.))
            .size(px(56.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(r)
            .cursor_pointer()
            .occlude()
            .bg(white(0.16))
            .shadow(shadow(vec![
                gpui::BoxShadow { color: gpui::hsla(0., 0., 0., 0.4), offset: gpui::point(px(0.), px(4.)), blur_radius: px(16.), spread_radius: px(0.), inset: false },
                gpui::BoxShadow { color: white(0.2), offset: gpui::point(px(0.), px(0.)), blur_radius: px(4.), spread_radius: px(0.), inset: false },
            ], 3.))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(r)
                    .bg(super::theme::alpha(th().accent_fill, if th().ega { 1. } else if th().light { 0.85 } else { 0.55 }))
                    .border_1()
                    .border_color(white(0.3)),
            )
            // The highlight: the top 45 %, fading out.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(25.))
                    .rounded_t(r)
                    .bg(gpui::linear_gradient(180., gpui::linear_color_stop(white(0.25), 0.), gpui::linear_color_stop(white(0.), 1.))),
            )
            .child(icon("plus", 28., white(1.)))
            .hover(|s| s.opacity(0.92))
            .active(|s| s.opacity(0.8))
            .on_click(cx.listener(|this, _, window, cx| this.new_note(window, cx)))
            .into_any_element()
    }

    fn render_rail(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let v = self.view;
        let all_active = v == View::Notes && self.filter == Filter::All;
        let open_tasks = self.score.total - self.score.done;
        let photo_count = self.images.values().flatten().filter(|i| self.notes.iter().any(|n| n.id == i.note_id)).count();
        let trash_count = self.store.trash().map(|t| t.len()).unwrap_or(0);
        let mut rail = div()
            .flex()
            .flex_col()
            .w(px(230.))
            .flex_none()
            .h_full()
            .when(!self.compact, |d| d.bg(th().rail))
            .px(px(10.))
            .pt(px(14.))
            // Trash and Settings stay above the floating bar.
            .pb(px(UNDER_BAR - 8.))
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    // Lined up with the menu items below (no icon).
                    .px(px(10.))
                    .pb(px(12.))
                    .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child("Calepin"))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("nouvelle")
                            .p(px(6.))
                            .rounded(radius(8.))
                            .cursor_pointer()
                            .bg(th().accent_fill)
                            .child(icon("plus", 16., th().on_accent))
                            .on_click(cx.listener(|this, _, window, cx| this.new_note(window, cx))),
                    ),
            )
            .child(
                self.nav_item("nav-notes", "notebook", tr("Toutes les notes", "All notes").into(), Some(self.notes.len()), all_active)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.view = View::Notes;
                        this.filter = Filter::All;
                        cx.notify();
                    })),
            )
            .child(
                self.nav_item("nav-taches", "list-checks", tr("Tâches", "Tasks").into(), Some(open_tasks), v == View::Tasks)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.save_now(cx) { return; }
                        this.view = View::Tasks;
                        cx.notify();
                    })),
            )
            .child(
                self.nav_item("nav-boucles", "circle-dashed", tr("Boucles ouvertes", "Open loops").into(), Some(loops::recent_count(&self.loops)), v == View::Loops)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.save_now(cx) { return; }
                        this.view = View::Loops;
                        cx.notify();
                    })),
            )
            .child(
                self.nav_item("nav-photos", "images", tr("Photos", "Photos").into(), Some(photo_count), v == View::Photos)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.save_now(cx) { return; }
                        this.view = View::Photos;
                        cx.notify();
                    })),
            )
            .child(
                self.nav_item("nav-shared", "share-2", tr("Notes partagées", "Shared notes").into(), Some(self.sharing.count()), v == View::Shared)
                    .on_click(cx.listener(|this, _, w, cx| this.share_screen(None, None, w, cx))),
            );

        let mut lists = div().id("rail-listes").flex().flex_col().flex_1().min_h(px(0.)).overflow_y_scroll().gap(px(2.)).pt(px(14.));
        if !self.folders.is_empty() {
            lists = lists.child(section_title(tr("Dossiers", "Folders")));
            for (i, (f, n)) in self.folders.iter().enumerate() {
                let active = v == View::Notes && self.filter == Filter::Folder(f.clone());
                let f2 = f.clone();
                let depth = f.matches('/').count();
                let name = f.rsplit('/').next().unwrap_or(f).to_string();
                lists = lists.child(
                    self.nav_item("dossier", "folder", name, Some(*n), active)
                        .id(("dossier", i))
                        .pl(px(10. + depth as f32 * 14.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view = View::Notes;
                            this.filter = Filter::Folder(f2.clone());
                            cx.notify();
                        })),
                );
            }
        }
        let tags = self.tags.borrow().clone();
        if !tags.is_empty() {
            lists = lists.child(section_title("Hashtags"));
            for (i, (t, n)) in tags.iter().take(60).enumerate() {
                let active = v == View::Notes && self.filter == Filter::Tag(t.clone());
                let t2 = t.clone();
                lists = lists.child(
                    self.nav_item("tag", "hash", t.clone(), Some(*n), active).id(("tag", i)).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.view = View::Notes;
                            this.filter = Filter::Tag(t2.clone());
                            cx.notify();
                        },
                    )),
                );
            }
        }
        rail = rail.child(lists).child(
            div().pb(px(8.)).child(
                self.nav_item("nav-archive", "archive", "Archive".into(), Some(self.archived.len()), v == View::Notes && self.filter == Filter::Archive)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.save_now(cx) { return; }
                        this.view = View::Notes;
                        this.filter = Filter::Archive;
                        this.list_tab = ListTab::Notes;
                        this.phone_note = false;
                        cx.notify();
                    })),
            ).child(
                self.nav_item("nav-corbeille", "trash", tr("Notes supprimées", "Deleted notes").into(), (trash_count > 0).then_some(trash_count), v == View::Trash)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.save_now(cx) { return; }
                        this.confirm_empty = false;
                        this.confirm_purge = None;
                        this.view = View::Trash;
                        cx.notify();
                    })),
            ).child(
                self.nav_item("nav-reglages", "settings", tr("Réglages", "Settings").into(), None, v == View::Settings)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.save_now(cx) { return; }
                        this.claude = calepin::claude_link::status();
                        this.view = View::Settings;
                        cx.notify();
                    })),
            ),
        );
        rail
    }

    // ---------------------------------------------------------- render: list

    fn filtered(&self, cx: &App) -> Vec<&Note> {
        let q = self.search.read(cx).value().trim().to_lowercase();
        let source = if self.filter == Filter::Archive { &self.archived } else { &self.notes };
        source.iter()
            .filter(|n| match &self.filter {
                Filter::All | Filter::Archive => true,
                Filter::Tag(t) => analysis::hashtags(&format!("{}\n{}", n.title, n.body)).contains(t),
                Filter::Folder(f) => &n.folder == f || n.folder.starts_with(&format!("{f}/")),
            })
            .filter(|n| q.is_empty() || n.title.to_lowercase().contains(&q) || n.body.to_lowercase().contains(&q))
            .collect()
    }

    /// The timeline behind the clock: the notes shown (search, folder, tag),
    /// newest first, under their month and day, with the month scrubber on
    /// the right (press or drag it: the list follows, a bubble names the month).
    fn render_timeline(&mut self, cx: &mut Context<Self>) -> AnyElement {
        use chrono::Datelike;
        use std::hash::{Hash, Hasher};
        let mut notes: Vec<(String, i64)> = self.filtered(cx).into_iter().map(|n| (n.id.clone(), n.modified)).collect();
        notes.sort_by(|a, b| b.1.cmp(&a.1));
        let mut h = std::collections::hash_map::DefaultHasher::new();
        notes.hash(&mut h);
        let key = h.finish();
        if key != self.timeline_key || self.timeline_rows.is_empty() != notes.is_empty() {
            let mut rows = Vec::new();
            let mut last_month = None;
            let mut last_day = None;
            for (id, modified) in &notes {
                let d = local(*modified).date_naive();
                let m = (d.year(), d.month());
                if last_month != Some(m) {
                    rows.push(TimelineRow::Month(m.0, m.1));
                    last_month = Some(m);
                    last_day = None;
                }
                let first = last_day != Some(d);
                last_day = Some(d);
                rows.push(TimelineRow::Card { id: id.clone(), day: first.then_some(d) });
            }
            self.timeline_rows = std::rc::Rc::new(rows);
            self.timeline_key = key;
            self.timeline_list.reset(self.timeline_rows.len());
        }
        if notes.is_empty() {
            return div().p(px(20.)).text_size(px(13.)).text_color(th().text_pale).child(tr("Aucune note", "No notes")).into_any_element();
        }
        let rows = self.timeline_rows.clone();
        let item = cx.processor(move |this: &mut Self, ix: usize, _window, cx| -> AnyElement {
            let Some(row) = rows.get(ix) else { return div().into_any_element() };
            let last = ix + 1 == rows.len();
            let body = match row {
                TimelineRow::Month(y, m) => div()
                    .pt(px(if ix == 0 { 2. } else { 18. }))
                    .pb(px(8.))
                    .pl(px(4.))
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(th().text_strong)
                    .child(month_label(*y, *m))
                    .into_any_element(),
                TimelineRow::Card { id, day } => {
                    let Some(n) = this.notes.iter().chain(&this.archived).find(|n| &n.id == id).cloned() else { return div().into_any_element() };
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .when_some(*day, |d, day| {
                            d.child(
                                div()
                                    .pl(px(4.))
                                    .pt(px(4.))
                                    .pb(px(6.))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(th().accent)
                                    .child(day_label(day)),
                            )
                        })
                        .child(this.note_row(ix, &n, 1., None, cx))
                        .into_any_element()
                }
            };
            div().w_full().when(last, |d| d.pb(px(UNDER_BAR))).child(body).into_any_element()
        });
        let rects = self.row_rects.clone();
        let column = div()
            .relative()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .pl(px(14.))
            .pr(px(4.))
            .child(gpui::canvas(move |_, _, _| rects.borrow_mut().clear(), |_, _, _, _| {}).absolute().size_0())
            .child(gpui::list(self.timeline_list.clone(), item).size_full());
        if let (Some(f), true) = (self.timeline_drag, self.timeline_list.logical_scroll_top().item_ix == 0) {
            let total = self.timeline_rows.len().max(2) - 1;
            self.timeline_list.scroll_to(gpui::ListOffset { item_ix: (f * total as f32).round() as usize, offset_in_item: px(0.) });
        }
        self.compact_timeline(column, cx)
    }

    fn compact_timeline(&mut self, column: gpui::Div, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.timeline_rows.clone();
        let total = rows.len().max(2) as f32 - 1.;
        let months: Vec<(usize, i32, u32, usize)> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| match r {
                TimelineRow::Month(y, m) => {
                    let n = rows[i + 1..].iter().take_while(|r| matches!(r, TimelineRow::Card { .. })).count();
                    Some((i, *y, *m, n))
                }
                _ => None,
            })
            .collect();
        let most = months.iter().map(|m| m.3).max().unwrap_or(1).max(1) as f32;
        let dragging = self.timeline_drag;
        let pos = dragging.unwrap_or(self.timeline_list.logical_scroll_top().item_ix as f32 / total).clamp(0., 1.);
        let current = {
            let target = (pos * total) as usize;
            months.iter().rev().find(|m| m.0 <= target).or(months.first()).copied()
        };
        let active = dragging.is_some();
        let bounds = self.timeline_scrub.clone();
        let this = cx.weak_entity();
        // It ends above the floating bar and, in the phone layout, the + button.
        let under = px(if self.compact { UNDER_BAR + 8. + 56. + 12. } else { UNDER_BAR });

        let mut strip = div()
            .id("glissiere")
            .relative()
            .flex_none()
            .w(px(if active { 44. } else { 26. }))
            .mb(under)
            .cursor(gpui::CursorStyle::ResizeUpDown)
            .child(
                gpui::canvas(move |b, _, _| bounds.set(b), move |_, _, window, _| {
                    // While dragging, follow the mouse everywhere, the bar and the + included.
                    if active {
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase == gpui::DispatchPhase::Capture {
                                this.update(cx, |this, cx| if this.timeline_drag.is_some() { this.scrub_to(e.position.y, cx) }).ok();
                            }
                        });
                    }
                })
                    .absolute()
                    .inset_0(),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.scrub_to(e.position.y, cx)));
        let mut year = None;
        let inner = |f: f32| gpui::relative(0.03 + f * 0.94);
        for &(ix, y, _, n) in &months {
            let f = ix as f32 / total;
            let near = active && current.map(|c| c.0) == Some(ix);
            let len = (4. + n as f32 / most * 14.).min(if active { 38. } else { 20. });
            strip = strip.child(
                div()
                    .absolute()
                    .top(inner(f))
                    .right(px(3.))
                    .w(px(len))
                    .h(px(if near { 3. } else { 1.5 }))
                    .rounded(round())
                    .bg(if near { th().tag } else { alpha(th().accent, if active { 0.9 } else { 0.55 }) }),
            );
            if year != Some(y) {
                year = Some(y);
                strip = strip.child(div().absolute().top(inner(f)).right(px(1.)).size(px(4.)).rounded(round()).bg(th().text_pale));
            }
        }
        // The thumb: where you are.
        strip = strip.child(
            div()
                .absolute()
                .top(inner(pos))
                .mt(px(-14.))
                .right(px(0.))
                .w(px(6.))
                .h(px(28.))
                .rounded(radius(3.))
                .bg(if active { th().text_strong } else { th().accent }),
        );

        div()
            .id("ligne-compacte")
            .relative()
            .flex()
            .size_full()
            .child(column)
            .child(strip)
            .when_some(current.filter(|_| active), |d, (_, y, m, n)| {
                let name = if is_english() { MONTHS[m as usize - 1].to_string() } else { { let m = MOIS[m as usize - 1]; let mut c = m.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() } };
                let notes = if is_english() { format!("{y} · {n} notes") } else { format!("{y} · {n} note{}", if n > 1 { "s" } else { "" }) };
                // Over the strip's own height, so the bubble stays beside the thumb.
                d.child(div().absolute().top_0().left_0().right_0().bottom(under).child(
                    div()
                        .absolute()
                        .top(inner(pos))
                        .mt(px(-22.))
                        .right(px(56.))
                        .flex()
                        .flex_col()
                        .items_end()
                        .px(px(16.))
                        .py(px(8.))
                        .rounded(radius(18.))
                        .bg(th().accent_fill)
                        .shadow(shadow_lg())
                        .child(div().text_size(px(18.)).font_weight(FontWeight::BOLD).text_color(th().on_accent).child(name))
                        .child(div().text_size(px(12.)).text_color(alpha(th().on_accent, 0.85)).child(notes)),
                ))
            })
            // The release (mouse up, here or outside) ends the drag.
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.timeline_drag = None;
                cx.notify();
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.timeline_drag = None;
                cx.notify();
            }))
            .into_any_element()
    }

    fn scrub_to(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let b = self.timeline_scrub.get();
        let h = f32::from(b.size.height) * 0.94;
        if h <= 0. {
            return;
        }
        let f = ((f32::from(y - b.origin.y) - f32::from(b.size.height) * 0.03) / h).clamp(0., 1.);
        self.timeline_drag = Some(f);
        let total = self.timeline_rows.len().max(2) - 1;
        self.timeline_list.scroll_to(gpui::ListOffset { item_ix: (f * total as f32).round() as usize, offset_in_item: px(0.) });
        cx.notify();
    }

    /// One note of the list.
    fn note_row(&mut self, i: usize, n: &Note, tl: f32, shared: Option<sharing::Link>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
            let active = match &shared {
                Some(link) => self.sharing.is_open(link),
                None => self.selected.as_deref() == Some(n.id.as_str()),
            };
            let id = n.id.clone();
            // The first line of real text (not the title again, not the tasks: counted apart).
            let body = self.sharing.preview_body(n, shared.as_ref()).unwrap_or(&n.body);
            let preview = analysis::preview_line(&n.title, body);
            let preview = calepin::mcp::redact(&Note { body: preview, ..n.clone() });
            let tasks = analysis::tasks(body);
            let done = tasks.iter().filter(|t| t.done).count();
            // Its pictures, as small thumbnails (four at most, then « +n »).
            let pics: Vec<ImageInfo> = self.images.get(&n.id).cloned().unwrap_or_default().into_iter().filter(|p| !p.deleted).collect();
            let more = pics.len().saturating_sub(4);
            let thumbs: Vec<Arc<gpui::Image>> = pics.iter().take(4).filter_map(|p| self.image_handle(p)).collect();
        let n = n;
        div().w_full().pb(px(if i + 1 == self.list_ids.len() { 12. } else { 6. })).child(
                div()
                    .id(("note", i))
                    .w_full()
                    .relative()
                    .child({
                        let rects = self.row_rects.clone();
                        gpui::canvas(move |b, _, _| rects.borrow_mut().push((b, active)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
                    })
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    // A little smaller beside the timeline.
                    .px(px(12. - 3. * tl))
                    .py(px(9. - 2. * tl))
                    .rounded(radius(10.))
                    .cursor_pointer()
                    .when(active, |d| d.bg(th().selected))
                    .when(!active, |d| d.bg(th().list).hover(|s| s.bg(th().hover)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .when(shared.is_some() || self.sharing.for_note(&n.id).is_some(), |d| d.child(icon("share-2", 14., th().accent)))
                            .when(n.pinned, |d| d.child(icon("pin", 12., th().warn)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_size(px(14. - tl))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(th().text_strong)
                                    .child({
                                        let t = n.display_title();
                                        if t.is_empty() { tr("Nouvelle note", "New note").to_string() } else { t }
                                    }),
                            )
                            // On the timeline the day is above: the hour is enough.
                            .child(div().text_size(px(12.)).text_color(th().text_pale).child(if n.modified==0 {String::new()} else if tl > 0.5 {
                                local(n.modified).format("%H:%M").to_string()
                            } else {
                                short_date(n.modified)
                            })),
                    )
                    .when_some(shared.as_ref(), |d, link| {
                        let by = if link.source.is_empty() { &link.name } else { tr("moi", "me") };
                        d.child(div().text_size(px(12.)).text_color(th().text_pale)
                            .overflow_hidden().text_ellipsis().whitespace_nowrap()
                            .child(format!("{} {by}",tr("Partagée par","Shared by"))))
                    })
                    .when(!preview.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(13. - tl))
                                .text_color(th().preview)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(preview),
                        )
                    })
                    // At a glance: the pictures, then the tasks' progress and the folder.
                    .when(!thumbs.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .pt(px(2.))
                                .children(thumbs.into_iter().map(|h| {
                                    div()
                                        .flex_none()
                                        .size(px(40. - 8. * tl))
                                        .rounded(radius(6.))
                                        .overflow_hidden()
                                        .bg(th().surface)
                                        .child(img(h).size_full().object_fit(gpui::ObjectFit::Cover))
                                }))
                                .when(more > 0, |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .size(px(40.))
                                            .rounded(radius(6.))
                                            .bg(th().surface)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(th().text_pale)
                                            .child(format!("+{more}")),
                                    )
                                }),
                        )
                    })
                    .when(!tasks.is_empty() || !n.folder.is_empty(), |d| {
                        let all = !tasks.is_empty() && done == tasks.len();
                        let tint = if all { th().success } else { th().accent };
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .pt(px(2.))
                                .text_size(px(11.))
                                .text_color(th().text_pale)
                                .when(!tasks.is_empty(), |d| {
                                    let frac = done as f32 / tasks.len() as f32;
                                    d.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .px(px(8.))
                                            .py(px(2.))
                                            .rounded(radius(99.))
                                            .bg(alpha(tint, 0.14))
                                            .child(icon("square-check", 12., tint))
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(tint)
                                                    .child(format!("{} {}/{}", tr("Tâches", "Tasks"), done, tasks.len())),
                                            )
                                            // A small progress bar.
                                            .child(
                                                div()
                                                    .w(px(36.))
                                                    .h(px(4.))
                                                    .rounded(radius(2.))
                                                    .bg(alpha(tint, 0.25))
                                                    .child(div().h_full().w(px(36. * frac)).rounded(radius(2.)).bg(tint)),
                                            ),
                                    )
                                })
                                .when(!n.folder.is_empty(), |d| {
                                    d.child(div().flex().items_center().gap(px(4.)).child(icon("folder", 11., th().text_pale)).child(n.folder.clone()))
                                })
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(l) = &shared {
                            if !this.sharing.is_open(l) {
                                this.share_screen(None,Some(l.clone()),window,cx);
                            }
                        } else if let Some(link) = this.sharing.for_note(&id).cloned() {
                            this.share_screen(None, Some(link), window, cx);
                        } else { this.open(&id,window,cx); }
                    })),
        )
    }

    fn render_list(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = match &self.filter {
            Filter::All => tr("Toutes les notes", "All notes").to_string(),
            Filter::Archive => "Archive".into(),
            Filter::Tag(t) => format!("#{t}"),
            Filter::Folder(f) => f.clone(),
        };
        let tab = self.list_tab;
        // Only the rows on screen are drawn (a virtual list): thousands of
        // notes stay smooth.
        use std::hash::{Hash, Hasher};
        let ids: Vec<String> = self.filtered(cx).into_iter().map(|n| n.id.clone()).collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ids.hash(&mut h);
        let key = h.finish();
        if key != self.list_key {
            self.list_key = key;
            self.list_state.reset(ids.len());
            self.list_ids = std::rc::Rc::new(ids);
        }
        let ids = self.list_ids.clone();
        let item = cx.processor(move |this: &mut Self, i: usize, _window, cx| -> AnyElement {
            let Some(n) = ids.get(i).and_then(|id| this.notes.iter().chain(&this.archived).find(|n| &n.id == id)).cloned() else {
                return div().into_any_element();
            };
            let last = i + 1 == ids.len();
            div().when(last, |d| d.pb(px(UNDER_BAR))).child(this.note_row(i, &n, 0., None, cx)).into_any_element()
        });
        let rects = self.row_rects.clone();
        let mut list = div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .px(px(14.))
            // Rows record where they land (for the frosted drawer); this clears first.
            .child(gpui::canvas(move |_, _, _| rects.borrow_mut().clear(), |_, _, _, _| {}).absolute().size_0())
            .child(gpui::list(self.list_state.clone(), item).size_full());
        let empty = self.list_ids.is_empty();
        if empty {
            list = list.child(div().p(px(20.)).text_size(px(13.)).text_color(th().text_pale).child(tr("Aucune note", "No notes")));
        }
        // Open, undone items due today or earlier: the tab's badge.
        let today = chrono::Local::now().date_naive();
        let urgent = calepin::remember::due_items(&self.store, &self.notes, today)
            .iter()
            .filter(|i| !i.done && i.due.as_deref().and_then(calepin::remember::parse_due).is_some_and(|(d, _)| d <= today))
            .count();
        let tab_button = |id: &'static str, ic: &'static str, label: &'static str, me: ListTab, badge: usize| {
            let on = tab == me;
            div()
                .id(id)
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .py(px(6.))
                .rounded(radius(8.))
                .cursor_pointer()
                .bg(if on { th().selected } else { th().list })
                .hover(|s| s.bg(th().hover))
                .child(icon(ic, 15., if on { th().text_strong } else { th().icon }))
                .child(div().text_size(px(13.)).text_color(if on { th().text_strong } else { th().text }).child(label))
                .when(badge > 0, |d| {
                    d.child(
                        div()
                            .px(px(6.))
                            .rounded(round())
                            .bg(th().danger)
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(th().text_strong)
                            .child(badge.to_string()),
                    )
                })
        };
        let tabs = div()
            .flex()
            .gap(px(4.))
            .p(px(3.))
            .rounded(radius(10.))
            .bg(th().surface).shadow(frame(false))
            .child(tab_button("onglet-notes", "notebook", tr("Notes", "Notes"), ListTab::Notes, 0).on_click(cx.listener(
                |this, _, _, cx| {
                    this.list_tab = ListTab::Notes;
                    cx.notify();
                },
            )))
            .child(tab_button("onglet-echeances", "calendar-clock", tr("Échéances", "Due"), ListTab::Due, urgent).on_click(
                cx.listener(|this, _, _, cx| {
                    if !this.save_now(cx) { return; }
                    this.list_tab = ListTab::Due;
                    cx.notify();
                }),
            ));
        let flips = self.timeline_flips;
        let body: AnyElement = if tab == ListTab::Due {
            self.render_due(cx)
        } else if self.timeline_on {
            // The timeline slides in from the left.
            div()
                .flex_1()
                .min_h(px(0.))
                .relative()
                .child(self.render_timeline(cx))
                .with_animation(("ligne-du-temps", flips), gpui::Animation::new(std::time::Duration::from_millis(280)).with_easing(gpui::ease_out_quint()), |d, t| {
                    d.opacity(t).left(px(-24. * (1. - t)))
                })
                .into_any_element()
        } else {
            list.with_animation(("liste", flips), gpui::Animation::new(std::time::Duration::from_millis(220)).with_easing(gpui::ease_out_quint()), |d, t| d.opacity(t))
                .into_any_element()
        };
        // The clock: the list as a timeline (blue while on).
        let on = self.timeline_on;
        let clock = div()
            .id("horloge")
            .p(px(6.))
            .rounded(radius(8.))
            .cursor_pointer()
            .when(on, |d| d.bg(alpha(th().accent, 0.18)))
            .hover(|s| s.bg(th().hover))
            .child(icon("clock", 17., if on { th().accent } else { th().icon }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.timeline_on = !this.timeline_on;
                this.timeline_flips += 1;
                cx.notify();
            }));
        let compact = self.compact;
        div()
            .flex()
            .flex_col()
            .map(|d| if compact { d.w_full() } else { d.w(px(330.)).flex_none() })
            .h_full()
            // The page's own color (black in dark): each note stands out as its own card.
            .bg(th().main)
            .when(!compact, |d| d.shadow(super::theme::pane_rule()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .px(px(14.))
                    .pt(px(14.))
                    .pb(px(10.))
                    .child(tabs)
                    .when(tab == ListTab::Notes, |d| {
                        // Lined up with the notes' titles below.
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().pl(px(12.)).text_size(px(17.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child(header))
                                .child(clock),
                        )
                            .child(
                                field()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(icon("search", 14., th().text_pale))
                                    .child(div().flex_1().child(Input::new(&self.search).appearance(false))),
                            )
                    }),
            )
            .child(body)
    }

    // ---------------------------------------------------------- render: editor

    fn banner(&self, id: &'static str, icon_name: &str, color: gpui::Hsla, text: String) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            // Narrow: the buttons drop under the text instead of running off.
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(px(10.))
            .px(px(14.))
            .py(px(8.))
            .flex_none()
            .min_w(px(0.))
            .rounded(radius(10.))
            .bg(th().surface).shadow(frame(false))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .flex_1()
                    .min_w(px(180.))
                    .child(div().flex_none().child(icon(icon_name, 16., color)))
                    .child(div().flex_1().min_w(px(0.)).text_size(px(13.)).text_color(th().text).child(text)),
            )
    }

    fn render_banners(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let Some(note) = self.current().cloned() else { return out };

        if let Some(link) = self.sharing.for_note(&note.id).cloned() {
            out.push(
                div().flex().child(
                    div().id("shared-note").flex().items_center().gap(px(7.))
                        .px(px(10.)).py(px(6.)).rounded(radius(8.))
                        .bg(alpha(th().accent, 0.12)).hover(|d| d.bg(alpha(th().accent, 0.22)))
                        .cursor_pointer().text_size(px(13.)).text_color(th().text_strong)
                        .child(icon("share-2", 15., th().accent))
                        .child(tr("Partagée par moi", "Shared by me"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.share_screen(None, Some(link.clone()), window, cx)
                        })),
                ).into_any_element(),
            );
        }
        out.extend(self.archive_banner(&note, cx));

        // Pasted image: offer to scribble.
        if let Some(img_id) = self.pasted_image.clone() {
            out.push(
                self.banner("b-image", "image", th().accent, tr("Image collée. Gribouiller dessus?", "Image pasted. Scribble on it?").into())
                    .child(button("b-image-oui", tr("Gribouiller", "Scribble"), true).on_click(cx.listener(move |this, _, _, cx| {
                        this.open_scribble(&img_id, cx)
                    })))
                    .child(button("b-image-non", tr("Non merci", "No thanks"), false).on_click(cx.listener(|this, _, _, cx| {
                        this.pasted_image = None;
                        cx.notify();
                    })))
                    .into_any_element(),
            );
        }

        // A password-looking value not answered yet.
        if let Some(c) = self.insights.creds.iter().find(|c| {
            let fp = secrets::fingerprint(&c.value);
            c.kind == Kind::Password && !note.secrets.yes.contains(&fp) && !note.secrets.no.contains(&fp)
        }) {
            let shown: String = c.value.chars().take(3).collect::<String>() + "•••";
            let (v1, v2) = (c.value.clone(), c.value.clone());
            out.push(
                self.banner(
                    "b-mdp",
                    "key-round",
                    th().warn,
                    trs(
                        format!("« {shown} » ressemble à un mot de passe. Est-ce un mot de passe?"),
                        format!("“{shown}” looks like a password. Is it one?"),
                    ),
                )
                .child(button("b-mdp-oui", tr("Oui, le cacher", "Yes, hide it"), true).on_click(cx.listener(move |this, _, _, cx| {
                    this.set_secret_answer(&v1, true, cx)
                })))
                .child(button("b-mdp-non", tr("Non", "No"), false).on_click(cx.listener(move |this, _, _, cx| {
                    this.set_secret_answer(&v2, false, cx)
                })))
                .into_any_element(),
            );
        }

        // Amounts on several lines → a total under them.
        let total = self.suggested_total(&note);
        if let Some(list) = total {
            let sum = totals::preview(&self.editor_body(cx), list, is_english());
            let id = note.id.clone();
            out.push(
                self.banner(
                    "b-total",
                    "sigma",
                    th().accent,
                    trs(format!("Plusieurs montants détectés. Ajouter le total en bas : {sum}?"), format!("Several amounts found. Add the total below: {sum}?")),
                )
                .child(button("b-total-oui", tr("Ajouter le total", "Add the total"), true).on_click(cx.listener(move |this, _, window, cx| {
                    this.add_total(list, window, cx)
                })))
                .child(button("b-total-non", tr("Non merci", "No thanks"), false).on_click(cx.listener(move |this, _, _, cx| {
                    let _ = this.store.set_meta(&Store::no_total_key(&id), "1");
                    cx.notify();
                })))
                .into_any_element(),
            );
        }

        // Loose bullets → tasks (one question at a time).
        if total.is_none()
            && let Some(run) = self.suggested_bullets(&note) {
            let n = run.len();
            let (r1, key) = (run.clone(), (note.id.clone(), run.start));
            out.push(
                self.banner(
                    "b-puces",
                    "list-checks",
                    th().success,
                    trs(format!("{n} points détectés. En faire des tâches?"), format!("{n} bullet points found. Make them tasks?")),
                )
                .child(button("b-puces-oui", tr("Transformer", "Convert"), true).on_click(cx.listener(move |this, _, window, cx| {
                    this.convert_bullets(r1.clone(), window, cx)
                })))
                .child(button("b-puces-non", tr("Non merci", "No thanks"), false).on_click(cx.listener(move |this, _, _, cx| {
                    this.dismissed_bullets.insert(key.clone());
                    cx.notify();
                })))
                .into_any_element(),
            );
        }

        // Several topics, open for a while → split and refile.
        if self.split_shown(&note.id)
            && self.opened_at.elapsed() >= SPLIT_AFTER
            && let Some(secs) = &self.insights.split
        {
            let names: Vec<String> = secs
                .iter()
                .map(|s| if let Some(t) = s.tags.first() { format!("#{t}") } else { format!("« {} »", s.title) })
                .collect();
            let key = split_key(&note.id, secs);
            out.push(
                self.banner(
                    "b-sujets",
                    "scissors",
                    th().tag,
                    trs(
                        format!("Cette note touche {} sujets ({}). Séparer et reclasser?", secs.len(), names.join(", ")),
                        format!("This note covers {} topics ({}). Split and refile?", secs.len(), names.join(", ")),
                    ),
                )
                .child(button("b-sujets-oui", tr("Séparer", "Split"), true).on_click(cx.listener(|this, _, window, cx| {
                    this.split_current(window, cx)
                })))
                .child(button("b-sujets-non", tr("Plus tard", "Later"), false).on_click(cx.listener(move |this, _, _, cx| {
                    this.dismissed_split.insert(key.clone());
                    cx.notify();
                })))
                .into_any_element(),
            );
        }
        out
    }

    /// The note covers several topics and they were not set aside with
    /// « Plus tard »: its cut lines show (and, after a while, the banner).
    /// « Plus tard » holds only for these topics: once the note gets
    /// another one, the suggestion comes back.
    pub(super) fn split_shown(&self, note_id: &str) -> bool {
        self.insights.split.as_ref().is_some_and(|secs| !self.dismissed_split.contains(&split_key(note_id, secs)))
    }

    fn render_note_tasks(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.selected.clone()?;
        let body = self.editor.read(cx).value().to_string();
        let tasks = analysis::tasks(&body);
        if tasks.is_empty() {
            return None;
        }
        let done = tasks.iter().filter(|t| t.done).count();
        let mut col = div().flex().flex_col().gap(px(2.)).child(
            div()
                .text_size(px(12. * self.task_scale()))
                .text_color(th().text_pale)
                .child(trs(format!("Tâches de la note · {done}/{}", tasks.len()), format!("Tasks in this note · {done}/{}", tasks.len()))),
        );
        let undone = tasks.iter().filter(|t| !t.done).count();
        for t in tasks {
            let row = task_row(("tache-note", t.line), &t, self.task_scale());
            col = col.child(self.task_item(format!("note-{}", t.line), t.done, row, Self::slide_task(&id, t.line), cx));
        }
        // At the end of the list: check them all.
        if undone >= 2 {
            col = col.child(check_all_row("tout-cocher-note", self.task_scale()).on_click(cx.listener(move |this, _, window, cx| this.check_all_tasks(&id, window, cx))));
        }
        Some(col.into_any_element())
    }

    /// Gives each picture the room it needs at the note's current width
    /// (spacer lines), keeping the cursor on the same text.
    fn refit_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.editor.read(cx).value().to_string();
        if !current.contains("](calepin:") {
            return;
        }
        let fitted = self.to_editor(&inline::to_body(&current));
        if fitted == current {
            return;
        }
        // The cursor's (line, column) in body terms, put back after.
        let cur = self.editor.read(cx).cursor().min(current.len());
        let li = current[..cur].matches('\n').count();
        let col = cur - current[..cur].rfind('\n').map_or(0, |p| p + 1);
        let body_line = current.split('\n').take(li + 1).filter(|l| !inline::is_spacer(l)).count().saturating_sub(1);
        self.loading = true;
        self.editor.update(cx, |s, cx| s.set_value(fitted.clone(), window, cx));
        self.loading = false;
        self.analyze(cx);
        let pos = inline::editor_line(&fitted, body_line)
            .and_then(|el| {
                let start = fitted.split('\n').take(el).map(|l| l.len() + 1).sum::<usize>();
                let line = fitted[start..].split('\n').next()?;
                let c = (0..=col.min(line.len())).rev().find(|c| line.is_char_boundary(*c))?;
                Some(start + c)
            })
            .unwrap_or(0);
        self.editor.update(cx, |s, cx| s.set_selected_range(pos..pos, cx));
        cx.notify();
    }

    /// Phone layout: switch between a note's text and its tasks.
    fn note_switch(&self, (done, total): (usize, usize), cx: &mut Context<Self>) -> AnyElement {
        let on_tasks = if self.view == View::Shared { self.sharing.tasks } else { self.phone_tasks };
        let seg = |id: &'static str, ic: &'static str, label: SharedString, on: bool| {
            div()
                .id(id)
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .py(px(6.))
                .rounded(radius(8.))
                .cursor_pointer()
                .bg(if on { th().selected } else { th().list })
                .hover(|s| s.bg(th().hover))
                .child(icon(ic, 15., if on { th().text_strong } else { th().icon }))
                .child(div().text_size(px(13.)).text_color(if on { th().text_strong } else { th().text }).child(label))
        };
        div()
            .flex()
            .gap(px(4.))
            .p(px(3.))
            .rounded(radius(10.))
            .bg(th().surface).shadow(frame(false))
            .child(seg("bascule-note", "notebook", tr("Note", "Note").into(), !on_tasks).on_click(cx.listener(|this, _, _, cx| {
                if this.view == View::Shared { this.sharing.tasks = false; } else { this.phone_tasks = false; }
                cx.notify();
            })))
            .child(
                seg("bascule-taches", "list-checks", trs(format!("Tâches {done}/{total}"), format!("Tasks {done}/{total}")).into(), on_tasks)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.view == View::Shared { this.sharing.tasks = true; cx.notify(); return; }
                        if !this.save_now(cx) { return; }
                        this.phone_tasks = true;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn render_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(note) = self.current().cloned() else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .child(div().text_color(th().text_pale).child(tr("Choisis une note ou crée-en une (Ctrl+N)", "Pick a note or create one (Ctrl+N)")))
                .child(button("vide-nouvelle", tr("Nouvelle note", "New note"), true).on_click(cx.listener(|this, _, window, cx| this.new_note(window, cx))))
                .into_any_element();
        };
        if std::mem::take(&mut self.totals_pending) {
            self.refresh_totals(window, cx);
        }
        if std::mem::take(&mut self.refit_pending) {
            cx.defer_in(window, |this, window, cx| this.refit_pictures(window, cx));
        }
        let banners = self.render_banners(cx);
        let tasks = self.render_note_tasks(cx);
        // Phone: a Note / Tasks switch instead of the tasks under the text.
        let compact = self.compact;
        let counts = {
            let t = analysis::tasks(&self.editor.read(cx).value().to_string());
            (t.iter().filter(|t| t.done).count(), t.len())
        };
        let switch = (compact && counts.1 > 0).then(|| self.note_switch(counts, cx));
        let only_tasks = compact && self.phone_tasks && counts.1 > 0;
        let tasks = if compact { tasks.filter(|_| only_tasks) } else { tasks };
        let inline = self.render_inline(cx);
        let confirm = self.confirm_delete;
        // A confirmed password in this note (its text sits under a pill).
        let has_hidden = secrets::detect(&note.body)
            .iter()
            .any(|c| c.kind == Kind::Password && note.secrets.yes.contains(&secrets::fingerprint(&c.value)));
        let sparkle = self.sparkle_button(cx);
        let sparkle_box = self.sparkle_box(cx);
        // The ✨ floats top right: the meta row keeps clear of it.
        let sparkle_room: f32 = if sparkle.is_some() { 46. + 18. + 8. - if compact { 16. } else { 28. } } else { 0. };
        // Deep folders: keep the last two levels, the part that tells them apart.
        let folder_label = if note.folder.is_empty() {
            tr("Aucun dossier", "No folder").to_string()
        } else {
            let parts: Vec<&str> = note.folder.split('/').collect();
            if parts.len() > 2 { format!("…/{}", parts[parts.len() - 2..].join("/")) } else { note.folder.clone() }
        };
        let vue = cx.entity().downgrade();

        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(if compact { 16. } else { 28. }))
            .pt(px(if compact { 12. } else { 18. }))
            .when(!super::client_frame() && !compact, |d|
                d.child(div().flex().justify_end().pr(px(sparkle_room.max(0.))).child(self.note_tools(false, cx))))
            .when(compact && self.more_tools, |d|
                d.child(div().flex().justify_end().pr(px(sparkle_room.max(0.))).child(self.note_tools(true, cx))))
            .pb(px(10.))
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .min_h(px(30.))
                    .pr(px(sparkle_room.max(0.)))
                    .text_size(px(12.))
                    .text_color(th().text_pale)
                    // While asking « Mettre à la corbeille? », the question takes the room.
                    .when(!confirm, |d| {
                        d.child(div().flex_none().child(icon("folder", 13., th().text_pale)))
                            // The folder gives way first; the date and buttons always show.
                            .child(div().flex_1().min_w(px(0.)).overflow_hidden().text_ellipsis().whitespace_nowrap().child(folder_label))
                            .child(div().flex_none().child("·"))
                            .child(div().flex_none().whitespace_nowrap().child(edited_label(note.modified)))
                    })
                    // Hidden passwords cover their text: « Modifier les codes » lifts
                    // the pills to edit them, « Cacher les codes » puts them back.
                    .when(has_hidden && !confirm, |d| {
                        let shown = self.reveal_secrets;
                        d.child(
                            div()
                                .id("reveler-codes")
                                .flex_none()
                                .ml(px(6.))
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(radius(6.))
                                .cursor_pointer()
                                .when(shown, |d| d.bg(th().selected))
                                .hover(|s| s.bg(th().hover))
                                .child(icon(if shown { "eye-off" } else { "eye" }, 14., if shown { th().warn } else { th().icon }))
                                .child(if shown { tr("Cacher les codes", "Hide codes") } else { tr("Modifier les codes", "Edit codes") })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.reveal_secrets = !this.reveal_secrets;
                                    this.hover_secret = None;
                                    cx.notify();
                                })),
                        )
                    })
                    .when(!compact && !confirm, |d| d.child(self.text_size_buttons(cx)))
                    .when(confirm, |d| {
                        d.child(div().flex_1().min_w(px(0.)).overflow_hidden().text_ellipsis().whitespace_nowrap().text_color(th().danger).child(tr("Mettre à la corbeille?", "Move to trash?")))
                            .child(button("supprimer-oui", tr("Oui", "Yes"), false).text_color(th().danger).on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.confirm_delete = false;
                                    this.delete_current(window, cx);
                                },
                            )))
                            .child(button("supprimer-non", tr("Annuler", "Cancel"), false).on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_delete = false;
                                cx.notify();
                            })))
                    }),
            )
            .child(
                div()
                    .text_size(px(24.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(th().text_strong)
                    .child(Input::new(&self.title).appearance(false).text_size(px(26.)).line_height(px(36.)).font_weight(FontWeight::BOLD)),
            )
            .children(banners)
            .children(switch)
            .child(
                div()
                    .when(only_tasks, |d| d.hidden())
                    .flex_1()
                    .min_h(px(120.))
                    .text_size(px(15.))
                    .text_color(th().text)
                    .line_height(px(24.))
                    .capture_action(move |_: &gpui_component::input::Paste, window, cx| {
                        if vue.update(cx, |this, cx| this.paste_image(window, cx)).unwrap_or(false) {
                            cx.stop_propagation();
                        }
                    })
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .child(
                                Editor::new(&self.editor)
                                    .appearance(false)
                                    .font_family(super::theme::font())
                                    .text_size(px(self.text_size))
                                    .line_height(px(zoom::line(self.text_size)))
                                    .h_full(),
                            )
                            // Pictures, hidden passwords, copy buttons, cut lines.
                            // (clipped short of the scrollbar, so nothing slides under it)
                            .child(div().absolute().top_0().left_0().bottom_0().right(px(14.)).overflow_hidden().children(inline))
                            .child({
                                let frame = self.editor_frame.clone();
                                let vue = cx.entity().downgrade();
                                let zoomed = vue.clone();
                                gpui::canvas(
                                    move |bounds, _, cx| {
                                        let old = frame.get();
                                        if old != Some(bounds) {
                                            frame.set(Some(bounds));
                                            let resized = old.is_none_or(|o| o.size.width != bounds.size.width);
                                            // First measure (or a resize): draw again in place.
                                            let _ = vue.update(cx, |this, cx| {
                                                this.refit_pending |= resized;
                                                cx.notify()
                                            });
                                        }
                                    },
                                    // Ctrl + wheel and two fingers zoom the text, caught
                                    // before the editor scrolls with them.
                                    move |bounds, _, window, _| {
                                        let vue = zoomed.clone();
                                        window.on_mouse_event(move |e: &gpui::ScrollEvent, phase, window, cx| {
                                            if phase == gpui::DispatchPhase::Capture && e.modifiers.secondary(cx) && bounds.contains(&e.position) {
                                                let by = zoom::wheel_steps(&e.delta);
                                                let _ = vue.update(cx, |this, cx| this.zoom_text(by, window, cx));
                                                cx.stop_propagation();
                                            }
                                        });
                                        let vue = zoomed.clone();
                                        window.on_mouse_event(move |e: &gpui::PinchEvent, phase, window, cx| {
                                            if phase == gpui::DispatchPhase::Capture && bounds.contains(&e.position) {
                                                let _ = vue.update(cx, |this, cx| this.zoom_text(this.text_size * e.delta, window, cx));
                                                cx.stop_propagation();
                                            }
                                        });
                                    },
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                            }),
                    ),
            )
            .when_some(tasks, |d, c| {
                d.child(
                    div()
                        .id("taches-note")
                        .when(only_tasks, |d| d.flex_1().min_h(px(0.)))
                        .when(!only_tasks, |d| d.max_h(px(180. * self.task_scale().clamp(1., 1.5))))
                        .overflow_y_scroll()
                        .child(c),
                )
            })
            .into_any_element();
        // The ✨ floats at the top right of the note, its list under it.
        div()
            .relative()
            .size_full()
            .child(page)
            .when(sparkle.is_some(), |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(18.))
                        .right(px(18.))
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(8.))
                        .children(sparkle)
                        .children(sparkle_box),
                )
            })
            .into_any_element()
    }

    // ---------------------------------------------------------- render: tasks

    fn render_tasks(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let f = self.task_filter;
        let mut col = div().id("toutes-taches").flex().flex_col().flex_1().min_h(px(0.)).overflow_y_scroll().gap(px(14.)).pb(px(UNDER_BAR));
        let mut any = false;
        for (ni, n) in self.notes.iter().enumerate() {
            let tasks: Vec<analysis::Task> = analysis::tasks(&n.body)
                .into_iter()
                .filter(|t| match f {
                    TaskFilter::Todo => !t.done,
                    TaskFilter::Done => t.done,
                    TaskFilter::All => true,
                })
                .collect();
            if tasks.is_empty() {
                continue;
            }
            any = true;
            let id = n.id.clone();
            let mut group = div().flex().flex_col().gap(px(2.)).child(
                div()
                    .id(("groupe", ni))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .pb(px(2.))
                    .text_size(px(15. * self.task_scale()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(th().text_strong)
                    .hover(|s| s.text_color(th().accent))
                    .child(icon("notebook", 15. * self.task_scale(), th().icon))
                    .child(n.display_title())
                    .on_click(cx.listener(move |this, _, window, cx| this.open(&id, window, cx))),
            );
            for t in tasks {
                let key = SharedString::from(format!("t-{}-{}", n.id, t.line));
                let row = task_row(key.clone(), &t, self.task_scale());
                group = group.child(self.task_item(key, t.done, row, Self::slide_task(&n.id, t.line), cx));
            }
            // At the end of the list: check them all.
            if analysis::tasks(&n.body).iter().filter(|t| !t.done).count() >= 2 {
                let id = n.id.clone();
                group = group.child(
                    check_all_row(SharedString::from(format!("tout-{}", n.id)), self.task_scale())
                        .on_click(cx.listener(move |this, _, window, cx| this.check_all_tasks(&id, window, cx))),
                );
            }
            col = col.child(group);
        }
        if !any {
            col = col.child(div().text_color(th().text_pale).child(match f {
                TaskFilter::Done => tr("Aucune tâche faite pour l'instant", "No finished tasks yet"),
                _ => tr("Rien à faire. Bravo!", "Nothing to do. Nice!"),
            }));
        }
        let tab = |id: &'static str, label: &'static str, me: TaskFilter| {
            div()
                .id(id)
                .px(px(12.))
                .py(px(5.))
                .rounded(radius(8.))
                .cursor_pointer()
                .text_size(px(13.))
                .bg(if f == me { th().selected } else { th().surface })
                .when(f != me, |d| d.shadow(frame(false)))
                .text_color(if f == me { th().text_strong } else { th().text })
                .child(label)
        };
        let pct = if self.score.total == 0 { 0. } else { self.score.done as f32 / self.score.total as f32 };
        let compact = self.compact;
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .px(px(if compact { 14. } else { 32. }))
            .pt(px(if compact { 14. } else { 22. }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    // On a phone the top bar already says « Tâches ».
                    .when(!compact, |d| d.child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child(tr("Tâches", "Tasks"))))
                    .child(div().flex_1())
                    .child(tab("f-afaire", tr("À faire", "To do"), TaskFilter::Todo).on_click(cx.listener(|this, _, _, cx| {
                        this.task_filter = TaskFilter::Todo;
                        cx.notify();
                    })))
                    .child(tab("f-faites", tr("Faites", "Done"), TaskFilter::Done).on_click(cx.listener(|this, _, _, cx| {
                        this.task_filter = TaskFilter::Done;
                        cx.notify();
                    })))
                    .child(tab("f-toutes", tr("Toutes", "All"), TaskFilter::All).on_click(cx.listener(|this, _, _, cx| {
                        this.task_filter = TaskFilter::All;
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .h(px(6.))
                    .w_full()
                    .rounded(round())
                    .bg(th().surface).shadow(frame(false))
                    .child(div().h_full().w(gpui::relative(pct)).rounded(round()).bg(th().success)),
            )
            .child(
                field()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(4.))
                    .child(icon("plus", 15., th().text_pale))
                    .child(div().flex_1().child(Input::new(&self.new_task).appearance(false))),
            )
            .child(col)
            .into_any_element()
    }

    // ---------------------------------------------------------- render: settings

    fn render_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let card = |title: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(18.))
                .rounded(radius(12.))
                .bg(th().rail)
                .shadow(frame(false))
                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(th().text_strong).child(title))
        };
        let note = |t: String| div().text_size(px(13.)).text_color(th().text_pale).child(t);

        let lang_btn = |id: &'static str, label: &'static str, code: &'static str, cur: &str| {
            button(id, label, cur == code).on_click(cx.listener(move |this, _, _, cx| this.set_lang(code, cx)))
        };
        let langue = card(tr("Langue", "Language")).child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .child(lang_btn("l-auto", "Auto", "auto", &self.lang))
                .child(lang_btn("l-fr", "Français", "fr", &self.lang))
                .child(lang_btn("l-en", "English", "en", &self.lang)),
        );
        let cur = super::theme::theme();
        let theme_btn = |id: &'static str, label: &'static str, t: Theme| {
            button(id, label, cur == t).on_click(cx.listener(move |this, _, _, cx| this.set_theme(t, cx)))
        };
        let themes = card(tr("Thème", "Theme")).child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .child(theme_btn("t-sombre", tr("Sombre", "Dark"), Theme::Sombre))
                .child(theme_btn("t-clair", tr("Clair", "Light"), Theme::Clair))
                .child(theme_btn("t-ega", "EGA", Theme::Ega)),
        );

        let taille = card(tr("Taille du texte", "Text size"))
            .child(note(tr(
                "La taille de départ des notes et celle des tâches, sur cet appareil. Chaque note peut ensuite avoir la sienne : Ctrl + molette, deux doigts sur le pavé tactile, Ctrl + et Ctrl -. Ctrl 0 revient à la taille de départ.",
                "The starting size of notes, and the size of tasks, on this device. Each note can then have its own: Ctrl + wheel, two fingers on the touchpad, Ctrl + and Ctrl -. Ctrl 0 goes back to the starting size.",
            ).into()))
            .child(self.text_size_setting(cx));

        let taches = card(tr("Tâches", "Tasks"))
            .child(note(if swipe::on() {
                tr(
                    "Glisse une tâche d'un côté : elle est faite. De l'autre : elle va au bas de sa liste. Essaie ici :",
                    "Slide a task one way: it is done. The other way: it goes to the bottom of its list. Try it here:",
                )
            } else {
                tr("Un clic sur la case coche la tâche. Ou bien glisse-la d'un côté ou de l'autre.", "A click on the box checks the task. Or slide it one way or the other.")
            }.into()))
            .child(self.task_style_setting(cx));

        let st = self.claude;
        let dot = |ok: bool, label: &'static str| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .text_size(px(13.))
                .text_color(th().text)
                .child(div().size(px(8.)).rounded(round()).bg(if ok { th().success } else { th().text_pale }))
                .child(label)
        };
        // In the snap or the Flatpak, the config files are out of reach: the commands to type.
        let sandbox = sandbox_mcp();
        let packaged = sandbox.is_some();
        let server = sandbox.map(str::to_string).unwrap_or_else(|| {
            format!(
                "{} mcp",
                std::env::current_exe()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            )
        });
        let claude_cmd = format!("claude mcp add --scope user calepin -- {server}");
        let grok_cmd = format!("grok mcp add --scope user calepin -- {server}");
        let codex_cmd = format!("codex mcp add calepin -- {server}");
        let gemini_cmd = format!("gemini mcp add --scope user calepin {server}");
        let mcp = card(tr("Connecteur MCP", "MCP connector"))
            .child(note(tr(
                "Calepin inclut son propre serveur MCP : Claude (Desktop, Code), Grok, ChatGPT (Codex) et Gemini (ligne de commande, Antigravity) peuvent chercher, lire, créer et modifier tes notes et tes tâches.",
                "Calepin ships its own MCP server: Claude (Desktop, Code), Grok, ChatGPT (Codex) and Gemini (command line, Antigravity) can search, read, create and edit your notes and tasks.",
            ).into()))
            .when(packaged, |d| d.child(note(tr(
                "Dans un terminal, une fois, la commande de chaque outil que tu utilises (Claude Code, Grok, Codex, Gemini). Pour Claude Desktop ou Antigravity, ajoute un serveur MCP avec la commande qui suit le -- de la première.",
                "In a terminal, once, the command of each tool you use (Claude Code, Grok, Codex, Gemini). For Claude Desktop or Antigravity, add an MCP server with the command after the -- of the first.",
            ).into())))
            .when(!packaged, |d| {
                d.child(div().flex().flex_wrap().gap(px(16.)).child(dot(st.desktop, "Claude Desktop")).child(dot(st.code, "Claude Code")).child(dot(st.grok, "Grok")).child(dot(st.codex, "Codex (ChatGPT)")).child(dot(st.gemini, "Gemini")))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .when(!packaged, |d| d.child(button("brancher", tr("Brancher", "Connect"), true).on_click(cx.listener(|this, _, _, cx| {
                        let msgs = calepin::claude_link::link_all();
                        this.claude = calepin::claude_link::status();
                        this.toast(msgs.join(" · "));
                        cx.notify();
                    }))))
                    .child(button("copier-cmd", tr("Copier les commandes", "Copy the commands"), false).on_click({
                        let cmd = format!("{claude_cmd}\n{grok_cmd}\n{codex_cmd}\n{gemini_cmd}");
                        cx.listener(move |this, _, _, cx| this.copy(&cmd, tr("Commandes", "Commands"), cx))
                    })),
            )
            .child(note(claude_cmd))
            .child(note(grok_cmd))
            .child(note(codex_cmd))
            .child(note(gemini_cmd))
            .when(cfg!(target_os = "linux"), |d| d.child({
                // Open at login: Calepin is there for Claude (and syncing) all day.
                let on = autostart_path().is_some_and(|p| p.exists());
                div()
                    .id("demarrage")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .pt(px(4.))
                    .cursor_pointer()
                    .child(icon(if on { "square-check" } else { "square" }, 17., if on { th().accent } else { th().icon }))
                    .child(div().text_size(px(13.)).text_color(th().text).child(tr("Ouvrir au démarrage", "Open at login")))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if calepin::flatpak::inside() {
                            this.portal_autostart(!on, cx);
                        } else if let Err(e) = set_autostart(!on) {
                            this.toast(e);
                        }
                        cx.notify();
                    }))
            }));

        let vault = calepin::sync::current(&self.store);
        let status = self.sync_status();
        let server = calepin::server_mode::is_server(&self.store);
        let mode_btn = |id: &'static str, label: &'static str, on: bool, to_server: bool| {
            button(id, label, on).on_click(cx.listener(move |this, _, _, cx| {
                if calepin::server_mode::is_server(&this.store) != to_server {
                    this.set_server_mode(to_server, cx);
                }
            }))
        };
        let mut sync = card(tr("Synchro entre appareils", "Sync between devices"))
            .child(note(tr(
                "Tes notes restent chez toi, chiffrées de bout en bout. Un code relie tes appareils; un ordinateur toujours allumé peut servir de serveur pour synchroniser de partout.",
                "Your notes stay with you, end-to-end encrypted. A code links your devices; an always-on computer can be the server to sync from anywhere.",
            ).into()))
            // Client or server: Linux only (the server is a systemd service).
            .when(calepin::server_mode::supported(), |d| d.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(13.)).text_color(th().text).child(tr("Cet ordinateur :", "This computer:")))
                    .child(mode_btn("mode-client", tr("Client Calepin", "Calepin client"), !server, false))
                    .child(mode_btn("mode-serveur", tr("Serveur Calepin", "Calepin server"), server, true)),
            ));
        if server {
            let running = calepin::server_mode::running();
            let addr = calepin::server_mode::address();
            let pairing = calepin::sync::pairing(&self.store);
            sync = sync
                .child(note(if running {
                    tr("● Le serveur tourne, même fenêtre fermée. Garde cet ordinateur allumé.", "● The server is running, even with the window closed. Keep this computer on.").into()
                } else {
                    tr("Le serveur ne tourne pas. Choisis « Serveur Calepin » à nouveau pour le relancer.", "The server isn't running. Pick « Calepin server » again to restart it.").into()
                }))
                .child(note(tr("Adresse à écrire sur tes autres appareils :", "Address to type on your other devices:").into()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(10.))
                        .child(div().px(px(12.)).py(px(8.)).rounded(radius(8.)).bg(th().surface).shadow(frame(false)).text_size(px(14.)).text_color(th().text_strong).child(addr.clone()))
                        .child(button("copier-adresse", tr("Copier", "Copy"), false).on_click(cx.listener(move |this, _, _, cx| {
                            this.copy(&addr, tr("Adresse", "Address"), cx)
                        }))),
                );
            sync = match pairing {
                Some(p) => sync
                    .child(note(tr("Code de jumelage, à taper sur l'autre appareil :", "Pairing code, to type on the other device:").into()))
                    .child(div().text_size(px(30.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child(p.shown()))
                    .child(note(trs(
                        format!("Valable jusqu'à {} · un seul appareil", local(p.until).format("%H:%M")),
                        format!("Valid until {} · one device", local(p.until).format("%H:%M")),
                    ))),
                None => sync.child(div().flex().child(button("jumeler", tr("Jumeler un appareil", "Pair a device"), true).on_click(cx.listener(|this, _, _, cx| {
                    if let Err(e) = calepin::sync::start_pairing(&this.store) {
                        this.toast(e.to_string());
                    }
                    cx.notify();
                })))),
            };
        } else if vault.is_some() {
            let peers = calepin::sync::manual_peers(&self.store).join(", ");
            sync = sync
                .child(note(if peers.is_empty() {
                    tr("Jumelé · sur le même Wi-Fi seulement", "Paired · same Wi-Fi only").into()
                } else {
                    trs(format!("Jumelé au serveur {peers}"), format!("Paired with the server {peers}"))
                }))
                .when(!status.is_empty(), |d| d.child(note(status)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(button("synchro-maint", tr("Synchroniser", "Sync now"), true).on_click(cx.listener(|this, _, _, cx| {
                            if let Some(n) = &this.sync {
                                n.sync_now();
                            }
                            this.toast(tr("Synchro lancée", "Sync started"));
                            cx.notify();
                        })))
                        .child(button("quitter", tr("Se déjumeler", "Unpair"), false).on_click(cx.listener(|this, _, _, cx| this.unpair(cx)))),
                );
        } else {
            sync = sync
                .child(note(tr(
                    "Sur le serveur, clique « Jumeler un appareil », puis écris ici son adresse et le code affiché :",
                    "On the server, click « Pair a device », then type its address and the code shown here:",
                ).into()))
                .child(field().child(Input::new(&self.relay_input).appearance(false)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(field().flex_1().min_w(px(160.)).child(Input::new(&self.join_input).appearance(false)))
                        .child(button("rejoindre", tr("Jumeler", "Pair"), true).on_click(cx.listener(|this, _, window, cx| this.join_vault(window, cx)))),
                );
        }

        let key_set = self.api_key().is_some();
        let choice = self.ia_choice.clone();
        let saved = self.ia_service();
        let saved_name = calepin::remember::name_of(&saved);
        let (prefix, site) = calepin::remember::key_hint(&choice);
        let choice_name = calepin::remember::name_of(&choice);
        let ai_error = self.ai_error.clone();
        let api = card(tr("Assistant (facultatif)", "Assistant (optional)"))
            .child(note(tr(
                "Choisis Claude, ChatGPT, Gemini ou Grok, puis colle ta clé. L'assistant lit la note ouverte et fait briller le bouton ✨ quand il y a des choses à retenir (rendez-vous, promesses, dates). Les mots de passe confirmés sont masqués avant l'envoi.",
                "Choose Claude, ChatGPT, Gemini or Grok, then paste your key. The assistant reads the open note and lights the ✨ button when there are things to remember (appointments, promises, dates). Confirmed passwords are masked before sending.",
            ).into()))
            .child(div().flex().flex_wrap().gap(px(8.)).children(calepin::remember::SERVICES.map(|s| {
                let on = choice == s;
                let name = calepin::remember::name_of(s);
                button(SharedString::from(format!("ia-{s}")), if on { format!("● {name}") } else { name.to_string() }, on).on_click(cx.listener(move |this, _, _, cx| {
                    this.ia_choice = s.into();
                    cx.notify();
                }))
            })))
            .child(note(trs(
                format!("La clé {choice_name} commence par {prefix} ({site})."),
                format!("A {choice_name} key starts with {prefix} ({site})."),
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(field().flex_1().child(Input::new(&self.api_key_input).appearance(false)))
                    .child(button("cle-garder", tr("Enregistrer", "Save"), true).on_click(cx.listener(|this, _, window, cx| {
                        let k = this.api_key_input.read(cx).value().trim().to_string();
                        let service = this.ia_choice.clone();
                        if k.is_empty() {
                            let _ = this.store.set_meta("ia_api_key", "");
                            let _ = this.store.set_meta("claude_api_key", "");
                            this.toast(tr("Clé retirée", "Key removed"));
                        } else if !calepin::remember::key_ok(&service, &k) {
                            let (name, prefix) = (calepin::remember::name_of(&service), calepin::remember::key_hint(&service).0);
                            this.toast(trs(format!("La clé {name} commence par {prefix}"), format!("A {name} key starts with {prefix}")));
                            cx.notify();
                            return;
                        } else {
                            let _ = this.store.set_meta("ia_service", &service);
                            let _ = this.store.set_meta("ia_api_key", &k);
                            let _ = this.store.set_meta("claude_api_key", if service == "claude" { k.as_str() } else { "" });
                            this.api_key_input.update(cx, |s, cx| s.set_value("", window, cx));
                            this.toast(tr("Clé enregistrée", "Key saved"));
                        }
                        this.schedule_ai(cx);
                        cx.notify();
                    }))),
            )
            .child(note(if key_set {
                trs(
                    format!("Clé enregistrée · {saved_name} · {}", calepin::remember::model_for(&saved)),
                    format!("Key saved · {saved_name} · {}", calepin::remember::model_for(&saved)),
                )
            } else {
                tr("Aucune clé : la détection des dates dans les tâches marche quand même.", "No key: dates in tasks are still detected.").into()
            }))
            .when_some(ai_error, |d, e| d.child(div().text_size(px(12.)).text_color(th().danger).child(e)));

        let import = card(tr("Importer", "Import"))
            .child(note(tr(
                "Standard Notes (sauvegarde décryptée), Google Keep (Takeout), Evernote (.enex), Simplenote, Obsidian, Joplin, Bear, Notion, Notesnook ou tout dossier de fichiers Markdown/texte. Fichier, dossier ou .zip. Réimporter met à jour sans doublons.",
                "Standard Notes (decrypted backup), Google Keep (Takeout), Evernote (.enex), Simplenote, Obsidian, Joplin, Bear, Notion, Notesnook or any folder of Markdown/text files. File, folder or .zip. Re-importing updates without duplicates.",
            ).into()))
            .child(div().flex().child(button("importer", tr("Choisir un fichier ou un dossier…", "Choose a file or folder…"), true).on_click(cx.listener(|this, _, _, cx| this.import(cx)))));

        let data = card(tr("Données", "Data"))
            .child(note(tr(
                "Tout est sur cet appareil. Exporte une copie complète (notes, corbeille, photos) en .zip; « Importer » la relit sans doublons.",
                "Everything is on this device. Export a full copy (notes, trash, photos) as a .zip; « Import » reads it back without duplicates.",
            ).into()))
            .child(div().flex().child(button("exporter", tr("Exporter tout…", "Export everything…"), true).on_click(cx.listener(|this, _, _, cx| this.export(cx)))))
            .child(note(self.store.dir().display().to_string()));

        // App icon, as in Jasette: dark or white tile.
        let white = self.store.meta("icone").as_deref() == Some("blanche");
        let tile = |id: &'static str, name: &'static str, chosen: bool, value: &'static str| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .p(px(10.))
                .rounded(radius(14.))
                .cursor_pointer()
                .border_2()
                .border_color(if chosen { th().accent } else { gpui::hsla(0., 0., 0., 0.) })
                .hover(|s| s.bg(th().hover))
                .child(img(icon_variant(value == "blanche", 128)).size(px(64.)))
                .child(div().text_size(px(13.)).text_color(th().text).child(name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let _ = this.store.set_meta("icone", value);
                    if let Err(e) = install_icon(value == "blanche") {
                        this.toast(e);
                    }
                    cx.notify();
                }))
        };
        let icon_card = card(tr("Icône de l'app", "App icon")).child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .child(tile("icone-sombre", tr("Sombre", "Dark"), !white, "sombre"))
                .child(tile("icone-blanche", tr("Blanche", "White"), white, "blanche")),
        );

        let about = card(tr("À propos", "About"))
            .child(div().text_size(px(13.)).text_color(th().text).child(format!("Calepin {}", env!("CARGO_PKG_VERSION"))))
            .child(note(format!("{} Jonathan Guernon", tr("Par", "By"))))
            .when(calepin::snap::inside(), |d| d.child(note(tr(
                "Installé par le Snap Store, qui fait les mises à jour. Le mode serveur demande le .deb ou le .tar.gz.",
                "Installed from the Snap Store, which handles updates. Server mode needs the .deb or the .tar.gz.",
            ).into())))
            .when(calepin::flatpak::inside(), |d| d.child(note(tr(
                "Installé par Flatpak, qui fait les mises à jour (GNOME Logiciels, Discover ou flatpak update). Le mode serveur demande le .deb ou le .tar.gz.",
                "Installed with Flatpak, which handles updates (GNOME Software, Discover or flatpak update). Server mode needs the .deb or the .tar.gz.",
            ).into())));

        div()
            .id("reglages")
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .max_w(px(760.))
                    .px(px(if self.compact { 14. } else { 32. }))
                    .pt(px(24.)).pb(px(UNDER_BAR))
                    .child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).text_color(th().text_strong).child(tr("Réglages", "Settings")))
                    .child(langue)
                    .child(self.sharing_settings(cx))
                    .child(themes)
                    .child(taille)
                    .child(taches)
                    .child(mcp)
                    .child(api)
                    .child(sync)
                    .child(import)
                    .child(data)
                    .when(!packaged, |d| d.child(icon_card))
                    .child(about),
            )
            .into_any_element()
    }

    // ---------------------------------------------------------- render: score bar

    /// `corners`: the window's own corner radii (a client-decorated window is
    /// rounded; the bar touches its two bottom corners and rounds them too).
    fn render_score(&self, corners: gpui::Corners<gpui::Pixels>) -> impl IntoElement {
        const SCORE_H: f32 = 68.;
        let gain = self.score.gain.filter(|(_, t)| t.elapsed() < Duration::from_millis(1800));
        let fade = gain.map(|(_, t)| 1. - t.elapsed().as_secs_f32() / 1.8).unwrap_or(0.);
        let words = self.score.shown.round().max(0.) as usize;
        let status = self.sync_status();
        // « Synchro 19:13 » over « 2/2 appareil(s) ».
        let (sync_line, devices_line) = match status.split_once(" · ") {
            Some((a, b)) => (a.to_string(), Some(b.to_string())),
            None => (status.clone(), None),
        };
        let row = || div().flex().items_center().gap(px(6.)).h(px(22.));
        // A card of its own under the panes, like Jasette's boxes: rounded,
        // set off from the edges, words over tasks on the left, sync over
        // devices on the right.
        // Floats over the panes' bottom: a frosted glass (gpui has no
        // backdrop blur on Linux), the content showing through faintly.
        // Narrow window: like Jasette's phone bar, a full-width panel flush
        // with the bottom, a thin line on top.
        let narrow = self.compact;
        // A blurred copy of what scrolls under the bar (as the drawer does):
        // the note rows or timeline cards, redrawn as soft blobs at the
        // positions they were laid out at in this very frame.
        let rows = (self.view == View::Notes && !(narrow && self.phone_note)).then(|| self.row_rects.clone());
        let (base, sel, strong, text, row_c) = (th().main, alpha(th().selected, 0.9), alpha(th().text_strong, 0.45), alpha(th().text, 0.25), th().list);
        let frost = gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.paint_quad(gpui::fill(bounds, base).corner_radii(gpui::Corners { top_left: px(0.), top_right: px(0.), ..corners }));
                let blob = |window: &mut Window, x: gpui::Pixels, y: gpui::Pixels, w: gpui::Pixels, h: gpui::Pixels, color: gpui::Hsla, r: f32| {
                    let b = gpui::Bounds::new(gpui::point(x, y), gpui::size(w.max(px(1.)), h));
                    if b.intersects(&bounds.dilate(px(r))) {
                        window.paint_drop_shadows(b, gpui::Corners::all(px(6.)), &[gpui::BoxShadow {
                            color,
                            offset: gpui::point(px(0.), px(0.)),
                            blur_radius: px(r),
                            spread_radius: px(-2.),
                            inset: false,
                        }]);
                    }
                };
                if let Some(rows) = &rows {
                    for (b, active) in rows.borrow().iter() {
                        let (x, y) = (b.origin.x, b.origin.y);
                        blob(window, x, y, b.size.width, b.size.height, if *active { sel } else { row_c }, 16.);
                        blob(window, x + px(12.), y + px(10.), (b.size.width - px(24.)).min(px(150.)), px(14.), strong, 14.);
                        blob(window, x + px(12.), y + px(34.), b.size.width - px(24.), px(12.), text, 14.);
                    }
                }
            },
        )
        // Absolute children are placed in the content box: reach over the
        // bar's 18 px side padding too.
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(-18.))
        .right(px(-18.));
        // Wide or narrow: like Jasette's phone bar, a full-width panel flush
        // with the bottom, a thin line on top.
        div().absolute().left_0().right_0().bottom_0().child(
            div()
                .id("barre-score")
                .occlude()
                .flex()
                .items_center()
                .gap(px(18.))
                .h(px(SCORE_H))
                .px(px(18.))
                .relative()
                .overflow_hidden()
                .rounded_bl(corners.bottom_left)
                .rounded_br(corners.bottom_right)
                .child(frost)
                .child(div().absolute().top_0().bottom_0().left(px(-18.)).right(px(-18.)).rounded_bl(corners.bottom_left).rounded_br(corners.bottom_right).bg(alpha(th().surface, 0.74)))
                .border_t_1()
                .border_color(th().rule)
                .text_size(px(13.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            row()
                                .child(icon("pencil", 14., th().accent))
                                .child(div().font_weight(FontWeight::BOLD).text_color(th().text_strong).child(fmt_int(words)))
                                .child(div().text_color(th().text_pale).child(tr("mots", "words")))
                                .when_some(gain, |d, (g, _)| {
                                    d.child(div().font_weight(FontWeight::BOLD).text_color(alpha(th().success, fade)).child(format!("+{g}")))
                                }),
                        )
                        .child(
                            row()
                                .child(icon("square-check", 14., th().success))
                                .child(div().font_weight(FontWeight::BOLD).text_color(th().text_strong).child(format!(
                                    "{}/{}",
                                    fmt_int(self.score.done),
                                    fmt_int(self.score.total)
                                )))
                                .child(div().text_color(th().text_pale).child(tr("tâches", "tasks"))),
                        ),
                )
                .child(div().flex_1())
                .when_some(self.toast.as_ref(), |d, (msg, _)| {
                    d.child(div().px(px(10.)).py(px(2.)).rounded(px(6.)).bg(th().selected).text_color(th().text_strong).child(msg.clone()))
                })
                .when(!status.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap(px(2.))
                            .text_color(th().text_pale)
                            .child(row().child(icon("refresh-cw", 12., th().text_pale)).child(sync_line))
                            .when_some(devices_line, |d, l| d.child(row().child(icon("monitor-smartphone", 12., th().text_pale)).child(l))),
                    )
                }),
        )
    }
}

fn section_title(t: &'static str) -> impl IntoElement {
    div().px(px(10.)).pt(px(10.)).pb(px(4.)).text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(th().text_pale).child(t.to_uppercase())
}

/// A task: its box, its text and its deadline, `k` times the usual size (the
/// text size from the settings, not the open note's zoom).
fn task_row(id: impl Into<gpui::ElementId>, t: &analysis::Task, k: f32) -> gpui::Stateful<gpui::Div> {
    let today = chrono::Local::now().date_naive();
    let chip = if t.done {
        None
    } else {
        calepin::remember::due_in_text(&t.text, today).and_then(|d| ai::due_chip(&d, today, chrono::Local::now().naive_local(), k))
    };
    div()
        .id(id.into())
        .flex()
        .items_start()
        .gap(px(10.))
        .px(px(8.))
        .py(px(5.))
        .rounded(radius(8.))
        .cursor_pointer()
        .hover(|s| s.bg(th().hover))
        .child(first_line(k).child(swipe::task_mark(t.done, k)))
        .child(
            // Long tasks wrap, aligned under their first line.
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(14. * k))
                .line_height(px(TASK_LINE * k))
                .text_color(if t.done { th().text_pale } else { th().text_strong })
                .when(t.done, |d| d.line_through())
                .child(t.text.clone()),
        )
        .children(chip.map(|c| first_line(k).child(c)))
}

/// The line height of a task's text, at the usual size.
const TASK_LINE: f32 = 22.;

/// What sits beside a task's text (its box, its deadline): centered on the
/// first line, whatever the size and however many lines the text takes.
fn first_line(k: f32) -> gpui::Div {
    // Letters sit a little under the middle of their line: half a pixel more.
    div().flex_none().h(px(TASK_LINE * k)).pt(px(k)).flex().items_center()
}

/// « modifiée 11 déc. 12:48 »: short, with the year only when it isn't this one.
fn edited_label(ms: i64) -> String {
    use chrono::Datelike;
    let t = local(ms);
    const FR: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    let month = if is_english() { MONTHS[t.month0() as usize][..3].to_string() } else { FR[t.month0() as usize].to_string() };
    let year = if t.year() == chrono::Local::now().year() { String::new() } else { format!(" {}", t.year()) };
    let when = if is_english() { format!("{month} {}{year} {}", t.day(), t.format("%H:%M")) } else { format!("{} {month}{year} {}", t.day(), t.format("%H:%M")) };
    format!("{} {when}", tr("modifiée", "edited"))
}

/// « Tout marquer fait » at the end of a task list, lined up with the tasks.
fn check_all_row(id: impl Into<gpui::ElementId>, k: f32) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(8.))
        .py(px(5.))
        .rounded(radius(8.))
        .cursor_pointer()
        .text_size(px(13. * k))
        .text_color(th().text_pale)
        .hover(|s| s.bg(th().hover).text_color(th().success))
        .child(icon("check-check", 17. * k, th().text_pale))
        .child(tr("Tout marquer fait", "Mark all done"))
}

gpui::actions!(calepin, [NewNote, FocusSearch, TextLarger, TextSmaller, TextReset]);

/// One row of the timeline's virtual list.
enum TimelineRow {
    Month(i32, u32),
    /// A note's card; `day` is set on the first card of its day.
    Card { id: String, day: Option<chrono::NaiveDate> },
}

/// The app icon on its white tile (assets/icon/calepin-mono-*.png), for the title bar.
/// The XDG autostart entry (~/.config/autostart/calepin.desktop).
fn autostart_path() -> Option<std::path::PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(config.join("autostart/calepin.desktop"))
}

/// The MCP server's command inside a sandbox (snap, Flatpak); None for a normal install.
fn sandbox_mcp() -> Option<&'static str> {
    if calepin::snap::inside() {
        Some(calepin::snap::MCP_COMMAND)
    } else if calepin::flatpak::inside() {
        Some(calepin::flatpak::MCP_COMMAND)
    } else {
        None
    }
}

/// Opens Calepin at login (or stops). In the Flatpak this file only remembers the
/// choice: the portal starts the app (`portal_autostart`).
fn set_autostart(on: bool) -> Result<(), String> {
    let path = autostart_path().ok_or("config folder not found")?;
    if !on {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    // In the snap, snapd reads this file (`autostart:` in snapcraft.yaml) and starts the app.
    let exe = if calepin::snap::inside() { "calepin".into() } else { std::env::current_exe().map_err(|e| e.to_string())?.display().to_string() };
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Calepin\nExec=\"{}\"\nIcon=calepin\nStartupWMClass=calepin\nX-GNOME-Autostart-enabled=true\n",
        exe
    );
    std::fs::write(&path, entry).map_err(|e| e.to_string())
}

/// Calepin's two icons (dark and white), at every icon theme size.
macro_rules! icon_sizes {
    ($name:literal) => {
        [
            (16, include_bytes!(concat!("../../assets/icon/", $name, "-16.png")).as_slice()),
            (32, include_bytes!(concat!("../../assets/icon/", $name, "-32.png")).as_slice()),
            (48, include_bytes!(concat!("../../assets/icon/", $name, "-48.png")).as_slice()),
            (64, include_bytes!(concat!("../../assets/icon/", $name, "-64.png")).as_slice()),
            (128, include_bytes!(concat!("../../assets/icon/", $name, "-128.png")).as_slice()),
            (256, include_bytes!(concat!("../../assets/icon/", $name, "-256.png")).as_slice()),
            (512, include_bytes!(concat!("../../assets/icon/", $name, "-512.png")).as_slice()),
        ]
    };
}
const ICON_DARK: [(u32, &[u8]); 7] = icon_sizes!("calepin");
const ICON_WHITE: [(u32, &[u8]); 7] = icon_sizes!("calepin-mono");
const ICON_DARK_SVG: &[u8] = include_bytes!("../../assets/icon/calepin.svg");
const ICON_WHITE_SVG: &[u8] = include_bytes!("../../assets/icon/calepin-mono.svg");

static ICON_IS_WHITE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The dark or white icon at a given size, as a GPUI image.
fn icon_variant(white: bool, size: u32) -> Arc<gpui::Image> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<(bool, u32), Arc<gpui::Image>>>> = std::sync::OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry((white, size))
        .or_insert_with(|| {
            let list = if white { &ICON_WHITE } else { &ICON_DARK };
            let bytes = list.iter().find(|(t, _)| *t == size).map(|(_, b)| *b).unwrap_or(list[3].1);
            Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes.to_vec()))
        })
        .clone()
}

/// The title bar's icon: the one chosen in the settings.
fn title_icon() -> Arc<gpui::Image> {
    icon_variant(ICON_IS_WHITE.load(std::sync::atomic::Ordering::Relaxed), 64)
}

/// Installs the chosen icon into the user's icon theme
/// (~/.local/share/icons/hicolor): the menu, dock and taskbar pick it up.
/// The launcher is touched so GNOME rereads it.
fn install_icon(white: bool) -> Result<(), String> {
    ICON_IS_WHITE.store(white, std::sync::atomic::Ordering::Relaxed);
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    return Ok(());
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")))
        .ok_or("data folder not found")?;
    let theme = data.join("icons/hicolor");
    for (t, bytes) in if white { &ICON_WHITE } else { &ICON_DARK } {
        let d = theme.join(format!("{t}x{t}/apps"));
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        std::fs::write(d.join("calepin.png"), bytes).map_err(|e| e.to_string())?;
    }
    let d = theme.join("scalable/apps");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("calepin.svg"), if white { ICON_WHITE_SVG } else { ICON_DARK_SVG }).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("gtk-update-icon-cache")
        .args(["-q", "-t", "-f"])
        .arg(&theme)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let launcher = data.join("applications/calepin.desktop");
    if let Ok(c) = std::fs::read(&launcher) {
        let _ = std::fs::write(&launcher, c);
    }
    Ok(())
}

impl Render for Calepin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::env::var_os("CALEPIN_DEBUG_RENDERS").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering};
            static N: AtomicU64 = AtomicU64::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            if n % 50 == 0 {
                eprintln!("render #{n} at {:?}", std::time::SystemTime::now());
            }
        }
        if window.focused(cx).is_none() {
            window.focus(&self.idle_focus, cx);
        }
        let compact = window.viewport_size().width < px(700.);
        if compact != self.compact {
            self.compact = compact;
            self.drawer = false;
        }
        let started = std::time::Instant::now();
        let main: AnyElement = match self.view {
            View::Tasks => self.render_tasks(cx),
            View::Loops => self.render_loops(cx),
            View::Photos => self.render_photos(cx),
            View::Trash => self.render_trash(cx),
            View::Shared => self.render_sharing(window,cx),
            View::Settings => self.render_settings(cx),
            View::Notes if compact && self.phone_note && self.selected.is_some() => div().size_full().pb(px(UNDER_BAR)).child(self.render_editor(window, cx)).into_any_element(),
            View::Notes if compact => self.render_list(cx).into_any_element(),
            View::Notes => div()
                .flex()
                .size_full()
                .child(self.render_list(cx))
                .child(div().flex_1().min_w(px(0.)).h_full().pb(px(UNDER_BAR)).child(self.render_editor(window, cx)))
                .into_any_element(),
        };
        let viewer = self.render_photo_viewer(cx);
        let score = self.render_score(gpui_component::window_corner_radii(window, cx)).into_any_element();
        let rail = (!compact || self.drawer).then(|| self.render_rail(cx).into_any_element());
        if std::env::var_os("CALEPIN_DEBUG_RENDERS").is_some() {
            eprintln!("render {:?} in {:?}", self.view, started.elapsed());
        }
        let floating = compact && self.view == View::Shared;
        let top_bar = (compact && !floating).then(|| self.render_phone_bar(cx));
        let shared_bar = floating.then(|| self.render_phone_bar(cx));
        let app = div()
            .id("calepin")
            .key_context("Calepin")
            .on_action(cx.listener(|this, _: &NewNote, window, cx| this.new_note(window, cx)))
            .on_action(cx.listener(|this, _: &TextLarger, window, cx| this.zoom_key(Some(1.), window, cx)))
            .on_action(cx.listener(|this, _: &TextSmaller, window, cx| this.zoom_key(Some(-1.), window, cx)))
            .on_action(cx.listener(|this, _: &TextReset, window, cx| this.zoom_key(None, window, cx)))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.view = View::Notes;
                this.search.update(cx, |s, cx| s.focus(window, cx));
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, |_, _, _| {})
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(th().bg)
            .text_color(th().text)
            .font_family(super::theme::font())
            .child(div().absolute().size_0().track_focus(&self.idle_focus))
            .children(top_bar)
            .child(if compact {
                // Phone: one column; the rail slides over it.
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(div().relative().size_full().overflow_hidden().bg(th().main).child(main).children(viewer))
                    .when(!(self.view == View::Notes && self.phone_note && self.selected.is_some()), |d| d.child(self.render_glass_plus(cx)))
                    .children(shared_bar)
                    .when_some(rail, |d, rail| {
                        d.child(
                            div()
                                .id("tiroir-fond")
                                .absolute()
                                .inset_0()
                                .bg(gpui::hsla(0., 0., 0., 0.3))
                                // Clicks stop here: nothing underneath reacts.
                                .occlude()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.drawer = false;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("tiroir")
                                .occlude()
                                .absolute()
                                .top_0()
                                .left_0()
                                .h_full()
                                .overflow_hidden()
                                .border_r_1()
                                .border_color(th().rule)
                                .shadow(shadow_lg())
                                .child(self.frosted_copy())
                                .child({
                                    let frame = self.drawer_frame.clone();
                                    let vue = cx.entity().downgrade();
                                    gpui::canvas(
                                        move |b, _, cx| {
                                            if frame.get().map(|f| f.origin) != Some(b.origin) {
                                                frame.set(Some(b));
                                                let _ = vue.update(cx, |_, cx| cx.notify());
                                            }
                                        },
                                        |_, _, _, _| {},
                                    )
                                    .absolute()
                                    .size_full()
                                })
                                // Any choice in the drawer closes it (before the item acts).
                                .capture_any_mouse_up(cx.listener(|this, _, _, cx| {
                                    this.drawer = false;
                                    this.phone_note = false;
                                    cx.notify();
                                }))
                                .child(rail),
                        )
                    })
            } else {
                div().flex().flex_1().min_h(px(0.)).children(rail).child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .p(px(8.))
                        .pl(px(0.))
                        .child(div().relative().size_full().rounded(radius(12.)).shadow(frame(true)).overflow_hidden().bg(th().main).child(main).children(viewer)),
                )
            })
            .child(score)
            .when_some(self.scribble.clone(), |d, s| d.child(s));
        if !super::client_frame() {
            return app.into_any_element();
        }
        // Our title bar (move, double-click, window buttons). The frame itself
        // (shadow margin, border, resizable edges) is drawn by gpui-component's
        // Root, which wraps every window in `window_border()`: a second border
        // here declared a zero inset to the compositor while Root's 20 px margin
        // stayed, which showed as a transparent ring around the window.
        div().size_full().child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .bg(th().bg)
                .child(
                    gpui_component::TitleBar::new().bg(th().rail).border_color(th().rule).child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .font_family(super::theme::font())
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(th().text)
                            // The white-tile app icon, as Jasette's title bar.
                            .flex_1()
                            .child(img(title_icon()).size(px(18.)))
                            .child("Calepin"),
                    ).when(!compact && self.view == View::Notes && self.current().is_some() && self.scribble.is_none() && self.photo_open.is_none(),
                        |bar| bar.child(self.note_tools(false, cx))),
                )
                .child(div().flex_1().min_h(px(0.)).child(app)),
        )
        .into_any_element()
    }
}

/// What « Plus tard » sets aside: this note with these topics.
fn split_key(note_id: &str, secs: &[analysis::Section]) -> String {
    let titles: Vec<&str> = secs.iter().map(|s| s.title.as_str()).collect();
    format!("{note_id}\u{1f}{}", titles.join("\u{1f}"))
}
