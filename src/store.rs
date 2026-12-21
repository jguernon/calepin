//! Local storage: one SQLite database (WAL, shared by the app, the MCP server
//! and the sync thread) plus a folder of pasted images.
//!
//! Default location: `$XDG_DATA_HOME/calepin` (`~/.local/share/calepin`),
//! overridable with `CALEPIN_DATA`.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The user's answers about password-looking values of a note
/// (fingerprints from [`crate::secrets::fingerprint`]).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SecretMarks {
    /// Confirmed passwords: hidden until clicked.
    #[serde(default)]
    pub yes: Vec<String>,
    /// "Not a password": never asked again.
    #[serde(default)]
    pub no: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    /// Folder path, "/"-separated ("" = no folder).
    #[serde(default)]
    pub folder: String,
    pub created: i64,
    pub modified: i64,
    #[serde(default)]
    pub deleted: bool,
    /// Emptied from the trash: a tombstone (no text) so other devices
    /// drop it from their trash too.
    #[serde(default)]
    pub purged: bool,
    #[serde(default)]
    pub pinned: bool,
    /// Where an imported note came from ("sn:<uuid>", "keep:<file>"…), so a
    /// second import updates instead of duplicating.
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub secrets: SecretMarks,
    #[serde(default)]
    pub archive: String,
}

impl Note {
    // Keep this order in sync with Modeles.kt and Modeles.swift. Strings
    // compare by unsigned UTF-8 bytes, independent of the device locale.
    fn wins_over(&self, other: &Self) -> bool {
        let key = |n: &Self| (n.modified, n.purged, n.deleted, n.created);
        key(self).cmp(&key(other))
            .then_with(|| self.title.cmp(&other.title))
            .then_with(|| self.body.cmp(&other.body))
            .then_with(|| self.folder.cmp(&other.folder))
            .then_with(|| self.pinned.cmp(&other.pinned))
            .then_with(|| self.source.cmp(&other.source))
            .then_with(|| self.archive.cmp(&other.archive))
            .then_with(|| self.secrets.yes.cmp(&other.secrets.yes))
            .then_with(|| self.secrets.no.cmp(&other.secrets.no))
            .is_gt()
    }

    pub fn new(title: &str, body: &str, folder: &str) -> Self {
        let t = now_ms();
        Note {
            id: new_id(),
            title: title.into(),
            body: body.into(),
            folder: folder.into(),
            created: t,
            modified: t,
            ..Default::default()
        }
    }

    pub fn display_title(&self) -> String {
        crate::analysis::display_title(&self.title, &self.body)
    }
}

/// A pen stroke drawn over a pasted image, in image pixel coordinates.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stroke {
    /// RGBA.
    pub color: u32,
    pub width: f32,
    /// Highlighter strokes are translucent.
    #[serde(default)]
    pub highlighter: bool,
    pub points: Vec<(f32, f32)>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ImageInfo {
    pub id: String,
    pub note_id: String,
    pub created: i64,
    pub modified: i64,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub strokes: Vec<Stroke>,
    /// Words attached to the photo, to find it again.
    #[serde(default)]
    pub words: Vec<String>,
}

pub struct Store {
    conn: Connection,
    dir: PathBuf,
}

pub fn default_dir() -> PathBuf {
    if let Ok(d) = std::env::var("CALEPIN_DATA")
        && !d.is_empty()
    {
        return PathBuf::from(d);
    }
    if let Some(d) = crate::snap::data_dir() {
        return d;
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("calepin")
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS notes(
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  folder TEXT NOT NULL DEFAULT '',
  created INTEGER NOT NULL,
  modified INTEGER NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0,
  pinned INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL DEFAULT '',
  secrets TEXT NOT NULL DEFAULT '{}',
  archive TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS notes_modified ON notes(modified);
CREATE INDEX IF NOT EXISTS notes_source ON notes(source);
CREATE TABLE IF NOT EXISTS images(
  id TEXT PRIMARY KEY,
  note_id TEXT NOT NULL,
  created INTEGER NOT NULL,
  modified INTEGER NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0,
  strokes TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS images_note ON images(note_id);
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS ai_points(
  note_id TEXT PRIMARY KEY,
  fingerprint TEXT NOT NULL,
  points TEXT NOT NULL,
  updated INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS ai_updated ON ai_points(updated);
CREATE TABLE IF NOT EXISTS point_marks(key TEXT PRIMARY KEY, state TEXT NOT NULL);
";

fn row_note(r: &rusqlite::Row) -> rusqlite::Result<Note> {
    row_note_at(r, 0)
}

fn row_note_at(r: &rusqlite::Row, o: usize) -> rusqlite::Result<Note> {
    let secrets: String = r.get(o + 9)?;
    Ok(Note {
        id: r.get(o)?,
        title: r.get(o + 1)?,
        body: r.get(o + 2)?,
        folder: r.get(o + 3)?,
        created: r.get(o + 4)?,
        modified: r.get(o + 5)?,
        deleted: r.get::<_, i64>(o + 6)? != 0,
        purged: r.get::<_, i64>(o + 6)? == 2,
        pinned: r.get::<_, i64>(o + 7)? != 0,
        source: r.get(o + 8)?,
        secrets: serde_json::from_str(&secrets).unwrap_or_default(),
        archive: r.get(o + 10)?,
    })
}

fn row_image(r: &rusqlite::Row) -> rusqlite::Result<ImageInfo> {
    row_image_at(r, 0)
}

fn row_image_at(r: &rusqlite::Row, o: usize) -> rusqlite::Result<ImageInfo> {
    let strokes: String = r.get(o + 5)?;
    let words: String = r.get(o + 6)?;
    Ok(ImageInfo {
        id: r.get(o)?,
        note_id: r.get(o + 1)?,
        created: r.get(o + 2)?,
        modified: r.get(o + 3)?,
        deleted: r.get::<_, i64>(o + 4)? != 0,
        strokes: serde_json::from_str(&strokes).unwrap_or_default(),
        words: serde_json::from_str(&words).unwrap_or_default(),
    })
}

const NOTE_COLS: &str = "id,title,body,folder,created,modified,deleted,pinned,source,secrets,archive";
const IMAGE_COLS: &str = "id,note_id,created,modified,deleted,strokes,words";

impl Store {
    pub fn open_default() -> Result<Self> {
        Self::open(&default_dir())
    }

    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir.join("images")).with_context(|| format!("creating {}", dir.display()))?;
        let conn = Connection::open(dir.join("calepin.db"))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(SCHEMA)?;
        // Added after the first release; fails harmlessly once present.
        let _ = conn.execute("ALTER TABLE images ADD COLUMN words TEXT NOT NULL DEFAULT '[]'", []);
        // Local write order, for peers pulling what changed here (sync).
        let _ = conn.execute("ALTER TABLE notes ADD COLUMN rev INTEGER NOT NULL DEFAULT 0", []);
        let _ = conn.execute("ALTER TABLE images ADD COLUMN rev INTEGER NOT NULL DEFAULT 0", []);
        if !conn.column_exists(None, "notes", "archive")? {
            conn.execute("ALTER TABLE notes ADD COLUMN archive TEXT NOT NULL DEFAULT ''", [])?;
        }
        Ok(Store { conn, dir: dir.to_path_buf() })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Changes whenever another connection (MCP server, sync) commits.
    pub fn data_version(&self) -> i64 {
        self.conn.query_row("PRAGMA data_version", [], |r| r.get(0)).unwrap_or(0)
    }

    // ---- meta

    pub fn meta(&self, key: &str) -> Option<String> {
        self.conn.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // Link secrets are local capabilities. Never export or synchronize them as notes.
    // Store one per row so an invitation opened in another process cannot overwrite
    // a newer list (or erase the owner's key).
    pub fn shared_links(&self) -> Result<Vec<String>> {
        let mut q = self.conn.prepare("SELECT value FROM meta WHERE key GLOB 'share_link:*' ORDER BY rowid DESC")?;
        Ok(q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // Read both values in one snapshot. Legacy names precede explicit edits.
    pub fn share_profile(&self) -> Result<(i64, String)> {
        let (named, name): (Option<String>, String) = self.conn.query_row(
            "SELECT (SELECT value FROM meta WHERE key='share_named'),
                coalesce((SELECT value FROM meta WHERE key='share_name'),'')", [],
            |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok((named.and_then(|s| s.parse().ok()).unwrap_or(i64::from(!name.is_empty())), name))
    }

    pub fn merge_share_profile(&self, named: i64, name: &str) -> Result<()> {
        let (stamp, old) = self.share_profile()?;
        if (stamp, old.as_str()) >= (named, name) { return Ok(()); }
        let tx = self.conn.unchecked_transaction()?;
        let (stamp, old) = self.share_profile()?;
        if (stamp, old.as_str()) < (named, name) {
            self.set_meta("share_name", name)?;
            self.set_meta("share_named", &named.to_string())?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn save_share_name(&self, name: &str) -> Result<()> {
        if self.share_profile()?.1 != name { self.merge_share_profile(now_ms(), name)?; }
        Ok(())
    }

    pub fn revoked_shares(&self) -> Result<std::collections::HashSet<String>> {
        let mut q = self.conn.prepare("SELECT value FROM meta WHERE key GLOB 'share_revoked:*'")?;
        Ok(q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_share(&self, link: &crate::share_sync::Link, refresh: bool) -> Result<()> {
        // A stale window or network reply must never demote the owner or undo a revocation.
        self.conn.execute(
            "INSERT INTO meta(key,value) SELECT ?1,?2 WHERE NOT EXISTS (SELECT 1 FROM meta WHERE key=?3)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value
             WHERE (json_extract(meta.value,'$.key')=?4 AND ?5)
                OR (json_extract(meta.value,'$.key')=?6 AND ?4<>?6)
                OR (json_extract(meta.value,'$.source')='' AND json_extract(excluded.value,'$.source')<>'')",
            params![format!("share_link:{}",link.invite),serde_json::to_string(link)?,
                format!("share_revoked:{}",link.invite),link.key,refresh,link.invite])?;
        Ok(())
    }

    pub fn forget_share(&self, invite: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        self.set_meta(&format!("share_revoked:{invite}"), invite)?;
        self.conn.execute("DELETE FROM meta WHERE key IN (?1,?2)",
            params![format!("share_draft:{invite}"), format!("seat:{invite}")])?;
        self.conn.execute("DELETE FROM meta WHERE key=?1", [format!("share_link:{invite}")])?;
        tx.commit()?;
        Ok(())
    }

    // ---- notes

    /// All live notes, most recently modified first.
    pub fn notes(&self) -> Result<Vec<Note>> {
        let mut st = self.conn.prepare(&format!("SELECT {NOTE_COLS} FROM notes WHERE deleted=0 ORDER BY modified DESC"))?;
        let v = st.query_map([], row_note)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn active_notes(&self) -> Result<Vec<Note>> {
        let now = now_ms();
        let mut notes = self.notes()?;
        notes.retain(|n| !n.archived(now));
        Ok(notes)
    }

    pub fn note(&self, id: &str) -> Result<Option<Note>> {
        Ok(self
            .conn
            .query_row(&format!("SELECT {NOTE_COLS} FROM notes WHERE id=?1"), [id], row_note)
            .optional()?)
    }

    pub fn note_by_source(&self, source: &str) -> Result<Option<Note>> {
        Ok(self
            .conn
            .query_row(&format!("SELECT {NOTE_COLS} FROM notes WHERE source=?1 AND source<>''"), [source], row_note)
            .optional()?)
    }

    /// Writes a note as is (timestamps untouched): imports and sync.
    pub fn put_note(&self, n: &Note) -> Result<()> {
        let tx = self.begin_write()?;
        self.write_note(n)?;
        Ok(tx.commit()?)
    }

    fn begin_write(&self) -> Result<Transaction<'_>> {
        Ok(Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?)
    }

    // Caller holds the write transaction, including revision allocation.
    fn write_note(&self, n: &Note) -> Result<()> {
        let rev = self.next_rev()?;
        self.conn.execute(
            "INSERT INTO notes(id,title,body,folder,created,modified,deleted,pinned,source,secrets,archive)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(id) DO UPDATE SET title=excluded.title, body=excluded.body, folder=excluded.folder,
               created=excluded.created, modified=excluded.modified, deleted=excluded.deleted,
               pinned=excluded.pinned, source=excluded.source, secrets=excluded.secrets, archive=excluded.archive",
            params![
                n.id,
                n.title,
                n.body,
                n.folder,
                n.created,
                n.modified,
                if n.purged { 2 } else { n.deleted as i64 },
                n.pinned as i64,
                n.source,
                serde_json::to_string(&n.secrets)?, n.archive
            ],
        )?;
        self.conn.execute("UPDATE notes SET rev=?1 WHERE id=?2", params![rev, n.id])?;
        Ok(())
    }

    /// A new local revision number (strictly increasing on this device).
    fn next_rev(&self) -> Result<i64> {
        let r: i64 = self.meta("rev").and_then(|s| s.parse().ok()).unwrap_or(0) + 1;
        self.set_meta("rev", &r.to_string())?;
        Ok(r)
    }

    /// Both lists must see the same snapshot, since they share one sync cursor.
    pub fn changes_since(&self, since: i64, limit: usize) -> Result<(Vec<(i64, Note)>, Vec<(i64, ImageInfo)>)> {
        let tx = self.conn.unchecked_transaction()?;
        let notes = self.notes_rev_since(since, limit)?;
        let images = self.images_rev_since(since, limit)?;
        tx.commit()?;
        Ok((notes, images))
    }

    /// Notes written here after revision `since` (sync), oldest first.
    pub fn notes_rev_since(&self, since: i64, limit: usize) -> Result<Vec<(i64, Note)>> {
        let mut st = self.conn.prepare(&format!("SELECT rev,{NOTE_COLS} FROM notes WHERE rev>?1 ORDER BY rev LIMIT ?2"))?;
        let v = st
            .query_map(params![since, limit as i64], |r| {
                let rev: i64 = r.get(0)?;
                // row_note reads from column 0: shift by one via a sub-row.
                Ok((rev, row_note_at(r, 1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Images written here after revision `since` (sync), oldest first.
    pub fn images_rev_since(&self, since: i64, limit: usize) -> Result<Vec<(i64, ImageInfo)>> {
        let mut st = self.conn.prepare(&format!("SELECT rev,{IMAGE_COLS} FROM images WHERE rev>?1 ORDER BY rev LIMIT ?2"))?;
        let v = st
            .query_map(params![since, limit as i64], |r| Ok((r.get(0)?, row_image_at(r, 1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Saves a local edit: bumps `modified`.
    pub fn save_note(&self, n: &mut Note) -> Result<()> {
        let previous = n.modified;
        n.modified = now_ms().max(previous.checked_add(1).context("timestamp overflow")?);
        let previous_archive = n.archive.clone();
        n.update_archive(now_ms());
        if let Err(e) = self.put_note(n) {
            n.archive = previous_archive;
            n.modified = previous;
            return Err(e);
        }
        Ok(())
    }

    /// Preserve a concurrent edit or deletion. A fresh id keeps the draft
    /// accessible without restoring a tombstone or sharing an import source.
    pub fn save_editor(&self, base: &Note, title: String, body: String) -> Result<Note> {
        let tx = self.begin_write()?;
        let mut note = match self.note(&base.id)? {
            Some(n) if !n.deleted && ((n.title == base.title && n.body == base.body)
                || (n.title == title && n.body == body)) => n,
            _ => {
                let mut copy = Note::new("", "", &base.folder);
                copy.secrets = base.secrets.clone();
                copy
            }
        };
        note.title = title;
        note.body = body;
        note.modified = now_ms().max(note.modified.checked_add(1).context("timestamp overflow")?);
        note.update_archive(now_ms());
        self.write_note(&note)?;
        tx.commit()?;
        Ok(note)
    }

    /// Change only the rule, preserving concurrent edits to the note.
    pub fn set_archive(&self, note: &mut Note, rule: String) -> Result<()> {
        let tx = self.begin_write()?;
        let mut latest = self.note(&note.id)?.context("missing note")?;
        anyhow::ensure!(!latest.deleted && latest == *note, "note changed");
        latest.archive = rule;
        latest.update_archive(now_ms());
        latest.modified = now_ms().max(latest.modified.checked_add(1).context("timestamp overflow")?);
        self.write_note(&latest)?;
        tx.commit()?;
        *note = latest;
        Ok(())
    }

    /// Never truncate the original unless every new section was saved.
    pub fn split_note(&self, original: &Note, remaining: String, sections: &[Note]) -> Result<()> {
        anyhow::ensure!(!sections.is_empty(), "empty split");
        let tx = self.begin_write()?;
        anyhow::ensure!(self.note(&original.id)?.as_ref() == Some(original), "note changed");
        for section in sections {
            anyhow::ensure!(self.note(&section.id)?.is_none(), "duplicate section");
            self.write_note(section)?;
        }
        let mut updated = original.clone();
        updated.body = remaining;
        updated.modified = now_ms().max(original.modified.checked_add(1).context("timestamp overflow")?);
        updated.update_archive(now_ms());
        self.write_note(&updated)?;
        Ok(tx.commit()?)
    }

    pub fn merge_note(&self, n: &Note) -> Result<bool> {
        let tx = self.begin_write()?;
        if let Some(local) = self.note(&n.id)? && !n.wins_over(&local) {
            return Ok(false);
        }
        self.write_note(n)?;
        tx.commit()?;
        Ok(true)
    }

    pub fn delete_note(&self, id: &str) -> Result<()> {
        if let Some(mut n) = self.note(id)? {
            n.deleted = true;
            self.save_note(&mut n)?;
        }
        Ok(())
    }

    /// Notes in the trash, most recently deleted first.
    pub fn trash(&self) -> Result<Vec<Note>> {
        let mut st = self.conn.prepare(&format!("SELECT {NOTE_COLS} FROM notes WHERE deleted=1 ORDER BY modified DESC"))?;
        let v = st.query_map([], row_note)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn restore_note(&self, id: &str) -> Result<()> {
        if let Some(mut n) = self.note(id)?
            && !n.purged
        {
            n.deleted = false;
            self.save_note(&mut n)?;
            for mut i in self.images_of_any(id)? {
                if i.deleted {
                    i.deleted = false;
                    i.modified = now_ms().max(i.modified + 1);
                    self.put_image(&i)?;
                }
            }
        }
        Ok(())
    }

    /// Where a note's own text size is kept, on this device only.
    pub fn text_size_key(id: &str) -> String {
        format!("taille:{id}")
    }

    /// « Non merci » to a total in this note, on this device only.
    pub fn no_total_key(id: &str) -> String {
        format!("total_non:{id}")
    }

    /// Deletes for good: the text and images go, a tombstone stays for sync.
    pub fn purge_note(&self, id: &str) -> Result<()> {
        if let Some(mut n) = self.note(id)? {
            n.deleted = true;
            n.purged = true;
            n.title.clear();
            n.body.clear();
            n.secrets = Default::default();
            self.save_note(&mut n)?;
            self.conn.execute("DELETE FROM meta WHERE key IN (?1, ?2)", [Self::text_size_key(id), Self::no_total_key(id)])?;
            for i in self.images_of_any(id)? {
                self.delete_image(&i.id)?;
                let _ = std::fs::remove_file(self.image_path(&i.id));
                let _ = std::fs::remove_file(self.image_original_path(&i.id));
            }
        }
        Ok(())
    }

    pub fn empty_trash(&self) -> Result<usize> {
        let ids: Vec<String> = self.trash()?.into_iter().map(|n| n.id).collect();
        for id in &ids {
            self.purge_note(id)?;
        }
        Ok(ids.len())
    }

    fn images_of_any(&self, note_id: &str) -> Result<Vec<ImageInfo>> {
        let mut st = self.conn.prepare(&format!("SELECT {IMAGE_COLS} FROM images WHERE note_id=?1"))?;
        let v = st.query_map([note_id], row_image)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn notes_modified_since(&self, since: i64) -> Result<Vec<Note>> {
        let mut st = self.conn.prepare(&format!("SELECT {NOTE_COLS} FROM notes WHERE modified>?1 ORDER BY modified"))?;
        let v = st.query_map([since], row_note)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Case-insensitive search in titles and bodies.
    pub fn search(&self, query: &str) -> Result<Vec<Note>> {
        let q = query.to_lowercase();
        Ok(self
            .active_notes()?
            .into_iter()
            .filter(|n| n.title.to_lowercase().contains(&q) || n.body.to_lowercase().contains(&q))
            .collect())
    }

    // ---- images

    pub fn image_path(&self, id: &str) -> PathBuf {
        self.dir.join("images").join(format!("{id}.png"))
    }

    /// The original, before any scribbles.
    pub fn image_original_path(&self, id: &str) -> PathBuf {
        self.dir.join("images").join(format!("{id}.orig.png"))
    }

    /// Stores a pasted image (any format, saved as PNG) for a note.
    pub fn add_image(&self, note_id: &str, bytes: &[u8]) -> Result<ImageInfo> {
        let img = image::load_from_memory(bytes).context("unreadable image")?;
        let id = new_id();
        img.save_with_format(self.image_original_path(&id), image::ImageFormat::Png)?;
        std::fs::copy(self.image_original_path(&id), self.image_path(&id))?;
        let t = now_ms();
        let info = ImageInfo { id, note_id: note_id.into(), created: t, modified: t, deleted: false, strokes: vec![], words: vec![] };
        self.put_image(&info)?;
        Ok(info)
    }

    pub fn put_image(&self, i: &ImageInfo) -> Result<()> {
        let tx = self.begin_write()?;
        let rev = self.next_rev()?;
        self.conn.execute(
            "INSERT INTO images(id,note_id,created,modified,deleted,strokes,words) VALUES(?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(id) DO UPDATE SET note_id=excluded.note_id, modified=excluded.modified,
               deleted=excluded.deleted, strokes=excluded.strokes, words=excluded.words",
            params![
                i.id,
                i.note_id,
                i.created,
                i.modified,
                i.deleted as i64,
                serde_json::to_string(&i.strokes)?,
                serde_json::to_string(&i.words)?
            ],
        )?;
        self.conn.execute("UPDATE images SET rev=?1 WHERE id=?2", params![rev, i.id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn image(&self, id: &str) -> Result<Option<ImageInfo>> {
        Ok(self
            .conn
            .query_row(&format!("SELECT {IMAGE_COLS} FROM images WHERE id=?1"), [id], row_image)
            .optional()?)
    }

    pub fn images_of(&self, note_id: &str) -> Result<Vec<ImageInfo>> {
        let mut st =
            self.conn.prepare(&format!("SELECT {IMAGE_COLS} FROM images WHERE note_id=?1 AND deleted=0 ORDER BY created"))?;
        let v = st.query_map([note_id], row_image)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// All live images, keyed by note: thumbnails in the timeline.
    pub fn all_images(&self) -> Result<Vec<ImageInfo>> {
        let mut st = self.conn.prepare(&format!("SELECT {IMAGE_COLS} FROM images WHERE deleted=0 ORDER BY created"))?;
        let v = st.query_map([], row_image)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn images_modified_since(&self, since: i64) -> Result<Vec<ImageInfo>> {
        let mut st = self.conn.prepare(&format!("SELECT {IMAGE_COLS} FROM images WHERE modified>?1 ORDER BY modified"))?;
        let v = st.query_map([since], row_image)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Saves the scribbles over an image and re-renders its PNG.
    pub fn save_strokes(&self, id: &str, strokes: Vec<Stroke>) -> Result<()> {
        let mut info = self.image(id)?.context("unknown image")?;
        let png = crate::scribble::render(&std::fs::read(self.image_original_path(id))?, &strokes)?;
        std::fs::write(self.image_path(id), png)?;
        info.strokes = strokes;
        info.modified = now_ms().max(info.modified + 1);
        self.put_image(&info)
    }

    /// Replaces the words attached to a photo (lowercase, no duplicates).
    pub fn set_image_words(&self, id: &str, words: &[String]) -> Result<()> {
        let mut info = self.image(id)?.context("unknown image")?;
        let mut w: Vec<String> = words.iter().map(|w| w.trim().trim_start_matches('#').to_lowercase()).filter(|w| !w.is_empty()).collect();
        w.dedup();
        info.words = w;
        info.modified = now_ms().max(info.modified + 1);
        self.put_image(&info)
    }

    pub fn delete_image(&self, id: &str) -> Result<()> {
        if let Some(mut i) = self.image(id)? {
            i.deleted = true;
            i.modified = now_ms().max(i.modified + 1);
            self.put_image(&i)?;
        }
        Ok(())
    }

    // ---- Claude's points (see crate::remember)

    pub fn points_of(&self, note_id: &str) -> Result<Vec<crate::remember::Point>> {
        let json: Option<String> =
            self.conn.query_row("SELECT points FROM ai_points WHERE note_id=?1", [note_id], |r| r.get(0)).optional()?;
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
    }

    /// Fingerprint of the note text the stored points were computed from.
    pub fn points_fingerprint(&self, note_id: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT fingerprint FROM ai_points WHERE note_id=?1", [note_id], |r| r.get(0)).optional()?)
    }

    /// A separate cursor for the assistant cache. The note itself is never
    /// rewritten when its analysis changes. Include ties from older databases.
    pub(crate) fn assistant_page(&self, since: i64) -> Result<(i64, Vec<serde_json::Value>)> {
        let mut st = self.conn.prepare(
            "SELECT a.updated, a.note_id, a.fingerprint, a.points, n.title, n.body
             FROM ai_points a JOIN notes n ON a.note_id=n.id
             WHERE a.updated>?1 AND n.deleted=0 ORDER BY a.updated"
        )?;
        let mut rows = st.query([since])?;
        let mut cursor = since;
        let mut count = 0;
        let mut items = Vec::new();
        while let Some(row) = rows.next()? {
            let updated = row.get::<_, i64>(0)?;
            if count >= 32 && updated != cursor { break; }
            cursor = updated;
            count += 1;
            let fp = row.get::<_, String>(2)?;
            let title = row.get::<_, String>(4)?;
            let body = row.get::<_, String>(5)?;
            if fp != crate::secrets::fingerprint(&format!("{title}\n{body}")) { continue; }
            let points: Vec<crate::remember::Point> = serde_json::from_str(&row.get::<_, String>(3)?)?;
            items.push(serde_json::json!({
                "id": row.get::<_, String>(1)?, "fingerprint": fp, "points": points, "updated": updated
            }));
        }
        Ok((cursor, items))
    }

    pub fn set_points(&self, note_id: &str, fingerprint: &str, points: &[crate::remember::Point]) -> Result<()> {
        self.conn.execute(
            "INSERT INTO ai_points(note_id,fingerprint,points,updated) VALUES(?1,?2,?3,MAX(?4,COALESCE((SELECT MAX(updated) FROM ai_points),0)+1))
             ON CONFLICT(note_id) DO UPDATE SET fingerprint=excluded.fingerprint, points=excluded.points, updated=excluded.updated",
            params![note_id, fingerprint, serde_json::to_string(points)?, now_ms()],
        )?;
        Ok(())
    }

    /// Done / later marks on points: key -> "fait" or "plus_tard:<ms>".
    pub fn point_marks(&self) -> Result<std::collections::HashMap<String, String>> {
        let mut st = self.conn.prepare("SELECT key, state FROM point_marks")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn set_point_mark(&self, key: &str, state: Option<&str>) -> Result<()> {
        match state {
            Some(s) => self.conn.execute(
                "INSERT INTO point_marks(key,state) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET state=excluded.state",
                params![key, s],
            )?,
            None => self.conn.execute("DELETE FROM point_marks WHERE key=?1", [key])?,
        };
        Ok(())
    }

    // ---- aggregates

    /// Every hashtag with how many notes use it, most used first.
    pub fn hashtag_counts(&self) -> Result<Vec<(String, usize)>> {
        let mut m: std::collections::HashMap<String, usize> = Default::default();
        for n in self.active_notes()? {
            for t in crate::analysis::hashtags(&format!("{}\n{}", n.title, n.body)) {
                *m.entry(t).or_default() += 1;
            }
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> Store {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(new_id());
        Store::open(&dir).unwrap()
    }

    #[test]
    fn archive_migrates_syncs_and_restores_without_losing_the_folder() -> Result<()> {
        let s = test_store();
        let mut n = Note::new("Tâches", "- [ ] Pain #maison", "Courses");
        s.save_note(&mut n)?;
        let dir = s.dir().to_owned();
        s.conn.execute("ALTER TABLE notes DROP COLUMN archive", [])?;
        drop(s);
        let s = Store::open(&dir)?;
        assert_eq!(s.note(&n.id)?, Some(n.clone()));
        s.set_archive(&mut n, "at:1".into())?;
        let peer = test_store();
        assert!(peer.merge_note(&s.note(&n.id)?.unwrap())?);
        assert!(peer.active_notes()?.is_empty());
        assert!(peer.hashtag_counts()?.is_empty());
        assert!(peer.trash()?.is_empty());
        assert_ne!(crate::mcp::tasks_note(&peer)?.id, n.id);
        peer.delete_note(&n.id)?;
        assert_eq!(peer.trash()?.len(), 1);
        peer.restore_note(&n.id)?;
        let restored = peer.note(&n.id)?.unwrap();
        assert!(!restored.deleted && !restored.archived(now_ms()));
        assert_eq!((restored.body, restored.folder), (n.body, n.folder));
        Ok(())
    }

    #[test]
    fn simultaneous_edits_converge_without_rewriting_identical_notes() -> Result<()> {
        let (a, b) = (test_store(), test_store());
        let mut left = Note::new("", "Ｚ", "");
        let mut right = left.clone();
        right.body = "😀".into();
        a.put_note(&left)?;
        b.put_note(&right)?;
        assert!(!b.merge_note(&left)?);
        assert!(a.merge_note(&right)?);
        assert_eq!(a.note(&left.id)?, b.note(&left.id)?);
        assert!(!a.merge_note(&right)?);
        assert_eq!(a.meta("rev").as_deref(), Some("2"));
        left.deleted = true;
        assert!(a.merge_note(&left)?);
        assert!(!a.merge_note(&right)?);
        Ok(())
    }

    #[test]
    fn failed_save_can_be_retried_without_consuming_a_revision() -> Result<()> {
        let s = test_store();
        let mut n = Note::new("", "before", "");
        s.put_note(&n)?;
        s.conn.execute_batch("CREATE TRIGGER fail BEFORE UPDATE ON notes BEGIN SELECT RAISE(ABORT, 'full'); END;")?;
        let modified = n.modified;
        assert!(s.save_note(&mut n).is_err());
        assert_eq!(n.modified, modified);
        assert!(s.save_editor(&n, "".into(), "after".into()).is_err());
        assert_eq!(s.note(&n.id)?, Some(n.clone()));
        assert_eq!(s.meta("rev").as_deref(), Some("1"));
        s.conn.execute_batch("DROP TRIGGER fail")?;
        let saved = s.save_editor(&n, "".into(), "after".into())?;
        assert_eq!(s.notes_rev_since(1, 10)?, vec![(2, saved)]);
        Ok(())
    }

    #[test]
    fn editor_preserves_concurrent_changes_and_deletions() -> Result<()> {
        let s = test_store();
        let base = Note::new("", "before", "");
        s.put_note(&base)?;
        let remote = s.save_editor(&base, "".into(), "remote".into())?;
        let draft = s.save_editor(&base, "".into(), "local".into())?;
        assert_ne!(draft.id, base.id);
        assert_eq!(s.note(&base.id)?, Some(remote.clone()));
        assert_eq!(s.note(&draft.id)?.unwrap().body, "local");
        s.delete_note(&base.id)?;
        let saved = s.save_editor(&remote, "".into(), "more".into())?;
        assert_ne!(saved.id, base.id);
        assert!(s.note(&base.id)?.unwrap().deleted);
        assert_eq!(s.note(&saved.id)?.unwrap().body, "more");
        Ok(())
    }

    #[test]
    fn split_is_atomic_and_rejects_a_stale_original() -> Result<()> {
        let s = test_store();
        let n = Note::new("", "one two three", "");
        s.put_note(&n)?;
        let parts = [Note::new("", "two", ""), Note::new("", "three", "")];
        s.conn.execute_batch("CREATE TRIGGER fail BEFORE INSERT ON notes WHEN NEW.body='three'
                              BEGIN SELECT RAISE(ABORT, 'full'); END;")?;
        assert!(s.split_note(&n, "one".into(), &parts).is_err());
        assert_eq!(s.notes()?, vec![n.clone()]);
        assert_eq!(s.meta("rev").as_deref(), Some("1"));
        s.conn.execute_batch("DROP TRIGGER fail")?;
        let changed = s.save_editor(&n, "updated".into(), n.body.clone())?;
        assert!(s.split_note(&n, "one".into(), &parts).is_err());
        assert_eq!(s.notes()?, vec![changed.clone()]);
        s.split_note(&changed, "one".into(), &parts)?;
        assert_eq!(s.notes()?.len(), 3);
        assert_eq!(s.note(&n.id)?.unwrap().body, "one");
        assert_eq!(s.meta("rev").as_deref(), Some("5"));
        Ok(())
    }

    #[test]
    fn independent_connections_allocate_distinct_revisions() -> Result<()> {
        let a = test_store();
        let b = Store::open(a.dir())?;
        let write = |store: &Store| -> Result<()> {
            for _ in 0..40 {
                store.put_note(&Note::new("", "", ""))?;
            }
            Ok(())
        };
        let writer = std::thread::spawn(move || write(&b));
        write(&a)?;
        writer.join().unwrap()?;
        let (notes, _) = a.changes_since(0, 100)?;
        assert_eq!(notes.into_iter().map(|(r, _)| r).collect::<Vec<_>>(), (1..=80).collect::<Vec<_>>());
        Ok(())
    }

    #[test]
    fn roundtrip_and_merge() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".cache/tests").join(new_id());
        let s = Store::open(&dir).unwrap();
        let mut n = Note::new("T", "corps #a", "Perso");
        s.save_note(&mut n).unwrap();
        assert_eq!(s.notes().unwrap().len(), 1);
        let mut old = n.clone();
        old.body = "vieux".into();
        old.modified -= 10;
        assert!(!s.merge_note(&old).unwrap());
        let mut newer = n.clone();
        newer.body = "neuf".into();
        newer.modified += 10;
        assert!(s.merge_note(&newer).unwrap());
        assert_eq!(s.note(&n.id).unwrap().unwrap().body, "neuf");
        assert_eq!(s.hashtag_counts().unwrap(), vec![]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
