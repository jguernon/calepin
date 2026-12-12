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
    let mut t: String = first.chars().take(48).collect();
    if first.chars().count() > 48 {
        t.push('…');
    }
    t
}

/// Splits a note into topic sections: by Markdown headings when there are
/// some, otherwise by blank-line separated blocks, merging neighbouring
/// blocks that share hashtags (or have none).
pub fn sections(text: &str) -> Vec<Section> {
    let lines: Vec<&str> = text.lines().collect();
    let mut bounds: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| heading(l).is_some()).map(|(i, _)| i).collect();
    let by_headings = bounds.len() >= 2;
    if !by_headings {
        bounds.clear();
        let mut in_block = false;
        for (i, l) in lines.iter().enumerate() {
            let blank = l.trim().is_empty();
            if !blank && !in_block {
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
    // Paragraph mode: a new topic starts only at a block whose tags differ
    // from the running topic's tags (untagged blocks follow the previous one).
    let mut merged: Vec<Section> = Vec::new();
    for s in raw {
        let starts_new = match merged.last() {
            None => true,
            Some(cur) => !s.tags.is_empty() && !cur.tags.is_empty() && s.tags.iter().all(|t| !cur.tags.contains(t)),
        };
        if starts_new {
            merged.push(s);
        } else if let Some(cur) = merged.last_mut() {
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

/// Whether a note mixes several topics enough to suggest splitting it:
/// at least two sections with distinct tags, or at least two headed sections
/// of 40+ words each.
pub fn split_suggestion(text: &str) -> Option<Vec<Section>> {
    let secs = sections(text);
    if secs.len() < 2 {
        return None;
    }
    let tagged: BTreeSet<&Vec<String>> = secs.iter().filter(|s| !s.tags.is_empty()).map(|s| &s.tags).collect();
    let substantial = secs.iter().filter(|s| s.words >= 40).count();
    (tagged.len() >= 2 || substantial >= 2).then_some(secs)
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
pub fn display_title(title: &str, body: &str) -> String {
    if !title.trim().is_empty() {
        return title.trim().to_string();
    }
    short_title(body)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
