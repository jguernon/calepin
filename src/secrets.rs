//! Credentials inside notes: things that look like passwords (the user is
//! asked to confirm, then they are hidden until clicked), usernames and email
//! addresses (shown with a copy button).
//!
//! Only fingerprints of the user's answers are stored with the note (see
//! [`fingerprint`]), never a second copy of the secret.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Looks like a password; needs the user's confirmation.
    Password,
    Username,
    Email,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential {
    /// Byte range of the value in the note.
    pub range: Range<usize>,
    pub value: String,
    pub kind: Kind,
    /// Found after a label like "password:" (more certain).
    pub labeled: bool,
}

const PASSWORD_LABELS: &[&str] = &[
    "mot de passe", "mot-de-passe", "motdepasse", "password", "passwd", "passcode", "pwd", "mdp", "pass", "pw",
    "nip", "pin", "secret", "token", "jeton", "clé", "key", "code", "code d'accès", "code d’accès", "access code",
    "code secret", "passphrase", "phrase de passe",
];
const USER_LABELS: &[&str] = &[
    "username", "user name", "utilisateur", "nom d'utilisateur", "nom d’utilisateur", "usager", "identifiant",
    "login", "user", "compte", "account", "id", "user id", "no client", "numéro de client", "client",
];

/// A short, stable fingerprint of a value (SHA-256, hex, 16 chars).
pub fn fingerprint(value: &str) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, value.as_bytes());
    d.as_ref().iter().take(8).map(|b| format!("{b:02x}")).collect()
}

fn is_email(t: &str) -> bool {
    let Some((user, domain)) = t.split_once('@') else { return false };
    !user.is_empty()
        && !domain.starts_with('.')
        && domain.contains('.')
        && !domain.ends_with('.')
        && t.chars().all(|c| c.is_alphanumeric() || "@._%+-".contains(c))
}

fn char_classes(t: &str) -> usize {
    let lower = t.chars().any(|c| c.is_lowercase());
    let upper = t.chars().any(|c| c.is_uppercase());
    let digit = t.chars().any(|c| c.is_ascii_digit());
    let symbol = t.chars().any(|c| !c.is_alphanumeric());
    [lower, upper, digit, symbol].iter().filter(|b| **b).count()
}

/// Whether an unlabeled token looks like a password.
fn looks_like_password(t: &str) -> bool {
    let n = t.chars().count();
    if !(8..=64).contains(&n) || t.contains("://") || t.starts_with('#') || t.starts_with('/') || t.starts_with('~') {
        return false;
    }
    if is_email(t) || t.starts_with("calepin:") || t.starts_with("![") || t.starts_with("[") {
        return false;
    }
    // Dates, times, phone numbers, version numbers, amounts.
    if t.chars().all(|c| c.is_ascii_digit() || "-./:,()+$€ ".contains(c)) {
        return false;
    }
    let classes = char_classes(t);
    let digits = t.chars().filter(char::is_ascii_digit).count();
    classes >= 3 && digits >= 1 || (classes == 2 && n >= 12 && digits >= 2 && t.chars().any(char::is_alphabetic))
}

/// Trims punctuation around a token, returning the inner byte offsets.
fn trim_token(tok: &str) -> (usize, usize) {
    let start = tok.len() - tok.trim_start_matches(['(', '"', '\'', '«', '[', '<']).len();
    let inner = &tok[start..];
    let end = start + inner.trim_end_matches(['.', ',', ';', ')', '"', '\'', '»', ']', '>', ':']).len();
    (start, end.max(start))
}

/// The label before a value on a line ("Mot de passe : xyz"), if any, and
/// the byte offset in `line` where the value starts.
fn label_value(line: &str) -> Option<(Kind, usize)> {
    let lower = line.to_lowercase();
    // Byte offsets must match `line`, so only accept labels where lowercasing
    // didn't change lengths before the separator.
    let sep = lower.find([':', '='])?;
    let label = lower[..sep].trim().trim_start_matches(['-', '*', '•', ' ']).trim();
    if label.len() > 24 || lower.len() != line.len() {
        return None;
    }
    let kind = if PASSWORD_LABELS.iter().any(|l| label == *l || label.ends_with(&format!(" {l}"))) {
        Kind::Password
    } else if USER_LABELS.iter().any(|l| label == *l || label.ends_with(&format!(" {l}"))) {
        Kind::Username
    } else {
        return None;
    };
    let rest = &line[sep + 1..];
    let skip = rest.len() - rest.trim_start().len();
    Some((kind, sep + 1 + skip))
}

/// All credentials found in a note.
pub fn detect(text: &str) -> Vec<Credential> {
    let mut out: Vec<Credential> = Vec::new();
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let mut labeled_range: Option<Range<usize>> = None;
        if let Some((kind, at)) = label_value(body) {
            let val = &body[at..];
            let len = val.find(char::is_whitespace).unwrap_or(val.len());
            let (s, e) = trim_token(&val[..len]);
            if e > s {
                let value = &val[s..e];
                let kind = if is_email(value) { Kind::Email } else { kind };
                let range = line_start + at + s..line_start + at + e;
                labeled_range = Some(range.clone());
                out.push(Credential { range, value: value.to_string(), kind, labeled: true });
            }
        }
        let mut pos = 0;
        for tok in body.split(char::is_whitespace) {
            let tok_start = pos;
            pos += tok.len() + 1;
            if tok.is_empty() {
                continue;
            }
            let (s, e) = trim_token(tok);
            if e <= s {
                continue;
            }
            let value = &tok[s..e];
            let range = line_start + tok_start + s..line_start + tok_start + e;
            if labeled_range.as_ref().is_some_and(|r| r.start < range.end && range.start < r.end) {
                continue;
            }
            if is_email(value) {
                out.push(Credential { range, value: value.to_string(), kind: Kind::Email, labeled: false });
            } else if looks_like_password(value) {
                out.push(Credential { range, value: value.to_string(), kind: Kind::Password, labeled: false });
            }
        }
        line_start += line.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labeled_password_and_user() {
        let t = "Banque\nUtilisateur : marie.tremblay\nMot de passe: hunter2\n";
        let c = detect(t);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].kind, Kind::Username);
        assert_eq!(c[0].value, "marie.tremblay");
        assert_eq!(c[1].kind, Kind::Password);
        assert_eq!(&t[c[1].range.clone()], "hunter2");
    }

    #[test]
    fn unlabeled() {
        let c = detect("wifi Tr0ub4dor&3 et moi@exemple.ca, le 2024-01-02 à 10:30 #tag-2024");
        let kinds: Vec<_> = c.iter().map(|c| (c.kind, c.value.as_str())).collect();
        assert_eq!(kinds, vec![(Kind::Password, "Tr0ub4dor&3"), (Kind::Email, "moi@exemple.ca")]);
    }

    #[test]
    fn plain_words_are_not_passwords() {
        assert!(detect("Saint-Jean-Baptiste et l'Île-d'Orléans, version 1.2.3").is_empty());
    }

    #[test]
    fn login_email() {
        let c = detect("login = a@b.co");
        assert_eq!(c[0].kind, Kind::Email);
    }
}
