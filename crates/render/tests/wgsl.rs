//! What browsers refuse and naga lets through. A pipeline Chrome will not build takes the whole picture with it.

/// The first line where `&&` and `||` meet without brackets between them: WGSL has no order for the two.
fn muddled(source: &str) -> Option<usize> {
    let mut seen = vec![(false, false)];
    for (n, line) in source.lines().enumerate() {
        let line = line.split("//").next().unwrap().as_bytes();
        for (i, c) in line.iter().enumerate() {
            let pair = line.get(i + 1) == Some(c);
            let top = seen.last_mut().unwrap();
            match c {
                b'(' | b'[' => seen.push((false, false)),
                b')' | b']' => { seen.pop(); if seen.is_empty() { seen.push((false, false)); } }
                b';' | b'{' | b'}' | b',' => *top = (false, false),
                b'&' if pair => top.0 = true,
                b'|' if pair => top.1 = true,
                _ => {}
            }
            if seen.last() == Some(&(true, true)) { return Some(n + 1); }
        }
    }
    None
}

#[test]
fn and_never_meets_or_without_brackets() {
    // The line that turned the first web preview black.
    assert_eq!(muddled("let a = b;\nif (solid || n.z < t * 8.0 && p.z >= t - 0.02) {"), Some(2));
    assert_eq!(muddled("if (x || (y && z)) { let q = a && b; }"), None);
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders");
    for f in std::fs::read_dir(dir).unwrap() {
        let f = f.unwrap().path();
        if let Some(line) = muddled(&std::fs::read_to_string(&f).unwrap()) { panic!("{}:{line} mixes && and || without brackets", f.display()); }
    }
}
