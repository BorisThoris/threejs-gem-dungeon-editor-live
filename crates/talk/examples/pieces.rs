//! The table of what has to be recorded: `cargo run -p gem_talk --example pieces > pieces.tsv`. With names, only for those.
use gem_talk::{Who, pieces::*};

fn main() {
    let names: Vec<String> = std::env::args().skip(1).collect();
    println!("id\tspeaker\ttext\treadings\tplace\tlongest_s\trules");
    for who in Who::ALL.into_iter().filter(|w| names.is_empty() || names.iter().any(|n| n == w.name())) { for p in pieces(who) {
        let mut places: Vec<&str> = p.places.iter().map(|p| match p { Place::Whole => "whole", Place::Opening => "opening", Place::Ending => "ending" }).collect();
        places.sort_unstable();
        println!("{}\t{}\t{}\t{}\t{}\t{:.1}\t{}", p.id, who.name(), p.text, p.readings.iter().map(|r| r.name()).collect::<Vec<_>>().join(","), places.join("+"), p.longest(), p.rules.join(","));
    } }
}
