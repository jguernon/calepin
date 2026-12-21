//! Sync between devices with a code: no account, no password, no server.
//!
//! The notes live on the devices. A "vault" is a random 120-bit secret shown
//! as a code like `K7QM-9X2P-…` (6 groups of 4, Crockford base32). From it
//! every device derives an id and an AES-256-GCM key.
//!
//! Each device running Calepin:
//! - serves what changed on it (`GET /v1/<vault id>/changes?since=<rev>`),
//!   every record encrypted with the vault key;
//! - announces itself on the local network (UDP broadcast) with a beacon
//!   derived from the vault id, and listens for the others;
//! - pulls from every peer it knows: the ones it heard on the network, plus
//!   addresses typed by hand (another network: a Tailscale name, an IP);
//! - then pushes its own changes to that peer (`POST /v1/<vault id>/push`),
//!   so a peer that can't reach it back (a phone asleep, behind a NAT) still
//!   gets them. That is what makes a « Calepin serveur » work: a headless
//!   device always on (`calepin serveur`), that the others reach over the
//!   Internet (Tailscale) to leave and pick up their changes.
//!
//! Each device keeps, per peer, the last revision it pulled. Conflicts
//! resolve by last write wins on `modified`.

use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{ImageInfo, Note, Store};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const SECRET_LEN: usize = 15;
/// UDP port of the beacons.
pub const BEACON_PORT: u16 = 47900;
/// First TCP port tried by a device's server (then the next ones).
pub const SERVE_PORT: u16 = 47910;
/// Records per page, and the size a page stops growing at.
const PAGE: usize = 200;
const PAGE_BYTES: usize = 8 << 20;

/// The keys derived from a code.
#[derive(Clone)]
pub struct Vault {
    pub secret: [u8; SECRET_LEN],
}

fn sha(parts: &[&[u8]]) -> [u8; 32] {
    let mut c = ring::digest::Context::new(&ring::digest::SHA256);
    for p in parts {
        c.update(p);
    }
    c.finish().as_ref().try_into().expect("32 bytes")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Vault {
    pub fn generate() -> Self {
        let mut secret = [0u8; SECRET_LEN];
        SystemRandom::new().fill(&mut secret).expect("random");
        Vault { secret }
    }

    /// The code to type on another device.
    pub fn code(&self) -> String {
        let mut bits: u128 = 0;
        for b in self.secret {
            bits = (bits << 8) | b as u128;
        }
        let chars: Vec<u8> = (0..24).rev().map(|i| ALPHABET[((bits >> (i * 5)) & 31) as usize]).collect();
        chars.chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-")
    }

    /// Parses a typed code; tolerant of case, spaces, O/0 and I/L/1 (and of
    /// an old `@relay` suffix, ignored).
    pub fn parse(code: &str) -> Result<Self> {
        let secret_part = code.trim().split('@').next().unwrap_or("");
        let mut bits: u128 = 0;
        let mut n = 0;
        for c in secret_part.chars() {
            let c = match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            };
            if c == '-' || c.is_whitespace() {
                continue;
            }
            let v = ALPHABET.iter().position(|a| *a as char == c).with_context(|| format!("caractère invalide « {c} »"))?;
            bits = (bits << 5) | v as u128;
            n += 1;
        }
        if n != 24 {
            bail!("le code doit avoir 24 caractères (il en a {n})");
        }
        let mut secret = [0u8; SECRET_LEN];
        for (i, b) in secret.iter_mut().enumerate() {
            *b = (bits >> (8 * (SECRET_LEN - 1 - i))) as u8;
        }
        Ok(Vault { secret })
    }

    /// The id in URLs (a hash: the secret never travels).
    pub fn vault_id(&self) -> String {
        hex(&sha(&[b"calepin/vault/v1", &self.secret])[..16])
    }

    /// What the beacons carry: another hash, so a listener on the network
    /// can't even ask for the encrypted records.
    fn beacon_id(&self) -> String {
        hex(&sha(&[b"calepin/beacon/v1", &self.secret])[..12])
    }

    fn key(&self) -> LessSafeKey {
        let k = sha(&[b"calepin/key/v1", &self.secret]);
        LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &k).expect("key"))
    }

    pub fn seal(&self, plain: &[u8]) -> Result<String> {
        let mut nonce = [0u8; 12];
        SystemRandom::new().fill(&mut nonce).map_err(|_| anyhow::anyhow!("random"))?;
        let mut buf = plain.to_vec();
        self.key()
            .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut buf)
            .map_err(|_| anyhow::anyhow!("encrypt"))?;
        let mut out = nonce.to_vec();
        out.extend(buf);
        Ok(B64.encode(out))
    }

    pub fn open(&self, blob: &str) -> Result<Vec<u8>> {
        let raw = B64.decode(blob)?;
        if raw.len() < 12 + 16 {
            bail!("short blob");
        }
        let (nonce, ct) = raw.split_at(12);
        let mut buf = ct.to_vec();
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| anyhow::anyhow!("nonce"))?;
        let plain = self.key().open_in_place(nonce, Aad::empty(), &mut buf).map_err(|_| anyhow::anyhow!("mauvais code"))?;
        Ok(plain.to_vec())
    }
}

/// One record on the wire: this device's revision and the sealed payload.
#[derive(Serialize, Deserialize, Debug, Clone)]
struct Record {
    rev: i64,
    blob: String,
}

/// What is inside a record's blob.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind")]
enum Payload {
    #[serde(rename = "note")]
    Note { note: Note },
    #[serde(rename = "image")]
    Image {
        info: ImageInfo,
        /// The original PNG, base64 (absent for a deleted image).
        #[serde(default)]
        png: String,
    },
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SyncReport {
    pub peers: usize,
    pub reached: usize,
    pub applied: usize,
}

const META_CODE: &str = "sync_code";
const META_PEERS: &str = "sync_peers";

/// The vault this device syncs with, if any.
pub fn current(store: &Store) -> Option<Vault> {
    store.meta(META_CODE).filter(|c| !c.is_empty()).and_then(|c| Vault::parse(&c).ok())
}

/// Joins (or creates) a vault: peers will pull everything from the start.
pub fn join(store: &Store, v: &Vault) -> Result<()> {
    store.set_meta(META_CODE, &v.code())
}

pub fn leave(store: &Store) -> Result<()> {
    store.set_meta(META_CODE, "")
}

/// This device's id (random, made once).
pub fn device_id(store: &Store) -> String {
    if let Some(d) = store.meta("device_id").filter(|d| !d.is_empty()) {
        return d;
    }
    let d = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
    let _ = store.set_meta("device_id", &d);
    d
}

/// Addresses typed by hand (`host` or `host:port`), for devices on another
/// network (Tailscale, a VPN, an IP).
pub fn manual_peers(store: &Store) -> Vec<String> {
    store.meta(META_PEERS).unwrap_or_default().split([',', ' ', '\n']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

pub fn set_manual_peers(store: &Store, peers: &[String]) -> Result<()> {
    store.set_meta(META_PEERS, &peers.join(","))
}

// ------------------------------------------------------------------ serving

/// The records written here after `since`, sealed, one page.
fn changes(store: &Store, v: &Vault, since: i64) -> Result<(Vec<Record>, bool)> {
    let (notes, images) = store.changes_since(since, PAGE)?;
    // Merge both lists by revision.
    let mut all: Vec<(i64, Payload)> = notes.into_iter().map(|(r, n)| (r, Payload::Note { note: n })).collect();
    for (r, i) in images {
        let png = if i.deleted {
            String::new()
        } else {
            std::fs::read(store.image_original_path(&i.id)).map(|b| B64.encode(b)).unwrap_or_default()
        };
        all.push((r, Payload::Image { info: i, png }));
    }
    all.sort_by_key(|(r, _)| *r);
    let full = all.len() >= PAGE;
    let mut out = Vec::new();
    let mut bytes = 0;
    for (rev, p) in all.into_iter().take(PAGE) {
        let blob = v.seal(&serde_json::to_vec(&p)?)?;
        bytes += blob.len();
        out.push(Record { rev, blob });
        if bytes > PAGE_BYTES {
            return Ok((out, true));
        }
    }
    Ok((out, full))
}

fn respond(req: tiny_http::Request, code: u16, body: serde_json::Value) {
    let h = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).expect("header");
    let _ = req.respond(tiny_http::Response::from_string(body.to_string()).with_status_code(code).with_header(h));
}

/// Seal only the result page. Credentials and note text stay out of this response.
fn assistant_blob(store: &Store, vault: &Vault, since: i64) -> Result<String> {
    let (cursor, items) = store.assistant_page(since)?;
    let page = json!({"kind":"assistant", "device":device_id(store), "since":since, "cursor":cursor, "items":items});
    vault.seal(&serde_json::to_vec(&page)?)
}

/// Serves this device's changes; returns the port it got.
fn serve(dir: PathBuf) -> Option<u16> {
    let (server, port) = (SERVE_PORT..SERVE_PORT + 10).find_map(|p| tiny_http::Server::http(("0.0.0.0", p)).ok().map(|s| (s, p)))?;
    std::thread::spawn(move || {
        let Ok(store) = Store::open(&dir) else { return };
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            let (path, query) = url.split_once('?').unwrap_or((&url, ""));
            if path == "/v1/jumeler" {
                answer_pairing(&store, req);
                continue;
            }
            let Some(v) = current(&store) else {
                respond(req, 404, json!({"error": "no vault"}));
                continue;
            };
            let base = format!("/v1/{}/", v.vault_id());
            match path.strip_prefix(&base) {
                Some("hello") => respond(req, 200, json!({"device": device_id(&store), "push": true, "assistant": true, "shares": crate::share_sync::snapshot(&store, &v).ok()})),
                Some("assistant") => {
                    let since = query.strip_prefix("since=").and_then(|s| s.parse().ok()).unwrap_or(0);
                    match assistant_blob(&store, &v, since) {
                        Ok(blob) => respond(req, 200, json!({"blob": blob})),
                        Err(_) => respond(req, 500, json!({"error": "assistant"})),
                    }
                }
                Some("shares") => {
                    let mut req = req;
                    let body = std::io::Read::take(req.as_reader(), PAGE_BYTES as u64);
                    let result = serde_json::from_reader::<_, serde_json::Value>(body).ok()
                        .and_then(|r| crate::share_sync::merge(&store, &v, r["blob"].as_str()?).ok());
                    respond(req, if result.is_some() { 200 } else { 400 }, json!({}));
                }
                Some("push") => {
                    let mut req = req;
                    let mut body = Vec::new();
                    if std::io::Read::read_to_end(&mut std::io::Read::take(req.as_reader(), PAGE_BYTES as u64 * 2), &mut body).is_err() {
                        respond(req, 400, json!({"error": "body"}));
                        continue;
                    }
                    let recs: Vec<Record> = serde_json::from_slice::<serde_json::Value>(&body)
                        .ok()
                        .and_then(|v| serde_json::from_value(v["records"].clone()).ok())
                        .unwrap_or_default();
                    match apply_records(&store, &v, &recs) {
                        Ok(n) => {
                            if n > 0 {
                                PUSHED_IN.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
                            }
                            respond(req, 200, json!({"applied": n}))
                        }
                        Err(e) => respond(req, 500, json!({"error": e.to_string()})),
                    }
                }
                Some("changes") => {
                    let since = query.split('&').find_map(|kv| kv.strip_prefix("since=")).and_then(|s| s.parse().ok()).unwrap_or(0);
                    match changes(&store, &v, since) {
                        Ok((records, more)) => respond(req, 200, json!({"device": device_id(&store), "records": records, "more": more})),
                        Err(e) => respond(req, 500, json!({"error": e.to_string()})),
                    }
                }
                _ => respond(req, 404, json!({"error": "not found"})),
            }
        }
    });
    Some(port)
}

/// Changes other devices pushed here (the app reloads when it grows).
static PUSHED_IN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Opens and merges records; returns how many changed something here.
fn apply_records(store: &Store, v: &Vault, recs: &[Record]) -> Result<usize> {
    let mut applied = 0;
    for r in recs {
        let Ok(plain) = v.open(&r.blob) else { continue };
        match serde_json::from_slice::<Payload>(&plain) {
            Ok(Payload::Note { note }) if store.merge_note(&note)? => applied += 1,
            Ok(Payload::Image { info, png }) if apply_image(store, &info, &png)? => applied += 1,
            _ => {}
        }
    }
    Ok(applied)
}

// ------------------------------------------------------------------ pairing
//
// As in Jasette: the server shows a 6-digit code (10 minutes, one device,
// 5 tries); a client types the server's address and that code, and gets the
// vault's code back. Accepted only over Tailscale (WireGuard: encrypted and
// authenticated) or from this machine, never in the clear on a LAN.

const PAIR_MINUTES: i64 = 10;
const PAIR_TRIES: i64 = 5;

/// A pairing code, shown on the server: « 219 229 », valid until `until` (ms).
#[derive(Debug, Clone, PartialEq)]
pub struct Pairing {
    pub code: String,
    pub until: i64,
}

impl Pairing {
    /// « 219 229 »
    pub fn shown(&self) -> String {
        format!("{} {}", &self.code[..3], &self.code[3..])
    }
}

/// Starts a pairing on the server (replaces any previous one). Makes the
/// vault first if there is none.
pub fn start_pairing(store: &Store) -> Result<Pairing> {
    if current(store).is_none() {
        join(store, &Vault::generate())?;
    }
    let mut b = [0u8; 4];
    SystemRandom::new().fill(&mut b).map_err(|_| anyhow::anyhow!("random"))?;
    let code = format!("{:06}", u32::from_be_bytes(b) % 1_000_000);
    let until = chrono::Utc::now().timestamp_millis() + PAIR_MINUTES * 60_000;
    store.set_meta("pair_code", &code)?;
    store.set_meta("pair_until", &until.to_string())?;
    store.set_meta("pair_tries", "0")?;
    Ok(Pairing { code, until })
}

/// The pairing in progress, if still valid.
pub fn pairing(store: &Store) -> Option<Pairing> {
    let code = store.meta("pair_code").filter(|c| c.len() == 6)?;
    let until: i64 = store.meta("pair_until")?.parse().ok()?;
    (until > chrono::Utc::now().timestamp_millis()).then_some(Pairing { code, until })
}

fn end_pairing(store: &Store) {
    let _ = store.set_meta("pair_code", "");
}

/// Tailscale (100.64.0.0/10, fd7a:115c:a1e0::/48) or this machine.
fn pairing_allowed(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(a) => a.is_loopback() || (a.octets()[0] == 100 && (a.octets()[1] & 0xC0) == 64),
        std::net::IpAddr::V6(a) => {
            a.is_loopback() || a.to_ipv4_mapped().is_some_and(|m| pairing_allowed(m.into())) || a.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0]
        }
    }
}

fn answer_pairing(store: &Store, mut req: tiny_http::Request) {
    if !req.remote_addr().is_some_and(|a| pairing_allowed(a.ip())) {
        return respond(req, 403, json!({"erreur": "tailscale", "texte": "jumelage seulement par Tailscale"}));
    }
    let mut body = Vec::new();
    let _ = std::io::Read::read_to_end(&mut std::io::Read::take(req.as_reader(), 4096), &mut body);
    let asked: String = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v["code"].as_str().map(|c| c.chars().filter(char::is_ascii_digit).collect()))
        .unwrap_or_default();
    let (Some(p), Some(v)) = (pairing(store), current(store)) else {
        std::thread::sleep(Duration::from_secs(1));
        return respond(req, 403, json!({"erreur": "code", "texte": "code de jumelage invalide ou expiré"}));
    };
    if asked != p.code {
        let tries = store.meta("pair_tries").and_then(|t| t.parse::<i64>().ok()).unwrap_or(0) + 1;
        let _ = store.set_meta("pair_tries", &tries.to_string());
        if tries >= PAIR_TRIES {
            end_pairing(store);
        }
        std::thread::sleep(Duration::from_secs(1));
        return respond(req, 403, json!({"erreur": "code", "texte": "code de jumelage invalide ou expiré"}));
    }
    end_pairing(store);
    respond(req, 200, json!({"coffre": v.code(), "appareil": device_id(store)}))
}

/// Client side: pairs with the server at `addr` using its 6-digit code,
/// then syncs through it.
pub fn pair_with(store: &Store, addr: &str, code: &str) -> Result<()> {
    let digits: String = code.chars().filter(char::is_ascii_digit).collect();
    let resp = agent().post(&format!("{}/v1/jumeler", url_of(addr))).send_json(json!({"code": digits}));
    let v: serde_json::Value = match resp {
        Ok(r) => r.into_json()?,
        Err(ureq::Error::Status(_, r)) => {
            let v: serde_json::Value = r.into_json().unwrap_or_default();
            bail!("{}", v["texte"].as_str().unwrap_or("refusé"));
        }
        Err(e) => bail!("serveur injoignable : {e}"),
    };
    let vault = Vault::parse(v["coffre"].as_str().unwrap_or(""))?;
    join(store, &vault)?;
    set_manual_peers(store, &[addr.trim().to_string()])
}

// ------------------------------------------------------------------ pulling

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(4)).timeout(Duration::from_secs(60)).build()
}

fn url_of(addr: &str) -> String {
    let a = addr.trim().trim_end_matches('/');
    let a = a.strip_prefix("http://").unwrap_or(a);
    let has_port = a.rsplit_once(':').is_some_and(|(h, p)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && !h.ends_with(']'));
    if has_port { format!("http://{a}") } else { format!("http://{a}:{SERVE_PORT}") }
}

/// Pulls everything new from one peer. Returns the number of changes applied.
fn pull_from(store: &Store, v: &Vault, addr: &str, me: &str) -> Result<usize> {
    let base = format!("{}/v1/{}", url_of(addr), v.vault_id());
    let a = agent();
    let hello: serde_json::Value = a.get(&format!("{base}/hello")).call()?.into_json()?;
    let device = hello["device"].as_str().unwrap_or("").to_string();
    if device.is_empty() || device == me {
        return Ok(0);
    }
    let cursor_key = format!("sync_cursor:{device}");
    let mut since: i64 = store.meta(&cursor_key).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut applied = 0;
    loop {
        let resp: serde_json::Value = a.get(&format!("{base}/changes")).query("since", &since.to_string()).call()?.into_json()?;
        let recs: Vec<Record> = serde_json::from_value(resp["records"].clone()).unwrap_or_default();
        for r in &recs {
            since = since.max(r.rev);
        }
        applied += apply_records(store, v, &recs)?;
        store.set_meta(&cursor_key, &since.to_string())?;
        if recs.is_empty() || resp["more"] != true {
            break;
        }
    }
    // Then leave it what changed here since the last push.
    if hello["push"] == true {
        push_to(store, v, &base, &device)?;
    }
    // Also exchange capabilities when neither peer has edited a note.
    if let Some(blob) = hello["shares"].as_str()
        && let Ok(Some(reply)) = crate::share_sync::merge(store, v, blob)
        && hello["push"] == true
    {
        let _ = a.post(&format!("{base}/shares")).send_json(json!({"blob":reply}));
    }
    // iOS only contacts its configured server, not LAN peers. Cache a matching
    // analysis there without making a cloud request or changing note revisions.
    if hello["assistant"] == true && crate::server_mode::is_server(store) {
        let _ = relay_assistant(store, v, &a, &base, &device);
    }
    Ok(applied)
}

#[derive(Deserialize)]
struct AssistantPage {
    kind: String,
    device: String,
    since: i64,
    cursor: i64,
    items: Vec<AssistantItem>,
}

#[derive(Deserialize)]
struct AssistantItem {
    id: String,
    fingerprint: String,
    updated: i64,
    points: Vec<crate::remember::Point>,
}

fn relay_assistant(store: &Store, vault: &Vault, agent: &ureq::Agent, base: &str, device: &str) -> Result<()> {
    let key = format!("ai_cursor:{}:{device}", vault.vault_id());
    let since = store.meta(&key).and_then(|s| s.parse().ok()).unwrap_or(0);
    let response: serde_json::Value = agent.get(&format!("{base}/assistant?since={since}")).call()?.into_json()?;
    let plain = vault.open(response["blob"].as_str().context("missing assistant page")?)?;
    let page: AssistantPage = serde_json::from_slice(&plain)?;
    anyhow::ensure!(page.kind == "assistant" && page.device == device && page.since == since && page.cursor >= since);
    if page.cursor == since { return Ok(()) }
    for item in page.items {
        anyhow::ensure!(item.updated > since && item.updated <= page.cursor);
        let Some(note) = store.note(&item.id)? else { continue };
        if note.deleted || item.fingerprint != crate::secrets::fingerprint(&format!("{}\n{}", note.title, note.body)) {
            continue;
        }
        // Keep a local analysis if one already exists. Never echo it back.
        if store.points_fingerprint(&item.id)?.as_deref() != Some(&item.fingerprint) {
            store.set_points(&item.id, &item.fingerprint, &item.points)?;
        }
    }
    store.set_meta(&key, &page.cursor.to_string())
}

/// Pushes this device's changes to a peer, page by page.
fn push_to(store: &Store, v: &Vault, base: &str, device: &str) -> Result<()> {
    let key = format!("sync_pushed:{device}");
    let mut since: i64 = store.meta(&key).and_then(|s| s.parse().ok()).unwrap_or(0);
    let a = agent();
    loop {
        let (recs, more) = changes(store, v, since)?;
        let Some(last) = recs.last().map(|r| r.rev) else { break };
        a.post(&format!("{base}/push")).send_json(json!({"device": device_id(store), "records": recs}))?;
        since = last;
        store.set_meta(&key, &since.to_string())?;
        if !more {
            break;
        }
    }
    Ok(())
}

fn apply_image(store: &Store, info: &ImageInfo, png: &str) -> Result<bool> {
    if store.image(&info.id)?.is_some_and(|l| l.modified >= info.modified) {
        return Ok(false);
    }
    if !png.is_empty() {
        std::fs::write(store.image_original_path(&info.id), B64.decode(png)?)?;
        let rendered = crate::scribble::render(&std::fs::read(store.image_original_path(&info.id))?, &info.strokes)?;
        std::fs::write(store.image_path(&info.id), rendered)?;
    }
    store.put_image(info)?;
    Ok(true)
}

/// One round over the given peers plus the hand-typed ones.
pub fn sync_round(store: &Store, found: &[String]) -> Result<SyncReport> {
    let v = current(store).context("pas de synchro configurée")?;
    let me = device_id(store);
    let mut addrs: Vec<String> = found.to_vec();
    for m in manual_peers(store) {
        if !addrs.contains(&m) {
            addrs.push(m);
        }
    }
    let mut rep = SyncReport { peers: addrs.len(), ..Default::default() };
    for a in &addrs {
        if let Ok(n) = pull_from(store, &v, a, &me) {
            rep.reached += 1;
            rep.applied += n;
        }
    }
    Ok(rep)
}

// ------------------------------------------------------------------ the node

#[derive(Default)]
struct NodeState {
    /// device id → (address, last heard)
    peers: HashMap<String, (String, Instant)>,
    kick: bool,
    status: String,
    applied_total: usize,
    port: u16,
}

/// The running sync of the app: server, beacons, pulls.
#[derive(Clone)]
pub struct Node(Arc<Mutex<NodeState>>);

#[derive(Serialize, Deserialize)]
struct Beacon {
    c: String,
    b: String,
    d: String,
    p: u16,
    /// Something changed here: pull now.
    #[serde(default)]
    ch: bool,
}

fn send_beacon(sock: &UdpSocket, store: &Store, port: u16, changed: bool) {
    let Some(v) = current(store) else { return };
    let b = Beacon { c: "calepin1".into(), b: v.beacon_id(), d: device_id(store), p: port, ch: changed };
    let msg = serde_json::to_vec(&b).unwrap_or_default();
    let _ = sock.send_to(&msg, ("255.255.255.255", BEACON_PORT));
}

impl Node {
    /// Starts serving, announcing and pulling (in background threads).
    pub fn start(dir: PathBuf) -> Node {
        let node = Node(Arc::new(Mutex::new(NodeState { kick: true, ..Default::default() })));
        let port = serve(dir.clone()).unwrap_or(0);
        node.0.lock().unwrap().port = port;

        // Listen for the others' beacons.
        if let Ok(sock) = UdpSocket::bind(("0.0.0.0", BEACON_PORT)) {
            let n = node.clone();
            let dir = dir.clone();
            std::thread::spawn(move || {
                let Ok(store) = Store::open(&dir) else { return };
                let mut buf = [0u8; 1024];
                while let Ok((len, from)) = sock.recv_from(&mut buf) {
                    let Ok(b) = serde_json::from_slice::<Beacon>(&buf[..len]) else { continue };
                    let Some(v) = current(&store) else { continue };
                    if b.c != "calepin1" || b.b != v.beacon_id() || b.d == device_id(&store) {
                        continue;
                    }
                    let addr = SocketAddr::new(from.ip(), b.p).to_string();
                    let mut st = n.0.lock().unwrap();
                    let new = !st.peers.contains_key(&b.d);
                    st.peers.insert(b.d, (addr, Instant::now()));
                    if new || b.ch {
                        st.kick = true;
                    }
                }
            });
        }

        // Announce, and pull every 20 s or when asked.
        let n = node.clone();
        std::thread::spawn(move || {
            let Ok(store) = Store::open(&dir) else { return };
            let sock = UdpSocket::bind(("0.0.0.0", 0)).ok();
            if let Some(s) = &sock {
                let _ = s.set_broadcast(true);
            }
            let mut last_beacon = Instant::now() - Duration::from_secs(60);
            let mut last_pull = Instant::now() - Duration::from_secs(60);
            loop {
                std::thread::sleep(Duration::from_millis(500));
                if current(&store).is_none() {
                    n.0.lock().unwrap().status.clear();
                    continue;
                }
                if last_beacon.elapsed() > Duration::from_secs(10)
                    && let Some(s) = &sock
                {
                    send_beacon(s, &store, port, false);
                    last_beacon = Instant::now();
                }
                let (kick, found) = {
                    let mut st = n.0.lock().unwrap();
                    st.peers.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(60));
                    (std::mem::take(&mut st.kick), st.peers.values().map(|(a, _)| a.clone()).collect::<Vec<_>>())
                };
                if !kick && last_pull.elapsed() < Duration::from_secs(20) {
                    continue;
                }
                last_pull = Instant::now();
                let status = match sync_round(&store, &found) {
                    Ok(r) => {
                        let mut st = n.0.lock().unwrap();
                        st.applied_total += r.applied;
                        if r.peers == 0 {
                            "searching".to_string()
                        } else {
                            format!("ok {} {} {}", r.reached, r.peers, chrono::Local::now().format("%H:%M"))
                        }
                    }
                    Err(e) => format!("err {e}"),
                };
                n.0.lock().unwrap().status = status;
            }
        });
        node
    }

    /// Something changed here: tell the others right away.
    pub fn changed(&self, store: &Store) {
        let port = self.0.lock().unwrap().port;
        if let Ok(s) = UdpSocket::bind(("0.0.0.0", 0)) {
            let _ = s.set_broadcast(true);
            send_beacon(&s, store, port, true);
        }
    }

    pub fn sync_now(&self) {
        self.0.lock().unwrap().kick = true;
    }

    /// "searching", "ok <reached> <peers> <HH:MM>", "err <message>" or "".
    pub fn status(&self) -> String {
        self.0.lock().unwrap().status.clone()
    }

    /// Devices heard on the network right now.
    pub fn nearby(&self) -> usize {
        self.0.lock().unwrap().peers.len()
    }

    /// Changes received since start, pulled or pushed here (the UI
    /// reloads when it grows).
    pub fn applied_total(&self) -> usize {
        self.0.lock().unwrap().applied_total + PUSHED_IN.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn port(&self) -> u16 {
        self.0.lock().unwrap().port
    }
}

// ------------------------------------------------------------------ export

#[derive(Serialize, Deserialize)]
struct Export {
    calepin_export: u32,
    notes: Vec<Note>,
    images: Vec<ImageInfo>,
}

/// Writes every note (trash included) and picture to a .zip.
pub fn export(store: &Store, path: &std::path::Path) -> Result<usize> {
    use std::io::Write;
    let mut notes = store.notes()?;
    notes.extend(store.trash()?);
    let images = store.all_images()?;
    let f = std::fs::File::create(path)?;
    let mut z = zip::ZipWriter::new(f);
    let opt: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for i in &images {
        if let Ok(b) = std::fs::read(store.image_original_path(&i.id)) {
            z.start_file(format!("images/{}.png", i.id), opt)?;
            z.write_all(&b)?;
        }
    }
    let n = notes.len();
    z.start_file("calepin-export.json", opt)?;
    z.write_all(&serde_json::to_vec_pretty(&Export { calepin_export: 1, notes, images })?)?;
    z.finish()?;
    Ok(n)
}

/// Reads a Calepin export (from `import`): newer wins, nothing duplicated.
pub fn import_export(store: &Store, json: &[u8], image: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<(usize, usize)> {
    let e: Export = serde_json::from_slice(json)?;
    let (mut applied, mut skipped) = (0, 0);
    for n in &e.notes {
        if store.merge_note(n)? { applied += 1 } else { skipped += 1 }
    }
    for i in &e.images {
        let png = image(&i.id).map(|b| B64.encode(b)).unwrap_or_default();
        apply_image(store, i, &png)?;
    }
    Ok((applied, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assistant_page_contains_only_current_results_inside_the_vault() -> Result<()> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(uuid::Uuid::new_v4().to_string());
        let s = Store::open(&dir)?;
        let v = Vault::generate();
        let mut n = Note::new("Private title", "Private body", "");
        s.save_note(&mut n)?;
        let fp = crate::secrets::fingerprint("Private title\nPrivate body");
        s.set_meta("ia_api_key", "private-key")?;
        s.set_points(&n.id, &fp, &[crate::remember::Point { text:"Appeler".into(), due:String::new(), kind:"suivi".into() }])?;
        let blob = assistant_blob(&s, &v, 0)?;
        assert!(Vault::generate().open(&blob).is_err());
        let clear = v.open(&blob)?;
        let page: serde_json::Value = serde_json::from_slice(&clear)?;
        assert_eq!(page["items"][0]["points"][0]["texte"], "Appeler");
        assert!(!String::from_utf8(clear)?.to_lowercase().contains("private"));
        let cursor = page["cursor"].as_i64().unwrap();
        assert!(s.assistant_page(cursor)?.1.is_empty());
        n.body.push('!');
        s.save_note(&mut n)?;
        assert!(s.assistant_page(0)?.1.is_empty());
        s.set_points(&n.id, &crate::secrets::fingerprint("Private title\nPrivate body!"), &[])?;
        assert_eq!(s.assistant_page(cursor)?.1.len(), 1);
        s.delete_note(&n.id)?;
        assert!(s.assistant_page(0)?.1.is_empty());
        Ok(())
    }

    #[test]
    fn code_roundtrip_and_crypto() {
        let v = Vault::generate();
        let code = v.code();
        let w = Vault::parse(&code.to_lowercase().replace('0', "o")).unwrap();
        assert_eq!(w.secret, v.secret);
        assert_eq!(Vault::parse(&format!("{code}@old.relay")).unwrap().secret, v.secret);
        assert_eq!(w.vault_id(), v.vault_id());
        let blob = v.seal(b"allo").unwrap();
        assert_eq!(w.open(&blob).unwrap(), b"allo");
        assert!(Vault::generate().open(&blob).is_err());
        assert!(Vault::parse("ABC").is_err());
        assert_eq!(url_of("laptop.ts.net"), "http://laptop.ts.net:47910");
        assert_eq!(url_of("10.0.0.2:47911"), "http://10.0.0.2:47911");
    }

    #[test]
    fn two_devices_pull_each_other() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(uuid::Uuid::new_v4().to_string());
        let (da, db) = (root.join("a"), root.join("b"));
        let (a, b) = (Store::open(&da).unwrap(), Store::open(&db).unwrap());
        let v = Vault::generate();
        join(&a, &v).unwrap();
        join(&b, &v).unwrap();
        let mut n = Note::new("Bonjour", "de A #test", "");
        a.save_note(&mut n).unwrap();
        let pa = serve(da.clone()).unwrap();
        let pb = serve(db.clone()).unwrap();
        let r = sync_round(&b, &[format!("127.0.0.1:{pa}")]).unwrap();
        assert_eq!(r.applied, 1);
        assert_eq!(b.note(&n.id).unwrap().unwrap().body, "de A #test");
        let mut m = b.note(&n.id).unwrap().unwrap();
        m.body = "modifiée sur B".into();
        b.save_note(&mut m).unwrap();
        let r = sync_round(&a, &[format!("127.0.0.1:{pb}")]).unwrap();
        assert_eq!(r.applied, 1);
        assert_eq!(a.note(&n.id).unwrap().unwrap().body, "modifiée sur B");
        // Nothing new: nothing applied, no echo.
        assert_eq!(sync_round(&b, &[format!("127.0.0.1:{pa}")]).unwrap().applied, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pairing_with_a_six_digit_code() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(uuid::Uuid::new_v4().to_string());
        let (ds, dc) = (root.join("serveur"), root.join("client"));
        let (srv, cli) = (Store::open(&ds).unwrap(), Store::open(&dc).unwrap());
        let p = start_pairing(&srv).unwrap();
        let at = format!("127.0.0.1:{}", serve(ds.clone()).unwrap());
        // A wrong code: refused, and the right one still works after.
        assert!(pair_with(&cli, &at, "000000").is_err() || p.code == "000000");
        pair_with(&cli, &at, &p.shown()).unwrap();
        assert_eq!(current(&cli).unwrap().code(), current(&srv).unwrap().code());
        assert_eq!(manual_peers(&cli), vec![at.clone()]);
        // One device per code.
        assert!(pair_with(&cli, &at, &p.code).is_err());
        assert!(!pairing_allowed("192.168.4.20".parse().unwrap()));
        assert!(pairing_allowed("100.100.1.2".parse().unwrap()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn relay_only_caches_current_suggestions_without_editing_notes() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(uuid::Uuid::new_v4().to_string());
        let pc = Store::open(&root.join("pc"))?;
        let server = Store::open(&root.join("server"))?;
        let v = Vault::generate();
        join(&pc, &v)?;
        join(&server, &v)?;
        let mut n = Note::new("Essai", "Appeler la clinique", "");
        pc.save_note(&mut n)?;
        server.merge_note(&n)?;
        let rev = server.meta("rev");
        let fp = crate::secrets::fingerprint("Essai\nAppeler la clinique");
        pc.set_points(&n.id, &fp, &[crate::remember::Point { text: "Appeler".into(), due: String::new(), kind: "suivi".into() }])?;
        let port = serve(root.join("pc")).unwrap();
        let base = format!("http://127.0.0.1:{port}/v1/{}", v.vault_id());
        let device = device_id(&pc);
        relay_assistant(&server, &v, &agent(), &base, &device)?;
        assert_eq!(server.points_of(&n.id)?[0].text, "Appeler");
        let cursor = server.assistant_page(0)?.0;
        relay_assistant(&server, &v, &agent(), &base, &device)?;
        assert!(server.assistant_page(cursor)?.1.is_empty());
        assert_eq!(server.meta("rev"), rev);
        n.body.push('!');
        server.save_note(&mut n)?;
        assert!(server.assistant_page(0)?.1.is_empty());
        Ok(())
    }

    #[test]
    fn server_relays_between_devices_that_cant_reach_each_other() {
        // A phone and a laptop that never see each other, and a server both reach.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(uuid::Uuid::new_v4().to_string());
        let (ds, dp, dl) = (root.join("serveur"), root.join("tel"), root.join("portable"));
        let (srv, tel, lap) = (Store::open(&ds).unwrap(), Store::open(&dp).unwrap(), Store::open(&dl).unwrap());
        let v = Vault::generate();
        for s in [&srv, &tel, &lap] {
            join(s, &v).unwrap();
        }
        let ps = serve(ds.clone()).unwrap();
        let at = format!("127.0.0.1:{ps}");
        let mut n = Note::new("Du téléphone", "écrite dans le métro", "");
        tel.save_note(&mut n).unwrap();
        // The phone syncs with the server: its note is pushed there.
        sync_round(&tel, &[at.clone()]).unwrap();
        assert!(srv.note(&n.id).unwrap().is_some());
        // The laptop, later, gets it from the server.
        assert_eq!(sync_round(&lap, &[at.clone()]).unwrap().applied, 1);
        assert_eq!(lap.note(&n.id).unwrap().unwrap().body, "écrite dans le métro");
        // Backfill an existing phone share without changing any note revision.
        let invite = "a".repeat(43);
        let owner = crate::share_sync::Link { key:"b".repeat(43), invite:invite.clone(),
            source:n.id.clone(), name:"Test".into(), title:n.title.clone() };
        let guest = crate::share_sync::Link { key:invite.clone(), source:String::new(), ..owner.clone() };
        lap.save_share(&guest, true).unwrap();
        let claimed = crate::share_sync::Link { key:"c".repeat(43), ..guest.clone() };
        lap.save_share(&claimed, true).unwrap();
        assert_eq!(lap.shared_links().unwrap(), vec![serde_json::to_string(&claimed).unwrap()]);
        tel.save_share(&owner, true).unwrap();
        tel.set_meta("share_name", "Émile").unwrap();
        let blob = crate::share_sync::snapshot(&tel,&v).unwrap();
        assert!(!blob.contains(&owner.key));
        assert!(crate::share_sync::merge(&srv,&Vault::generate(),&blob).is_err());
        for dev in [&lap,&tel,&lap] { sync_round(dev, &[at.clone()]).unwrap(); }
        lap.save_share(&guest, true).unwrap();
        assert_eq!(lap.shared_links().unwrap(), tel.shared_links().unwrap());
        assert_eq!(lap.share_profile().unwrap(), (1, "Émile".into()));
        lap.save_share_name("Alice").unwrap();
        lap.forget_share(&invite).unwrap();
        for dev in [&lap,&tel,&lap] { sync_round(dev, &[at.clone()]).unwrap(); }
        crate::share_sync::merge(&srv,&v,&blob).unwrap();
        for dev in [&tel,&srv,&lap] {
            assert!(dev.shared_links().unwrap().is_empty());
            assert_eq!(dev.share_profile().unwrap().1, "Alice");
        }
        // And an edit on the laptop comes back to the phone the same way.
        let mut m = lap.note(&n.id).unwrap().unwrap();
        m.body = "corrigée sur le portable".into();
        lap.save_note(&mut m).unwrap();
        sync_round(&lap, &[at.clone()]).unwrap();
        sync_round(&tel, &[at]).unwrap();
        assert_eq!(tel.note(&n.id).unwrap().unwrap().body, "corrigée sur le portable");
        let _ = std::fs::remove_dir_all(root);
    }
}
