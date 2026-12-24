//! What a thing does is to come from what it is made of and how that is, and not from what it is called. These are the lines in
//! the files of matter that ask for a kind all the same. The number may only fall: whoever takes some away writes the new one here.
//! A line that has to ask says why, with `kind:` in a comment at its end, and is not counted.

const MOST: [(&str, &str, usize); 7] = [
    ("ether", include_str!("../src/ether.rs"), 24),
    ("props", include_str!("../src/props.rs"), 14),
    ("support", include_str!("../src/support.rs"), 11),
    ("green", include_str!("../src/green.rs"), 7),
    ("growth", include_str!("../src/growth.rs"), 4),
    ("shards", include_str!("../src/shards.rs"), 2),
    ("wet", include_str!("../src/wet.rs"), 1),
];
/// `stance` is the table of which shape a kind has, and no rule: it grows with every piece of furniture.
fn asks(text: &str) -> Vec<(usize, &str)> {
    let game = text.split("#[cfg(test)]").next().unwrap_or(text);
    let mut table = false;
    game.lines().enumerate().filter(|(_, l)| { table = l.starts_with("pub fn stance(") || table && *l != "}"; !table }).map(|(i, l)| (i + 1, l.trim())).filter(|(_, l)| !l.starts_with("//") && !l.starts_with("use ") && (l.contains("ThingKind") || l.contains("MobKind")) && !l.contains("// kind:")).collect()
}
#[test]
fn ever_fewer_rules_ask_what_a_thing_is_called() {
    for (file, text, most) in MOST {
        let found = asks(text);
        assert!(found.len() <= most, "{file}.rs asks for a kind in {} lines, and {most} is the most. Ask the stuff or the anatomy, or say why with `// kind:`.\n{found:#?}", found.len());
        if found.len() < most { println!("{file}.rs: {} now, so {most} can be lowered", found.len()); }
    }
}
