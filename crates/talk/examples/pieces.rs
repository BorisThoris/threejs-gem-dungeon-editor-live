//! The table of everything that can be said: `cargo run -p gem_talk --example pieces > pieces.tsv`. With names, only for those.
use gem_talk::{Who, pieces::*};

fn main() {
    let names: Vec<String> = std::env::args().skip(1).collect();
    println!("id\tspeaker\ttext\treadings\tplace\tlongest_s\trules");
    if names.iter().any(|n| n == "--yard") {
        use gem_core::folk::{OUTFITTER, PEOPLE};
        for who in PEOPLE.iter().chain([&OUTFITTER]) {
            for text in who.voice_lines().collect::<std::collections::BTreeSet<_>>() {
                println!("{}_{:08x}\t{}\t{}\tcalm\twhole\t{:.1}\tyard", who.name.to_lowercase(),
                    gem_core::rng::hash(text), who.name, text, gem_talk::talk::takes(text.chars().count()) * 1.3);
            }
        }
        return;
    }
    for who in Who::ALL.into_iter().filter(|w| names.is_empty() || names.iter().any(|n| n == w.name())) { for p in pieces(who) {
        let mut places: Vec<&str> = p.places.iter().map(|p| match p { Place::Whole => "whole", Place::Opening => "opening", Place::Ending => "ending" }).collect();
        places.sort_unstable();
        println!("{}\t{}\t{}\t{}\t{}\t{:.1}\t{}", p.id, who.name(), p.text, p.readings.iter().map(|r| r.name()).collect::<Vec<_>>().join(","), places.join("+"), p.longest(), p.rules.join(","));
    } }
}
