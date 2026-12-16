//! Text analysis of a note: hashtags, word count, checkbox tasks, loose
//! bullet lists that could become tasks, and topic sections that could be
//! split into separate notes.
//!
//! Everything here is pure (no I/O) so it can be shared by the UI, the MCP
//! server and the importers, and unit-tested.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

// ---------------------------------------------------------------- hashtags

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '/'
}

/// A hashtag found in a text: its byte range (including `#`) and its name
/// (without `#`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagMatch {
    pub range: Range<usize>,
    pub name: String,
}

/// All hashtags of a text. A hashtag is `#` at the start of a word, followed
/// by letters/digits/`_`/`-`/`/`, with at least one letter. Markdown headings
/// (`# Title`), `#123` issue numbers, colors like `#fff` inside words and URL
/// fragments are not hashtags.
pub fn tag_matches(text: &str) -> Vec<TagMatch> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let prev = text[..i].chars().next_back();
            let starts_word = match prev {
                None => true,
                Some(p) => p.is_whitespace() || "([{,;:!?\"'«".contains(p),
            };
            if starts_word {
                let rest = &text[i + 1..];
                let len: usize = rest.chars().take_while(|c| is_tag_char(*c)).map(char::len_utf8).sum();
                let mut name = &rest[..len];
                // Trailing separators are punctuation, not part of the tag.
                name = name.trim_end_matches(['-', '/', '_']);
                if !name.is_empty() && name.chars().any(char::is_alphabetic) {
                    out.push(TagMatch { range: i..i + 1 + name.len(), name: name.to_string() });
                    i += 1 + len;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// The distinct hashtags of a text, lowercased, sorted.
pub fn hashtags(text: &str) -> Vec<String> {
    tag_matches(text)
        .into_iter()
        .map(|m| m.name.to_lowercase())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The partial hashtag being typed right before `offset` (byte offset), if
/// any: its start (the `#`) and what was typed after it.
pub fn tag_prefix_at(text: &str, offset: usize) -> Option<(usize, String)> {
    let before = text.get(..offset)?;
    let start = before.rfind('#')?;
    let typed = &before[start + 1..];
    if !typed.chars().all(is_tag_char) {
        return None;
    }
    let prev = before[..start].chars().next_back();
    if prev.is_some_and(|p| !p.is_whitespace() && !"([{,;:!?\"'«".contains(p)) {
        return None;
    }
    Some((start, typed.to_string()))
}

// ------------------------------------------------------------ word counts

/// Words in a text (runs of characters containing a letter or a digit).
pub fn word_count(text: &str) -> usize {
    text.split(|c: char| c.is_whitespace())
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

// ------------------------------------------------------------------ tasks

/// A checkbox task inside a note: `- [ ] text` or `- [x] text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// 0-based line number in the note.
    pub line: usize,
    pub done: bool,
    pub text: String,
}

fn parse_checkbox(line: &str) -> Option<(bool, &str)> {
    let t = line.trim_start();
    let t = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ "))?;
    let (done, rest) = if let Some(r) = t.strip_prefix("[ ]") {
        (false, r)
    } else if let Some(r) = t.strip_prefix("[x]").or_else(|| t.strip_prefix("[X]")) {
        (true, r)
    } else {
        return None;
    };
    Some((done, rest.trim()))
}

/// All checkbox tasks of a note, in order.
pub fn tasks(text: &str) -> Vec<Task> {
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| parse_checkbox(l).map(|(done, t)| Task { line: i, done, text: t.to_string() }))
        .collect()
}

/// Flips the checkbox on `line`; returns the new text (unchanged when the
/// line is not a task).
pub fn toggle_task(text: &str, line: usize) -> String {
    set_task(text, line, None)
}

/// Sets the checkbox on `line` to `done` (or flips it when `None`).
pub fn set_task(text: &str, line: usize, done: Option<bool>) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i == line
            && let Some((was, _)) = parse_checkbox(l)
        {
            let now = done.unwrap_or(!was);
            let (from, to) = if was { ("[x]", "[ ]") } else { ("[ ]", "[x]") };
            let l = if was && l.contains("[X]") { l.replacen("[X]", to, 1) } else { l.replacen(from, to, 1) };
            if now != was {
                out.push_str(&l);
                continue;
            }
        }
        out.push_str(l);
    }
    out
}

/// Sends the task on `line`, with what is indented under it, below the last
/// task of its list: same section, same level. Unchanged when it is already there.
pub fn task_to_bottom(text: &str, line: usize) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let Some(own) = lines.get(line).filter(|l| parse_checkbox(l).is_some()).map(|l| indent(l)) else {
        return text.to_string();
    };
    let block_end = |from: usize| {
        (from + 1..lines.len()).find(|&j| lines[j].trim().is_empty() || indent(lines[j]) <= own).unwrap_or(lines.len())
    };
    let end = block_end(line);
    let (mut j, mut target) = (end, None);
    while j < lines.len() {
        let l = lines[j];
        if heading(l).is_some() || l.trim() == "---" || (!l.trim().is_empty() && indent(l) < own) {
            break;
        }
        if indent(l) == own && parse_checkbox(l).is_some() {
            j = block_end(j);
            target = Some(j);
        } else {
            j += 1;
        }
    }
    let Some(target) = target else { return text.to_string() };
    [&lines[..line], &lines[end..target], &lines[line..end], &lines[target..]].concat().join("\n")
}

/// Loose bullet markers people type, "whatever the way": the marker and the
/// item text, or None. Checkboxes are not loose bullets.
fn loose_bullet(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if parse_checkbox(t).is_some() {
        return None;
    }
    for m in ["[]", "☐", "□", "->", "=>", "→", "•", "◦", "▪", "‣", "·", "-", "*", "+", "–", "—", ">"] {
        if let Some(r) = t.strip_prefix(m) {
            let r = r.trim_start();
            if !r.is_empty() && (m != "-" || !r.starts_with('-')) {
                return Some(r);
            }
        }
    }
    // "o item" (letter o used as a bullet)
    if let Some(r) = t.strip_prefix("o ") {
        return Some(r.trim_start()).filter(|r| !r.is_empty());
    }
    // "1. item", "1) item", "a) item", "a. item"
    let head: String = t.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    if !head.is_empty() && head.len() <= 3 && (head.chars().all(|c| c.is_ascii_digit()) || head.len() == 1) {
        let r = &t[head.len()..];
        if let Some(r) = r.strip_prefix(". ").or_else(|| r.strip_prefix(") ")).or_else(|| r.strip_prefix("- ")) {
            return Some(r.trim_start()).filter(|r| !r.is_empty());
        }
    }
    None
}

/// Runs of at least two consecutive loose bullet lines (0-based line ranges).
pub fn bullet_runs(text: &str) -> Vec<Range<usize>> {
    let mut runs = Vec::new();
    let mut start = None;
    let lines: Vec<&str> = text.lines().collect();
    for (i, l) in lines.iter().enumerate() {
        match (loose_bullet(l).is_some(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if i - s >= 2 {
                    runs.push(s..i);
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start
        && lines.len() - s >= 2
    {
        runs.push(s..lines.len());
    }
    runs
}

/// Turns the loose bullet lines in `lines` into `- [ ] item` checkboxes,
/// keeping the indentation.
pub fn bullets_to_tasks(text: &str, lines: Range<usize>) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if lines.contains(&i) {
            let (body, nl) = match l.strip_suffix('\n') {
                Some(b) => (b, "\n"),
                None => (l, ""),
            };
            if let Some(item) = loose_bullet(body) {
                let indent: String = body.chars().take_while(|c| c.is_whitespace()).collect();
                out.push_str(&format!("{indent}- [ ] {}{nl}", item.trim_end()));
                continue;
            }
        }
        out.push_str(l);
    }
    out
}

/// The list button: lines turned into `- [ ] item` tasks. The `selected` lines
/// (`first` to `last`); otherwise the note's loose bullets; otherwise the
/// paragraph at `first`, or a first checkbox on that empty line. Returns the
/// text, and the line of that new checkbox. `None`: nothing to turn.
pub fn make_tasks(text: &str, first: usize, last: usize, selected: bool) -> Option<(String, Option<usize>)> {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let rule = |t: &str| t.len() >= 3 && t.chars().all(|c| c == '-');
    let stop = |l: &str| l.trim().is_empty() || heading(l).is_some() || rule(l.trim()) || crate::totals::is_total(l);
    let item = |i: usize| {
        let l = lines.get(i)?;
        let t = l.trim();
        let tags = t.split_whitespace().all(|w| w.starts_with('#') && w.len() > 1);
        // « - 20 » in a total is a minus; « Épicerie : » is the list's title.
        let sign = t.starts_with(['-', '+', '−', '–']) && crate::totals::counted(text, i);
        if stop(l) || parse_checkbox(l).is_some() || t.starts_with("![") || t.ends_with(':') || tags || sign {
            return None;
        }
        Some(loose_bullet(l).unwrap_or(t).trim_end().to_string())
    };
    let pick = |r: Range<usize>| r.filter_map(|i| item(i).map(|t| (i, t))).collect::<Vec<_>>();
    let mut found = if selected { pick(first..last + 1) } else { bullet_runs(text).into_iter().flat_map(pick).collect() };
    if !selected && found.is_empty() {
        let here = lines.get(first)?;
        if here.trim().is_empty() {
            lines[first] = "- [ ] ".into();
            return Some((lines.join("\n"), Some(first)));
        }
        let top = (0..first).rev().find(|&i| stop(&lines[i])).map_or(0, |i| i + 1);
        let end = (first + 1..lines.len()).find(|&i| stop(&lines[i])).unwrap_or(lines.len());
        found = pick(top..end);
    }
    if found.is_empty() {
        return None;
    }
    for (i, t) in found {
        let indent: String = lines[i].chars().take_while(|c| c.is_whitespace()).collect();
        lines[i] = format!("{indent}- [ ] {t}");
    }
    Some((lines.join("\n"), None))
}

/// A list that is already tasks keeps growing as tasks: when a line typed
/// right under a checkbox starts with a simple bullet (`-`, `*`, `+`, `•`)
/// and has some text, it becomes `- [ ] text` (same indentation). Called
/// when the line is finished (Enter). None: leave the line as it is.
pub fn continue_tasks(prev: &str, line: &str) -> Option<String> {
    parse_checkbox(prev)?;
    if parse_checkbox(line).is_some() {
        return None;
    }
    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
    let t = line.trim_start();
    let item = ["-", "*", "+", "•"].iter().find_map(|m| t.strip_prefix(m))?;
    // "- item", but not "---" (a rule) nor "-5" (a number).
    if !item.starts_with(char::is_whitespace) {
        return None;
    }
    let item = item.trim();
    if item.is_empty() {
        return None;
    }
    Some(format!("{indent}- [ ] {item}"))
}

// ----------------------------------------------------------------- topics

/// A topic section of a note: a heading (or a paragraph block) and its tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// A short title: the heading, or the first words of the block.
    pub title: String,
    /// 0-based line range.
    pub lines: Range<usize>,
    pub tags: Vec<String>,
    pub words: usize,
}

fn heading(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
        return Some(t[hashes..].trim());
    }
    None
}

fn short_title(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let first = first.trim_start_matches(['#', '-', '*', ' ']);
    // A task's box is not part of its title.
    let first = ["[ ]", "[x]", "[X]"].iter().find_map(|b| first.strip_prefix(b)).unwrap_or(first).trim_start();
    let mut t: String = first.chars().take(48).collect();
    if first.chars().count() > 48 {
        t.push('…');
    }
    t
}

/// Words that say nothing about a topic (French and English).
const STOP: &[&str] = &[
    "alors", "aussi", "autre", "avec", "avoir", "bien", "cela", "cette", "comme", "dans", "demain", "depuis", "donc", "elle", "elles",
    "encore", "entre", "être", "faire", "fait", "faut", "leur", "leurs", "mais", "même", "moins", "nous", "notre", "pour", "plus",
    "quand", "quel", "quelle", "sans", "sont", "sous", "tous", "tout", "toute", "très", "vers", "votre", "vous", "était", "aujourd",
    "about", "after", "also", "before", "been", "from", "have", "into", "just", "like", "more", "only", "over", "should", "some",
    "than", "that", "their", "them", "then", "there", "these", "they", "this", "today", "tomorrow", "very", "were", "what", "when",
    "will", "with", "would", "your",
];

/// The content words of a text, roughly stemmed (lower case, at most 6
/// letters, no plural s/x): two blocks about the same thing share some.
fn stems(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for w in text.split(|c: char| !c.is_alphanumeric()) {
        let w = w.to_lowercase();
        if w.chars().count() < 4 || w.chars().all(|c| c.is_ascii_digit()) || STOP.contains(&w.as_str()) {
            continue;
        }
        let w = w.trim_end_matches(['s', 'x']);
        out.insert(w.chars().take(6).collect::<String>());
    }
    out
}

/// A line that reads as the title of what follows: short, not a sentence,
/// not a list item ("Souper de Noël", "Épicerie :", "IDÉES").
fn title_line(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || heading(t).is_some() {
        return heading(t).is_some();
    }
    if parse_checkbox(t).is_some() || loose_bullet(t).is_some() || t.starts_with('#') {
        return false;
    }
    let words = t.split_whitespace().count();
    words <= 6 && t.chars().count() <= 50 && !t.ends_with(['.', '!', '?', ',', ';'])
}

/// Splits a note into topic sections: by Markdown headings when there are
/// some, otherwise by blank-line separated blocks, a new topic starting at a
/// block that is about something else (other hashtags, or a titled block
/// with no words in common with the topic so far).
pub fn sections(text: &str) -> Vec<Section> {
    let lines: Vec<&str> = text.lines().collect();
    let mut bounds: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| heading(l).is_some()).map(|(i, _)| i).collect();
    let by_headings = bounds.len() >= 2;
    if !by_headings {
        bounds.clear();
        let mut in_block = false;
        for (i, l) in lines.iter().enumerate() {
            let blank = l.trim().is_empty();
            // A heading or a "Title :" line starts a block even without a blank line.
            let opens = !blank && in_block && (heading(l).is_some() || (l.trim_end().ends_with(':') && title_line(l.trim_end().trim_end_matches(':'))));
            // A total belongs to the amounts above it.
            if ((!blank && !in_block) || opens) && !crate::totals::is_total(l) {
                bounds.push(i);
            }
            in_block = !blank;
        }
    }
    if bounds.is_empty() {
        return Vec::new();
    }
    if by_headings && bounds[0] != 0 && lines[..bounds[0]].iter().any(|l| !l.trim().is_empty()) {
        bounds.insert(0, 0);
    }
    let mut raw: Vec<Section> = Vec::new();
    for (k, &s) in bounds.iter().enumerate() {
        let e = bounds.get(k + 1).copied().unwrap_or(lines.len());
        let body = lines[s..e].join("\n");
        let title = lines.get(s).and_then(|l| heading(l)).map(str::to_string).unwrap_or_else(|| short_title(&body));
        raw.push(Section { title, lines: s..e, tags: hashtags(&body), words: word_count(&body) });
    }
    if by_headings {
        return raw;
    }
    let mut merged: Vec<Section> = Vec::new();
    let mut topic_stems: BTreeSet<String> = BTreeSet::new();
    for s in raw {
        let body = lines[s.lines.clone()].join("\n");
        let st = stems(&body);
        let first = lines[s.lines.start];
        let next_lines = s.lines.end - s.lines.start > 1;
        let starts_new = match merged.last() {
            None => true,
            Some(cur) => {
                let shares_tag = s.tags.iter().any(|t| cur.tags.contains(t));
                let other_tags = !s.tags.is_empty() && !cur.tags.is_empty() && !shares_tag;
                let shared = st.intersection(&topic_stems).count();
                // A titled block ("Souper de Noël" + its lines) about other things.
                let titled = next_lines && title_line(first) && shared == 0 && !shares_tag;
                // Two real paragraphs with nothing in common.
                let unrelated = !shares_tag && shared == 0 && st.len() >= 6 && topic_stems.len() >= 6;
                other_tags || titled || unrelated
            }
        };
        if starts_new {
            topic_stems = st;
            merged.push(s);
        } else if let Some(cur) = merged.last_mut() {
            topic_stems.extend(st);
            cur.lines.end = s.lines.end;
            cur.words += s.words;
            for t in s.tags {
                if !cur.tags.contains(&t) {
                    cur.tags.push(t);
                }
            }
        }
    }
    merged
}

/// Whether a note covers several topics: at least two sections, each with
/// a few words.
pub fn split_suggestion(text: &str) -> Option<Vec<Section>> {
    let secs = sections(text);
    (secs.len() >= 2 && secs.iter().all(|s| s.words >= 2)).then_some(secs)
}

// ---- open loops

/// What kind of open loop a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopKind {
    /// « je dois rappeler Luc », « I'll send the photos »
    Promise,
    /// « Luc doit me revenir », « waiting for the quote »
    Waiting,
    /// « l'assurance couvre ça? »
    Question,
}

/// Something promised, awaited or asked in a note's free text (not a
/// checkbox), still open: no ✓ at the end of its line.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenLoop {
    pub line: usize,
    pub kind: LoopKind,
    pub text: String,
    pub person: Option<String>,
}

/// Mark that closes a loop, at the end of its line.
pub const LOOP_CLOSED: &str = " ✓";

const PROMISES: &[&str] = &[
    "je dois ", "il faut que je ", "faut que je ", "j'ai promis", "je lui ai promis", "je vais lui ", "je vais leur ",
    "je vais te ", "je vais vous ", "je vais rappeler", "je vais appeler", "je vais envoyer", "je vais vérifier", "je vais demander",
    "je vais écrire", "je vais confirmer", "je vais répondre", "je lui reviens", "je te reviens", "je vous reviens",
    "à vérifier", "à confirmer", "à rappeler", "à suivre",
    "i need to ", "i have to ", "i must ", "i promised", "i'll get back", "i'll send", "i'll call", "i'll check", "i'll ask",
    "i'll email", "i'll write", "i'll confirm", "i owe ", "to follow up", "follow up with", "to confirm", "to double-check",
];
const WAITING: &[&str] = &[
    "doit me revenir", "doit me rappeler", "doit me répondre", "doit m'envoyer", "doit me confirmer", "doit me dire", "doivent me ",
    "doit nous revenir", "doit nous répondre", "j'attends ", "attendre la réponse", "attendre le retour",
    "pas encore de réponse", "pas de nouvelles", "pas eu de nouvelles", "waiting for", "waiting on", "will get back to me",
    "should get back to me", "to get back to me", "to hear back", "haven't heard", "owes me",
];
/// Capitalized words that are not people.
const NOT_PEOPLE: &[&str] = &[
    "Je", "J", "Il", "Elle", "On", "Nous", "Vous", "Ils", "Elles", "Le", "La", "Les", "Un", "Une", "Des", "Ce", "Ça", "Ca", "Cette",
    "Mon", "Ma", "Mes", "Ton", "Ta", "Son", "Sa", "Si", "Et", "Mais", "Pour", "Pas", "Est", "Faut", "Demain", "Aujourd", "Hier",
    "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche", "Janvier", "Février", "Mars", "Avril", "Mai", "Juin",
    "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre", "I", "The", "A", "An", "We", "You", "He", "She", "They", "It",
    "My", "Our", "To", "Need", "Waiting", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "Today",
    "Tomorrow", "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December", "OK", "TODO", "TBD", "Qui", "Quoi", "Quand", "Où", "Comment", "Pourquoi", "Tout", "Tous", "Plus", "Admin", "Create",
    "Est-ce", "Mettre", "Demandes", "Demander", "Au", "Aux", "Du", "De", "En", "Par", "Sur", "Avec", "Dans",
];

/// The person a loop is about: the first capitalized word that is a name
/// (not a pronoun, an article, a day or a month). The line's first word
/// counts only before « doit », « va »… (« Luc doit me revenir »).
fn loop_person(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\'')).filter(|w| !w.is_empty()).collect();
    let subject_verbs = ["doit", "doivent", "va", "vont", "devait", "a", "should", "will", "owes", "has", "must"];
    words
        .iter()
        .enumerate()
        .filter(|(i, w)| w.chars().count() >= 2 && (*i > 0 || words.get(1).is_some_and(|v| subject_verbs.contains(&v.to_lowercase().as_str()))))
        .map(|(_, w)| *w)
        .find(|w| {
            let mut cs = w.chars();
            cs.next().is_some_and(char::is_uppercase)
                && cs.all(|c| c.is_lowercase() || c == '-')
                && !NOT_PEOPLE.contains(w)
        })
        .map(str::to_string)
}

/// The open loops of a note, in order.
pub fn open_loops(text: &str) -> Vec<OpenLoop> {
    let mut out = Vec::new();
    let all: Vec<&str> = text.lines().collect();
    for (i, raw) in all.iter().enumerate() {
        let t = raw.trim();
        if t.is_empty() || parse_checkbox(t).is_some() || heading(t).is_some() || t.starts_with("![") || t.starts_with('#') {
            continue;
        }
        if t.ends_with('✓') || t.ends_with('✔') || t.ends_with("✔\u{fe0f}") {
            continue;
        }
        let body = loose_bullet(t).unwrap_or(t).trim();
        // Pasted tables, HTML and long paragraphs (stories, documents) are not loops.
        if body.starts_with('|') || body.contains("<br") || body.contains("](") || body.chars().count() > 160 {
            continue;
        }
        // Already settled (« FAIT - … », « DONE: … »), or a password line.
        let up = body.to_uppercase();
        if ["FAIT", "DONE", "OK ", "RÉGLÉ", "REGLE"].iter().any(|p| up.starts_with(p)) || ["PASS", "MOT DE PASSE", "PWD"].iter().any(|p| up.contains(p)) {
            continue;
        }
        let low = format!(" {}", body.to_lowercase().replace('’', "'"));
        let has = |list: &[&str]| list.iter().any(|p| low.contains(&format!(" {p}")) || low.contains(&format!(",{p}")));
        let kind = if has(WAITING) {
            LoopKind::Waiting
        } else if has(PROMISES) {
            LoopKind::Promise
        } else if body.ends_with('?')
            && (3..=16).contains(&body.split_whitespace().count())
            && !body.contains("://")
            // Questions to a reader (« voulez-vous… », ads) are not the user's own.
            && ![" vous ", " votre ", " vos ", "voulez", "avez-vous", "pouvez", "pouvons", " you ", " your "].iter().any(|v| low.contains(v))
            // A question answered on the next line (Q&A, jokes, forms) is not open.
            && all.get(i + 1).is_none_or(|n| n.trim().is_empty() || n.trim_end().ends_with('?'))
        {
            LoopKind::Question
        } else {
            continue;
        };
        out.push(OpenLoop { line: i, kind, text: body.to_string(), person: loop_person(body) });
    }
    out
}

/// Closes a loop: « ✓ » at the end of its line.
pub fn close_loop(text: &str, line: usize) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if let Some(l) = lines.get_mut(line) {
        let t = l.trim_end().to_string();
        *l = format!("{t}{LOOP_CLOSED}");
    }
    let mut s = lines.join("\n");
    if text.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Whether another note seems to answer a loop: it names the same person
/// (when the loop has one) and shares content words with it (two, or one
/// with the person).
pub fn answers_loop(lp: &OpenLoop, other: &str) -> bool {
    let mine = stems(&lp.text);
    if mine.is_empty() {
        return false;
    }
    let theirs = stems(other);
    let person_stem = lp.person.as_ref().map(|p| stems(p));
    let shared = mine.iter().filter(|w| theirs.contains(*w) && person_stem.as_ref().is_none_or(|ps| !ps.contains(*w))).count();
    match &lp.person {
        Some(p) => other.split(|c: char| !(c.is_alphanumeric() || c == '-')).any(|w| w == p) && shared >= 1,
        None => shared >= 2,
    }
}

/// The scissors on a selection: its lines (first..=last, blank edges left
/// out) as a section to cut out of the note. None when nothing would be cut,
/// or when the whole note would leave.
pub fn cut_out(text: &str, first: usize, last: usize) -> Option<Section> {
    let lines: Vec<&str> = text.lines().collect();
    let filled = |i: &usize| lines.get(*i).is_some_and(|l| !l.trim().is_empty());
    let start = (first..=last).find(filled)?;
    let end = (first..=last).rev().find(filled)? + 1;
    if (0..lines.len()).filter(filled).all(|i| (start..end).contains(&i)) {
        return None;
    }
    let body = lines[start..end].join("\n");
    Some(Section { title: short_title(&body), lines: start..end, tags: hashtags(&body), words: body.split_whitespace().count() })
}

/// Extracts the given section lines of a note as a new note body.
pub fn section_text(text: &str, lines: &Range<usize>) -> String {
    text.lines().skip(lines.start).take(lines.end - lines.start).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// For each tag, how often it appears with each folder, given (folder, tags)
/// pairs: used to suggest where a split section should be filed.
pub fn folder_for_tags(notes: &[(String, Vec<String>)], tags: &[String]) -> Option<String> {
    let mut score: BTreeMap<&str, usize> = BTreeMap::new();
    for (folder, ntags) in notes {
        if folder.is_empty() {
            continue;
        }
        let hits = tags.iter().filter(|t| ntags.contains(t)).count();
        if hits > 0 {
            *score.entry(folder.as_str()).or_default() += hits;
        }
    }
    score.into_iter().max_by_key(|(_, s)| *s).map(|(f, _)| f.to_string())
}

/// The title of a note: its explicit title, else its first non-empty line.
/// The note list's preview: the first line of real text, not the title again,
/// not a task (counted apart), not a picture, a rule or a lone hashtag line.
pub fn preview_line(title: &str, body: &str) -> String {
    let shown = display_title(title, body);
    let norm = |t: &str| t.trim_start_matches(['#', '-', '*', ' ']).trim().trim_end_matches('…').to_lowercase();
    let head = norm(&shown);
    for l in body.lines() {
        let t = l.trim();
        if t.is_empty() || parse_checkbox(l).is_some() {
            continue;
        }
        if t.starts_with("![") && t.contains("](calepin:") {
            continue;
        }
        if t.chars().all(|c| matches!(c, '-' | '_' | '=' | '*' | '\u{2063}')) {
            continue;
        }
        let n = norm(t);
        if n.is_empty() || (!head.is_empty() && (n == head || n.starts_with(&head) && head.chars().count() >= 40)) {
            continue;
        }
        if t.split_whitespace().all(|w| w.starts_with('#') && w.len() > 1) {
            continue;
        }
        return t.trim_start_matches(['#', ' ']).chars().take(140).collect();
    }
    String::new()
}

pub fn display_title(title: &str, body: &str) -> String {
    if !title.trim().is_empty() {
        return title.trim().to_string();
    }
    short_title(body)
}

#[cfg(test)]
mod tests {
    #[test]
    fn cut_out_selection() {
        let t = "Épicerie\n- pain\n\nIdées #cadeaux\nun livre\n";
        let c = cut_out(t, 2, 4).unwrap();
        assert_eq!(c.lines, 3..5);
        assert_eq!(c.title, "Idées #cadeaux");
        assert_eq!(c.tags, vec!["cadeaux".to_string()]);
        assert!(cut_out(t, 0, 4).is_none());
        assert!(cut_out(t, 2, 2).is_none());
        assert_eq!(cut_out("Liste\n- [ ] Tourtière\n", 1, 1).unwrap().title, "Tourtière");
    }

    use super::*;

    #[test]
    fn the_list_button() {
        let go = |t: &str, line: usize| make_tasks(t, line, line, false);
        let text = |t: &str, line: usize| go(t, line).map(|(t, _)| t);
        // The bullets, wherever the cursor is.
        assert_eq!(text("Bonjour\n- pain\n- lait", 0).unwrap(), "Bonjour\n- [ ] pain\n- [ ] lait");
        // Otherwise the paragraph, without its title nor what isn't an item.
        assert_eq!(text("Salut\n\nÉpicerie :\npain\n  lait\n- [x] œufs\n#maison\n\nfin", 4).unwrap(), "Salut\n\nÉpicerie :\n- [ ] pain\n  - [ ] lait\n- [x] œufs\n#maison\n\nfin");
        // The selected lines only.
        assert_eq!(make_tasks("a1\nb1\nc1\n- x\n- y", 0, 1, true).unwrap().0, "- [ ] a1\n- [ ] b1\nc1\n- x\n- y");
        // An empty line starts a list.
        assert_eq!(go("", 0), Some(("- [ ] ".into(), Some(0))));
        assert_eq!(go("Bonjour\n", 1), Some(("Bonjour\n- [ ] ".into(), Some(1))));
        // A minus in a total stays a minus; nothing to turn.
        assert_eq!(text("+ Paye 2000\n- Loyer 900\n\nTotal = 1 100", 1), None);
        assert_eq!(text("- [ ] pain\n- [ ] lait", 0), None);
        assert_eq!(text("# Titre", 0), None);
    }

    #[test]
    fn preview_skips_title_tasks_and_pictures() {
        assert_eq!(preview_line("", "# Jasette — VPS\nBut : que Jasette tienne\n- [ ] a"), "But : que Jasette tienne");
        assert_eq!(preview_line("Achats", "Test\n- [x] Listerine\n- [ ] jus"), "Test");
        assert_eq!(preview_line("Costco", "- [x] bouffe\n- [ ] lait"), "");
        assert_eq!(preview_line("A", "![](calepin:abc123)\n\nVoir la photo #maison"), "Voir la photo #maison");
    }

    #[test]
    fn task_goes_to_the_bottom_of_its_list() {
        let t = "Liste\n- [ ] a\n  - [ ] a1\n  détail\n- [ ] b\n\n- [x] c\nfin\n# Autre\n- [ ] d";
        assert_eq!(task_to_bottom(t, 1), "Liste\n- [ ] b\n\n- [x] c\n- [ ] a\n  - [ ] a1\n  détail\nfin\n# Autre\n- [ ] d");
        // Already last of its section, a subtask alone, not a task: nothing moves.
        for line in [6, 2, 0, 9, 99] {
            assert_eq!(task_to_bottom(t, line), t);
        }
        assert_eq!(task_to_bottom("- [ ] a\n  - [ ] x\n  - [ ] y\n- [ ] b", 1), "- [ ] a\n  - [ ] y\n  - [ ] x\n- [ ] b");
        assert_eq!(task_to_bottom("- [ ] a\n- [ ] b\n", 0), "- [ ] b\n- [ ] a\n");
    }

    #[test]
    fn a_total_is_not_a_topic() {
        let t = "Dépenses de décembre\nLoyer 900 $\nÉpicerie 120 $\n\nTotal = 1 020 $\n\n#maison";
        assert_eq!(split_suggestion(t), None);
        assert_eq!(sections(t).len(), 1);
    }

    #[test]
    fn finds_hashtags() {
        let t = "# Titre\nVoir #projet et #Épicerie, pas #123 ni a#b ni #fff-\nhttp://x.com/#frag";
        assert_eq!(hashtags(t), vec!["fff", "projet", "épicerie"]);
    }

    #[test]
    fn tag_prefix() {
        let t = "allo #pro";
        assert_eq!(tag_prefix_at(t, t.len()), Some((5, "pro".into())));
        assert_eq!(tag_prefix_at("a#b", 3), None);
        assert_eq!(tag_prefix_at("#", 1), Some((0, String::new())));
    }

    #[test]
    fn counts_words() {
        assert_eq!(word_count("Bonjour, le monde ! — 42"), 4);
    }

    #[test]
    fn tasks_and_toggle() {
        let t = "x\n- [ ] lait\n- [x] pain\n";
        assert_eq!(tasks(t).len(), 2);
        assert_eq!(toggle_task(t, 1), "x\n- [x] lait\n- [x] pain\n");
        assert_eq!(toggle_task(t, 2), "x\n- [ ] lait\n- [ ] pain\n");
        assert_eq!(set_task(t, 2, Some(true)), t);
    }

    #[test]
    fn bullets_any_style() {
        let t = "Courses\n• lait\n* pain\n1) oeufs\no beurre\n\n- seul\nfin";
        assert_eq!(bullet_runs(t), vec![1..5]);
        let n = bullets_to_tasks(t, 1..5);
        assert!(n.starts_with("Courses\n- [ ] lait\n- [ ] pain\n- [ ] oeufs\n- [ ] beurre\n\n- seul"));
    }

    #[test]
    fn tasks_keep_growing() {
        assert_eq!(continue_tasks("- [ ] lait", "- pain").as_deref(), Some("- [ ] pain"));
        assert_eq!(continue_tasks("- [x] lait", "  * pain ").as_deref(), Some("  - [ ] pain"));
        assert_eq!(continue_tasks("- [ ] lait", "• œufs").as_deref(), Some("- [ ] œufs"));
        assert_eq!(continue_tasks("lait", "- pain"), None); // not under a task
        assert_eq!(continue_tasks("- [ ] lait", "- "), None); // nothing written
        assert_eq!(continue_tasks("- [ ] lait", "---"), None);
        assert_eq!(continue_tasks("- [ ] lait", "-5 degrés"), None);
        assert_eq!(continue_tasks("- [ ] lait", "- [ ] pain"), None);
        assert_eq!(continue_tasks("- [ ] lait", "pain"), None);
    }

    #[test]
    fn no_bullets_for_checkboxes_or_rules() {
        assert!(bullet_runs("- [ ] a\n- [ ] b").is_empty());
        assert!(bullet_runs("---\n---").is_empty());
    }

    #[test]
    fn topics_by_tags() {
        let t = "Réunion #travail\nbudget\n\nsuite #travail\n\nRecette #cuisine\nfarine";
        let s = sections(t);
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].tags, vec!["cuisine"]);
        assert!(split_suggestion(t).is_some());
        assert!(split_suggestion("juste #un sujet\n\nencore").is_none());
    }

    #[test]
    fn open_loops_found() {
        let t = "Chalet\nLuc doit me revenir sur le prix du chalet.\nJe dois rappeler l'assurance pour le toit\nL'assurance couvre la grêle?\n\nJe vais au chalet samedi.\n- [ ] acheter du pain\nJ'ai envoyé les photos à Julie ✓\nJe dois envoyer les photos à Julie ✓\nIl fait beau.";
        let l = open_loops(t);
        assert_eq!(l.iter().map(|x| (x.line, x.kind)).collect::<Vec<_>>(), [(1, LoopKind::Waiting), (2, LoopKind::Promise), (3, LoopKind::Question)]);
        assert_eq!(l[0].person.as_deref(), Some("Luc"));
        assert_eq!(l[1].person, None);
        assert_eq!(open_loops("- I'll send Dana the quote").first().map(|x| (x.kind, x.person.clone())), Some((LoopKind::Promise, Some("Dana".into()))));
        // A question answered on the next line is not open.
        assert!(open_loops("Pourquoi le loup se gare?\nParce que.").is_empty());
        let c = close_loop(t, 1);
        assert!(c.lines().nth(1).unwrap().ends_with(" ✓"));
        assert_eq!(open_loops(&c).len(), 2);
        // Answered by a later note naming Luc and the chalet.
        assert!(answers_loop(&l[0], "Luc a confirmé 900 $ pour le chalet"));
        assert!(!answers_loop(&l[0], "Julie a confirmé 900 $ pour le chalet"));
        assert!(answers_loop(&l[1], "Appelé l'assurance : le toit est couvert"));
        assert!(!answers_loop(&l[1], "Le toit du garage fuit"));
    }

    #[test]
    fn topics_without_tags() {
        // Titled blocks about different things, no hashtags.
        let t = "Épicerie\n- [ ] lait\n- [ ] pain\n\nSouper de Noël\nRéserver le restaurant, demander à Luc pour le vin.\n\nGarage\nChanger les pneus avant l'hiver.";
        let s = sections(t);
        assert_eq!(s.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Épicerie", "Souper de Noël", "Garage"]);
        assert!(split_suggestion(t).is_some());
        // "Title :" right under the previous block also starts a topic.
        let u = "Réunion lundi avec Luc sur le budget.\nVacances :\nRéserver le chalet au lac en juillet";
        assert_eq!(sections(u).len(), 2);
        // One topic in several paragraphs: words in common, no split.
        let v = "Le budget de la cuisine dépasse.\n\nRevoir le budget des armoires de cuisine avec Gagnon.";
        assert!(split_suggestion(v).is_none());
        // A short follow-up line is not a new topic.
        assert!(split_suggestion("Appeler le garage pour les pneus.\n\nMerci!").is_none());
    }
}
