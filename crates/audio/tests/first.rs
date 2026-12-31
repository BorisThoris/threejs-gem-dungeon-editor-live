//! The first sound is asked for by the first key somebody presses, and a browser has one thread: nothing that takes long may hang on it.
//! It stands alone in its file, for whoever runs beside it makes bodies too.

use gem_audio::{Audio, Cmd, Scene};
use gem_matter::Figure;

#[test]
fn the_first_sound_makes_nobodys_body() {
    let made = || Figure::ALL.iter().copied().filter(|f| *f != Figure::OwnLimbs && gem_matter::is_made(*f)).collect::<Vec<_>>();
    assert_eq!(made(), []);
    let mut a = Audio::new(48000., 3);
    a.apply(Cmd::Scene(Scene { volume: 1., ..Scene::empty() }));
    a.apply(Cmd::Ui(1));
    let mut out = vec![0.; 48000];
    a.render(&mut out);
    assert!(out.iter().any(|x| x.abs() > 0.001), "it is heard");
    assert_eq!(made(), []);
}
