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

/// The file a shader is in, after `common`.
fn file(name: &str) -> String { if name == "swarm" { "swarm_draw".into() } else { name.replace(' ', "_") } }

/// Reads and checks every shader of a checkout, before there is a renderer. Says which are not as they were built in; or, one to
/// a line, what is wrong with them and where. What a checkout has no file for stays as it was built in.
pub fn from(checkout: &Path) -> Result<Vec<String>, String> {
    let dir = checkout.join("crates/render/src/shaders");
    if !dir.is_dir() { return Err(format!("{}: no shaders there", dir.display())); }
    let read = |f: &str| { let p = dir.join(format!("{f}.wgsl")); match std::fs::read_to_string(&p) { Ok(t) => Ok(Some(t)), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None), Err(e) => Err(format!("{}: {e}", p.display())) } };
    let baked_common = include_str!("shaders/common.wgsl");
    let common = read("common")?.unwrap_or_else(|| baked_common.into());
    let (mut all, mut said, mut wrong) = (HashMap::new(), vec![], vec![]);
    if common != baked_common { said.push("common".to_string()); }
    for (name, baked) in crate::gpu::SHADERS.into_iter().chain(crate::ether::SHADERS) {
        let f = file(name);
        let was = &baked[baked_common.len() + 1..];
        let own = read(&f)?;
        let own = own.as_deref().unwrap_or(was);
        if own.trim_end() != was.trim_end() { said.push(f.clone()); }
        let text = format!("{common}\n{own}\n");
        for w in check(&text, &dir, &common, &f) { if !wrong.contains(&w) { wrong.push(w); } }
        all.insert(name, &*text.leak());
    }
    if !wrong.is_empty() { return Err(wrong.join("\n")); }
    let _ = FRESH.set(all);
    Ok(said)
}

/// The same questions the test in `lib.rs` asks, but for the translation to WebGL.
fn check(text: &str, dir: &Path, common: &str, own: &str) -> Vec<String> {
    // Whose line it is, of the two files that were put together.
    let ahead = common.matches('\n').count() + 1;
    let at = |line: usize| -> (PathBuf, usize) { if line > ahead { (dir.join(format!("{own}.wgsl")), line - ahead) } else { (dir.join("common.wgsl"), line) } };
    let say = |span: Option<naga::Span>, what: String| {
        let Some(l) = span.filter(|s| s.is_defined()).map(|s| s.location(text)) else { return format!("{}: error: {what}", dir.join(format!("{own}.wgsl")).display()) };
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
    fn the_files_are_the_shaders_that_were_built_in() { assert_eq!(from(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")), Ok(vec![])); }

    /// In either file, and whether it is the grammar that is wrong or the sense.
    #[test]
    fn a_fault_is_named_by_its_own_file_and_line() {
        let common = "fn a() -> f32 { return 1.0; }\n";
        let says = |common: &str, own: &str, place: &str| { let t = format!("{common}\n{own}\n"); let w = check(&t, Path::new("s"), common, "own"); assert!(w.len() == 1 && w[0].starts_with(place), "{w:?}"); };
        assert!(check(&format!("{common}\nfn b() -> f32 {{ return a(); }}\n"), Path::new("s"), common, "own").is_empty());
        says(common, "\nfn b() -> f32 { return nobody; }", "s/own.wgsl:2:");
        says(common, "fn b() -> f32 {\n    return 1.0 +;\n}", "s/own.wgsl:2:");
        says(common, "\n\nfn b() -> f32 { return vec2f(1.0); }", "s/own.wgsl:3:");
        says("\nfn a() -> f32 { return 1u; }\n", "fn b() {}", "s/common.wgsl:2:");
    }
}
