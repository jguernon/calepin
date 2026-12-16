//! What is drawn inside the note text: pictures where they were pasted,
//! blurred passwords (shown while the pointer is over them), a copy button
//! at the end of each credential line, and the « cut here » lines.
//!
//! The editor only knows lines of equal height, so a picture is given room
//! with spacer lines (a lone zero-width space) after its `![…](calepin:id)`
//! line. Spacers exist only in the editor: they are stripped on save.

use gpui::{
    AnyElement, App, BoxShadow, Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, div, hsla, img, point, prelude::FluentBuilder, px,
};

use calepin::i18n::tr;
use calepin::secrets::{self, Kind};

use super::super::theme::{alpha, frame, icon, radius, round, th};
use super::Calepin;

/// Wraps the last overlay pushed so it follows its anchor (see [`Follow`]).
fn follow(
    out: &mut Vec<AnyElement>,
    editor: &gpui::Entity<super::EditorState>,
    anchor: std::ops::Range<usize>,
    was: gpui::Point<Pixels>,
) {
    if let Some(child) = out.pop() {
        out.push(Follow { child, editor: editor.clone(), anchor, was }.into_any_element());
    }
}

pub(super) const SPACER: char = '\u{200B}';

/// Keeps an overlay on its text while typing. The overlay is placed at
/// render time from the editor's layout of the previous frame; once the
/// editor has laid out this frame (it comes first in the wrapper), the
/// overlay is shifted by how much its anchor moved, so it never lags.
struct Follow {
    child: AnyElement,
    editor: gpui::Entity<super::EditorState>,
    anchor: std::ops::Range<usize>,
    was: gpui::Point<Pixels>,
}

impl gpui::Element for Follow {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut App,
    ) {
        let now = self.editor.read(cx).range_to_bounds(&self.anchor).map_or(self.was, |b| b.origin);
        let delta = now - self.was;
        window.with_element_offset(delta, |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut gpui::Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
/// Widest a picture is shown in a note.
const PICTURE_MAX_W: f32 = 520.;

/// The image id of a `![…](calepin:<id>)` line.
pub(super) fn picture_id(line: &str) -> Option<&str> {
    let t = line.trim();
    let rest = t.strip_prefix("![")?;
    let close = rest.find("](calepin:")?;
    let id = rest[close + "](calepin:".len()..].strip_suffix(')')?;
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')).then_some(id)
}

pub(super) fn is_spacer(line: &str) -> bool {
    !line.is_empty() && line.chars().all(|c| c == SPACER)
}

/// Editor text → note body.
pub(super) fn to_body(text: &str) -> String {
    text.split('\n').filter(|l| !is_spacer(l)).map(|l| l.replace(SPACER, "")).collect::<Vec<_>>().join("\n")
}

/// Body line index → editor line index.
pub(super) fn editor_line(text: &str, body_line: usize) -> Option<usize> {
    text.split('\n').enumerate().filter(|(_, l)| !is_spacer(l)).nth(body_line).map(|(i, _)| i)
}

/// Shown size of a picture: at most PICTURE_MAX_W (or `avail`) wide.
fn shown_size(dims: (u32, u32), avail: f32) -> (f32, f32) {
    let (w, h) = (dims.0.max(1) as f32, dims.1.max(1) as f32);
    let sw = w.min(PICTURE_MAX_W).min(avail.max(80.));
    (sw, sw * h / w)
}

impl Calepin {
    fn picture_dims(&mut self, id: &str) -> Option<(u32, u32)> {
        if let Some(d) = self.img_dims.get(id) {
            return Some(*d);
        }
        let d = image::image_dimensions(self.store.image_path(id)).ok()?;
        self.img_dims.insert(id.to_string(), d);
        Some(d)
    }

    /// Spacer lines a picture needs under its own line.
    pub(super) fn spacers_for(&mut self, id: &str) -> usize {
        let Some(d) = self.picture_dims(id) else { return 0 };
        // The width it will have in this window (text indent and right margin off).
        let avail = self.editor_frame.get().map_or(PICTURE_MAX_W, |f| f.size.width.to_f64() as f32 - 60.);
        let (_, h) = shown_size(d, avail);
        (((h + 10.) / super::zoom::line(self.text_size)).ceil() as usize).saturating_sub(1)
    }

    /// Note body → editor text (room made under each picture).
    pub(super) fn to_editor(&mut self, body: &str) -> String {
        let mut out: Vec<String> = Vec::new();
        for line in body.split('\n') {
            out.push(line.to_string());
            if let Some(id) = picture_id(line) {
                let n = self.spacers_for(id);
                out.extend(std::iter::repeat_n(SPACER.to_string(), n));
            }
        }
        out.join("\n")
    }

    pub(super) fn editor_body(&self, cx: &App) -> String {
        to_body(&self.editor.read(cx).value())
    }

    /// Everything drawn over the editor, in the editor's own coordinates
    /// (the caller clips it to the editor).
    pub(super) fn render_inline(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(note) = self.current().cloned() else { return Vec::new() };
        let (text, area, view, lh) = {
            let ed = self.editor.read(cx);
            let Some(area) = ed.text_bounds() else { return Vec::new() };
            (ed.value().to_string(), area, ed.input_bounds(), ed.line_height().unwrap_or(px(super::zoom::line(self.text_size))))
        };
        let editor = self.editor.clone();
        let bounds = move |cx: &App, r: std::ops::Range<usize>| editor.read(cx).range_to_bounds(&r);
        // The overlay sits exactly on the editor's wrapper, measured last frame.
        let origin = self.editor_frame.get().map_or(view.origin, |b| b.origin);
        let mut out: Vec<AnyElement> = Vec::new();

        // Line starts (bytes).
        let mut starts = vec![0usize];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        let lines: Vec<&str> = text.split('\n').collect();
        let first_char = |off: usize| text[off..].chars().next().filter(|c| *c != '\n').map_or(off + 1, |c| off + c.len_utf8());

        // Pictures.
        let avail = (area.size.width - px(16.)).to_f64() as f32;
        for (li, line) in lines.iter().enumerate() {
            let Some(id) = picture_id(line) else { continue };
            let id = id.to_string();
            let n = lines[li + 1..].iter().take_while(|l| is_spacer(l)).count();
            // The top of the block, from whichever of its lines is laid out.
            let place = (0..=n).find_map(|k| {
                let off = starts[li + k];
                let r = off..first_char(off).min(text.len()).max(off + 1);
                bounds(cx, r.clone()).map(|b| (b.left(), b.top() - lh * k as f32, r, b.origin))
            });
            let Some((left, top, anchor, was)) = place else { continue };
            let Ok(Some(info)) = self.store.image(&id) else { continue };
            let Some(handle) = self.image_handle(&info) else { continue };
            let Some(d) = self.picture_dims(&id) else { continue };
            // Never under the scrollbar: a margin on the right, like on the left.
            let room = self.editor_frame.get().map_or(avail, |f| (f.right() - left - px(28.)).to_f64() as f32);
            let (w, h) = shown_size(d, avail.min(room));
            let words = info.words.clone();
            let (id1, id2, id3) = (id.clone(), id.clone(), id.clone());
            let busy = self.ai_busy.contains(&format!("photo:{id}"));
            out.push(
                div()
                    .id(SharedString::from(format!("photo-{id}")))
                    .absolute()
                    .left(left - origin.x)
                    .top(top - origin.y + px(3.))
                    .w(px(w))
                    .h(px(h))
                    .rounded(radius(10.))
                    .overflow_hidden()
                    .bg(th().surface).shadow(frame(false))
                    .cursor_pointer()
                    .group("photo")
                    .child(img(handle).size_full().object_fit(ObjectFit::Cover))
                    // Its words, bottom left; tools on hover, top right.
                    .when(!words.is_empty(), |d| {
                        d.child(
                            div()
                                .absolute()
                                .bottom(px(8.))
                                .left(px(8.))
                                .flex()
                                .flex_wrap()
                                .gap(px(4.))
                                .children(words.iter().map(|w| {
                                    div()
                                        .px(px(7.))
                                        .py(px(1.))
                                        .rounded(radius(999.))
                                        .bg(hsla(0., 0., 0., 0.6))
                                        .text_size(px(12.))
                                        .text_color(th().text_strong)
                                        .child(format!("#{w}"))
                                })),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .top(px(8.))
                            .right(px(8.))
                            .flex()
                            .gap(px(4.))
                            .when(!busy, |d| d.invisible().group_hover("photo", |s| s.visible()))
                            .child(
                                photo_tool("photo-gribouiller", "pencil", tr("Gribouiller", "Scribble"))
                                    .id(SharedString::from(format!("g-{id1}")))
                                    .on_click(cx.listener(move |this, _, _, cx| this.open_scribble(&id1, cx))),
                            )
                            .child(super::photos::ai_chip(SharedString::from(format!("ia-{id3}")), busy, self.assistant_name(), cx.listener(
                                move |this, _, _, cx| this.analyse_photo(&id3, cx),
                            )))
                            .child(
                                photo_tool("photo-mots", "tag", tr("Mots", "Words"))
                                    .id(SharedString::from(format!("m-{id2}")))
                                    .on_click(cx.listener(move |this, _, window, cx| this.open_photo(&id2, window, cx))),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| this.open_photo(&id, window, cx)))
                    .into_any_element(),
            );
            follow(&mut out, &self.editor, anchor, was);
        }

        // Credentials: blurred passwords, copy buttons at line ends. Nothing
        // past the editor's right edge (a long code in a narrow window): the
        // pill stops short with « … » and the button stays in view.
        const COPY_W: f32 = 84.;
        const COPY_ICON_W: f32 = 34.;
        let right_edge = self.editor_frame.get().map(|f| f.right() - px(24.));
        let mut copy_lines = std::collections::HashSet::new();
        for (ci, c) in secrets::detect(&text).into_iter().enumerate() {
            let fp = secrets::fingerprint(&c.value);
            let confirmed = note.secrets.yes.contains(&fp);
            if c.kind == Kind::Password && !confirmed {
                continue;
            }
            if c.kind != Kind::Password && note.secrets.no.contains(&fp) {
                continue;
            }
            if c.kind == Kind::Password && !self.reveal_secrets {
                // One pill per laid-out line: a long password wrapped by the
                // editor must not show its second half in clear.
                let mut segs: Vec<(gpui::Bounds<gpui::Pixels>, std::ops::Range<usize>)> = Vec::new();
                for (i, ch) in text[c.range.clone()].char_indices() {
                    let r = c.range.start + i..c.range.start + i + ch.len_utf8();
                    let Some(cb) = bounds(cx, r.clone()) else { continue };
                    match segs.last_mut() {
                        Some((sb, sr)) if (sb.top() - cb.top()).abs() < px(2.) => {
                            *sb = sb.union(&cb);
                            sr.end = r.end;
                        }
                        _ => segs.push((cb, r)),
                    }
                }
                let hovered = self.hover_secret.as_deref() == Some(fp.as_str());
                let n = segs.len();
                for (k, (b, r)) in segs.into_iter().enumerate() {
                    // A piece the editor wrapped also covers the break character
                    // left at its end (measured on the next line).
                    let full_w = b.size.width + px(if k + 1 < n { 20. } else { 8. });
                    let pill_left = b.left() - px(2.);
                    // The last piece leaves room for the copy button after it.
                    // Cut short before the edge: the last piece leaves room for the
                    // copy button beside it (not over it).
                    let room = if k + 1 == n { px(COPY_W + 8.) } else { px(0.) };
                    let pill_w = right_edge.map_or(full_w, |e| full_w.min((e - room - pill_left).max(px(48.))));
                    // « … » only where the code really goes on past the edge.
                    let cut = k + 1 == n && pill_w < full_w;
                    // Cut short: the rest of the code, beside and past the button, is
                    // covered with the page's own color up to the editor's edge.
                    if cut && let Some(f) = self.editor_frame.get() {
                        // From under the pill's rounded end (its corners would let
                        // letters show), drawn before the pill so it stays on top.
                        let from = pill_left + pill_w - lh / 2.;
                        out.push(
                            div()
                                .absolute()
                                .left(from - origin.x)
                                .top(b.top() - origin.y)
                                .w(f.right() - from)
                                .h(lh)
                                .bg(th().main)
                                .into_any_element(),
                        );
                    }
                    let fp2 = fp.clone();
                    let value = c.value.clone();
                    out.push(
                        div()
                            .id(("secret", ci * 100 + k))
                            .absolute()
                            // Starts on the word (not over the « : » before it).
                            .left(pill_left - origin.x)
                            .top(b.top() - origin.y + px(1.))
                            .w(pill_w)
                            .h(lh - px(2.))
                            .rounded(round())
                            .overflow_hidden()
                            .cursor_pointer()
                            .when(!hovered, |d| d.child(blur(ci * 100 + k, pill_w, lh - px(2.))))
                            .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                                if *h {
                                    this.hover_secret = Some(fp2.clone());
                                } else if this.hover_secret.as_deref() == Some(fp2.as_str()) {
                                    this.hover_secret = None;
                                }
                                cx.notify();
                            }))
                            .on_click(cx.listener(move |this, _, _, cx| this.copy(&value, tr("Mot de passe", "Password"), cx)))
                            .into_any_element(),
                    );
                    follow(&mut out, &self.editor, r, b.origin);
                }
            }
            // One copy button per line, after its text; none while the codes
            // are being edited (« Modifier les codes »): the text is free.
            if self.reveal_secrets {
                continue;
            }
            let li = starts.partition_point(|&s| s <= c.range.start) - 1;
            if !copy_lines.insert(li) {
                continue;
            }
            let end = starts.get(li + 1).map_or(text.len(), |&s| s - 1);
            let last = text[..end].char_indices().next_back().map_or(0, |(i, _)| i).max(starts[li]);
            let Some(b) = bounds(cx, last..end.max(last + 1)) else { continue };
            let value = c.value.clone();
            let what = match c.kind {
                Kind::Password => tr("Mot de passe", "Password"),
                Kind::Email => tr("Courriel", "Email"),
                Kind::Username => tr("Utilisateur", "Username"),
            };
            // Large text in a narrow window: only the icon when the word has no
            // room, and nothing when even that would cover the text. (A hidden
            // password's pill is cut short instead, so its button always fits.)
            let left = b.right() + px(12.);
            let fits = |w: f32| c.kind == Kind::Password || right_edge.is_none_or(|e| left + px(w) <= e);
            let word = fits(COPY_W);
            if !word && !fits(COPY_ICON_W) {
                continue;
            }
            out.push(
                div()
                    .id(("copier", ci))
                    .absolute()
                    .left(right_edge.map_or(left, |r| left.min(r - px(if word { COPY_W } else { COPY_ICON_W }))) - origin.x)
                    // A pill, the same height as the hidden password's.
                    .top(b.top() - origin.y + px(1.))
                    .h(lh - px(2.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px(px(11.))
                    .rounded(round())
                    .cursor_pointer()
                    .bg(th().surface).shadow(frame(false))
                    .hover(|s| s.bg(th().selected))
                    .child(icon("copy", 12., th().icon))
                    .when(word, |d| d.child(div().text_size(px(12.)).text_color(th().text).child(tr("Copier", "Copy"))))
                    .on_click(cx.listener(move |this, _, _, cx| this.copy(&value, what, cx)))
                    .into_any_element(),
            );
            follow(&mut out, &self.editor, last..end.max(last + 1), b.origin);
        }

        // Where a multi-topic note would be cut.
        if self.split_shown(&note.id)
            && let Some(secs) = self.insights.split.clone()
        {
            let color = th().tag;
            for (k, s) in secs.iter().enumerate().skip(1) {
                let Some(l) = editor_line(&text, s.lines.start) else { continue };
                let off = starts[l];
                let anchor = off..first_char(off).min(text.len()).max(off + 1);
                let Some(b) = bounds(cx, anchor.clone()) else { continue };
                let prev_blank = l > 0 && lines[l - 1].trim().is_empty();
                let y = if prev_blank { b.top() - lh / 2. } else { b.top() - px(2.) };
                // The scissors hang left of the text, but the overlay is clipped
                // to the editor's wrapper: never start left of its edge, or they
                // vanish.
                let left = (area.left() - origin.x - px(24.)).max(px(0.));
                out.push(
                    div()
                        .absolute()
                        .left(left)
                        .top(y - origin.y - px(8.))
                        .w(area.right() - origin.x - left)
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            // Click: this topic becomes a note of its own.
                            div()
                                .id(("couper", k))
                                .flex_none()
                                .p(px(2.))
                                .rounded(radius(4.))
                                .cursor_pointer()
                                .hover(|d| d.bg(th().selected))
                                .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tr("Couper ici : ce sujet devient une note", "Cut here: this topic becomes a note")).build(window, cx))
                                .child(icon("scissors", 14., color))
                                .on_click(cx.listener(move |this, _, window, cx| this.split_at(k, window, cx))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h(px(2.))
                                .overflow_hidden()
                                .flex()
                                .gap(px(5.))
                                .children((0..300).map(|_| div().flex_none().w(px(8.)).h_full().rounded(radius(1.)).bg(color))),
                        )
                        .into_any_element(),
                );
                follow(&mut out, &self.editor, anchor, b.origin);
            }
        }
        out
    }
}

/// A frosted bar over a hidden password: soft grey blobs, no text.
/// A hidden password: smears drifting slowly *under* a frosted pill, so
/// they show only softened through the frost (no dots, no light spots).
fn blur(id: usize, w: Pixels, h: Pixels) -> impl IntoElement {
    use gpui::{Animation, AnimationExt as _};
    let wf = w.to_f64() as f32;
    let hf = h.to_f64() as f32;
    let n = ((wf - 16.) / 20.).ceil().max(2.) as usize;
    div()
        .relative()
        .w(w)
        .h(h)
        .rounded(round())
        .overflow_hidden()
        .bg(th().field).shadow(frame(false))
        .child(div().absolute().inset_0().with_animation(
            ("secret-flou", id),
            Animation::new(std::time::Duration::from_millis(4000)).repeat(),
            move |d, t| {
                let tau = std::f32::consts::TAU;
                let step = (wf - 16.) / n as f32;
                d.children((0..n).map(|i| {
                    let phase = i as f32 * 2.1;
                    let x = 8. + i as f32 * step + (t * tau + phase).sin() * 2.5;
                    let a = 0.75 + (t * tau + phase).cos() * 0.15;
                    let color = if th().light { alpha(th().text_pale, a) } else { hsla(0., 0., 0.85, a) };
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(hf / 2. - 3.))
                        .w(px((step * 0.5).max(6.)))
                        .h(px(6.))
                        .rounded(round())
                        // No fill: only a wide blurred shadow, so no sharp edge
                        // anywhere (GPUI has no backdrop blur; this is the blur).
                        .shadow(vec![BoxShadow { color, offset: point(px(0.), px(0.)), blur_radius: px(8.), spread_radius: px(1.), inset: false }])
                }))
            },
        ))
        // The frost on top: the pill itself, see-through, softening what moves under it.
        .child(div().absolute().inset_0().rounded(round()).bg(gpui::Hsla { a: 0.35, ..th().field }))
}

fn photo_tool(_id: &'static str, ic: &'static str, label: &'static str) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(8.))
        .py(px(3.))
        .rounded(radius(999.))
        .bg(hsla(0., 0., 0., 0.65))
        .hover(|s| s.bg(hsla(0., 0., 0., 0.85)))
        .child(icon(ic, 12., gpui::white()))
        .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(gpui::white()).child(label))
}
