//! The built-in MCP server: `calepin mcp` speaks JSON-RPC 2.0 over stdio
//! (newline-delimited, MCP "stdio" transport) on the same database as the
//! app. The app sees changes live (it polls `PRAGMA data_version`).
//!
//! Registered automatically with Claude Desktop, Claude Code, Grok, Codex
//! (ChatGPT), Gemini and Antigravity by [`crate::claude_link`].

use std::io::{BufRead, Write};

use anyhow::Result;
use serde_json::{Value, json};

use crate::analysis;
use crate::store::{Note, Store};

const PROTOCOL: &str = "2025-06-18";

pub fn serve_stdio() -> Result<()> {
    let store = Store::open_default()?;
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            let err = json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}});
            writeln!(out, "{err}")?;
            out.flush()?;
            continue;
        };
        if let Some(resp) = handle(&store, &req) {
            writeln!(out, "{resp}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// Handles one request; None for notifications.
pub fn handle(store: &Store, req: &Value) -> Option<Value> {
    let id = req.get("id").cloned()?;
    let method = req["method"].as_str().unwrap_or_default();
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "calepin", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Calepin is the user's notes and tasks app. Notes are Markdown-ish text with #hashtags and folders; tasks are `- [ ]` / `- [x]` lines inside notes. Use the tools to search, read, create and edit notes and tasks. Passwords the user marked as such are redacted unless reveal_secrets is set."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or_default();
            let args = req["params"].get("arguments").cloned().unwrap_or(json!({}));
            match call(store, name, &args) {
                Ok(v) => Ok(json!({"content":[{"type":"text","text": serde_json::to_string_pretty(&v).unwrap_or_default()}]})),
                Err(e) => Ok(json!({"content":[{"type":"text","text": format!("Erreur : {e}")}],"isError":true})),
            }
        }
        _ => Err(json!({"code":-32601,"message":format!("unknown method {method}")})),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc":"2.0","id":id,"result":r}),
        Err(e) => json!({"jsonrpc":"2.0","id":id,"error":e}),
    })
}

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({"name": name, "description": description,
           "inputSchema": {"type":"object","properties": props, "required": required}})
}

fn tools() -> Vec<Value> {
    vec![
        tool(
            "lister_notes",
            "List notes (most recent first) with id, title, folder, hashtags, dates and a short preview. Filter by folder or hashtag.",
            json!({"dossier":{"type":"string","description":"Folder path"},"hashtag":{"type":"string","description":"Without #"},"limite":{"type":"integer","default":50}}),
            &[],
        ),
        tool(
            "chercher_notes",
            "Full-text search in titles and bodies.",
            json!({"requete":{"type":"string"},"limite":{"type":"integer","default":30}}),
            &["requete"],
        ),
        tool(
            "lire_note",
            "Read a whole note by id.",
            json!({"id":{"type":"string"},"reveal_secrets":{"type":"boolean","default":false,"description":"Include confirmed passwords in clear"}}),
            &["id"],
        ),
        tool(
            "creer_note",
            "Create a note. Use #hashtags in the body and `- [ ] ` lines for tasks.",
            json!({"titre":{"type":"string"},"corps":{"type":"string"},"dossier":{"type":"string"}}),
            &["corps"],
        ),
        tool(
            "modifier_note",
            "Edit a note: replace title/body/folder, or append text at the end.",
            json!({"id":{"type":"string"},"titre":{"type":"string"},"corps":{"type":"string"},"dossier":{"type":"string"},"ajouter":{"type":"string","description":"Text appended on a new line"}}),
            &["id"],
        ),
        tool("supprimer_note", "Move a note to the trash.", json!({"id":{"type":"string"}}), &["id"]),
        tool(
            "lister_taches",
            "List tasks (`- [ ]` lines) across all notes, with note id and line number.",
            json!({"inclure_faites":{"type":"boolean","default":false},"hashtag":{"type":"string"}}),
            &[],
        ),
        tool(
            "cocher_tache",
            "Check or uncheck a task, given its note id and line number (from lister_taches).",
            json!({"note_id":{"type":"string"},"ligne":{"type":"integer"},"faite":{"type":"boolean","default":true}}),
            &["note_id", "ligne"],
        ),
        tool(
            "ajouter_tache",
            "Add a task to a note (default: the « Tâches » note, created if needed).",
            json!({"texte":{"type":"string"},"note_id":{"type":"string"}}),
            &["texte"],
        ),
        tool("lister_hashtags", "All hashtags with the number of notes using each.", json!({}), &[]),
        tool("lister_dossiers", "All folders with their note counts.", json!({}), &[]),
        tool("statistiques", "Word count, note count and task score.", json!({}), &[]),
    ]
}

fn preview(body: &str) -> String {
    let p: String = body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
    p
}

/// A note body with confirmed passwords replaced by •••.
pub fn redact(n: &Note) -> String {
    let mut body = n.body.clone();
    let mut creds = crate::secrets::detect(&n.body);
    creds.sort_by_key(|c| std::cmp::Reverse(c.range.start));
    for c in creds {
        if c.kind == crate::secrets::Kind::Password && n.secrets.yes.contains(&crate::secrets::fingerprint(&c.value)) {
            body.replace_range(c.range, "••••••••");
        }
    }
    body
}

fn summary(n: &Note) -> Value {
    json!({
        "id": n.id, "titre": n.display_title(), "dossier": n.folder,
        "hashtags": analysis::hashtags(&n.body), "epinglee": n.pinned,
        "modifiee": fmt_ms(n.modified), "creee": fmt_ms(n.created),
        "apercu": preview(&redact(n)),
    })
}

fn fmt_ms(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|d| d.to_rfc3339()).unwrap_or_default()
}

fn get_note(store: &Store, id: &str) -> Result<Note> {
    store.note(id)?.filter(|n| !n.deleted).ok_or_else(|| anyhow::anyhow!("note introuvable : {id}"))
}

pub const TASKS_NOTE_TITLE: &str = "Tâches";

/// The note that receives tasks added without a note.
pub fn tasks_note(store: &Store) -> Result<Note> {
    if let Some(n) = store.active_notes()?.into_iter().find(|n| n.title == TASKS_NOTE_TITLE) {
        return Ok(n);
    }
    let mut n = Note::new(TASKS_NOTE_TITLE, "", "");
    store.save_note(&mut n)?;
    Ok(n)
}

fn call(store: &Store, name: &str, a: &Value) -> Result<Value> {
    let s = |k: &str| a[k].as_str().map(str::to_string);
    let limit = |d: u64| a["limite"].as_u64().unwrap_or(d) as usize;
    Ok(match name {
        "lister_notes" => {
            let tag = s("hashtag").map(|t| t.trim_start_matches('#').to_lowercase());
            let folder = s("dossier");
            let v: Vec<Value> = store
                .active_notes()?
                .iter()
                .filter(|n| folder.as_ref().is_none_or(|f| &n.folder == f || n.folder.starts_with(&format!("{f}/"))))
                .filter(|n| tag.as_ref().is_none_or(|t| analysis::hashtags(&n.body).contains(t)))
                .take(limit(50))
                .map(summary)
                .collect();
            json!(v)
        }
        "chercher_notes" => {
            let q = s("requete").unwrap_or_default();
            json!(store.search(&q)?.iter().take(limit(30)).map(summary).collect::<Vec<_>>())
        }
        "lire_note" => {
            let n = get_note(store, &s("id").unwrap_or_default())?;
            let body = if a["reveal_secrets"] == true { n.body.clone() } else { redact(&n) };
            json!({"id": n.id, "titre": n.title, "dossier": n.folder, "corps": body,
                   "hashtags": analysis::hashtags(&n.body), "modifiee": fmt_ms(n.modified)})
        }
        "creer_note" => {
            let mut n = Note::new(&s("titre").unwrap_or_default(), &s("corps").unwrap_or_default(), &s("dossier").unwrap_or_default());
            store.save_note(&mut n)?;
            json!({"id": n.id, "ok": true})
        }
        "modifier_note" => {
            let mut n = get_note(store, &s("id").unwrap_or_default())?;
            if let Some(t) = s("titre") {
                n.title = t;
            }
            if let Some(b) = s("corps") {
                n.body = b;
            }
            if let Some(f) = s("dossier") {
                n.folder = f;
            }
            if let Some(x) = s("ajouter") {
                if !n.body.is_empty() && !n.body.ends_with('\n') {
                    n.body.push('\n');
                }
                n.body.push_str(&x);
            }
            store.save_note(&mut n)?;
            json!({"id": n.id, "ok": true})
        }
        "supprimer_note" => {
            store.delete_note(&s("id").unwrap_or_default())?;
            json!({"ok": true})
        }
        "lister_taches" => {
            let all = a["inclure_faites"] == true;
            let tag = s("hashtag").map(|t| t.trim_start_matches('#').to_lowercase());
            let mut v = Vec::new();
            for n in store.active_notes()? {
                if tag.as_ref().is_some_and(|t| !analysis::hashtags(&n.body).contains(t)) {
                    continue;
                }
                for t in analysis::tasks(&n.body) {
                    if all || !t.done {
                        v.push(json!({"note_id": n.id, "note": n.display_title(), "ligne": t.line, "texte": t.text, "faite": t.done}));
                    }
                }
            }
            json!(v)
        }
        "cocher_tache" => {
            let mut n = get_note(store, &s("note_id").unwrap_or_default())?;
            let line = a["ligne"].as_u64().unwrap_or(u64::MAX) as usize;
            if !analysis::tasks(&n.body).iter().any(|t| t.line == line) {
                anyhow::bail!("pas de tâche à la ligne {line}");
            }
            n.body = analysis::set_task(&n.body, line, Some(a["faite"].as_bool().unwrap_or(true)));
            store.save_note(&mut n)?;
            json!({"ok": true})
        }
        "ajouter_tache" => {
            let mut n = match s("note_id") {
                Some(id) => get_note(store, &id)?,
                None => tasks_note(store)?,
            };
            if !n.body.is_empty() && !n.body.ends_with('\n') {
                n.body.push('\n');
            }
            n.body.push_str(&format!("- [ ] {}", s("texte").unwrap_or_default().trim()));
            store.save_note(&mut n)?;
            json!({"note_id": n.id, "ok": true})
        }
        "lister_hashtags" => json!(store.hashtag_counts()?.into_iter().map(|(t, c)| json!({"hashtag": t, "notes": c})).collect::<Vec<_>>()),
        "lister_dossiers" => {
            let mut m: std::collections::BTreeMap<String, usize> = Default::default();
            for n in store.active_notes()? {
                *m.entry(n.folder).or_default() += 1;
            }
            json!(m.into_iter().map(|(f, c)| json!({"dossier": f, "notes": c})).collect::<Vec<_>>())
        }
        "statistiques" => {
            let notes = store.active_notes()?;
            let words: usize = notes.iter().map(|n| analysis::word_count(&n.title) + analysis::word_count(&n.body)).sum();
            let tasks: Vec<_> = notes.iter().flat_map(|n| analysis::tasks(&n.body)).collect();
            json!({"notes": notes.len(), "mots": words, "taches_faites": tasks.iter().filter(|t| t.done).count(), "taches": tasks.len()})
        }
        _ => anyhow::bail!("outil inconnu : {name}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_roundtrip() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(crate::store::new_id());
        let s = Store::open(&dir).unwrap();
        let r = handle(&s, &json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).unwrap();
        assert!(r["result"]["tools"].as_array().unwrap().len() >= 10);
        let r = handle(&s, &json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ajouter_tache","arguments":{"texte":"Acheter du lait"}}})).unwrap();
        assert!(r["result"]["isError"].is_null(), "{r}");
        let r = handle(&s, &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"lister_taches","arguments":{}}})).unwrap();
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("Acheter du lait"));
        assert!(handle(&s, &json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
