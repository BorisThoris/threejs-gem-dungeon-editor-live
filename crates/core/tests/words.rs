//! What things are called when somebody speaks of them.

use gem_core::{Charge, Delver, Item, World};

/// "You take Potion of Healing." was how it read.
#[test]
fn a_thing_is_spoken_of_with_one_article() {
    for seed in gem_asked::seeds(8) {
        let mut w = World::new(seed, Delver::ALL[0]);
        for known in [false, true] { for charge in [Charge::Blessed, Charge::Plain, Charge::Cursed] { for i in Item::ALL {
            w.player.known = if known { Item::ALL.to_vec() } else { vec![] };
            w.lore.charge = vec![charge; Item::ALL.len()];
            let n = w.name_of(*i);
            let (article, rest) = n.split_once(' ').unwrap();
            assert_eq!(article, if rest.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }, "{n}");
            assert!(!rest.starts_with("a ") && !rest.starts_with("an ") && rest.ends_with(w.plain_name(*i)), "{n}");
        } } }
    }
}
