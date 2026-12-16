//! "Things to remember": what a note says you must do, attend or keep in
//! mind, with due dates.
//!
//! Two sources, merged into one list of [`DueItem`]s (the "Échéances" tab):
//! - the note's own `- [ ]` tasks, with a due date read locally from their
//!   text ("demain", "vendredi 17 h", "15 déc", "2026-12-15"…);
//! - with a Claude or Grok API key, points extracted from the whole note
//!   (shown behind the ✨ button, like Jasette's). Confirmed passwords are
//!   redacted before anything leaves the machine.

use anyhow::{Context as _, Result, bail};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Note, Store, now_ms};

pub const MODEL: &str = "claude-opus-5-5";
pub const MODEL_GROK: &str = "grok-4.7";
pub const MODEL_GPT: &str = "gpt-6.3-astra";
pub const MODEL_GEMINI: &str = "gemini-4-hydrogen";
const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const GROK_URL: &str = "https://api.x.ai/v1/responses";
const GPT_URL: &str = "https://api.openai.com/v1/responses";
const GEMINI_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";

/// The assistants, as stored: "claude", "grok", "chatgpt", "gemini".
pub const SERVICES: [&str; 4] = ["claude", "chatgpt", "gemini", "grok"];

/// A stored choice wins; otherwise the key's prefix tells (`xai-` Grok,
/// `AIza` Gemini, `sk-` other than `sk-ant-` ChatGPT), else Claude.
pub fn service_of(stored: Option<&str>, key: Option<&str>) -> &'static str {
    if let Some(s) = stored.and_then(|s| SERVICES.iter().find(|x| **x == s)) {
        return s;
    }
    let k = key.unwrap_or("").trim();
    if k.starts_with("xai-") {
        "grok"
    } else if k.starts_with("AIza") {
        "gemini"
    } else if k.starts_with("sk-") && !k.starts_with("sk-ant-") {
        "chatgpt"
    } else {
        "claude"
    }
}

/// Its name, as shown.
pub fn name_of(service: &str) -> &'static str {
    match service {
        "grok" => "Grok",
        "chatgpt" => "ChatGPT",
        "gemini" => "Gemini",
        _ => "Claude",
    }
}

pub fn model_for(service: &str) -> &'static str {
    match service {
        "grok" => MODEL_GROK,
        "chatgpt" => MODEL_GPT,
        "gemini" => MODEL_GEMINI,
        _ => MODEL,
    }
}

/// How the service's keys start, and where to get one.
pub fn key_hint(service: &str) -> (&'static str, &'static str) {
    match service {
        "grok" => ("xai-", "console.x.ai"),
        "chatgpt" => ("sk-", "platform.openai.com"),
        "gemini" => ("AIza", "aistudio.google.com"),
        _ => ("sk-ant-", "console.anthropic.com"),
    }
}

/// The prefix has to match the chosen service.
pub fn key_ok(service: &str, key: &str) -> bool {
    let k = key.trim();
    let right = match service {
        "chatgpt" => k.starts_with("sk-") && !k.starts_with("sk-ant-"),
        _ => k.starts_with(key_hint(service).0),
    };
    right && k.len() >= 16
}

/// One point Claude found in a note.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Point {
    #[serde(rename = "texte")]
    pub text: String,
    /// "", "YYYY-MM-DD" or "YYYY-MM-DDTHH:MM".
    #[serde(rename = "echeance", default)]
    pub due: String,
    /// a_faire, rendez_vous, a_retenir, suivi.
    #[serde(rename = "genre", default)]
    pub kind: String,
}

// ------------------------------------------------------------ local dates

const MONTHS_FR: [&str; 12] =
    ["janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc"];
const MONTHS_EN: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const DAYS_EN: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

fn month_of(word: &str) -> Option<u32> {
    let w = word.trim_end_matches('.');
    if w.len() < 3 {
        return None;
    }
    let alt = w.replace("fev", "fév").replace("aou", "aoû").replace("dec", "déc");
    for (i, (fr, en)) in MONTHS_FR.iter().zip(MONTHS_EN).enumerate() {
        if w.starts_with(fr) || alt.starts_with(fr) || w.starts_with(en) {
            return Some(i as u32 + 1);
        }
    }
    None
}

/// A date without a year: the next one from `today` (a date up to two
/// months back counts as this year: it's overdue, not next year's).
fn infer_year(today: NaiveDate, m: u32, d: u32) -> Option<NaiveDate> {
    let this = NaiveDate::from_ymd_opt(today.year(), m, d)?;
    if this < today - Duration::days(60) { NaiveDate::from_ymd_opt(today.year() + 1, m, d) } else { Some(this) }
}

fn next_weekday(today: NaiveDate, wd: Weekday) -> NaiveDate {
    let ahead = (wd.num_days_from_monday() + 7 - today.weekday().num_days_from_monday()) % 7;
    today + Duration::days(ahead as i64)
}

fn parse_time(words: &[String], i: usize) -> Option<NaiveTime> {
    for w in words.iter().skip(i).take(4) {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != ':');
        // 17h, 17h30, 17:00, 9am, 5pm, 17 h (number followed by "h")
        let (h, m) = if let Some((h, m)) = w.split_once(['h', ':']) {
            (h.parse::<u32>().ok()?, if m.is_empty() { 0 } else { m.parse().ok()? })
        } else if let Some(h) = w.strip_suffix("pm") {
            (h.parse::<u32>().ok()? % 12 + 12, 0)
        } else if let Some(h) = w.strip_suffix("am") {
            (h.parse::<u32>().ok()? % 12, 0)
        } else {
            continue;
        };
        return NaiveTime::from_hms_opt(h, m, 0);
    }
    None
}

/// A due date in free text, as "YYYY-MM-DD" or "YYYY-MM-DDTHH:MM".
pub fn due_in_text(text: &str, today: NaiveDate) -> Option<String> {
    let lower = text.to_lowercase();
    let words: Vec<String> = lower
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect();
    let mut found: Option<(NaiveDate, usize)> = None;
    for (i, w) in words.iter().enumerate() {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '/' && c != '\'');
        let date = match w {
            "aujourd'hui" | "aujourd’hui" | "today" | "tonight" => Some(today),
            "demain" | "tomorrow" => Some(today + Duration::days(1)),
            "après-demain" => Some(today + Duration::days(2)),
            _ => None,
        }
        .or_else(|| {
            DAYS_FR.iter().chain(DAYS_EN.iter()).position(|d| *d == w).map(|k| {
                let wd = Weekday::try_from((k % 7) as u8).unwrap_or(Weekday::Mon);
                next_weekday(today, wd)
            })
        })
        .or_else(|| {
            // 2026-12-15
            let p: Vec<&str> = w.split('-').collect();
            if p.len() == 3 && p[0].len() == 4 {
                return NaiveDate::from_ymd_opt(p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
            }
            // 15/12 or 15/12/2026 (day first, as in Québec)
            let p: Vec<&str> = w.split('/').collect();
            if (2..=3).contains(&p.len()) && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
                let (d, m) = (p[0].parse().ok()?, p[1].parse().ok()?);
                return match p.get(2) {
                    Some(y) => {
                        let y: i32 = y.parse().ok()?;
                        NaiveDate::from_ymd_opt(if y < 100 { 2000 + y } else { y }, m, d)
                    }
                    None => infer_year(today, m, d),
                };
            }
            // "15 décembre", "1er déc", "december 15"
            let num = |s: &str| s.trim_end_matches("er").trim_end_matches("st").trim_end_matches("nd").trim_end_matches("th").parse::<u32>().ok();
            if let Some(d) = num(w)
                && let Some(m) = words.get(i + 1).and_then(|n| month_of(n))
            {
                return infer_year(today, m, d);
            }
            if let Some(m) = month_of(w)
                && let Some(d) = words.get(i + 1).and_then(|n| num(n.trim_matches(|c: char| !c.is_alphanumeric())))
            {
                return infer_year(today, m, d);
            }
            None
        });
        if let Some(d) = date {
            found = Some((d, i));
            break;
        }
    }
    let (d, i) = found?;
    Some(match parse_time(&words, i) {
        Some(t) => format!("{}T{:02}:{:02}", d.format("%Y-%m-%d"), t.hour(), t.minute()),
        None => d.format("%Y-%m-%d").to_string(),
    })
}

/// Parses a due string back.
pub fn parse_due(s: &str) -> Option<(NaiveDate, Option<NaiveTime>)> {
    if let Ok(dt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M") {
        return Some((dt.date(), Some(dt.time())));
    }
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok().map(|d| (d, None))
}

/// Past at `now`? A day alone is due at its end.
pub fn is_overdue(due: &str, now: NaiveDateTime) -> bool {
    parse_due(due).is_some_and(|(d, t)| d.and_time(t.unwrap_or_else(|| NaiveTime::from_hms_opt(23, 59, 59).unwrap())) < now)
}

const MOIS: [&str; 12] =
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "📅 demain 17 h", "📅 15 décembre", "📅 Dec 15, 2027" (same wording as
/// Jasette's deadline chips).
pub fn due_label(due: &str, today: NaiveDate, english: bool) -> Option<String> {
    let (day, time) = parse_due(due)?;
    let gap = (day - today).num_days();
    let other_year = day.year() != today.year();
    let date = match (gap, english) {
        (0, false) => "aujourd'hui".to_string(),
        (0, true) => "today".to_string(),
        (1, false) => "demain".to_string(),
        (1, true) => "tomorrow".to_string(),
        (-1, false) => "hier".to_string(),
        (-1, true) => "yesterday".to_string(),
        (_, false) => {
            let n = if day.day() == 1 { "1er".to_string() } else { day.day().to_string() };
            let d = format!("{n} {}", MOIS[day.month0() as usize]);
            if other_year { format!("{d} {}", day.year()) } else { d }
        }
        (_, true) => {
            let d = format!("{} {}", MONTHS[day.month0() as usize], day.day());
            if other_year { format!("{d}, {}", day.year()) } else { d }
        }
    };
    let Some(t) = time else { return Some(format!("📅 {date}")) };
    let (hh, mm) = (t.hour(), t.minute());
    let hour = if english {
        let h12 = if hh % 12 == 0 { 12 } else { hh % 12 };
        let ap = if hh < 12 { "AM" } else { "PM" };
        if mm == 0 { format!("{h12} {ap}") } else { format!("{h12}:{mm:02} {ap}") }
    } else if mm == 0 {
        format!("{hh} h")
    } else {
        format!("{hh} h {mm:02}")
    };
    Some(format!("📅 {date} {hour}"))
}

// ------------------------------------------------------------ due items

#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    /// A `- [ ]` line of the note.
    Task { line: usize },
    /// A point found by Claude; `key` identifies it for done/later marks.
    Point { key: String, kind: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DueItem {
    pub note_id: String,
    pub note_title: String,
    pub text: String,
    pub due: Option<String>,
    pub done: bool,
    pub origin: Origin,
}

pub fn point_key(note_id: &str, text: &str) -> String {
    format!("{note_id}|{}", crate::secrets::fingerprint(text))
}

/// Everything due across all notes: tasks (dated or not) and Claude's
/// points that are not put off, earliest first, undated last.
pub fn due_items(store: &Store, notes: &[Note], today: NaiveDate) -> Vec<DueItem> {
    let marks = store.point_marks().unwrap_or_default();
    let now = now_ms();
    let mut items = Vec::new();
    for n in notes {
        for t in crate::analysis::tasks(&n.body) {
            items.push(DueItem {
                note_id: n.id.clone(),
                note_title: n.display_title(),
                due: due_in_text(&t.text, today),
                text: t.text,
                done: t.done,
                origin: Origin::Task { line: t.line },
            });
        }
        for p in store.points_of(&n.id).unwrap_or_default() {
            let key = point_key(&n.id, &p.text);
            let mark = marks.get(&key).map(String::as_str).unwrap_or("");
            if let Some(until) = mark.strip_prefix("plus_tard:").and_then(|t| t.parse::<i64>().ok())
                && until > now
            {
                continue;
            }
            items.push(DueItem {
                note_id: n.id.clone(),
                note_title: n.display_title(),
                due: (!p.due.is_empty()).then(|| p.due.clone()),
                text: p.text,
                done: mark == "fait",
                origin: Origin::Point { key, kind: p.kind },
            });
        }
    }
    items.sort_by(|a, b| match (&a.due, &b.due) {
        (Some(x), Some(y)) => x.cmp(y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    items
}

// ------------------------------------------------------------ Claude API

fn system_prompt() -> &'static str {
    "You read one personal note from a notes app and list what its owner must remember: \
things to do, appointments and deadlines, promises made, things to follow up on, and facts they \
asked themselves to keep in mind. Only include what the note actually says; no advice, no \
summaries of the note, nothing generic. Skip tasks already written as checkbox lines `- [ ]` or \
`- [x]` (the app shows those itself) unless the note gives them a date the line doesn't say. \
Write each point as a short line (under 15 words) in the note's own language, with any person's \
name it involves. `echeance`: the date as YYYY-MM-DD, or YYYY-MM-DDTHH:MM with a time, resolved \
against today's date given by the user; empty string when the note gives none. `genre`: \
a_faire (an action), rendez_vous (a meeting or event at a time), a_retenir (a fact to keep in \
mind), suivi (waiting on someone or following up). Return an empty list when nothing qualifies."
}

/// Asks the assistant for a note's points. `today` like "2026-12-11 (jeudi)".
/// `service` is one of [`SERVICES`].
pub fn ask(service: &str, api_key: &str, note: &Note, today: &str) -> Result<Vec<Point>> {
    let body = crate::mcp::redact(note);
    let schema = json!({
        "type": "object",
        "properties": {"points": {"type": "array", "items": {
            "type": "object",
            "properties": {
                "texte": {"type": "string"},
                "echeance": {"type": "string"},
                "genre": {"type": "string", "enum": ["a_faire", "rendez_vous", "a_retenir", "suivi"]}
            },
            "required": ["texte", "echeance", "genre"],
            "additionalProperties": false
        }}},
        "required": ["points"],
        "additionalProperties": false
    });
    let user = format!(
        "Today: {today}\n\n<note title=\"{}\">\n{}\n</note>",
        note.display_title().replace('"', "'"),
        body
    );
    let parsed = if service == "grok" || service == "chatgpt" {
        let input = json!([
            {"role": "system", "content": system_prompt()},
            {"role": "user", "content": user}
        ]);
        call_responses(service, api_key, input, "points", &schema, 8000)?
    } else if service == "gemini" {
        call_gemini(api_key, Some(system_prompt()), json!([{"text": user}]), &schema, 8000)?
    } else {
        // On a policy decline, the API retries on a suitable model itself.
        let req = json!({
            "model": MODEL,
            "max_tokens": 8000,
            "system": system_prompt(),
            "output_config": {"effort": "low", "format": {"type": "json_schema", "schema": schema}},
            "fallbacks": "default",
            "messages": [{"role": "user", "content": user}]
        });
        call_json(api_key, req)?
    };
    let Some(parsed) = parsed else {
        return Ok(vec![]);
    };
    Ok(serde_json::from_value(parsed["points"].clone()).unwrap_or_default())
}

/// One Messages API call with a JSON-schema answer. None when Claude
/// declined (refusal stop reason).
fn call_json(api_key: &str, req: serde_json::Value) -> Result<Option<serde_json::Value>> {
    let resp = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .post(API_URL)
        .set("x-api-key", api_key.trim())
        .set("anthropic-version", API_VERSION)
        .set("anthropic-beta", FALLBACK_BETA)
        .set("content-type", "application/json")
        .send_json(req);
    let v: serde_json::Value = match resp {
        Ok(r) => r.into_json()?,
        Err(ureq::Error::Status(code, r)) => {
            let e: serde_json::Value = r.into_json().unwrap_or_default();
            bail!(
                "API {code} : {}",
                e["error"]["message"].as_str().unwrap_or("erreur")
            );
        }
        Err(e) => return Err(e.into()),
    };
    match v["stop_reason"].as_str() {
        Some("refusal") => return Ok(None),
        Some("max_tokens") => bail!("réponse coupée (max_tokens)"),
        _ => {}
    }
    let text = v["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect::<String>();
    Ok(Some(
        serde_json::from_str(&text).context("réponse illisible")?,
    ))
}

/// One Responses API call (xAI and OpenAI share its shape). None when the
/// model refused. `input` is the `input` array.
fn call_responses(
    service: &str,
    api_key: &str,
    input: serde_json::Value,
    schema_name: &str,
    schema: &serde_json::Value,
    max: u64,
) -> Result<Option<serde_json::Value>> {
    let gpt = service == "chatgpt";
    let mut req = json!({
        "model": model_for(service),
        "max_output_tokens": max,
        "input": input,
        "text": {"format": {"type": "json_schema", "name": schema_name, "schema": schema, "strict": true}},
    });
    if gpt {
        req["reasoning"] = json!({"effort": "low"});
    }
    let auth = format!("Bearer {}", api_key.trim());
    let resp = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .post(if gpt { GPT_URL } else { GROK_URL })
        .set("Authorization", &auth)
        .set("content-type", "application/json")
        .send_json(req);
    let v: serde_json::Value = match resp {
        Ok(r) => r.into_json()?,
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            bail!("{}", http_error(service, code, &body));
        }
        Err(e) => return Err(e.into()),
    };
    let Some(text) = responses_text(&v, name_of(service))? else {
        return Ok(None);
    };
    parse_answer(&text)
}

/// The JSON in a model's text (some wrap it in a ``` fence).
fn parse_answer(text: &str) -> Result<Option<serde_json::Value>> {
    let text = text.trim();
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .unwrap_or(text);
    let text = text.trim().strip_suffix("```").unwrap_or(text).trim();
    Ok(Some(
        serde_json::from_str(text).context("réponse illisible")?,
    ))
}

/// One Gemini `generateContent` call. None when Gemini blocked it.
/// `parts` are the user turn's parts (text, inline pictures).
fn call_gemini(
    api_key: &str,
    system: Option<&str>,
    parts: serde_json::Value,
    schema: &serde_json::Value,
    max: u64,
) -> Result<Option<serde_json::Value>> {
    let mut req = json!({
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": {
            "maxOutputTokens": max,
            "responseMimeType": "application/json",
            "responseJsonSchema": schema,
        },
    });
    if let Some(s) = system {
        req["systemInstruction"] = json!({"parts": [{"text": s}]});
    }
    let resp = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .post(&format!("{GEMINI_URL}/{MODEL_GEMINI}:generateContent"))
        .set("x-goog-api-key", api_key.trim())
        .set("content-type", "application/json")
        .send_json(req);
    let v: serde_json::Value = match resp {
        Ok(r) => r.into_json()?,
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            bail!("{}", http_error("gemini", code, &body));
        }
        Err(e) => return Err(e.into()),
    };
    let Some(text) = gemini_text(&v)? else {
        return Ok(None);
    };
    parse_answer(&text)
}

/// Gemini's text. None when the prompt or the answer was blocked.
fn gemini_text(v: &serde_json::Value) -> Result<Option<String>> {
    if v["promptFeedback"]["blockReason"].is_string() {
        return Ok(None);
    }
    let c = &v["candidates"][0];
    let text: String = c["content"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["thought"] != true)
        .filter_map(|p| p["text"].as_str())
        .collect();
    let text = text.trim().to_string();
    match c["finishReason"].as_str() {
        Some("SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "SPII" | "RECITATION") if text.is_empty() => return Ok(None),
        Some("MAX_TOKENS") => bail!("Gemini n'a pas terminé sa réponse"),
        _ => {}
    }
    if text.is_empty() {
        bail!("Gemini n'a rien répondu");
    }
    Ok(Some(text))
}

/// The assistant's text (Responses API). None when the answer is a refusal.
fn responses_text(v: &serde_json::Value, name: &str) -> Result<Option<String>> {
    if v.get("id")
        .and_then(|i| i.as_str())
        .unwrap_or("")
        .is_empty()
        && let Some(msg) = v["error"]["message"].as_str().filter(|s| !s.is_empty())
    {
        bail!("{name} : {msg}");
    }
    let mut text = String::new();
    let mut refusal = false;
    for item in v["output"].as_array().into_iter().flatten() {
        if item["type"] != "message" {
            continue;
        }
        for c in item["content"].as_array().into_iter().flatten() {
            match c["type"].as_str() {
                Some("output_text" | "text") => {
                    if let Some(t) = c["text"].as_str() {
                        text.push_str(t);
                    }
                }
                Some("refusal") => refusal = true,
                _ => {}
            }
        }
    }
    if refusal {
        return Ok(None);
    }
    let text = text.trim().to_string();
    let status = v["status"].as_str().unwrap_or("");
    if status == "failed" || (status == "incomplete" && text.is_empty()) {
        bail!("{name} n'a pas terminé sa réponse");
    }
    if text.is_empty() {
        bail!("{name} n'a rien répondu");
    }
    Ok(Some(text))
}

fn http_error(service: &str, code: u16, body: &str) -> String {
    let name = name_of(service);
    let company = match service {
        "grok" => "xAI",
        "chatgpt" => "OpenAI",
        "gemini" => "Google",
        _ => "Anthropic",
    };
    let low = body.to_lowercase();
    match code {
        401 | 403 => format!("{company} refuse la clé {name} (Réglages)"),
        400 if service == "gemini" && low.contains("api key") => format!("{company} refuse la clé {name} (Réglages)"),
        429 if low.contains("quota") || low.contains("billing") => format!("plus de crédit sur le compte de l'API {name}"),
        429 => format!("trop de demandes à {name} pour l'instant"),
        402 => format!("plus de crédit sur le compte de l'API {name}"),
        400 if low.contains("credit") => format!("plus de crédit sur le compte de l'API {name}"),
        _ => format!("{name} : erreur {code}"),
    }
}

/// Words to find a photo again: what it shows, any readable text, the place.
/// `language` is "fr" or "en". The PNG is shrunk first if large.
/// `service` is one of [`SERVICES`].
pub fn describe_image(
    service: &str,
    api_key: &str,
    png: &[u8],
    note_title: &str,
    language: &str,
) -> Result<Vec<String>> {
    use base64::Engine;
    let img = image::load_from_memory(png)?;
    let img = if img.width().max(img.height()) > 1568 {
        img.resize(1568, 1568, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)?;
    let data = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
    let schema = json!({
        "type": "object",
        "properties": {"mots": {"type": "array", "items": {"type": "string"}}},
        "required": ["mots"],
        "additionalProperties": false
    });
    let lang = if language == "en" {
        "English"
    } else {
        "Canadian French"
    };
    let prompt = format!(
        "This picture is in a personal note titled \"{}\". Give 3 to 8 short search words (in {lang}, \
         lowercase, one or two words each, no '#') someone would type to find it again: what it shows, \
         the kind of picture (screenshot, receipt, photo…), the place or app, key readable text. \
         Never include passwords, codes or personal numbers.",
        note_title.replace('"', "'")
    );
    let parsed = if service == "gemini" {
        let parts = json!([
            {"inlineData": {"mimeType": "image/png", "data": data}},
            {"text": prompt}
        ]);
        call_gemini(api_key, None, parts, &schema, 2000)?
    } else if service == "grok" || service == "chatgpt" {
        let input = json!([{
            "role": "user",
            "content": [
                {"type": "input_image", "image_url": format!("data:image/png;base64,{data}")},
                {"type": "input_text", "text": prompt}
            ]
        }]);
        call_responses(service, api_key, input, "mots", &schema, 2000)?
    } else {
        let req = json!({
            "model": MODEL,
            "max_tokens": 2000,
            "output_config": {"effort": "low", "format": {"type": "json_schema", "schema": schema}},
            "fallbacks": "default",
            "messages": [{"role": "user", "content": [
                {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": data}},
                {"type": "text", "text": prompt}
            ]}]
        });
        call_json(api_key, req)?
    };
    let Some(parsed) = parsed else {
        return Ok(vec![]);
    };
    Ok(serde_json::from_value(parsed["mots"].clone()).unwrap_or_default())
}

/// Today's date for the prompt, with the weekday (so "vendredi" resolves).
pub fn today_label() -> String {
    let d = chrono::Local::now().date_naive();
    format!(
        "{} ({})",
        d.format("%Y-%m-%d"),
        DAYS_EN[d.weekday().num_days_from_monday() as usize]
    )
}

/// Re-analyses a note if it changed since its last analysis. Returns true
/// when new points were stored.
pub fn refresh_note(store: &Store, service: &str, api_key: &str, note: &Note) -> Result<bool> {
    let fp = crate::secrets::fingerprint(&format!("{}\n{}", note.title, note.body));
    if store.points_fingerprint(&note.id)?.as_deref() == Some(fp.as_str()) {
        return Ok(false);
    }
    if crate::analysis::word_count(&note.body) < 3 {
        store.set_points(&note.id, &fp, &[])?;
        return Ok(true);
    }
    let points = ask(service, api_key, note, &today_label())?;
    store.set_points(&note.id, &fp, &points)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn dates_in_text() {
        let today = d(2026, 12, 11); // a Friday
        assert_eq!(due_in_text("Appeler Marie demain 17h", today).as_deref(), Some("2026-12-12T17:00"));
        assert_eq!(due_in_text("payer le loyer lundi", today).as_deref(), Some("2026-12-14"));
        assert_eq!(due_in_text("rapport pour le 15 décembre", today).as_deref(), Some("2026-12-15"));
        assert_eq!(due_in_text("dentiste 3 janv à 9h30", today).as_deref(), Some("2027-01-03T09:30"));
        assert_eq!(due_in_text("renouveler 2027-02-01", today).as_deref(), Some("2027-02-01"));
        assert_eq!(due_in_text("party 24/12", today).as_deref(), Some("2026-12-24"));
        assert_eq!(due_in_text("meeting friday 3pm", today).as_deref(), Some("2026-12-11T15:00"));
        assert_eq!(due_in_text("acheter du lait", today), None);
        assert_eq!(due_in_text("j'ai 15 ans", today), None);
    }

    #[test]
    fn overdue() {
        let noon = d(2026, 12, 2).and_hms_opt(12, 0, 0).unwrap();
        assert!(!is_overdue("2026-12-02", noon));
        assert!(is_overdue("2026-12-02T11:00", noon));
        assert!(is_overdue("2026-12-01", noon));
        assert!(!is_overdue("", noon));
    }

    #[test]
    fn service_and_key() {
        assert_eq!(service_of(None, Some("xai-abcdefghijklmnopqrst")), "grok");
        assert_eq!(service_of(None, Some("sk-ant-abcdefghijklmnopqrst")), "claude");
        assert_eq!(service_of(Some("claude"), Some("xai-abcdefghijklmnopqrst")), "claude");
        assert_eq!(service_of(Some("grok"), None), "grok");
        assert!(key_ok("grok", "xai-abcdefghijklmnopqrst"));
        assert!(!key_ok("grok", "sk-ant-abcdefghijklmnopqrst"));
        assert!(key_ok("claude", "sk-ant-abcdefghijklmnopqrst"));
        assert!(!key_ok("claude", "xai-abcdefghijklmnopqrst"));
        assert_eq!(model_for("grok"), MODEL_GROK);
        assert_eq!(model_for("claude"), MODEL);
        // ChatGPT and Gemini, by key or by choice.
        assert_eq!(service_of(None, Some("sk-proj-abcdefghijklmnop")), "chatgpt");
        assert_eq!(service_of(None, Some("AIzaSyabcdefghijklmnop")), "gemini");
        assert_eq!(service_of(Some("gemini"), None), "gemini");
        assert_eq!(service_of(Some("autre"), None), "claude");
        assert!(key_ok("chatgpt", "sk-proj-abcdefghijklmnop"));
        assert!(!key_ok("chatgpt", "sk-ant-abcdefghijklmnop"));
        assert!(key_ok("gemini", "AIzaSyabcdefghijklmnop"));
        assert!(!key_ok("gemini", "sk-abcdefghijklmnopqrst"));
        assert_eq!(model_for("chatgpt"), MODEL_GPT);
        assert_eq!(model_for("gemini"), MODEL_GEMINI);
    }

    #[test]
    fn gemini_answer() {
        let ok = serde_json::json!({"candidates": [{"content": {"parts": [{"text": "{\"points\":[]}"}]}, "finishReason": "STOP"}]});
        assert_eq!(gemini_text(&ok).unwrap().as_deref(), Some("{\"points\":[]}"));
        let blocked = serde_json::json!({"promptFeedback": {"blockReason": "SAFETY"}});
        assert_eq!(gemini_text(&blocked).unwrap(), None);
        let cut = serde_json::json!({"candidates": [{"content": {"parts": [{"text": "{"}]}, "finishReason": "MAX_TOKENS"}]});
        assert!(gemini_text(&cut).is_err());
        assert_eq!(parse_answer("```json\n{\"a\":1}\n```").unwrap(), Some(serde_json::json!({"a": 1})));
    }

    #[test]
    fn grok_answer() {
        let ok = serde_json::json!({
            "id": "resp_1",
            "status": "completed",
            "output": [{"type": "message", "content": [{"type": "output_text", "text": "{\"points\":[]}"}]}]
        });
        assert_eq!(responses_text(&ok, "Grok").unwrap().as_deref(), Some("{\"points\":[]}"));
        let refused = serde_json::json!({
            "id": "resp_2",
            "status": "completed",
            "output": [{"type": "message", "content": [{"type": "refusal", "refusal": "no"}]}]
        });
        assert_eq!(responses_text(&refused, "Grok").unwrap(), None);
        let failed = serde_json::json!({"id": "resp_3", "status": "failed", "output": []});
        assert!(responses_text(&failed, "Grok").is_err());
    }
}
