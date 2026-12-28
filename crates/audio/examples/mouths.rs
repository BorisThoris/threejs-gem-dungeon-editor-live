//! Everybody who makes a noise with a throat, into files, dry: `cargo run --release -p gem_audio --example mouths -- <folder>`.
//! First a grunt and two syllables; then phrases, in each mood; then the cries. `list.tsv` says which is which.
use gem_audio::babble::{Words, speak};
use gem_audio::cry::{Sung, alone};
use gem_audio::dsp::BLOCK;
use gem_audio::throat::{Feels, Throat};
use gem_audio::mouth::{Mouth, Score};
use gem_core::rng::hash;
use gem_matter::Figure;
use std::{fs, path::Path, time::Instant};

const SR: f32 = 48000.;
fn save(dir: &Path, name: &str, s: &[f32]) {
    let mut b = b"RIFF".to_vec();
    b.extend((36 + s.len() as u32 * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    for x in [16u32, 0x1_0001, SR as u32, SR as u32 * 2, 0x10_0002] { b.extend(x.to_le_bytes()); }
    b.extend(b"data");
    b.extend((s.len() as u32 * 2).to_le_bytes());
    for x in s { b.extend(((x.clamp(-1., 1.) * 32767.) as i16).to_le_bytes()); }
    fs::write(dir.join(format!("{name}.wav")), b).unwrap();
}
fn sing(score: &Score, t: &Throat) -> Vec<f32> {
    let (mut v, mut out) = (Mouth::new(SR), vec![]);
    v.begin(0., t, 5);
    while !v.done(score) { let mut b = [0.; BLOCK]; v.run(score, t, &mut b); out.extend(b); }
    out
}
fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    let dir = Path::new(&dir);
    fs::create_dir_all(dir).unwrap();
    let mut score = Box::new(Score::default());
    let (mut list, mut secs, from) = (String::new(), 0., Instant::now());
    let mut put = |name: String, what: &str, s: Vec<f32>| { secs += s.len() as f32 / SR; save(dir, &name, &s); list += &format!("{name}\t{what}\n"); };
    let named = |n: &str, f| Throat { seed: hash(n), ..Throat::of(f, None, hash(n)) };
    let who = [("nine", named("Nine", Figure::Bonehand)), ("four", named("Four", Figure::Bonehand)), ("pell", named("Pell", Figure::Shopkeeper)), ("orra", named("Orra", Figure::Smith)), ("bram", named("Bram", Figure::Lamplighter)), ("ilse", named("Ilse", Figure::Watcher)), ("marek", named("Marek", Figure::Outfitter)), ("shopkeeper", Throat::of(Figure::Shopkeeper, None, 1)), ("golem", Throat::of(Figure::Golem, None, 2)), ("slime", Throat::of(Figure::Slime, None, 3)), ("prism", Throat::of(Figure::Prism, None, 4))];
    for (name, t) in who {
        println!("{name} {t:?}");
        put(format!("{name}_2_grunt"), "a grunt", alone(Sung::Hurt, &t, SR, 4));
        for (n, text) in [("3_two", "Hello."), ("4_calm", "Dry wood, then damp, then green. Never the other way about."), ("5_asks", "Did you hear that?"), ("6_shout", "Water, Four! Get in it!")] {
            let shouts = n == "6_shout";
            let t = t.feels(Feels { raised: if shouts { 0.8 } else { 0. }, ..Feels::default() }).speaking();
            speak(&mut score, &Words::new(text), &t, f32::MAX);
            put(format!("{name}_{n}"), text, sing(&score, &t));
        }
        let text = "Somebody is in here with us.";
        for (n, f) in [("7_afraid", Feels { afraid: 1., ..Feels::default() }), ("8_low", Feels { raised: -0.8, ..Feels::default() }), ("9_hurt", Feels { hurt: 1., tired: 0.6, ..Feels::default() })] {
            let t = t.feels(f).speaking();
            speak(&mut score, &Words::new(text), &t, f32::MAX);
            put(format!("{name}_{n}"), text, sing(&score, &t));
        }
    }
    use Sung::*;
    for (f, all) in [(Figure::Rat, vec![Squeak, Hurt, Dying]), (Figure::Toad, vec![Croak]), (Figure::Bat, vec![Squeak, Giggle]), (Figure::Harrier, vec![Shriek, Stoop, Dying]), (Figure::Warden, vec![Roar, Growl, Bark, Dying]),
        (Figure::Keeper, vec![Growl, Hurt, Dying]), (Figure::Crown, vec![Roar, Growl, Dying]), (Figure::Golem, vec![Call, Bark, Dying]), (Figure::Husk, vec![Moan, Hurt]), (Figure::Reaper, vec![Wail, Shriek]), (Figure::Cutpurse, vec![Giggle, Yelp]),
        (Figure::Slime, vec![Call, Bark]), (Figure::Bonehand, vec![Growl, Hurt, Dying]), (Figure::Ironhand, vec![Growl, Hurt]), (Figure::Clockwork, vec![Call, Bark, Dying]), (Figure::Cinder, vec![Call, Bark, Dying]), (Figure::Prism, vec![Call, Hurt, Dying]),
        (Figure::Briar, vec![Growl, Bark, Dying]), (Figure::Mimic, vec![Growl, Yelp, Dying]), (Figure::Vagrant, vec![Hurt, Cough, Dying])] {
        let (t, name) = (Throat::of(f, None, 1), format!("{f:?}"));
        for c in all { put(format!("cry_{name}_{c:?}").to_lowercase(), "", alone(c, &t, SR, 3)); }
    }
    fs::write(dir.join("list.tsv"), list).unwrap();
    println!("{secs:.0} s of sound; one throat costs {:.2} % of a core", from.elapsed().as_secs_f32() / secs * 100.);
}
