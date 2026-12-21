//! Private capabilities travel only inside a paired vault, independently of note cursors.
use crate::{store::Store, sync::Vault};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Serialize, Deserialize)]
pub struct Link {
    pub key: String,
    pub invite: String,
    pub source: String,
    pub name: String,
    pub title: String,
}

#[derive(Serialize, Deserialize)]
struct Registry {
    kind: String,
    links: Vec<Link>,
    revoked: HashSet<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    named: i64,
}

fn valid(s: &str) -> bool {
    s.len() == 43
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Registry {
    fn local(store: &Store) -> Result<Self> {
        let (named, name) = store.share_profile()?;
        Ok(Self {
            named,
            name,
            kind: "shares-v1".into(),
            links: store
                .shared_links()?
                .iter()
                .map(|s| serde_json::from_str(s))
                .collect::<Result<_, _>>()?,
            revoked: store.revoked_shares()?,
        })
    }

    fn seal(&self, v: &Vault) -> Result<String> {
        v.seal(&serde_json::to_vec(self)?)
    }
}

pub fn snapshot(store: &Store, v: &Vault) -> Result<String> {
    Registry::local(store)?.seal(v)
}

// An invite is never reused. Revocation wins over stale devices, then owner over guest.
// Names and titles are refreshed from the public copy when opened.
pub fn merge(store: &Store, v: &Vault, blob: &str) -> Result<Option<String>> {
    let remote: Registry = serde_json::from_slice(&v.open(blob)?)?;
    ensure!(
        remote.kind == "shares-v1"
            && remote.revoked.iter().all(|s| valid(s))
            && remote.links.iter().all(|l| valid(&l.key)
                && valid(&l.invite)
                && (l.source.is_empty() || l.key != l.invite)),
        "invalid shares"
    );
    if remote.named > 0
        && remote.name.chars().count() <= 40
        && !remote.name.contains(char::is_control)
    {
        store.merge_share_profile(remote.named, &remote.name)?;
    }
    let known = store.revoked_shares()?;
    for id in remote.revoked.difference(&known) {
        store.forget_share(id)?;
    }
    for link in &remote.links {
        store.save_share(link, false)?;
    }
    let local = Registry::local(store)?;
    let need_push = (local.named, &local.name) > (remote.named, &remote.name)
        || !local.revoked.is_subset(&remote.revoked)
        || local.links.iter().any(|l| {
            !remote.links.iter().any(|r| {
                r.invite == l.invite
                    && (l.key == l.invite
                        || r.key == l.key
                        || (l.source.is_empty() && !r.source.is_empty()))
            })
        });
    Ok(if need_push {
        Some(local.seal(v)?)
    } else {
        None
    })
}
