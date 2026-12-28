//! What `make` does to the source, as text. Each list is found by what it begins with and grown at its end, so whatever
//! others have put in it since is left alone; and nothing is written before every one of them has been found.

use gem_matter::bank::MOST;
use gem_matter::laws::{self, LATE, OWN};
use gem_matter::{Stuff, sheet, trial};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const BODIES: &str = "crates/matter/src/lib.rs";
const BANK: &str = "crates/matter/src/bank.rs";
const LAWS: &str = "crates/matter/src/laws.rs";
/// What the game has otherwise than the laws: the pairs that do nothing, and those that do something else.
const NOTHING: &str = "pub const LATE: &[(Stuff, Stuff)] = &[";
const ELSE: &str = "pub const OWN: &[(Stuff, Stuff, Meet)] = &[";
const SHEET: &str = "crates/matter/src/sheet.rs";
const LENS: &str = "crates/render/src/lens.rs";
const MAP: &str = "crates/core/src/map.rs";
const KEPT: &str = "crates/core/src/kept.rs";
const TRIES: &str = "crates/core/src/tries.rs";
const PLAN: &str = "crates/core/examples/floors/plan.rs";
const PAGES: &str = "crates/core/tests/codex.rs";
const MADE: &str = "crates/core/src/made.rs";
const PLANS: &str = "crates/core/src/plans.rs";
const SCENE: &str = "crates/core/src/scene.rs";

/// What to say when it is done.
#[derive(Debug)]
pub struct Done(pub String);
pub struct Src { root: PathBuf, was: BTreeMap<String, String>, pub now: BTreeMap<String, String> }

/// Where what opens at `at` closes again. Text in quotes, characters and remarks are not looked into.
fn closes(t: &str, at: usize) -> Option<usize> {
    let b = t.as_bytes();
    let (mut deep, mut i) = (0i32, at);
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => { i += t[i..].find('\n')?; }
            b'"' => { i += 1; while *b.get(i)? != b'"' { i += if b[i] == b'\\' { 2 } else { 1 }; } }
            b'\'' if b.get(i + 2) == Some(&b'\'') => i += 2,
            b'(' | b'[' | b'{' => deep += 1,
            b')' | b']' | b'}' => { deep -= 1; if deep == 0 { return Some(i); } }
            _ => {}
        }
        i += 1;
    }
    None
}
/// Behind whatever begins at `i`: a remark, a text, all of what opens there, or one letter.
fn over(t: &str, i: usize) -> Option<usize> {
    let r = &t[i..];
    if r.starts_with("//") { return Some(i + r.find('\n')?); }
    if r.starts_with(['(', '[', '{']) { return Some(closes(t, i)? + 1); }
    if r.starts_with('"') { let b = t.as_bytes(); let mut k = i + 1; while *b.get(k)? != b'"' { k += if b[k] == b'\\' { 2 } else { 1 }; } return Some(k + 1); }
    Some(i + r.chars().next()?.len_utf8())
}
/// Where the arms of a `match` say what they are for. `open` is where it opens.
fn arms(t: &str, open: usize) -> Option<Vec<std::ops::Range<usize>>> {
    let (end, mut i, mut all) = (closes(t, open)?, open + 1, vec![]);
    while i < end {
        let from = i;
        while i < end && !t[i..].starts_with("=>") { i = over(t, i)?; }
        if i >= end { break; }
        all.push(from..i);
        i += 2;
        while t[i..].starts_with(char::is_whitespace) { i = over(t, i)?; }
        if t[i..].starts_with('{') { i = over(t, i)?; if t[i..].starts_with(',') { i += 1; } } else { while i < end && !t[i..].starts_with(',') { i = over(t, i)?; } i += 1; }
    }
    Some(all)
}
/// The same text with every remark in it blank, so that whatever is found stands where it stood.
fn unremarked(t: &str) -> String { t.split_inclusive('\n').map(|l| match l.find("//") { Some(i) => l[..i].to_string() + &" ".repeat(l.trim_end_matches('\n').len() - i) + if l.ends_with('\n') { "\n" } else { "" }, None => l.into() }).collect() }
/// Where a word stands by itself.
fn word(t: &str, w: &str) -> Option<usize> { let part = |c: char| c.is_alphanumeric() || c == '_'; t.match_indices(w).map(|m| m.0).find(|&i| !t[..i].ends_with(part) && !t[i + w.len()..].starts_with(part)) }
fn once(t: &str, what: &str) -> Result<usize, String> { let mut all = t.match_indices(what); match (all.next(), all.next()) { (Some(a), None) => Ok(a.0), (None, _) => Err(format!("there is no `{what}`")), _ => Err(format!("there is more than one `{what}`")) } }
/// `sea_brine` as a type is called, and as it is said.
pub fn names(name: &str) -> Result<(String, String), String> {
    if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_lowercase()) || !name.chars().all(|c| c.is_ascii_lowercase() || c == '_') { return Err(format!("a name in small letters, as `lamp_man`, not {name:?}")); }
    let camel = name.split('_').filter(|w| !w.is_empty()).map(|w| w[..1].to_uppercase() + &w[1..]).collect();
    Ok((camel, name.replace('_', " ")))
}

impl Src {
    /// The source this was built from, or the one it is run in.
    pub fn here() -> Src {
        let from = std::env::current_dir().unwrap_or_default();
        let root = from.ancestors().find(|d| d.join(BANK).is_file()).map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf());
        Src { root, was: BTreeMap::new(), now: BTreeMap::new() }
    }
    fn file(&mut self, at: &str) -> Result<&mut String, String> {
        if !self.now.contains_key(at) {
            let t = std::fs::read_to_string(self.root.join(at)).map_err(|e| format!("{at}: {e}"))?;
            self.was.insert(at.into(), t.clone());
            self.now.insert(at.into(), t);
        }
        Ok(self.now.get_mut(at).expect("just read"))
    }
    /// Every file of the source that ends so.
    fn all(&self, ends: &[&str]) -> Vec<PathBuf> {
        let (mut out, mut dirs) = (vec![], vec![self.root.join("crates")]);
        while let Some(d) = dirs.pop() {
            let mut all: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()).collect();
            all.sort();
            for f in all { if f.is_dir() { dirs.push(f); } else if f.extension().is_some_and(|e| ends.iter().any(|k| e == *k)) { out.push(f); } }
        }
        out
    }
    fn new_file(&mut self, at: String, text: String) -> Result<(), String> { if self.root.join(&at).exists() || self.now.contains_key(&at) { return Err(format!("{at} is there already")); } self.now.insert(at, text); Ok(()) }
    pub fn write(&self) -> Result<(), String> { for (at, t) in &self.now { if self.was.get(at) != Some(t) { std::fs::write(self.root.join(at), t).map_err(|e| format!("{at}: {e}, and what is above it in the alphabet is written"))?; } } Ok(()) }
    /// Every line that is new, and where.
    pub fn changed(&self) -> Vec<String> {
        let mut out = vec![];
        for (at, t) in &self.now {
            let Some(was) = self.was.get(at) else { out.push(format!("{at}: new, {} lines", t.lines().count())); continue };
            let old: std::collections::HashSet<&str> = was.lines().collect();
            for (i, l) in t.lines().enumerate().filter(|l| !old.contains(l.1)) { let l = l.trim(); out.push(format!("{at}:{}: {}", i + 1, l.chars().take(150).collect::<String>())); }
        }
        out
    }

    /// Puts `item` on a line of its own at the end of the list that opens with the first `open` after `from`. If the list says
    /// how long it is, right after `from`, it is one longer.
    fn grow(&mut self, at: &str, from: &str, open: char, item: &str) -> Result<(), String> {
        let t = self.file(at)?;
        let mut i = once(t, from).map_err(|e| format!("{at}: {e}"))? + from.len();
        let digits = t[i..].bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 { let n: usize = t[i..i + digits].parse().map_err(|_| "a length")?; t.replace_range(i..i + digits, &(n + 1).to_string()); i += t[i..].find('=').ok_or(format!("{at}: `{from}` has no value"))?; }
        // The anchor may end with what opens the list.
        let a = if from.ends_with(open) { i - 1 } else { i + t[i..].find(open).ok_or(format!("{at}: nothing opens after `{from}`"))? };
        let e = closes(t, a).ok_or(format!("{at}: `{from}` never closes"))?;
        let start = t[..a].rfind('\n').map_or(0, |n| n + 1);
        let indent: String = t[start..].chars().take_while(|c| *c == ' ').collect();
        let body = t[a + 1..e].trim_end();
        let comma = if item.ends_with(',') && !body.is_empty() && !body.ends_with(',') { "," } else { "" };
        let new = format!("{comma}\n{indent}    {item}\n{indent}");
        let end = a + 1 + body.len();
        t.replace_range(end..e, &new);
        Ok(())
    }
    /// Takes those two out of a list of the laws, whichever of them is named first.
    fn struck(&mut self, list: &str, a: Stuff, b: Stuff) -> Result<(), String> {
        let t = self.file(LAWS)?;
        let from = once(t, list).map_err(|e| format!("{LAWS}: {e}"))? + list.len();
        for (a, b) in [(a, b), (b, a)] {
            let end = closes(t, from - 1).ok_or(format!("{LAWS}: `{list}` never closes"))?;
            let is = format!("({a:?}, {b:?}");
            let Some(i) = t[from..end].match_indices(&is).map(|m| from + m.0).find(|i| t[i + is.len()..].starts_with([',', ')'])) else { continue };
            let mut e = closes(t, i).ok_or(format!("{LAWS}: {is} never closes"))? + 1;
            if t[e..].starts_with(',') { e += 1; }
            // One that has a line to itself takes the line with it.
            let line = t[..i].rfind('\n').map_or(0, |n| n + 1);
            if t[line..i].trim().is_empty() && t[e..].starts_with('\n') { t.replace_range(line..=e, ""); }
            else if t[e..].starts_with(' ') { t.replace_range(i..=e, ""); }
            else { let i = t[..i].trim_end().len(); t.replace_range(i..e, ""); }
        }
        Ok(())
    }
    /// Every `match` that names all stuffs one by one has no answer for another: it goes with the one it is like. Says how many
    /// there were.
    fn answered(&mut self, of: Stuff, camel: &str) -> Result<usize, String> {
        let mut n = 0;
        for f in self.all(&["rs"]) {
            let at = f.strip_prefix(&self.root).unwrap_or(&f).display().to_string();
            // This program speaks of them as text.
            if at.contains("/examples/make/") || !self.file(&at)?.contains("Stuff") { continue; }
            let t = self.file(&at)?;
            let mut from = 0;
            while let Some(i) = t[from..].find("match ").map(|i| from + i) {
                from = i + 6;
                let Some(open) = t[i..].find('{').map(|k| i + k) else { break };
                let Some(arms) = arms(t, open) else { continue };
                // A remark over an arm may speak of a stuff that the arm is not about.
                let arms: Vec<(usize, String)> = arms.into_iter().map(|a| (a.start, unremarked(&t[a]))).collect();
                let said = |w: &str| arms.iter().any(|a| word(&a.1, w).is_some());
                if said(camel) || !Stuff::ALL.iter().all(|s| said(&format!("{s:?}"))) { continue; }
                let is = format!("{of:?}");
                let Some(k) = arms.iter().find_map(|a| word(&a.1, &is).map(|k| a.0 + k)) else { continue };
                let first = if t[..k].ends_with("Stuff::") { "Stuff::" } else { "" };
                t.insert_str(k + is.len(), &format!(" | {first}{camel}"));
                n += 1;
            }
        }
        Ok(n)
    }
    /// Puts a name at the end of one of the lists of names in the test of the codex.
    fn paged(&mut self, of: &str, camel: &str) -> Result<(), String> {
        let t = self.file(PAGES)?;
        let i = once(t, &format!("in all!({of}: ")).map_err(|e| format!("{PAGES}: {e}"))?;
        let e = i + t[i..].find(')').ok_or(format!("{PAGES}: the list never closes"))?;
        t.insert_str(e, &format!(" {camel}"));
        Ok(())
    }
    fn taken(&mut self, at: &str, list: &str, camel: &str) -> Result<(), String> {
        let t = self.file(at)?;
        let a = once(t, list).map_err(|e| format!("{at}: {e}"))? + list.len() - 1;
        let e = closes(t, a).ok_or("it never closes")?;
        if t[a..e].split(|c: char| !c.is_alphanumeric()).any(|w| w == camel) { return Err(format!("there is a {camel} already")); }
        Ok(())
    }

    pub fn creature(&mut self, name: &str, like: Option<&str>) -> Result<Done, String> {
        let (camel, said) = names(name)?;
        self.taken(BODIES, "\nfigures! {", &camel)?;
        self.taken(MAP, "pub enum MobKind {", &camel)?;
        let text = match like {
            None => self.file("crates/matter/sheets/draft.txt")?.clone(),
            Some(l) => { let f = sheet::figure(l).ok_or(format!("no figure is called {l}"))?; sheet::of(f).map_or(format!("like {l}\n"), |s| s.text.clone()) }
        };
        // Its own remark, and its own name for whoever it has killed.
        let mut lines: Vec<String> = text.lines().skip_while(|l| l.starts_with('#')).filter(|l| !l.starts_with("who ")).map(String::from).collect();
        lines.insert(0, format!("# {}: say here what is new about it.", said));
        lines.insert(2.min(lines.len()), format!("who {} {said}", if said.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }));
        let text = lines.join("\n") + "\n";
        let s = sheet::Sheet::read(&text).map_err(|e| format!("what it is made from does not read: {e}"))?;
        gem_core::kept::read(&s).map_err(|e| format!("what it is made from does not read: {e}"))?;
        self.new_file(format!("crates/matter/sheets/{name}.txt"), text)?;
        self.grow(BODIES, "\nfigures! {", '{', &camel)?;
        self.grow(SHEET, "    kept! {", '{', &format!("{camel} \"{name}\""))?;
        self.grow(MAP, "pub enum MobKind {", '{', &format!("{camel},"))?;
        self.grow(KEPT, "pub const KEPT: &[(MobKind, Figure)] = &[", '[', &format!("(MobKind::{camel}, Figure::{camel}),"))?;
        let t = self.file(TRIES)?;
        let from = "pub const MOBS: [MobKind; ";
        let i = once(t, from)? + from.len();
        let n = t[i..].chars().take_while(char::is_ascii_digit).collect::<String>();
        self.grow(TRIES, from, '[', &format!("{camel},"))?;
        // The order is that of the list above it.
        let t = self.file(TRIES)?;
        let f = once(t, "pub const fn listed(")?;
        let m = f + t[f..].find("match ").ok_or("`listed` matches nothing")?;
        let head = t[f..m + t[m..].find('{').ok_or("`listed` matches nothing")? + 1].to_string();
        self.grow(TRIES, &head, '{', &format!("{camel} => {n},"))?;
        // A letter for the plan of a floor: one of its own name if that is free.
        let used: Vec<char> = self.file(PLAN)?.split("    mob(").skip(1).filter_map(|r| r.split('\'').nth(1)?.chars().next()).collect();
        let l = camel.to_uppercase().chars().chain('A'..='Z').chain('0'..='9').chain('a'..='z').find(|c| !used.contains(c)).ok_or("every letter of the plan of a floor is taken")?;
        self.grow(PLAN, "pub const MOBS: &[(MobKind, Look)] = { use MobKind::*; &[", '[', &format!("mob({camel}, '{l}', BONE[4]),"))?;
        self.paged("MobKind", &camel)?;
        Ok(Done(format!("{camel} is a creature. What it is: crates/matter/sheets/{name}.txt. It is in the lab at once; it lives on a floor when `homes` and `most` say so.")))
    }

    pub fn room(&mut self, name: &str, like: Option<&str>) -> Result<Done, String> {
        let (camel, said) = names(name)?;
        self.taken(MADE, "pub enum Made {", &camel)?;
        let text = match like {
            None => self.file("crates/core/rooms/draft.txt")?.clone(),
            Some(l) => { let m = gem_core::made::Made::named(l).ok_or(format!("no room is called {l}"))?; gem_core::plans::of(m).ok_or(format!("{l} is written in Rust, and there is no sheet to begin with"))?.text.clone() }
        };
        let body: Vec<&str> = text.lines().skip_while(|l| l.starts_with('#')).collect();
        let text = format!("# {said}: say here what is wrong with it and how it can be used.\n{}\n", body.join("\n"));
        gem_core::plans::read(&text).map_err(|e| format!("what it is made from does not read: {e}"))?;
        self.new_file(format!("crates/core/rooms/{name}.txt"), text)?;
        self.grow(MADE, "pub enum Made {", '{', &format!("{camel},"))?;
        self.grow(MADE, "pub const ALL: [Made; ", '[', &format!("Made::{camel},"))?;
        self.grow(PLANS, "const KEPT: &[(Made, &str, &str)] = &[", '[', &format!("(Made::{camel}, \"{name}\", include_str!(\"../rooms/{name}.txt\")),"))?;
        self.grow(SCENE, "pub const ALL: [Place; ", '[', &format!("Place::Made(Made::{camel}),"))?;
        Ok(Done(format!("{camel} is a room. What is in it: crates/core/rooms/{name}.txt. `cargo test -p gem_core --test made` says whether enough floors have it and whether it is fair there.")))
    }

    pub fn stuff(&mut self, name: &str, like: &str) -> Result<Done, String> {
        let (camel, said) = names(name)?;
        let of = sheet::stuff(like).ok_or(format!("no stuff is called {like}"))?;
        self.taken(BODIES, "pub enum Stuff {", &camel)?;
        if Stuff::ALL.len() >= MOST { return Err(format!("the rules keep sets of stuffs in {MOST} bits, and there are as many")); }
        self.grow(BODIES, "pub enum Stuff {", '{', &format!("{camel},"))?;
        self.grow(BANK, "pub const ALL: [Stuff; ", '[', &format!("Stuff::{camel},"))?;
        // What turns into something else and back does so with one other: that stays with the one it was made from.
        let row = trial::printed(None, of).replacen(&format!("Stuff::{of:?} =>"), &format!("Stuff::{camel} =>"), 1).replacen(&format!("name: {:?}", of.written().name), &format!("name: {said:?}"), 1);
        let row = no_turning(&row);
        // In the air it goes by a name of its own.
        let row = match of.written().airs { Some(a) => row.replacen(&format!("Airs {{ name: {:?}", a.name), &format!("Airs {{ name: {:?}", format!("{said} fumes")), 1), None => row };
        let t = self.file(BANK)?;
        let f = once(t, "pub const fn written(self)")?;
        let head = t[f..f + t[f..].find("match self {").ok_or("`written` matches nothing")? + "match self {".len()].to_string();
        self.grow(BANK, &head, '{', &row)?;
        // What it does with every other follows from its rows. Only where the game has the one it is like otherwise than the laws, it has this so too.
        let own = |s: Stuff| if s == of { camel.clone() } else { format!("{s:?}") };
        let late: Vec<String> = LATE.iter().filter(|m| m.0 == of || m.1 == of).map(|m| format!("({}, {}),", own(m.0), own(m.1))).collect();
        let other: Vec<String> = OWN.iter().filter(|m| m.0 == of || m.1 == of).map(|m| format!("({}, {}, Meet::{:?}),", own(m.0), own(m.1), m.2)).collect();
        for (list, all) in [(NOTHING, &late), (ELSE, &other)] { if !all.is_empty() { self.grow(LAWS, list, '[', &format!("// As it is with {}.\n    {}", of.written().name, all.join(" ")))?; } }
        let rgb = self.apart()?;
        self.paged("Stuff", &camel)?;
        let lists = self.answered(of, &camel)?;
        self.grow(LENS, "const STUFFS: [[u8; 3]; ", '[', &format!("{rgb:?},"))?;
        let rest = format!("Stuff::{of:?}");
        Ok(Done(format!("{camel} is a stuff: a row, {lists} lists that leave nobody out, and a colour in the lens. What it does with the others the laws say, by its rows in bank.rs, goes.rs and kin.rs{}. Nothing is made of it yet: pour or paint it in the lab. Rules that ask for {rest} by name do not mean it (`make where {of:?}`).", match late.len() + other.len() { 0 => String::new(), n => format!(", but for {n} lines in laws.rs") })))
    }
    /// A colour for the lens that is far from all the others.
    fn apart(&mut self) -> Result<[u8; 3], String> {
        let t = self.file(LENS)?;
        let i = once(t, "const STUFFS: ")?;
        let a = i + t[i..].find("= [").ok_or("no colours")? + 2;
        let e = closes(t, a).ok_or("it never closes")?;
        let n: Vec<f32> = t[a..e].split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
        let far = |c: [f32; 3]| n.chunks(3).map(|o| (0..3).map(|k| (o[k] - c[k]).powi(2)).sum::<f32>()).fold(f32::MAX, f32::min);
        let all = (0..512).map(|i| [i % 8, i / 8 % 8, i / 64].map(|k| 20. + k as f32 * 33.));
        all.max_by(|a, b| far(*a).total_cmp(&far(*b))).map(|c| c.map(|v| v as u8)).ok_or("no colour is left".into())
    }

    /// What a line of the lab has other than the bank, written into the bank.
    pub fn bank(&mut self, line: &str) -> Result<Done, String> {
        let one = |w: &str| sheet::stuff(w).ok_or(format!("no stuff is called {w}"));
        let mut rows = None;
        for w in line.split_whitespace() {
            let v: Vec<&str> = w.split_once('=').map_or(vec![], |w| w.1.split(',').collect());
            match (w.split('=').next(), &v[..]) {
                (Some("row"), [s, n, to]) => rows = Some(trial::with(rows, one(s)?, trial::Number::named(n).ok_or(format!("no number is called {n}"))?, to.parse().map_err(|_| format!("{to} is no number"))?).ok_or(format!("the bank could not be so: {w}"))?),
                (Some("meet"), [a, b, how]) => rows = Some(trial::meeting(rows, one(a)?, one(b)?, trial::said(how).ok_or(format!("nothing is called {how}"))?).ok_or(format!("the bank could not be so: {w}"))?),
                (Some("row" | "meet"), _) => return Err(format!("{w} is not whole")),
                _ => {}
            }
        }
        let mut of: Vec<Stuff> = trial::changes(rows).iter().map(|c| c.0).collect();
        of.dedup();
        let met = trial::met(rows);
        if of.is_empty() && met.is_empty() { return Err("that is the bank as it is".into()); }
        for s in &of {
            let t = self.file(BANK)?;
            let f = once(t, "pub const fn written(self)")?;
            let is = format!("            Stuff::{s:?} => const {{");
            let i = f + t[f..].find(&is).ok_or(format!("{BANK}: there is no row for {s:?}"))? + 12;
            let e = closes(t, i + t[i..].find('{').expect("it is what was looked for")).ok_or("it never closes")?;
            t.replace_range(i..e + 2, &trial::printed(rows, *s));
        }
        for (a, b, how) in &met {
            // The laws come first: a line stands only where they say something else.
            for list in [NOTHING, ELSE] { self.struck(list, *a, *b)?; }
            let by = laws::law(*a, *b);
            match how {
                Some(h) if by != Some((*h, true)) => self.grow(LAWS, ELSE, '[', &trial::row_of(*a, *b, *h))?,
                None if let Some((_, first)) = by => { let (a, b) = if first { (a, b) } else { (b, a) }; self.grow(LAWS, NOTHING, '[', &format!("({a:?}, {b:?}),"))?; }
                _ => {}
            }
        }
        Ok(Done(format!("It is written: {} rows, {} meetings.{}", of.len(), met.len(), if of.is_empty() { "" } else { " The laws read the numbers as well, so what a row does with others may have changed: `cargo test -p gem_matter --test laws`." })))
    }

    /// Every line of the source that has the name in it as a word, in any of the ways it is written.
    pub fn places(&self, name: &str) -> Vec<String> {
        let mut out = vec![];
        for f in self.all(&["rs", "txt", "wgsl"]) {
            let Ok(t) = std::fs::read_to_string(&f) else { continue };
            for (i, l) in t.lines().enumerate().filter(|l| l.1.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w.eq_ignore_ascii_case(name))) { out.push(format!("{}:{}: {}", f.strip_prefix(&self.root).unwrap_or(&f).display(), i + 1, l.trim().chars().take(150).collect::<String>())); }
        }
        out
    }
}
fn no_turning(row: &str) -> String {
    let mut t = row.to_string();
    for k in ["melts: Some(", "freezes: Some(", "bakes: Some("] { if let Some(i) = t.find(k) { let a = i + k.len() - 1; if let Some(e) = closes(&t, a) { t.replace_range(i + k.len() - 5..=e, "None"); } } }
    t
}
