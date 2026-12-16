//! Amounts in a note's lines (« Loyer 900 $ », « +50 », « 12,50 CAD »…) and
//! the line that adds them up: `Total = 1 020,50 $`. That line is plain text,
//! so it syncs and shows everywhere; it is kept up to date while the note is
//! edited, with an empty line above it to add more amounts.
//!
//! A list goes from a heading, a `---` or the previous total to the next one.
//! (Ported to Kotlin in android/…/Totaux.kt: same rules, same tests.)

use std::collections::BTreeMap;
use std::ops::Range;

/// Amounts count in ten-thousandths: sums stay exact.
const UNIT: i64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cur {
    Cad,
    /// A bare `$`.
    Dollar,
    Usd,
    Eur,
    Gbp,
    Chf,
    Aud,
    Jpy,
    Mxn,
}

/// The words that name a currency, after (or before) a number.
const CODES: &[(&str, Cur)] = &[
    ("cad", Cur::Cad),
    ("usd", Cur::Usd),
    ("eur", Cur::Eur),
    ("gbp", Cur::Gbp),
    ("chf", Cur::Chf),
    ("aud", Cur::Aud),
    ("jpy", Cur::Jpy),
    ("mxn", Cur::Mxn),
    ("dollar", Cur::Dollar),
    ("dollars", Cur::Dollar),
    ("piastre", Cur::Dollar),
    ("piastres", Cur::Dollar),
    ("euro", Cur::Eur),
    ("euros", Cur::Eur),
];

/// Right before a number without a currency, these say it is not an amount.
const NOT_MONEY: &[&str] = &[
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "january",
    "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "janv", "févr", "avr",
    "juil", "sept", "oct", "nov", "déc", "jan", "feb", "apr", "jun", "jul", "aug", "sep", "dec", "version", "page", "chapitre", "chapter",
    "saison", "season", "épisode", "episode", "code", "nip", "pin", "passe", "password", "mdp", "tél", "tel", "téléphone", "phone", "cell",
    "poste", "compte", "account", "numéro", "number", "no", "app", "apt", "bus", "route", "salle", "room", "vers", "à", "at",
];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Amount {
    value: i64,
    cur: Option<Cur>,
    /// Surely a sum of money: a currency, a sign, or cents.
    sure: bool,
}

/// A run of amounts, with its total line if it has one.
#[derive(Debug, Clone, Default)]
struct List {
    start: usize,
    /// Line, amount, and a bullet that may be a minus (« - 20 »).
    amounts: Vec<(usize, Amount, bool)>,
    /// Some line starts with a +: then a leading - is a minus, not a bullet.
    signed: bool,
    /// Lines with something written on them.
    written: usize,
    total: Option<usize>,
}

fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}' | '\u{2009}')
}

fn minus(c: char) -> bool {
    matches!(c, '-' | '−' | '–')
}

fn symbol(c: char) -> Option<Cur> {
    match c {
        '$' => Some(Cur::Dollar),
        '€' => Some(Cur::Eur),
        '£' => Some(Cur::Gbp),
        _ => None,
    }
}

fn code(word: &str) -> Option<Cur> {
    let w = word.to_lowercase();
    CODES.iter().find(|(c, _)| *c == w).map(|(_, cur)| *cur)
}

/// Whose dollars: « CA$ », « $ US ».
fn dollars_of(word: &str) -> Option<Cur> {
    match word {
        "CA" | "C" | "CAD" => Some(Cur::Cad),
        "US" | "USD" => Some(Cur::Usd),
        _ => None,
    }
}

/// The word that ends right before `i` / that starts at `i`.
fn word_before(s: &[char], i: usize) -> String {
    let n = s[..i].iter().rev().take_while(|c| c.is_alphabetic()).count();
    s[i - n..i].iter().collect()
}
fn word_at(s: &[char], i: usize) -> String {
    s[i.min(s.len())..].iter().take_while(|c| c.is_alphabetic()).collect()
}

struct Number {
    value: i64,
    end: usize,
    decimals: usize,
}

/// The number starting at `i`.
fn number(s: &[char], i: usize) -> Option<Number> {
    let digits = |from: usize| s[from.min(s.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    let read = |r: Range<usize>| s[r].iter().fold(0i64, |n, c| n * 10 + (*c as i64 - '0' as i64));
    let first = digits(i);
    if first == 0 || first > 9 {
        return None;
    }
    let mut whole = read(i..i + first);
    let mut end = i + first;
    // Thousands: « 14 200 », « 14,200 », « 14.200 ».
    let mut sep = None;
    if first <= 3 && s[i] != '0' {
        while let Some(&c) = s.get(end) {
            let grouping = (space(c) && c != '\t') || matches!(c, ',' | '.' | '\'');
            if !grouping || sep.is_some_and(|p| p != c) || digits(end + 1) != 3 || whole >= 1_000_000_000 {
                break;
            }
            whole = whole * 1000 + read(end + 1..end + 4);
            end += 4;
            sep = Some(c);
        }
    }
    let mut value = whole * UNIT;
    let mut decimals = 0;
    if s.get(end).is_some_and(|&c| matches!(c, ',' | '.') && sep != Some(c)) {
        decimals = digits(end + 1);
        if decimals > 0 {
            let kept = decimals.min(4);
            value += read(end + 1..end + 1 + kept) * 10i64.pow(4 - kept as u32);
            end += 1 + decimals;
        }
    }
    Some(Number { value, end, decimals })
}

/// « 3 x » right before `i`: how many.
fn quantity(s: &[char], i: usize) -> i64 {
    let back = |mut k: usize| {
        while k > 0 && space(s[k - 1]) {
            k -= 1;
        }
        k
    };
    let k = back(i);
    if k == 0 || !matches!(s[k - 1], 'x' | 'X' | '×' | '*' | '@') {
        return 1;
    }
    let k = back(k - 1);
    let n = s[..k].iter().rev().take_while(|c| c.is_ascii_digit()).count();
    if n == 0 || n > 4 || (k > n && !space(s[k - n - 1])) {
        return 1;
    }
    s[k - n..k].iter().collect::<String>().parse().unwrap_or(1)
}

/// The amount written on a line (its markers already off): the last one with
/// a currency, else a number that ends the line or a signed one that starts it.
fn amount(s: &[char]) -> Option<Amount> {
    let mut best: Option<Amount> = None;
    let mut i = 0;
    while i < s.len() {
        if !s[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let Some(n) = number(s, i) else {
            i += s[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            continue;
        };
        let (start, mut end) = (i, n.end);
        i = n.end;

        // The currency, before…
        let mut cur = None;
        let mut left = start;
        let near = if left > 0 && space(s[left - 1]) { left - 1 } else { left };
        let after_digit = |k: usize| s[..k].iter().rev().find(|c| !space(**c)).is_some_and(|c| c.is_ascii_digit());
        if near > 0 {
            if let Some(c) = symbol(s[near - 1]) {
                let whose = word_before(s, near - 1);
                if !after_digit(near - 1) {
                    cur = Some(if c == Cur::Dollar { dollars_of(&whose).unwrap_or(c) } else { c });
                    left = near - 1 - if c == Cur::Dollar && dollars_of(&whose).is_some() { whose.chars().count() } else { 0 };
                }
            } else {
                let w = word_before(s, near);
                let at = near - w.chars().count();
                if w.len() == 3 && code(&w).is_some() && !after_digit(at) {
                    cur = code(&w);
                    left = at;
                }
            }
        }
        // … or after.
        if cur.is_none() {
            let j = if s.get(end).is_some_and(|c| space(*c)) { end + 1 } else { end };
            if let Some(c) = s.get(j).and_then(|c| symbol(*c)) {
                cur = Some(c);
                end = j + 1;
                if c == Cur::Dollar {
                    let k = if s.get(end).is_some_and(|c| space(*c)) { end + 1 } else { end };
                    let w = word_at(s, k);
                    if let Some(whose) = dollars_of(&w) {
                        cur = Some(whose);
                        end = k + w.chars().count();
                    }
                }
            } else {
                let w = word_at(s, j);
                if let Some(c) = code(&w) {
                    cur = Some(c);
                    end = j + w.chars().count();
                }
            }
        }

        // A sign stuck to it, with nothing stuck before the sign.
        let mut sign = None;
        if left > 0 && (minus(s[left - 1]) || s[left - 1] == '+') {
            if left > 1 && !space(s[left - 2]) && !matches!(s[left - 2], '(' | ':' | '=') {
                continue;
            }
            sign = Some(if s[left - 1] == '+' { 1 } else { -1 });
            left -= 1;
        } else if left > 0 {
            let p = s[left - 1];
            let clock = p == ':' && left > 1 && s[left - 2].is_ascii_digit();
            let times = matches!(p, 'x' | 'X' | '×' | '@') && quantity(s, left) > 1;
            if clock || !(space(p) || times || matches!(p, ':' | '(' | '=' | '*' | '~' | '"' | '«')) {
                continue;
            }
        }
        // « 20h », « 2 % », « 1/2 », « 514-555 » are not amounts.
        let next = s.get(end).copied();
        if next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '%' | '°' | ':')) || (cur.is_none() && next.is_some_and(|c| c == '/' || minus(c))) {
            continue;
        }
        let rest = s[end..].iter().copied().find(|c| !space(*c));
        if matches!(rest, Some('%' | '°')) {
            continue;
        }
        if cur.is_none() {
            let ends = s[end..].iter().all(|c| space(*c) || matches!(c, '.' | ',' | ';' | '!' | ')' | '*'));
            let before = s[..left].iter().rposition(|c| !space(*c) && !matches!(c, ':' | '.' | '=')).map_or(0, |p| p + 1);
            let named = NOT_MONEY.contains(&word_before(s, before).to_lowercase().as_str());
            let starts = left == 0 && sign.is_some();
            if !(ends || starts) || named || after_digit(left) {
                continue;
            }
            if best.is_some_and(|b| b.cur.is_some()) {
                continue;
            }
        }
        best = Some(Amount {
            value: n.value * sign.unwrap_or(1) * quantity(s, left),
            cur,
            sure: cur.is_some() || sign.is_some() || n.decimals == 2,
        });
    }
    best
}

fn heading(line: &str) -> bool {
    let t = line.trim_start();
    let n = t.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&n) && t[n..].starts_with(' ')
}

/// The text after « Total = », if this is a total line.
fn total_value(line: &str) -> Option<&str> {
    let t = line.trim();
    let head = t.get(..5).filter(|h| h.eq_ignore_ascii_case("total"))?;
    t[head.len()..].trim_start().strip_prefix('=').map(str::trim)
}

/// Whether a line is a total kept up to date (shown in the accent color).
pub fn is_total(line: &str) -> bool {
    total_value(line).is_some()
}

fn lists(text: &str) -> Vec<List> {
    let mut out = Vec::new();
    let mut cur = List::default();
    for (i, line) in text.split('\n').enumerate() {
        let t = line.trim();
        if total_value(t).is_some() {
            cur.total = Some(i);
            out.push(std::mem::replace(&mut cur, List { start: i + 1, ..Default::default() }));
            continue;
        }
        if heading(t) || (t.len() >= 3 && t.chars().all(|c| c == '-')) {
            out.push(std::mem::replace(&mut cur, List { start: i + 1, ..Default::default() }));
            continue;
        }
        // Hashtags at the end don't count.
        let words: Vec<&str> = t.split(' ').collect();
        let kept = words.iter().rposition(|w| !(w.is_empty() || (w.starts_with('#') && w.len() > 1))).map_or(0, |p| p + 1);
        let t = words[..kept].join(" ");
        if t.is_empty() {
            continue;
        }
        cur.written += 1;
        if t.contains("](") || t.contains("://") {
            continue;
        }
        // The line's marker: a checkbox, a number, a bullet (or a sign).
        let mut s: &[char] = &t.chars().collect::<Vec<_>>();
        let mut marker = None;
        if s.len() > 1 && space(s[1]) && (minus(s[0]) || matches!(s[0], '+' | '*' | '•')) {
            marker = Some(s[0]);
            s = &s[2..];
            if s.len() >= 3 && s[0] == '[' && s[2] == ']' {
                marker = None;
                s = &s[3..];
            }
        } else {
            let n = s.iter().take_while(|c| c.is_ascii_digit()).count();
            if (1..=2).contains(&n) && s.get(n).is_some_and(|c| matches!(c, '.' | ')')) && s.get(n + 1).is_some_and(|c| space(*c)) {
                s = &s[n + 2..];
            }
        }
        while s.first().is_some_and(|c| space(*c)) {
            s = &s[1..];
        }
        let Some(mut a) = amount(s) else { continue };
        let plus = marker == Some('+') || s[0] == '+';
        cur.signed |= plus;
        a.sure |= plus;
        // « - Rabais -20 »: its own sign wins over the bullet.
        cur.amounts.push((i, a, marker.is_some_and(minus) && a.value > 0));
    }
    out.push(cur);
    out
}

impl List {
    /// The sum, one per currency: bare numbers follow the list's main one,
    /// a bare $ is Canadian when the list also says CAD.
    fn sums(&self) -> Vec<(Option<Cur>, i64)> {
        let has_cad = self.amounts.iter().any(|(_, a, _)| a.cur == Some(Cur::Cad));
        let own = |a: &Amount| a.cur.map(|c| if c == Cur::Dollar && has_cad { Cur::Cad } else { c });
        let mut count: BTreeMap<Cur, usize> = BTreeMap::new();
        for c in self.amounts.iter().filter_map(|(_, a, _)| own(a)) {
            *count.entry(c).or_default() += 1;
        }
        let main = count.iter().rev().max_by_key(|(_, n)| **n).map(|(c, _)| *c);
        let mut sums: BTreeMap<Option<Cur>, i64> = BTreeMap::new();
        for (_, a, bullet) in &self.amounts {
            let v = if *bullet && self.signed { -a.value } else { a.value };
            *sums.entry(own(a).or(main)).or_default() += v;
        }
        sums.into_iter().collect()
    }

    fn line(&self, english: bool) -> String {
        let sums: Vec<String> = self.sums().into_iter().map(|(c, v)| money(v, c, english)).collect();
        format!("Total = {}", sums.join(" + "))
    }
}

/// « 1 020,50 $ » or « $1,020.50 ».
fn money(value: i64, cur: Option<Cur>, english: bool) -> String {
    let cents = (value.abs() + 50) / 100;
    let whole = (cents / 100).to_string();
    let mut n = String::new();
    for (i, d) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            n.push(if english { ',' } else { '\u{a0}' });
        }
        n.push(d);
    }
    if cents % 100 != 0 {
        n.push_str(&format!("{}{:02}", if english { '.' } else { ',' }, cents % 100));
    }
    let sign = if value < 0 && cents > 0 { "-" } else { "" };
    let sym = match cur {
        None => return format!("{sign}{n}"),
        Some(Cur::Dollar) => "$",
        Some(Cur::Eur) => "€",
        Some(Cur::Gbp) => "£",
        Some(c) => {
            let name = CODES.iter().find(|(_, x)| *x == c).map_or("", |(w, _)| w).to_uppercase();
            return format!("{sign}{n}\u{a0}{name}");
        }
    };
    if english { format!("{sign}{sym}{n}") } else { format!("{sign}{n}\u{a0}{sym}") }
}

/// How an existing total is written (so two devices in two languages agree);
/// `None` when it could be either.
fn written_english(value: &str) -> Option<bool> {
    let v = value.trim_start_matches('-');
    if v.starts_with(['$', '€', '£']) || v.contains('.') {
        return Some(true);
    }
    let grouped = v.split('\u{a0}').skip(1).any(|p| p.starts_with(|c: char| c.is_ascii_digit()));
    if grouped || v.contains(['$', '€', '£']) {
        return Some(false);
    }
    let (_, dec) = v.split_once(',')?;
    Some(dec.chars().take_while(|c| c.is_ascii_digit()).count() == 3)
}

/// The list worth a total: several amounts, none added up yet. Returns its
/// first line, for [`add`].
pub fn offer(text: &str) -> Option<usize> {
    lists(text)
        .into_iter()
        .find(|l| {
            let sure = l.amounts.iter().filter(|(_, a, _)| a.sure).count();
            l.total.is_none() && l.amounts.len() >= 2 && (sure >= 2 || l.amounts.len() * 3 >= l.written * 2)
        })
        .map(|l| l.start)
}

/// The list the Σ button adds up, for [`add`]: the cursor's, else the one
/// [`offer`] would pick, else any list with an amount. Asked for by hand, so a
/// « Non merci » doesn't count. `None`: no amount left without a total.
pub fn to_add(text: &str, line: usize) -> Option<usize> {
    let all = lists(text);
    let open = |l: &&List| l.total.is_none() && !l.amounts.is_empty();
    let here = all.iter().rfind(|l| l.start <= line).filter(open);
    here.filter(|l| l.amounts.len() >= 2)
        .map(|l| l.start)
        .or_else(|| offer(text))
        .or_else(|| here.or_else(|| all.iter().find(open)).map(|l| l.start))
}

/// Whether a line is already counted in a total: a bullet there is part of
/// the sum (« - 20 »), not a task to be.
pub fn counted(text: &str, line: usize) -> bool {
    lists(text).iter().any(|l| l.total.is_some() && l.amounts.iter().any(|(i, _, _)| *i == line))
}

/// What [`offer`]'s list adds up to (for the question).
pub fn preview(text: &str, start: usize, english: bool) -> String {
    lists(text).into_iter().find(|l| l.start == start).map(|l| l.line(english).replacen("Total = ", "", 1)).unwrap_or_default()
}

/// Puts a total under the list that starts at line `start`, after an empty
/// line to go on. Returns the text and that empty line's number.
pub fn add(text: &str, start: usize, english: bool) -> Option<(String, usize)> {
    let list = lists(text).into_iter().find(|l| l.start == start && l.total.is_none())?;
    let last = list.amounts.last()?.0;
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if lines.get(last + 1).is_none_or(|l| !l.trim().is_empty()) {
        lines.insert(last + 1, String::new());
    }
    lines.insert(last + 2, list.line(english));
    if lines.get(last + 3).is_some_and(|l| !l.trim().is_empty()) {
        lines.insert(last + 3, String::new());
    }
    Some((lines.join("\n"), last + 1))
}

/// Brings every total up to date, each with an empty line above it.
/// `None` when nothing changes.
pub fn refresh(text: &str, english: bool) -> Option<String> {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    for l in lists(text).into_iter().rev() {
        let Some(at) = l.total.filter(|_| !l.amounts.is_empty()) else { continue };
        let en = total_value(&lines[at]).and_then(written_english).unwrap_or(english);
        lines[at] = l.line(en);
        if at > 0 && !lines[at - 1].trim().is_empty() {
            lines.insert(at, String::new());
        }
    }
    let new = lines.join("\n");
    (new != text).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The total of a list, plain spaces for reading.
    fn total(text: &str) -> String {
        let l = &lists(text)[0];
        if l.amounts.is_empty() { String::new() } else { l.line(false).replace('\u{a0}', " ") }
    }

    #[test]
    fn reads_amounts_however_written() {
        for (line, sum) in [
            ("Loyer 900 $", "900 $"),
            ("Loyer 900$", "900 $"),
            ("Loyer : 1 250,75 $ par mois", "1 250,75 $"),
            ("$1,250.75 rent", "1 250,75 $"),
            ("Épicerie 120", "120"),
            ("- Épicerie 120,5", "120,50"),
            ("- [x] Lait 4,50 #maison", "4,50"),
            ("20 CAD", "20 CAD"),
            ("CAD 20", "20 CAD"),
            ("CA$20", "20 CAD"),
            ("20 $ US taxi", "20 USD"),
            ("Hôtel 99.99usd", "99,99 USD"),
            ("Musée 12 €", "12 €"),
            ("Rabais -20 $", "-20 $"),
            ("-$20 coupon", "-20 $"),
            ("+50 vente", "50"),
            ("−15", "-15"),
            ("3 x 15 $", "45 $"),
            ("2x 4,25", "8,50"),
            ("1. Sapin 60 piastres", "60 $"),
            ("Armoires : 14 200 $ (taxes incluses)", "14 200 $"),
            ("Loyer - 900 $", "900 $"),
            ("14.200 €", "14 200 €"),
            ("0,125 $", "0,13 $"),
        ] {
            assert_eq!(total(line), format!("Total = {sum}"), "{line}");
        }
    }

    #[test]
    fn leaves_other_numbers_alone() {
        for line in [
            "Lait 2 %", "350 °F, 35 minutes.", "Rendez-vous à 17:30", "Souper le 15 décembre 2026", "514-555-1234", "514 555 1234", "Tél : 5145551234",
            "Ouvert 9h", "½ tasse de lait", "2 tasses de farine", "Version 2", "Mot de passe : 1234", "#123", "Filtre 1/2", "24/12", "https://x.com/20",
            "![photo](calepin:12)", "v2",
        ] {
            assert_eq!(total(line), "", "{line}");
        }
    }

    #[test]
    fn signs_and_currencies() {
        // With a + somewhere, a leading - takes away; otherwise it is a bullet.
        assert_eq!(total("+ Paye 2000\n- Loyer 900\n- 100 $"), "Total = 1 000 $");
        assert_eq!(total("- Loyer 900\n- Épicerie 100"), "Total = 1 000");
        assert_eq!(total("Loyer 900 $\nÉpicerie 100"), "Total = 1 000 $");
        assert_eq!(total("10 $\n20 CAD\n5"), "Total = 35 CAD");
        assert_eq!(total("10 $\n20 $\n5 USD"), "Total = 30 $ + 5 USD");
        assert_eq!(total("0,10 $\n0,20 $"), "Total = 0,30 $");
    }

    #[test]
    fn offers_when_it_is_a_list_of_amounts() {
        assert_eq!(offer("Budget\nLoyer 900 $\nÉpicerie 120 $"), Some(0));
        assert_eq!(offer("Loyer 900\nÉpicerie 120"), Some(0));
        let dated = "200$ le 17 Déc\n1000$ le 22 Déc\nreste ";
        assert_eq!(offer(dated), Some(0));
        assert_eq!(preview(dated, 0, false), "1\u{a0}200\u{a0}$");
        assert_eq!(offer("# Avant\nx\n# Dépenses\n12,50\n7,25"), Some(3));
        assert_eq!(offer("Loyer 900 $"), None);
        assert_eq!(offer("Points :\n1. Lancement de la version 2\n2. Budget 2027\n3. Vacances\nla salle 4 est prise\nOn est 12"), None);
        assert_eq!(offer("Loyer 900 $\nÉpicerie 120 $\n\nTotal = 1 020 $"), None);
    }

    #[test]
    fn adds_a_total_with_room_to_go_on() {
        let (t, line) = add("Loyer 900 $\nÉpicerie 120 $", 0, false).unwrap();
        assert_eq!((t.as_str(), line), ("Loyer 900 $\nÉpicerie 120 $\n\nTotal = 1\u{a0}020\u{a0}$", 2));
        let (t, line) = add("Loyer 900 $\nÉpicerie 120 $\n\n#maison", 0, true).unwrap();
        assert_eq!((t.as_str(), line), ("Loyer 900 $\nÉpicerie 120 $\n\nTotal = $1,020\n\n#maison", 2));
    }

    #[test]
    fn the_button_finds_the_list() {
        // The cursor's list first, then the one the banner offers.
        let two = "# Avant\n10 $\n20 $\n# Dépenses\n12,50\n7,25\n# Vide\nx";
        assert_eq!((to_add(two, 1), to_add(two, 4), to_add(two, 7)), (Some(1), Some(4), Some(1)));
        // Asked for by hand: one amount is enough.
        assert_eq!(to_add("Loyer 900 $", 0), Some(0));
        // Nothing to add up, or already done.
        assert_eq!(to_add("Bonjour", 0), None);
        assert_eq!(to_add("900 $\n120 $\n\nTotal = 1 020 $", 0), None);
        assert_eq!(to_add("900 $\n120 $\n\nTotal = 1 020 $\n5 €", 0), Some(4));
    }

    #[test]
    fn keeps_the_total_up_to_date() {
        // A new amount on the empty line: the sum follows, and a new empty line.
        assert_eq!(refresh("900 $\n120 $\n4,50 $\nTotal = 1 020 $", false).unwrap(), "900 $\n120 $\n4,50 $\n\nTotal = 1\u{a0}024,50\u{a0}$");
        // Written in English, it stays so.
        assert_eq!(refresh("900 $\n200 $\n\nTotal = $1,020\nfin", false).unwrap(), "900 $\n200 $\n\nTotal = $1,100\nfin");
        // Typed by hand; two lists; nothing to do.
        assert_eq!(refresh("1 $\n2 $\n\ntotal =\n5 €\n5 €\n\nTotal = 1 €", false).unwrap(), "1 $\n2 $\n\nTotal = 3\u{a0}$\n5 €\n5 €\n\nTotal = 10\u{a0}€");
        let done = refresh("900 $\n120 $\nTotal =", false).unwrap();
        assert_eq!(refresh(&done, true), None);
        assert_eq!(refresh("Total = 5", false), None);
        assert_eq!(refresh("Total : 5\n1 $\n2 $", false), None);
        for (cur, en) in [("CAD", false), ("CAD", true), ("", true), ("", false)] {
            let t = refresh(&format!("900,25 {cur}\n120 {cur}\n\nTotal ="), en).unwrap();
            assert_eq!(refresh(&t, !en), None, "{t}");
            let t = refresh(&format!("900 {cur}\n1200 {cur}\n\nTotal ="), en).unwrap();
            assert_eq!(refresh(&t, !en), None, "{t}");
        }
    }
}
