//! Importers. One entry point, [`import_path`], takes a file, a folder or a
//! zip archive and recognises, per file:
//!
//! - Standard Notes backups (decrypted `.txt`/`.json`, including "Super"
//!   notes stored as Lexical JSON, tags as folders + hashtags);
//! - Simplenote exports (`notes.json`);
//! - Google Keep (Google Takeout `Keep/*.json`);
//! - Evernote (`.enex`);
//! - Calepin's own export (`calepin-export.json` + `images/`, see
//!   [`crate::sync::export`]);
//! - Markdown / plain text (Obsidian, Joplin, Bear, Notion, Notesnook,
//!   Logseq exports…), with YAML front-matter tags.
//!
//! Each imported note keeps a `source` key, so importing the same export
//! again updates notes instead of duplicating them.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use anyhow::{Result, bail};
use serde_json::Value;

use crate::store::{Note, Store, now_ms};

#[derive(Debug, Default, Clone)]
pub struct Report {
    pub created: usize,
    pub updated: usize,
    pub skipped: usize,
    pub formats: Vec<&'static str>,
    pub errors: Vec<String>,
}

impl Report {
    fn format(&mut self, f: &'static str) {
        if !self.formats.contains(&f) {
            self.formats.push(f);
        }
    }
}

/// A file to look at: its path inside the import (relative) and its bytes.
struct Entry {
    path: String,
    bytes: Vec<u8>,
    modified: Option<i64>,
}

fn collect(path: &Path) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    if path.is_dir() {
        for e in walkdir::WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
            if !e.file_type().is_file() {
                continue;
            }
            let rel = e.path().strip_prefix(path).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
            let p = e.path();
            if is_zip(p) {
                out.extend(collect(p)?);
                continue;
            }
            if interesting(&rel) {
                let modified = e
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64);
                out.push(Entry { path: rel, bytes: std::fs::read(p)?, modified });
            }
        }
    } else if is_zip(path) {
        let mut z = zip::ZipArchive::new(std::fs::File::open(path)?)?;
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            if !f.is_file() || !interesting(f.name()) {
                continue;
            }
            let name = f.name().to_string();
            let mut bytes = Vec::new();
            f.read_to_end(&mut bytes)?;
            out.push(Entry { path: name, bytes, modified: None });
        }
    } else {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        out.push(Entry { path: name, bytes: std::fs::read(path)?, modified: None });
    }
    Ok(out)
}

fn is_zip(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

fn ext(p: &str) -> String {
    p.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn interesting(p: &str) -> bool {
    !p.split('/').any(|c| c.starts_with('.') || c == "__MACOSX")
        && matches!(ext(p).as_str(), "json" | "txt" | "md" | "markdown" | "enex")
}

/// Imports everything recognisable under `path` into `store`.
pub fn import_path(store: &Store, path: &Path) -> Result<Report> {
    if let Some(r) = calepin_export(store, path)? {
        return Ok(r);
    }
    let mut entries = collect(path)?;
    // A Standard Notes backup also holds a plain-text copy of each note under
    // `Items/` (without dates): the JSON already has them, dates included.
    let sn_backup = entries.iter().any(|e| {
        matches!(ext(&e.path).as_str(), "json" | "txt")
            && serde_json::from_slice::<Value>(&e.bytes).is_ok_and(|v| v["items"].as_array().is_some_and(|i| i.iter().any(|i| i["content_type"] == "Note")))
    });
    if sn_backup {
        entries.retain(|e| !(e.path.starts_with("Items/") || e.path.contains("/Items/")));
    }
    if entries.is_empty() {
        bail!("nothing importable in {}", path.display());
    }
    let mut rep = Report::default();
    for e in &entries {
        let r = match ext(&e.path).as_str() {
            "enex" => enex(store, e, &mut rep),
            "json" | "txt" => match serde_json::from_slice::<Value>(&e.bytes) {
                Ok(v) => json_file(store, e, &v, &mut rep),
                Err(_) if ext(&e.path) == "txt" => markdown(store, e, &mut rep),
                Err(_) => Ok(()),
            },
            _ => markdown(store, e, &mut rep),
        };
        if let Err(err) = r {
            rep.errors.push(format!("{}: {err}", e.path));
        }
    }
    Ok(rep)
}

/// A Calepin export (a .zip or its unzipped folder), if that's what it is.
fn calepin_export(store: &Store, path: &Path) -> Result<Option<Report>> {
    const NAME: &str = "calepin-export.json";
    let (json, images): (Vec<u8>, HashMap<String, Vec<u8>>) = if path.is_dir() {
        let Ok(json) = std::fs::read(path.join(NAME)) else { return Ok(None) };
        let mut images = HashMap::new();
        if let Ok(rd) = std::fs::read_dir(path.join("images")) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if let Some(id) = name.strip_suffix(".png") {
                    images.insert(id.to_string(), std::fs::read(e.path())?);
                }
            }
        }
        (json, images)
    } else if is_zip(path) {
        let mut z = zip::ZipArchive::new(std::fs::File::open(path)?)?;
        let Ok(mut f) = z.by_name(NAME) else { return Ok(None) };
        let mut json = Vec::new();
        f.read_to_end(&mut json)?;
        drop(f);
        let mut images = HashMap::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            let name = f.name().to_string();
            if let Some(id) = name.strip_prefix("images/").and_then(|n| n.strip_suffix(".png")) {
                let mut b = Vec::new();
                f.read_to_end(&mut b)?;
                images.insert(id.to_string(), b);
            }
        }
        (json, images)
    } else if path.file_name().is_some_and(|n| n == NAME) {
        (std::fs::read(path)?, HashMap::new())
    } else {
        return Ok(None);
    };
    let (updated, skipped) = crate::sync::import_export(store, &json, &|id| images.get(id).cloned())?;
    let mut rep = Report { updated, skipped, ..Default::default() };
    rep.format("Calepin");
    Ok(Some(rep))
}

/// Inserts or updates an imported note (matched by `source`).
fn upsert(store: &Store, mut n: Note, rep: &mut Report) -> Result<()> {
    if n.title.trim().is_empty() && n.body.trim().is_empty() {
        rep.skipped += 1;
        return Ok(());
    }
    if let Some(old) = store.note_by_source(&n.source)? {
        if old.title == n.title && old.body == n.body && old.folder == n.folder {
            // Same note: only its dates may be better now (see standard_notes).
            if (old.created, old.modified) != (n.created, n.modified) && n.source.starts_with("sn:") {
                let mut fixed = old.clone();
                fixed.created = n.created;
                fixed.modified = n.modified;
                store.put_note(&fixed)?;
                rep.updated += 1;
            } else {
                rep.skipped += 1;
            }
            return Ok(());
        }
        n.id = old.id;
        n.secrets = old.secrets;
        n.modified = n.modified.max(old.modified + 1);
        store.put_note(&n)?;
        rep.updated += 1;
    } else {
        store.put_note(&n)?;
        rep.created += 1;
    }
    Ok(())
}

/// Appends missing `#tags` on a last line.
fn with_tags(body: String, tags: &[String]) -> String {
    let have = crate::analysis::hashtags(&body);
    let missing: Vec<String> = tags
        .iter()
        .map(|t| tag_slug(t))
        .filter(|t| !t.is_empty() && !have.contains(&t.to_lowercase()))
        .map(|t| format!("#{t}"))
        .collect();
    if missing.is_empty() {
        return body;
    }
    format!("{}\n\n{}", body.trim_end(), missing.join(" "))
}

/// A tag name usable as a hashtag ("Mes recettes" -> "mes-recettes").
pub fn tag_slug(t: &str) -> String {
    let s: String = t
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '_' || c == '/' { c.to_lowercase().next().unwrap_or(c) } else { '-' })
        .collect();
    let mut out = String::new();
    for c in s.chars() {
        if c == '-' && (out.is_empty() || out.ends_with('-')) {
            continue;
        }
        out.push(c);
    }
    out.trim_end_matches('-').to_string()
}

fn iso_ms(v: Option<&Value>) -> Option<i64> {
    let s = v?.as_str()?;
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis())
}

fn json_file(store: &Store, e: &Entry, v: &Value, rep: &mut Report) -> Result<()> {
    if v.get("items").is_some_and(Value::is_array) {
        rep.format("Standard Notes");
        return standard_notes(store, v, rep);
    }
    if v.get("activeNotes").is_some() {
        rep.format("Simplenote");
        return simplenote(store, v, rep);
    }
    if v.get("textContent").is_some() || v.get("listContent").is_some() {
        rep.format("Google Keep");
        return keep(store, e, v, rep);
    }
    Ok(())
}

// ---- Standard Notes

fn standard_notes(store: &Store, v: &Value, rep: &mut Report) -> Result<()> {
    let items = v["items"].as_array().cloned().unwrap_or_default();
    if items.iter().any(|i| i.get("content").is_some_and(Value::is_string)) {
        bail!(
            "sauvegarde chiffrée : exporte une sauvegarde « décryptée » depuis Standard Notes / encrypted backup: export a decrypted backup"
        );
    }
    // Tags: uuid -> (title, parent uuid), and note uuid -> tag uuids.
    let mut tags: HashMap<String, (String, Option<String>)> = HashMap::new();
    let mut note_tags: HashMap<String, Vec<String>> = HashMap::new();
    for i in &items {
        if i["content_type"] != "Tag" {
            continue;
        }
        let id = i["uuid"].as_str().unwrap_or_default().to_string();
        let title = i["content"]["title"].as_str().unwrap_or_default().to_string();
        let mut parent = None;
        for r in i["content"]["references"].as_array().into_iter().flatten() {
            let rid = r["uuid"].as_str().unwrap_or_default().to_string();
            match (r["content_type"].as_str(), r["reference_type"].as_str()) {
                (Some("Note"), _) => note_tags.entry(rid).or_default().push(id.clone()),
                (Some("Tag"), Some("TagToParentTag")) => parent = Some(rid),
                _ => {}
            }
        }
        tags.insert(id, (title, parent));
    }
    let tag_path = |id: &str| -> String {
        let mut parts = Vec::new();
        let mut cur = Some(id.to_string());
        let mut guard = 0;
        while let Some(c) = cur {
            let Some((t, p)) = tags.get(&c) else { break };
            parts.push(t.clone());
            cur = p.clone();
            guard += 1;
            if guard > 16 {
                break;
            }
        }
        parts.reverse();
        parts.join("/")
    };
    // Standard Notes sometimes rewrites every note at once (a sync or
    // encryption migration): `updated_at` is then the same day for a big
    // share of the notes and says nothing about the note. On such a day,
    // the creation date is the best date left.
    let mut per_day: HashMap<String, usize> = HashMap::new();
    let note_count = items.iter().filter(|i| i["content_type"] == "Note").count();
    for i in items.iter().filter(|i| i["content_type"] == "Note") {
        if let Some(d) = i["updated_at"].as_str() {
            *per_day.entry(d.chars().take(10).collect()).or_default() += 1;
        }
    }
    let bulk_day = |d: &str| per_day.get(&d.chars().take(10).collect::<String>()).is_some_and(|&n| n >= 50 && n * 5 >= note_count);
    for i in &items {
        if i["content_type"] != "Note" || i["deleted"] == true {
            continue;
        }
        let c = &i["content"];
        if c["trashed"] == true {
            rep.skipped += 1;
            continue;
        }
        let uuid = i["uuid"].as_str().unwrap_or_default();
        let mut text = c["text"].as_str().unwrap_or_default().to_string();
        if c["noteType"] == "super"
            && let Ok(lex) = serde_json::from_str::<Value>(&text)
        {
            text = lexical_to_text(&lex);
        }
        let paths: Vec<String> = note_tags.get(uuid).into_iter().flatten().map(|t| tag_path(t)).collect();
        let created = iso_ms(i.get("created_at")).unwrap_or_else(now_ms);
        let modified = match i["updated_at"].as_str() {
            Some(d) if bulk_day(d) => created,
            _ => iso_ms(i.get("updated_at")).unwrap_or(created),
        };
        let pinned = c["appData"]["org.standardnotes.sn"]["pinned"] == true;
        let n = Note {
            id: crate::store::new_id(),
            title: c["title"].as_str().unwrap_or_default().to_string(),
            body: with_tags(text, &paths),
            folder: paths.first().cloned().unwrap_or_default(),
            created,
            modified,
            pinned,
            source: format!("sn:{uuid}"),
            ..Default::default()
        };
        upsert(store, n, rep)?;
    }
    Ok(())
}

/// Plain text (with Markdown lists and checkboxes) from a Lexical editor
/// state, the format of Standard Notes "Super" notes.
pub fn lexical_to_text(v: &Value) -> String {
    let mut out = String::new();
    let root = v.get("root").unwrap_or(v);
    for child in root["children"].as_array().into_iter().flatten() {
        block(child, &mut out, 0);
    }
    out.trim_end().to_string()
}

fn inline(v: &Value, out: &mut String) {
    match v["type"].as_str() {
        Some("text") | Some("code-highlight") | Some("hashtag") => out.push_str(v["text"].as_str().unwrap_or_default()),
        Some("linebreak") => out.push('\n'),
        Some("tab") => out.push('\t'),
        _ => {
            for c in v["children"].as_array().into_iter().flatten() {
                inline(c, out);
            }
        }
    }
}

fn block(v: &Value, out: &mut String, depth: usize) {
    match v["type"].as_str() {
        Some("heading") => {
            let lvl = v["tag"].as_str().and_then(|t| t.strip_prefix('h')).and_then(|n| n.parse().ok()).unwrap_or(1);
            out.push_str(&"#".repeat(lvl));
            out.push(' ');
            inline(v, out);
            out.push_str("\n\n");
        }
        Some("list") => {
            let kind = v["listType"].as_str().unwrap_or("bullet");
            for (k, item) in v["children"].as_array().into_iter().flatten().enumerate() {
                let nested: Vec<&Value> =
                    item["children"].as_array().into_iter().flatten().filter(|c| c["type"] == "list").collect();
                if !nested.is_empty() {
                    for n in nested {
                        block(n, out, depth + 1);
                    }
                    continue;
                }
                out.push_str(&"  ".repeat(depth));
                match kind {
                    "check" => out.push_str(if item["checked"] == true { "- [x] " } else { "- [ ] " }),
                    "number" => out.push_str(&format!("{}. ", k + 1)),
                    _ => out.push_str("- "),
                }
                inline(item, out);
                out.push('\n');
            }
            if depth == 0 {
                out.push('\n');
            }
        }
        Some("quote") => {
            out.push_str("> ");
            inline(v, out);
            out.push_str("\n\n");
        }
        Some("code") => {
            out.push_str("```\n");
            inline(v, out);
            out.push_str("\n```\n\n");
        }
        Some("horizontalrule") => out.push_str("---\n\n"),
        _ => {
            inline(v, out);
            out.push_str("\n\n");
        }
    }
}

// ---- Simplenote

fn simplenote(store: &Store, v: &Value, rep: &mut Report) -> Result<()> {
    for n in v["activeNotes"].as_array().into_iter().flatten() {
        let content = n["content"].as_str().unwrap_or_default();
        let (title, body) = match content.split_once('\n') {
            Some((t, b)) => (t.trim().to_string(), b.trim_start().to_string()),
            None => (content.trim().to_string(), String::new()),
        };
        let tags: Vec<String> =
            n["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect();
        let created = iso_ms(n.get("creationDate")).unwrap_or_else(now_ms);
        let note = Note {
            id: crate::store::new_id(),
            title,
            body: with_tags(body, &tags),
            created,
            modified: iso_ms(n.get("lastModified")).unwrap_or(created),
            pinned: n["pinned"] == true,
            source: format!("simplenote:{}", n["id"].as_str().unwrap_or_default()),
            ..Default::default()
        };
        upsert(store, note, rep)?;
    }
    rep.skipped += v["trashedNotes"].as_array().map(Vec::len).unwrap_or(0);
    Ok(())
}

// ---- Google Keep

fn keep(store: &Store, e: &Entry, v: &Value, rep: &mut Report) -> Result<()> {
    if v["isTrashed"] == true {
        rep.skipped += 1;
        return Ok(());
    }
    let mut body = v["textContent"].as_str().unwrap_or_default().to_string();
    for item in v["listContent"].as_array().into_iter().flatten() {
        let mark = if item["isChecked"] == true { "x" } else { " " };
        body.push_str(&format!("\n- [{mark}] {}", item["text"].as_str().unwrap_or_default()));
    }
    let labels: Vec<String> =
        v["labels"].as_array().into_iter().flatten().filter_map(|l| l["name"].as_str().map(String::from)).collect();
    let created = v["createdTimestampUsec"].as_i64().map(|u| u / 1000).unwrap_or_else(now_ms);
    let mut folder = labels.first().cloned().unwrap_or_default();
    if v["isArchived"] == true {
        folder = "Archives".into();
    }
    let n = Note {
        id: crate::store::new_id(),
        title: v["title"].as_str().unwrap_or_default().to_string(),
        body: with_tags(body.trim().to_string(), &labels),
        folder,
        created,
        modified: v["userEditedTimestampUsec"].as_i64().map(|u| u / 1000).unwrap_or(created),
        pinned: v["isPinned"] == true,
        source: format!("keep:{}", e.path),
        ..Default::default()
    };
    upsert(store, n, rep)
}

// ---- Evernote

fn enex(store: &Store, e: &Entry, rep: &mut Report) -> Result<()> {
    use quick_xml::events::Event;
    rep.format("Evernote");
    let mut r = quick_xml::Reader::from_reader(e.bytes.as_slice());
    let mut buf = Vec::new();
    let mut field = String::new();
    let (mut title, mut content, mut created, mut updated, mut tags) =
        (String::new(), String::new(), String::new(), String::new(), Vec::<String>::new());
    let mut index = 0usize;
    let book = e.path.rsplit('/').next().unwrap_or("").trim_end_matches(".enex").to_string();
    loop {
        match r.read_event_into(&mut buf)? {
            Event::Start(s) => field = String::from_utf8_lossy(s.name().as_ref()).to_string(),
            Event::Text(t) => {
                let raw = String::from_utf8_lossy(&t).to_string();
                let s = quick_xml::escape::unescape(&raw).map(|c| c.into_owned()).unwrap_or(raw.clone());
                push_field(&field, &s, &mut title, &mut content, &mut created, &mut updated, &mut tags);
            }
            Event::CData(t) => {
                let s = String::from_utf8_lossy(&t).to_string();
                push_field(&field, &s, &mut title, &mut content, &mut created, &mut updated, &mut tags);
            }
            Event::End(s) if s.name().as_ref() == b"note" => {
                let created_ms = enex_date(&created).unwrap_or_else(now_ms);
                let n = Note {
                    id: crate::store::new_id(),
                    title: std::mem::take(&mut title),
                    body: with_tags(html_to_text(&std::mem::take(&mut content)), &tags),
                    folder: book.clone(),
                    created: created_ms,
                    modified: enex_date(&updated).unwrap_or(created_ms),
                    source: format!("enex:{}:{index}:{created}", e.path),
                    ..Default::default()
                };
                tags.clear();
                created.clear();
                updated.clear();
                index += 1;
                upsert(store, n, rep)?;
            }
            Event::End(_) => field.clear(),
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(())
}

fn push_field(
    field: &str,
    s: &str,
    title: &mut String,
    content: &mut String,
    created: &mut String,
    updated: &mut String,
    tags: &mut Vec<String>,
) {
    match field {
        "title" => title.push_str(s),
        "content" => content.push_str(s),
        "created" => created.push_str(s.trim()),
        "updated" => updated.push_str(s.trim()),
        "tag" => tags.push(s.trim().to_string()),
        _ => {}
    }
}

/// "20200131T235959Z" -> ms.
fn enex_date(s: &str) -> Option<i64> {
    chrono::NaiveDateTime::parse_from_str(s.trim(), "%Y%m%dT%H%M%SZ").ok().map(|d| d.and_utc().timestamp_millis())
}

/// A rough HTML/ENML to Markdown-ish text conversion: blocks become lines,
/// list items `- `, Evernote checkboxes `- [ ]`/`- [x]`.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    let b = html.as_bytes();
    while i < b.len() {
        if b[i] == b'<' {
            let end = html[i..].find('>').map(|e| i + e).unwrap_or(b.len() - 1);
            let tag = html[i + 1..end].trim().to_lowercase();
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_alphanumeric() || *c == '-').collect();
            let closing = tag.starts_with('/');
            match name.as_str() {
                "br" | "p" | "div" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "en-note" => {
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    if !closing && name.starts_with('h') && name.len() == 2 {
                        out.push_str(&"#".repeat(name[1..].parse().unwrap_or(1)));
                        out.push(' ');
                    }
                }
                "li" if !closing => {
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str("- ");
                }
                "en-todo" => {
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(if tag.contains("checked=\"true\"") { "- [x] " } else { "- [ ] " });
                }
                "td" if closing => out.push('\t'),
                _ => {}
            }
            i = end + 1;
        } else {
            let next = html[i..].find('<').map(|n| i + n).unwrap_or(b.len());
            out.push_str(&decode_entities(&html[i..next]));
            i = next;
        }
    }
    // "- " followed directly by "- [ ]" when a todo sits in a list item.
    let out = out.replace("- - [", "- [");
    let mut lines: Vec<&str> = out.lines().map(str::trim_end).collect();
    lines.dedup_by(|a, b| a.is_empty() && b.is_empty());
    lines.join("\n").trim().to_string()
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let Some(semi) = rest[..rest.len().min(10)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..semi];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

// ---- Markdown / text

fn markdown(store: &Store, e: &Entry, rep: &mut Report) -> Result<()> {
    rep.format("Markdown");
    let text = String::from_utf8_lossy(&e.bytes).replace("\r\n", "\n");
    let (front, body) = split_front_matter(&text);
    let mut tags = Vec::new();
    let mut title = None;
    if let Some(f) = front {
        let mut in_tags = false;
        for l in f.lines() {
            let t = l.trim();
            if let Some(v) = t.strip_prefix("tags:").or_else(|| t.strip_prefix("tag:")) {
                let v = v.trim().trim_start_matches('[').trim_end_matches(']');
                tags.extend(v.split(',').map(|s| s.trim().trim_matches(['"', '\'']).to_string()).filter(|s| !s.is_empty()));
                in_tags = v.is_empty();
            } else if in_tags && let Some(v) = t.strip_prefix("- ") {
                tags.push(v.trim().trim_matches(['"', '\'']).to_string());
            } else {
                in_tags = false;
                if let Some(v) = t.strip_prefix("title:") {
                    title = Some(v.trim().trim_matches(['"', '\'']).to_string());
                }
            }
        }
    }
    let (dir, file) = e.path.rsplit_once('/').unwrap_or(("", &e.path));
    let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
    let title = title.unwrap_or_else(|| strip_notion_id(stem));
    let folder = dir.split('/').map(strip_notion_id).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("/");
    let t = e.modified.unwrap_or_else(now_ms);
    let n = Note {
        id: crate::store::new_id(),
        title,
        body: with_tags(body.trim().to_string(), &tags),
        folder,
        created: t,
        modified: t,
        source: format!("md:{}", e.path),
        ..Default::default()
    };
    upsert(store, n, rep)
}

fn split_front_matter(text: &str) -> (Option<&str>, &str) {
    if let Some(rest) = text.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---")
    {
        let after = &rest[end + 4..];
        return (Some(&rest[..end]), after.strip_prefix('\n').unwrap_or(after));
    }
    (None, text)
}

/// Notion appends " <32 hex>" to exported file and folder names.
fn strip_notion_id(s: &str) -> String {
    if let Some((head, tail)) = s.rsplit_once(' ')
        && tail.len() == 32
        && tail.chars().all(|c| c.is_ascii_hexdigit())
    {
        return head.to_string();
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_store() -> (Store, std::path::PathBuf) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(crate::store::new_id());
        (Store::open(&dir).unwrap(), dir)
    }

    #[test]
    fn standard_notes_backup() {
        let (s, dir) = tmp_store();
        let backup = serde_json::json!({"version":"004","items":[
          {"uuid":"n1","content_type":"Note","created_at":"2024-01-02T03:04:05.000Z","updated_at":"2024-02-02T03:04:05.000Z",
           "content":{"title":"Épicerie","text":"lait\npain","references":[]}},
          {"uuid":"n2","content_type":"Note","created_at":"2024-01-02T03:04:05.000Z","updated_at":"2024-01-02T03:04:05.000Z",
           "content":{"title":"Super","noteType":"super","text":"{\"root\":{\"children\":[{\"type\":\"list\",\"listType\":\"check\",\"children\":[{\"type\":\"listitem\",\"checked\":true,\"children\":[{\"type\":\"text\",\"text\":\"fait\"}]}]}]}}","references":[]}},
          {"uuid":"t1","content_type":"Tag","content":{"title":"Maison","references":[{"uuid":"n1","content_type":"Note"}]}}
        ]});
        let f = dir.join("sn.txt");
        std::fs::write(&f, backup.to_string()).unwrap();
        let r = import_path(&s, &f).unwrap();
        assert_eq!(r.created, 2, "{r:?}");
        let notes = s.notes().unwrap();
        let e = notes.iter().find(|n| n.title == "Épicerie").unwrap();
        assert_eq!(e.folder, "Maison");
        assert!(e.body.ends_with("#maison"));
        assert!(notes.iter().any(|n| n.body == "- [x] fait"));
        // Importing again does not duplicate.
        let r = import_path(&s, &f).unwrap();
        assert_eq!((r.created, r.updated), (0, 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn standard_notes_backup_folder_skips_item_copies() {
        // The unzipped backup: the JSON plus `Items/Note/<title>-<id>.txt` copies.
        let (s, dir) = tmp_store();
        let root = dir.join("backup");
        std::fs::create_dir_all(root.join("Items/Note")).unwrap();
        let backup = serde_json::json!({"version":"004","items":[
          {"uuid":"n1abcdef","content_type":"Note","created_at":"2024-01-02T03:04:05.000Z","updated_at":"2024-02-02T03:04:05.000Z",
           "content":{"title":"Épicerie","text":"lait","references":[]}}
        ]});
        std::fs::write(root.join("Standard Notes Backup.txt"), backup.to_string()).unwrap();
        std::fs::write(root.join("Items/Note/Épicerie-n1abcdef.txt"), "lait").unwrap();
        let r = import_path(&s, &root).unwrap();
        assert_eq!(r.created, 1, "{r:?}");
        let n = &s.notes().unwrap()[0];
        assert_eq!(n.modified, chrono::DateTime::parse_from_rfc3339("2024-02-02T03:04:05Z").unwrap().timestamp_millis());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn standard_notes_bulk_update_day_uses_created() {
        // 60 notes all « updated » the same day (a migration): keep their creation dates.
        let (s, dir) = tmp_store();
        let items: Vec<serde_json::Value> = (0..60)
            .map(|k| serde_json::json!({"uuid": format!("u{k}"), "content_type":"Note",
                "created_at": format!("2019-03-{:02}T10:00:00.000Z", k % 28 + 1),
                "updated_at":"2025-12-04T09:31:00.000Z",
                "content":{"title": format!("N{k}"),"text":"x","references":[]}}))
            .collect();
        let f = dir.join("sn.txt");
        std::fs::write(&f, serde_json::json!({"version":"004","items":items}).to_string()).unwrap();
        import_path(&s, &f).unwrap();
        let n = s.notes().unwrap().into_iter().find(|n| n.title == "N0").unwrap();
        assert_eq!(n.modified, n.created);
        assert_eq!(n.created, chrono::DateTime::parse_from_rfc3339("2019-03-01T10:00:00Z").unwrap().timestamp_millis());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn html() {
        assert_eq!(
            html_to_text("<en-note><div>Liste &amp; co</div><ul><li>a</li><li>b</li></ul><div><en-todo checked=\"true\"/>ok</div></en-note>"),
            "Liste & co\n- a\n- b\n- [x] ok"
        );
    }

    #[test]
    fn slugs() {
        assert_eq!(tag_slug("Mes recettes!"), "mes-recettes");
        assert_eq!(strip_notion_id("Projet 0123456789abcdef0123456789abcdef"), "Projet");
    }
}
