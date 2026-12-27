use super::*;
use gem_matter::{Figure, Stuff, plan};

fn paid_yard(seed: u32) -> World {
    World::above_as(seed, Delver::ALL[0], 7, gem_core::home::Home { road: true, ..Default::default() }, Default::default())
}

#[test]
fn the_old_cart_has_a_clear_approach_and_return_across_seeds() {
    for seed in gem_asked::seeds(24).chain([7, u32::MAX]) {
        let w = paid_yard(seed);
        let (x, y) = w.worksite_at().unwrap_or_else(|| panic!("no cart on seed {seed}"));
        let start = w.floor.start;
        let cellar = ways(seed)[2];
        let walked = w.floor.steps(start);
        let back = w.floor.steps(cellar);
        let around = [(x - 1., y), (x + 1., y), (x, y - 1.), (x, y + 1.)];
        assert!(around.into_iter().any(|at| walked[id(&w.floor, at)] < u16::MAX && back[id(&w.floor, at)] < u16::MAX),
            "cart at {x},{y} on seed {seed} lost the cellar or the yard");
        assert_ne!(w.floor.soil_at(x, y), Soil::Path);
    }
}

fn cart(w: &World) -> (usize, (f32, f32)) {
    let at = w.worksite_at().expect("old cart");
    let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Cart && (t.x, t.y) == at).unwrap();
    (i, at)
}

fn stock(w: &World) -> usize { w.player.craft.store.of(Stuff::Iron) as usize }
fn shards(w: &World) -> usize {
    w.grains.iter().filter(|g| g.stuff == Stuff::Iron).count()
        + w.lost.iter().filter(|l| matches!(l.figure, Figure::CartWorn | Figure::CartBraced))
            .flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == Stuff::Iron).count()
}

#[test]
fn a_plank_looses_the_cart_iron_and_the_blast_scatters_the_same_stock() {
    let mut w = paid_yard(7);
    let (i, (x, y)) = cart(&w);
    let at = (x, y);
    let n = |f| plan(f).slots.iter().filter(|s| s.stuff == Stuff::Iron).count();
    let iron = n(Figure::CartWorn);
    assert!((16..=23).contains(&iron) && n(Figure::CartBraced) == iron, "original iron {iron}, braced iron {}", n(Figure::CartBraced));
    let before = stock(&w);
    let mut blast = w.clone();
    let k = w.player.kits;
    stand(&mut w, (x, y + 1.), at);
    let press = Input { aim: Some(w.player.face), use_: true, ..Default::default() };
    w.step(&press);
    assert!(w.floor.things[i].on && !w.floor.things[i].gone, "{:?}", w.prompt);
    assert_eq!(w.player.kits, k - 1);
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).expect("keep the braced cart");
    assert!(w.floor.things[i].on);
    w.step(&press);
    assert!(w.floor.things[i].gone, "{:?}", w.prompt);
    let kept = stock(&w) - before;
    assert_eq!(shards(&w) + kept, iron);
    for _ in 0..180 {
        if stock(&w) - before == iron { break; }
        w.step(&Input { aim: press.aim, ..Default::default() });
    }
    println!("seed 7: {} iron carried after standing at the braced cart, of {iron} in the fitting", stock(&w) - before);
    assert!(stock(&w) - before >= 12, "not enough pried-off iron could be taken to repair the hoist");
    assert_eq!(stock(&w) - before + shards(&w), iron);
    w.finish_ahead();
    let reloaded = World::resume(&w.save_exact()).expect("keep the material");
    assert!(reloaded.floor.things[i].gone);
    assert_eq!(stock(&reloaded) + shards(&reloaded), stock(&w) + shards(&w));
    w.audit().unwrap();

    blast.lab_bomb(x + 0.75, y);
    for _ in 0..60 {
        blast.step(&Input::default());
        if blast.floor.things[i].gone { break; }
    }
    assert!(blast.floor.things[i].gone, "the cart withstood the blast");
    assert_eq!(stock(&blast) - before + shards(&blast), iron);
    assert!(blast.lost.iter().filter(|l| l.figure == Figure::CartWorn).any(|l| l.v.0.abs() > 0.1 || l.v.1.abs() > 0.1));
    blast.audit().unwrap();
    blast.finish_ahead();
}
