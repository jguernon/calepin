//! A synced deadline, evaluated locally even after the app was closed.
//! Empty = undecided, off = no suggestion, done = waiting for completion,
//! done:<ms> = 24 h grace period, at:<ms> = explicit deadline (Unix ms).
//! The original folder and all note contents stay intact.
use crate::{analysis::tasks, store::Note};

pub const DAY: i64 = 86_400_000;

impl Note {
    pub fn archive_deadline(&self) -> Option<i64> {
        let (kind, time) = self.archive.split_once(':')?;
        if !matches!(kind, "at" | "done") {
            return None;
        }
        time.parse().ok().filter(|&t| t > 0)
    }

    pub fn archived(&self, now: i64) -> bool {
        self.archive_deadline().is_some_and(|t| t <= now)
    }

    /// Update only on local edits. A received deadline must never restart on sync.
    pub(crate) fn update_archive(&mut self, now: i64) {
        if self.deleted {
            self.archive = "off".into();
        } else if !self.archived(now)
            && (self.archive == "done" || self.archive.starts_with("done:"))
        {
            let list = tasks(&self.body);
            if list.is_empty() || list.iter().any(|t| !t.done) {
                self.archive = "done".into();
            } else if self.archive_deadline().is_none() {
                self.archive = format!("done:{}", now.saturating_add(DAY));
            }
        }
    }
}

/// Local suggestion only. Avoid recurring lists and long mixed notes.
pub fn suggest(title: &str, body: &str) -> bool {
    let heading = format!("{} {}", title, body.lines().next().unwrap_or_default()).to_lowercase();
    let words: Vec<_> = heading.split(|c: char| !c.is_alphanumeric()).collect();
    if words.iter().any(|w| {
        matches!(
            *w,
            "weekly" | "daily" | "recurring" | "hebdo" | "hebdomadaire" | "routine" | "quotidien"
        )
    }) {
        return false;
    }
    let count = tasks(body).len();
    count > 0
        && (words.iter().any(|w| {
            matches!(
                *w,
                "épicerie"
                    | "epicerie"
                    | "courses"
                    | "achats"
                    | "groceries"
                    | "grocery"
                    | "shopping"
            )
        }) || (count >= 2 && body.lines().filter(|l| !l.trim().is_empty()).count() == count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grace_period_follows_last_check_and_survives_sync() {
        let mut n = Note::new("Épicerie", "- [ ] Pain", "Maison");
        n.archive = "done".into();
        n.update_archive(10);
        assert_eq!(n.archive_deadline(), None);
        n.body = "- [x] Pain".into();
        n.update_archive(20);
        n.update_archive(30);
        let mut n: Note = serde_json::from_str(&serde_json::to_string(&n).unwrap()).unwrap();
        assert!(!n.archived(19 + DAY));
        assert!(n.archived(20 + DAY));
        let mut expired = n.clone();
        expired.body = "- [ ] Pain".into();
        expired.update_archive(21 + DAY);
        assert!(expired.archived(21 + DAY));
        n.body.push_str("\n- [ ] Lait");
        n.update_archive(40);
        assert_eq!(n.archive_deadline(), None);
        n.body = "- [x] Pain\n- [x] Lait".into();
        n.update_archive(50);
        assert_eq!(n.archive_deadline(), Some(50 + DAY));
        n.body.clear();
        n.update_archive(60);
        assert_eq!(n.archive_deadline(), None);
        n.archive = "at:61".into();
        n.update_archive(60);
        assert!(n.archived(61));
        assert_eq!(n.folder, "Maison");
    }

    #[test]
    fn suggestion_needs_an_actual_list() {
        assert!(suggest("Épicerie", "- [ ] Pain"));
        assert!(suggest("", "- [x] Tea\n- [ ] Milk"));
        assert!(!suggest("Weekly groceries", "- [ ] Tea\n- [ ] Milk"));
        assert!(!suggest("Courses", "texte"));
    }
}
