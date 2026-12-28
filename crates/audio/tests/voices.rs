//! Voices that are made and not recorded: every word there is can be said, and it is the body that decides how it sounds.

use gem_audio::cry::{self, Sung};
use gem_audio::dsp::BLOCK;
use gem_audio::say::{self, Score, Words};
use gem_audio::speech::seconds;
use gem_audio::throat::{Feels, Throat};
use gem_audio::tract::Tract;
use gem_core::ether::Body;
use gem_core::rng::hash;
use gem_matter::{Figure, Stuff, Zone, plan};

const SR: f32 = 48000.;

fn spoken(text: &str, t: &Throat) -> Vec<f32> {
    let mut score = Box::new(Score::default());
    score.say(&Words::new(text), t.pace, t.lively, f32::MAX, t.seed);
    sung(&score, t)
}
fn sung(score: &Score, t: &Throat) -> Vec<f32> {
    let (mut v, mut out) = (Tract::new(SR), vec![]);
    v.begin(0., t, 5);
    while !v.done(score) { let mut b = [0.; BLOCK]; v.run(score, t, &mut b); out.extend(b); }
    out
}
fn whole(s: &[f32]) { for x in s { assert!(x.is_finite() && x.abs() < 1., "{x}"); } }
fn power(s: &[f32], from: f32, to: f32) -> f32 {
    // As much of it as a row of narrow filters between the two lets through.
    (0..12).map(|i| { let f = from + (to - from) * (i as f32 + 0.5) / 12.; let mut v = gem_audio::dsp::Svf::default(); v.set(f, f / ((to - from) / 12.), SR); s.iter().map(|x| { let y = v.band(*x); y * y }).sum::<f32>() }).sum::<f32>() / s.len() as f32
}
/// Everything that is said anywhere, of the two below and of those above.
fn corpus() -> Vec<String> {
    let mut all: Vec<String> = gem_talk::Who::ALL.into_iter().flat_map(gem_talk::pieces::pieces).map(|p| p.text).collect();
    for p in gem_core::folk::PEOPLE.iter().chain([&gem_core::folk::OUTFITTER]) { all.extend(p.voice_lines().map(str::to_string)); }
    all
}

#[test]
fn every_word_that_is_ever_said_is_in_the_list() {
    assert!(say::WORDS.windows(2).all(|w| w[0].0 < w[1].0), "in the order of their letters, and none twice");
    let all = corpus();
    assert!(all.len() > 400);
    for text in &all {
        let w = Words::new(text);
        assert_eq!(w.text().len(), text.chars().count(), "{text} is cut off");
        for word in w.text().split(' ').map(|w| w.trim_matches(|c: char| !c.is_ascii_alphabetic())).filter(|w| !w.is_empty()) { assert!(say::known(word).is_some(), "{word} in {text}"); }
    }
}

#[test]
fn a_word_nobody_wrote_down_is_said_as_it_is_spelt() {
    for (word, sounds) in [("shine", "S'Yn"), ("throat", "Tr'Ot"), ("lamps", "l'Amps"), ("ghost's", "")] { let mut s = String::new(); say::spell(word, |b| s.push(b as char)); assert!(!s.is_empty() && (sounds.is_empty() || s == sounds), "{word}: {s}"); }
    whole(&spoken("Zxq, brrk! ''' 12 ?", &Throat::MAN));
    assert!(spoken("", &Throat::MAN).len() < SR as usize);
}

#[test]
fn whatever_speaks_or_cries_stays_a_sound() {
    for (i, f) in Figure::ALL.iter().enumerate().filter(|(_, f)| plan(**f).slots.iter().any(|s| s.zone == Zone::Head)) {
        let t = Throat::of(*f, None, i as u32);
        let s = spoken("Three big things thrown at the measuring judge. Why?", &t.speaking());
        whole(&s);
        assert!(s.iter().fold(0f32, |a, x| a.max(x.abs())) > 0.05, "{f:?} is heard");
        for c in Sung::ALL { let s = cry::alone(c, &t.feels(Feels { afraid: 1., tired: 0., hurt: 1., raised: 1. }), SR, 3); whole(&s); assert!(s.iter().fold(0f32, |a, x| a.max(x.abs())) > 0.01, "{f:?} {c:?}"); }
    }
}

#[test]
fn the_same_piece_out_of_the_same_throat_is_the_same_samples() {
    let t = Throat::of(Figure::Bonehand, None, 7);
    assert_eq!(spoken("Two of us, by the door.", &t), spoken("Two of us, by the door.", &t));
    assert_ne!(spoken("Two of us, by the door.", &t), spoken("Two of us, by the door.", &Throat { seed: 8, ..t }));
}

#[test]
fn two_of_a_kind_are_told_apart_and_stay_who_they_are() {
    let of = |n: &str| Throat::of(Figure::Bonehand, None, hash(n)).speaking();
    let (nine, four) = (of("Nine"), of("Four"));
    assert_eq!(nine, of("Nine"));
    let apart = 12. * (four.pitch / nine.pitch).log2();
    assert!(apart >= 4., "{apart} semitones: {} and {}", nine.pitch, four.pitch);
    assert!(four.mouth > nine.mouth);
}

#[test]
fn what_is_bigger_is_lower() {
    let of = |f| Throat::of(f, None, 0);
    let row = [Figure::Crown, Figure::Warden, Figure::Bonehand, Figure::Harrier, Figure::Rat].map(|f| (f, of(f)));
    for w in row.windows(2) { assert!(w[0].1.pitch < w[1].1.pitch && w[0].1.mouth < w[1].1.mouth, "{:?} {:?}", w[0], w[1]); }
    let t = Throat::of(Figure::Warden, None, 3).speaking();
    assert!((55. ..=330.).contains(&t.pitch) && (0.65..=1.5).contains(&t.mouth));
}

#[test]
fn what_it_is_made_of_is_heard() {
    let man = Throat::MAN;
    let of = |of: Stuff| { let r = of.ring(); spoken("All of us are here.", &Throat { of, rings: 0.1 + 0.34 * r.hard, knock: 0.5 * r.hard, breath: 0., ..man }) };
    let shape = |s: &[f32]| { let p: Vec<f32> = [(100., 700.), (700., 2000.), (2000., 4500.), (4500., 9000.), (9000., 15000.)].iter().map(|(a, b)| 10. * (power(s, *a, *b) + 1e-12).log10()).collect(); p };
    let all: Vec<_> = [Stuff::Flesh, Stuff::Bone, Stuff::Iron, Stuff::Gem].map(|s| (s, shape(&of(s)))).into();
    for (i, a) in all.iter().enumerate() { for b in &all[i + 1..] { let d = a.1.iter().zip(&b.1).map(|(x, y)| (x - y).abs()).fold(0., f32::max); assert!(d > 1.5, "{:?} and {:?} differ by {d} dB at the most", a.0, b.0); } }
    // Of a body: bone knocks and has no breath, flesh the other way about, and what is all water bubbles.
    let (bone, man, slime) = (Throat::of(Figure::Bonehand, None, 0), Throat::of(Figure::Smith, None, 0), Throat::of(Figure::Slime, None, 0));
    assert!(bone.knock > 0.2 && bone.breath == 0. && man.knock == 0. && man.breath > 0. && slime.wet > 0.5 && man.wet == 0., "{bone:?} {man:?} {slime:?}");
    assert!(Throat::of(Figure::Prism, None, 0).ether > 0.8 && man.ether < 0.4);
}

#[test]
fn what_is_gone_from_a_body_is_gone_from_its_voice() {
    let f = Figure::Bonehand;
    let mut m = { let mut w = gem_core::World::lab(5); w.mobs.clear(); let id = w.lab_guard(7.5, 7.5, false); let i = w.mobs.iter().position(|m| m.id == id).unwrap(); w.mobs.remove(i) };
    let before = Throat::mob(&m, None);
    m.strip(&[Zone::Torso]);
    let after = Throat::mob(&m, None);
    assert!(before.holes < 0.05 && after.holes > 0.5, "{} {}", before.holes, after.holes);
    assert_eq!(Throat::of(f, None::<&Body>, 1), Throat::of(f, None, 1));
}

#[test]
fn a_piece_keeps_to_the_time_there_is_for_it() {
    let t = Throat::MAN;
    let text = "I counted nine of them, and two were not there.";
    let mut s = Box::new(Score::default());
    s.say(&Words::new(text), 1., 1., 1.5, 0);
    assert!(s.long <= 1.5001 && s.segs[..s.n].windows(2).all(|w| w[0].at <= w[1].at));
    assert!((2. ..4.5).contains(&seconds(text, &t)), "{}", seconds(text, &t));
    assert!(seconds(text, &t.feels(Feels { tired: 1., ..Feels::default() })) > seconds(text, &t));
}

#[test]
fn a_question_goes_up_and_an_answer_down() {
    let end = |text: &str| { let mut s = Box::new(Score::default()); s.say(&Words::new(text), 1., 1., f32::MAX, 0); s.tune[s.notes - 1].1 };
    assert!(end("Is it gone?") > 3. && end("It is gone.") < -2. && end("Where is it?") < 0.);
}

#[test]
fn whatever_cries_in_the_game_is_heard_and_then_over() {
    use gem_audio::{Audio, Cmd, Scene, mixer::CEILING, voice::HERE};
    let mut cries = 0;
    for ev in gem_audio::patches::every() {
        let Some(t) = cry::made(ev, 1.) else { continue };
        cries += 1;
        let mut a = Audio::new(SR, 3);
        a.apply(Cmd::Scene(Scene { music: 0., ..Scene::empty() }));
        a.apply(Cmd::Throat(t));
        a.apply(Cmd::Play { ev, n: 1., at: HERE });
        let mut b = vec![0.; SR as usize * 2 * 13];
        a.render(&mut b);
        let (heard, after) = b.split_at(SR as usize * 2 * 12);
        let loud = |s: &[f32]| s.iter().fold(0f32, |a, x| a.max(x.abs()));
        assert!(heard.iter().all(|x| x.is_finite()) && (0.02..CEILING * 0.999).contains(&loud(heard)), "{ev:?} at {}", loud(heard));
        assert!(loud(after) < 1e-3, "{ev:?} goes on: {}", loud(after));
    }
    assert!(cries > 15, "{cries}");
}
