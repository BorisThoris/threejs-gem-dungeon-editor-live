//! What makes a noise with a throat: that it stays a sound, and that body, stops and mood are heard in it.
use gem_audio::babble::{Words, beats, seconds, speak};
use gem_audio::cry::{Sung, alone};
use gem_audio::dsp::BLOCK;
use gem_audio::throat::{Feels, Throat};
use gem_audio::cast::{Role, pool};
use gem_audio::mouth::{Mouth, Score};
use gem_core::folk;
use gem_matter::{Figure, Zone, plan};

const SR: f32 = 48000.;
fn track(text: &str, t: &Throat) -> Box<Score> { let mut k = Box::new(Score::default()); speak(&mut k, &Words::new(text), t, f32::MAX); k }
fn said(text: &str, t: &Throat) -> Vec<f32> {
    let k = track(text, t);
    let (mut v, mut out) = (Mouth::new(SR), vec![]);
    v.begin(0., t, 5);
    while !v.done(&k) { let mut b = [0.; BLOCK]; v.run(&k, t, &mut b); out.extend(b); }
    out
}
fn loud(s: &[f32]) -> f32 { (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt() }
/// How often it goes through nothing in a second: what is dull does so seldom.
fn bright(s: &[f32]) -> f32 { s.windows(2).filter(|w| (w[0] < 0.) != (w[1] < 0.)).count() as f32 * SR / s.len() as f32 }
fn heads() -> impl Iterator<Item = Figure> { Figure::ALL.iter().copied().filter(|f| plan(*f).slots.iter().any(|s| s.zone == Zone::Head)) }

#[test]
fn whatever_has_a_head_makes_a_sound_and_then_is_still() {
    for f in heads() {
        let t = Throat::of(f, None, 7).feels(Feels { afraid: 1., tired: 0., hurt: 1., raised: 1. });
        let all = Sung::ALL.iter().map(|c| (format!("{f:?} {c:?}"), alone(*c, &t, SR, 3))).chain([(format!("{f:?} speaks"), said("Water, Four! Is it gone?", &t.speaking()))]);
        for (who, s) in all {
            assert!(s.iter().all(|x| x.is_finite() && x.abs() < 1.2), "{who}");
            assert!(loud(&s) > 0.008, "{who} is hardly heard: {}", loud(&s));
            assert!(loud(&s[s.len() - 480..]) < 0.02, "{who} goes on: {}", loud(&s[s.len() - 480..]));
        }
    }
}

#[test]
fn all_that_is_ever_written_can_be_mumbled_whole_and_soon_is_over() {
    let below = gem_talk::Who::ALL.into_iter().flat_map(|w| gem_talk::pieces::pieces(w).iter().map(|p| p.text.to_string()).collect::<Vec<_>>());
    let above = folk::PEOPLE.iter().chain([&folk::OUTFITTER]).flat_map(|p| p.voice_lines().map(|s| s.to_string()).collect::<Vec<_>>());
    let mut n = 0;
    for text in below.chain(above) {
        let w = Words::new(&text);
        assert!(w.text().len() + 4 >= text.chars().filter(|c| *c != '"').count(), "{text} is cut off");
        let (_, count) = beats(&w);
        let secs = seconds(&text, &Throat::MAN);
        assert!(count > 0 && secs > 0.1 && secs < 6., "{count} beats, {secs} s: {text}");
        n += 1;
    }
    assert!(n > 400, "{n}");
}

#[test]
fn what_nobody_would_write_is_still_no_trouble() {
    for text in ["", " ", "?", "...", "'", "Zxq, brrk! ''' 12 ?", "—", "a", "é ü 日本", "- - -"] { let s = said(text, &Throat::MAN); assert!(s.iter().all(|x| x.is_finite()), "{text}"); }
    said(&"Never ".repeat(80), &Throat::MAN);
}

#[test]
fn a_question_goes_up_and_an_answer_down() {
    let end = |text: &str| { let k = track(text, &Throat::MAN); let n = k.notes[k.n - 1]; n.tune[2] - n.tune[0] };
    assert!(end("Is it gone?") > 2., "{}", end("Is it gone?"));
    assert!(end("It is gone.") < -2., "{}", end("It is gone."));
    assert!(end("Where is it?") < 0., "{}", end("Where is it?"));
}

#[test]
fn a_stop_is_a_silence_and_a_comma_a_shorter_one() {
    let t = Throat::MAN;
    let (none, comma, stop) = (seconds("Dry wood then damp", &t), seconds("Dry wood, then damp", &t), seconds("Dry wood. Then damp", &t));
    assert!(none < comma && comma < stop, "{none} {comma} {stop}");
}

#[test]
fn a_shout_is_louder_than_talk_and_a_whisper_softer() {
    let of = |raised| loud(&said("Somebody is in here.", &Throat::MAN.feels(Feels { raised, ..Feels::default() })));
    let (low, calm, high) = (of(-0.8), of(0.), of(0.8));
    assert!(low * 1.2 < calm && calm * 1.1 < high, "{low} {calm} {high}");
}

#[test]
fn whoever_is_tired_takes_longer() {
    let tired = Throat::MAN.feels(Feels { tired: 1., ..Feels::default() });
    assert!(seconds("Two of us, by the door.", &tired) > seconds("Two of us, by the door.", &Throat::MAN));
}

#[test]
fn the_same_out_of_the_same_throat_is_the_same_and_out_of_another_is_not() {
    let t = Throat::of(Figure::Bonehand, None, 7);
    assert_eq!(said("Two of us, by the door.", &t), said("Two of us, by the door.", &t));
    assert_ne!(said("Two of us, by the door.", &t), said("Two of us, by the door.", &Throat { seed: 8, ..t }));
}

#[test]
fn what_is_bigger_and_heavier_is_lower() {
    let of = |f| Throat::of(f, None, 1);
    let row = [Figure::Crown, Figure::Warden, Figure::Golem, Figure::Bonehand, Figure::Slime, Figure::Rat].map(|f| (f, of(f)));
    for w in row.windows(2) { assert!(w[0].1.size > w[1].1.size && w[0].1.pitch < w[1].1.pitch && w[0].1.mouth < w[1].1.mouth, "{:?} and {:?}", w[0], w[1]); }
}

#[test]
fn what_it_is_made_of_is_heard() {
    let one = Throat { seed: 1, ..Throat::MAN };
    let of = |s: gem_matter::Stuff| { let r = s.ring(); Throat { of: s, knock: 0.62 * r.hard + 0.35 * r.grit, breath: 0., ..one } };
    let (stone, bone) = (said("By the door.", &of(gem_matter::Stuff::Stone)), said("By the door.", &of(gem_matter::Stuff::Bone)));
    assert!((bright(&bone) / bright(&stone) - 1.).abs() > 0.03, "bone rings otherwise than stone: {} {}", bright(&bone), bright(&stone));
    assert_ne!(said("By the door.", &Throat { wet: 0.8, ..one }), said("By the door.", &one));
}

#[test]
fn what_is_gone_from_a_body_is_gone_from_its_voice() {
    let t = Throat::of(Figure::Bonehand, None, 1);
    assert!(t.holes < 0.05);
    assert!(loud(&said("By the door.", &Throat { holes: 0.9, ..t })) > 0.005);
    assert_ne!(said("By the door.", &Throat { holes: 0.9, ..t }), said("By the door.", &t));
}

#[test]
fn a_piece_keeps_to_the_time_there_is_for_it() {
    let mut k = Box::new(Score::default());
    speak(&mut k, &Words::new("Dry wood, then damp, then green. Never the other way about."), &Throat::MAN, 1.5);
    assert!(k.long <= 1.501 && k.notes[..k.n].windows(2).all(|w| w[0].at <= w[1].at));
}

#[test]
fn everybody_has_a_voice_that_nobody_else_has() {
    let own = gem_talk::Who::ALL.iter().map(|w| Throat { seed: gem_core::rng::hash(w.name()), ..Throat::of(Figure::Bonehand, None, 0) })
        
        // The smith is Orra, and she is asked for by name.
        .chain([Figure::Lamplighter, Figure::Watcher, Figure::Outfitter, Figure::Pilgrim, Figure::Robber, Figure::Ratcatcher, Figure::Vagrant,
            Figure::Bonehand, Figure::Ironhand, Figure::Warden, Figure::Keeper, Figure::Crown, Figure::Husk, Figure::Reaper, Figure::Harrier, Figure::Cutpurse, Figure::Rat, Figure::Bat, Figure::Toad, Figure::Golem,
            Figure::Slime, Figure::Gob, Figure::Clockwork, Figure::Cinder, Figure::Prism, Figure::Briar, Figure::Mimic, Figure::Stoat, Figure::Olm, Figure::Chiton].map(|f| Throat::of(f, None, 0))).collect::<Vec<_>>();
    let mut all: Vec<(*const i16, usize)> = vec![];
    for (i, t) in own.iter().enumerate() {
        let p = pool(t);
        for role in [Role::Talk, Role::Cry] { assert!(p.of(role).len() > 1, "{:?} has nothing to {role:?} with", t.who); }
        all.extend(p.talk.iter().chain(&p.cry).map(|x| (x.clip.of.as_ptr(), i)));
    }
    all.sort();
    for w in all.windows(2) { assert!(w[0].0 != w[1].0 || w[0].1 == w[1].1, "{:?} and {:?} share a voice", own[w[0].1].who, own[w[1].1].who); }
}
