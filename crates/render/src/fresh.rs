//! Shaders out of a checkout's files instead of the ones built in, to look at a change without compiling. Only with the feature
//! `look`, which nothing a player gets is built with: there `source` is the text that was built in, and this file is not.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static FRESH: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

/// The text of a shader: the checkout's, once `from` has read one.
pub(crate) fn source(name: &str, baked: &'static str) -> &'static str { FRESH.get().and_then(|f| f.get(name).copied()).unwrap_or(baked) }
/// With shaders of somebody's own, nothing is quietly done without because the card refused one.
pub(crate) fn strict() -> bool { FRESH.get().is_some() }

macro_rules! files { ($($f:literal)+) => { [$(($f, include_str!(concat!("shaders/", $f, ".wgsl")))),+] } }
/// Every file there is, as it was built in.
const FILES: [(&str, &str); 36] = files!["above" "air" "bloom" "clouds" "common" "compose" "dug" "ether_copy" "ether_mote" "ether_plane" "ether_pour" "final" "fx" "gaze" "grain" "grass" "hand" "high_floor" "hole" "land" "level" "level_floor" "light" "loads" "reach" "rock" "roof" "sky" "stars" "stream" "swarm_draw" "swarm_step" "ui" "weapon_mesh" "weather" "window"];
/// Which files a shader was put together from, read off its text: so whoever adds one says it once, in `SHADERS`.
fn parts(name: &str, mut baked: &str) -> Vec<&'static str> {
    let mut out = vec![];
    while !baked.is_empty() {
        let (f, rest) = FILES.iter().find_map(|(f, t)| Some((*f, baked.strip_prefix(t)?))).unwrap_or_else(|| panic!("{name} has a file in it that is not in `fresh::FILES`"));
        out.push(f);
        baked = rest.strip_prefix('\n').unwrap_or(rest);
    }
    out
}

/// Reads and checks every shader of a checkout, before there is a renderer. Says which are not as they were built in; or, one to
/// a line, what is wrong with them and where. What a checkout has no file for stays as it was built in.
pub fn from(checkout: &Path) -> Result<Vec<String>, String> {
    let dir = checkout.join("crates/render/src/shaders");
    if !dir.is_dir() { return Err(format!("{}: no shaders there", dir.display())); }
    let read = |f: &str| { let p = dir.join(format!("{f}.wgsl")); match std::fs::read_to_string(&p) { Ok(t) => Ok(Some(t)), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None), Err(e) => Err(format!("{}: {e}", p.display())) } };
    let (mut now, mut all, mut said, mut wrong) = (HashMap::new(), HashMap::new(), vec![], vec![]);
    for (f, was) in FILES {
        let own = read(f)?.unwrap_or_else(|| was.into());
        if own != was { said.push(f.to_string()); }
        now.insert(f, own);
    }
    for (name, baked) in crate::gpu::SHADERS.into_iter().chain(crate::ether::SHADERS) {
        let own: Vec<(&str, &str)> = parts(name, baked).into_iter().map(|f| (f, now[f].as_str())).collect();
        let text = put_together(&own);
        for w in check(&text, &dir, &own) { if !wrong.contains(&w) { wrong.push(w); } }
        all.insert(name, &*text.leak());
    }
    if !wrong.is_empty() { return Err(wrong.join("\n")); }
    let colours = checkout.join("crates/render/src/palette.txt");
    if let Ok(t) = std::fs::read_to_string(&colours) {
        if t != crate::palette::BUILT_IN { said.push("palette.txt".into()); }
        crate::palette::from_text(&t).map_err(|e| format!("{}:{e}", colours.display()))?;
    }
    let _ = FRESH.set(all);
    Ok(said)
}

fn put_together(parts: &[(&str, &str)]) -> String { parts.iter().map(|p| format!("{}\n", p.1)).collect() }

/// The same questions the test in `lib.rs` asks, but for the translation to WebGL.
fn check(text: &str, dir: &Path, parts: &[(&str, &str)]) -> Vec<String> {
    // Whose line it is, of the files that were put together.
    let at = |mut line: usize| -> (PathBuf, usize) {
        for (f, t) in parts { let n = t.matches('\n').count() + 1; if line <= n { return (dir.join(format!("{f}.wgsl")), line); } line -= n; }
        (dir.join("the end"), line)
    };
    let say = |span: Option<naga::Span>, what: String| {
        let Some(l) = span.filter(|s| s.is_defined()).map(|s| s.location(text)) else { return format!("{}: error: {what}", dir.join(format!("{}.wgsl", parts.last().map_or("", |p| p.0))).display()) };
        let (path, line) = at(l.line_number as usize);
        format!("{}:{line}:{}: error: {what}\n    {}", path.display(), l.line_position, text.lines().nth(l.line_number as usize - 1).unwrap_or("").trim())
    };
    let module = match naga::front::wgsl::parse_str(text) {
        Ok(m) => m,
        Err(e) => { let first = e.labels().next().map(|l| l.0); return vec![say(first, e.message().to_string())]; }
    };
    match naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module) {
        Ok(_) => vec![],
        Err(e) => {
            let mut what = e.as_inner().to_string();
            let mut why = std::error::Error::source(e.as_inner());
            while let Some(w) = why { what += &format!(": {w}"); why = w.source(); }
            // The last place named is the closest to it.
            let span = e.spans().last().map(|s| s.0);
            vec![say(span, what)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_the_shaders_that_were_built_in() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut disk: Vec<_> = std::fs::read_dir(root.join("src/shaders")).unwrap().map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|s| s == "wgsl")).map(|p| p.file_stem().unwrap().to_string_lossy().into_owned()).collect();
        disk.sort();
        assert_eq!(disk, FILES.map(|(name, _)| name));
        assert_eq!(from(root.ancestors().nth(2).unwrap()), Ok(vec![]));
    }

    /// In any of the files, and whether it is the grammar that is wrong or the sense.
    #[test]
    fn a_fault_is_named_by_its_own_file_and_line() {
        let common = "fn a() -> f32 { return 1.0; }\n";
        let faults = |common: &str, mid: &str, own: &str| { let p = [("common", common), ("mid", mid), ("own", own)]; check(&put_together(&p), Path::new("s"), &p) };
        let says = |common: &str, mid: &str, own: &str, place: &str| { let w = faults(common, mid, own); assert!(w.len() == 1 && w[0].starts_with(place), "{w:?}"); };
        assert!(faults(common, "", "fn b() -> f32 { return a(); }").is_empty());
        says(common, "", "\nfn b() -> f32 { return nobody; }", "s/own.wgsl:2:");
        says(common, "", "fn b() -> f32 {\n    return 1.0 +;\n}", "s/own.wgsl:2:");
        says(common, "\n\nfn b() -> f32 { return vec2f(1.0); }\n", "fn c() {}", "s/mid.wgsl:3:");
        says("\nfn a() -> f32 { return 1u; }\n", "", "fn b() {}", "s/common.wgsl:2:");
    }
}
