//! What the game asks of Steam, without Steam: people who find each other, what is kept with an account, and that the papers say what the
//! program does.

use gem_core::{Deed, Delver, Records};
use gem_dungeon::platform::{alone::{Alone, Town}, *};
use gem_dungeon::{game::Game, store::Store};

fn opened(p: &mut Alone) -> LobbyId { match p.turn()[..] { [Told::Opened(l)] => l, ref o => panic!("{o:?}") } }

#[test]
fn friends_find_each_other_and_hear_who_comes_and_goes() {
    let town = Town::default();
    let [mut a, mut b, mut c] = ["Ann", "Bo", "Cy"].map(|n| town.person(n));
    a.open(2);
    let l = opened(&mut a);
    a.note("build", "7");
    b.note("build", "8");
    b.enter(l);
    assert_eq!(b.turn(), [Told::Entered { lobby: l, host: a.me() }]);
    assert_eq!((a.turn(), b.noted("build").as_deref(), b.name(a.me())), (vec![Told::Came(b.me())], Some("7"), "Ann".into()));
    b.note("build", "8");
    b.joinable(false);
    assert_eq!(a.noted("build").as_deref(), Some("7"), "only the host writes on it");
    c.enter(l);
    assert!(matches!(c.turn()[..], [Told::NotEntered(Why::Full)]) && c.members().is_empty(), "two places are two");
    a.leave();
    assert_eq!(b.turn(), [Told::Went(a.me()), Told::Host(b.me())]);
    b.joinable(false);
    c.enter(l);
    assert!(matches!(c.turn()[..], [Told::NotEntered(Why::Shut)]), "the door is shut");
    b.joinable(true);
    c.enter(l);
    assert_eq!((c.turn(), b.members()), (vec![Told::Entered { lobby: l, host: b.me() }], vec![b.me(), c.me()]));
    let gone = c.me();
    drop(c);
    assert_eq!(b.turn(), [Told::Came(gone), Told::Went(gone)], "whose program stops is gone");
    b.leave();
    a.enter(l);
    assert!(matches!(a.turn()[..], [Told::NotEntered(Why::Gone)]), "an empty one is over");
}

#[test]
fn without_anybody_the_game_says_so() {
    let mut p = Alone::nobody(None);
    p.open(4);
    assert!(matches!(p.turn()[..], [Told::NotOpened(Why::Nobody)]) && p.members().is_empty() && !p.can_invite());
}

#[test]
fn whoever_was_invited_starts_the_game_with_it() {
    let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
    for (said, want) in [
        ("+connect_lobby 109775241234567890", Some(Join::Lobby(LobbyId(109775241234567890)))), ("--inspect x --join 192.168.1.5:7000", Some(Join::Address("192.168.1.5:7000".into()))),
        ("+connect_lobby", None), ("+connect_lobby 0", None), ("+connect_lobby rubbish", None), ("--join --yard", None), ("", None),
    ] {
        assert_eq!(join_in(&args(said)), want, "{said}");
        assert_eq!(Alone::nobody(want.clone()).turn(), want.map(|j| Told::Asked(j, None)).into_iter().collect::<Vec<_>>());
    }
}

/// A test run must not unlock anything on somebody's account.
#[test]
fn only_somebody_playing_reaches_an_account() {
    let real = |s: &str| for_real(&s.split(' ').map(String::from).collect::<Vec<_>>(), false);
    for no in ["--autoplay 20 --seed 7", "--lab", "--lab-room smithy", "--lab-scene x", "--inspect", "--measure 30 --trace frames.txt"] { assert!(!real(no), "{no}"); }
    for yes in ["", "+connect_lobby 5", "--join 10.0.0.2:7000", "--yard"] { assert!(real(yes), "{yes}"); }
    assert!(!for_real(&[], true), "a folder of a test's own");
}

#[test]
fn a_name_is_one_line_that_fits() {
    assert_eq!(fit("  Ann\n\u{202e}bad\u{0} "), "Annbad");
    assert_eq!(fit(&"é".repeat(500)).chars().count(), NAME);
}

/// Done while nobody listened, it is there when somebody does; and another machine's better number stays.
#[test]
fn what_was_done_alone_is_made_up_for() {
    let town = Town::default();
    let (mut other, atlas) = (town.person("Ann"), gem_art::Atlas::load());
    let me = other.me();
    other.counts(&[(Count::Fastest, 300), (Count::BestHaul, 20)]);
    let mut g = Game::new(&atlas, Store::Nowhere);
    g.records = Records { deeds: vec![Deed::Escape, Deed::Haul], runs: 9, best_haul: 16, fastest: 512.3, ..Records::default() };
    let mut desk = Desk::new(Box::new(other), "1");
    desk.frame(0.1, &mut g);
    assert_eq!(town.done(me), [Deed::Escape, Deed::Haul]);
    assert_eq!([Count::Runs, Count::BestHaul, Count::Fastest].map(|c| town.count(me, c)), [9, 20, 300]);
    assert_eq!(town.doing(me), Doing::Title);
    g.start(Delver::ALL[0], Some(7));
    town.tell(me, Told::Asked(Join::Lobby(LobbyId(5)), Some(Who(9))));
    for _ in 0..40 { desk.frame(0.1, &mut g); }
    assert_eq!((town.doing(me), &desk.asked), (Doing::Below { floor: 1, gems: 0, party: 0 }, &Some((Join::Lobby(LobbyId(5)), Some(Who(9))))));
    g.lab(5);
    for _ in 0..40 { desk.frame(0.1, &mut g); }
    assert_eq!(town.doing(me), Doing::Lab);
}

/// Two that would not stay the same dungeon do not begin one.
#[test]
fn another_version_is_turned_away() {
    let (town, mut g) = (Town::default(), Game::new(&gem_art::Atlas::load(), Store::Nowhere));
    let [mut a, mut old, mut b] = [("Ann", "2"), ("Bo", "1"), ("Cy", "2")].map(|(n, rules)| Desk::new(Box::new(town.person(n)), rules));
    a.place.open(3);
    let [Told::Opened(l)] = a.frame(0.1, &mut g)[..] else { panic!("no party") };
    old.place.enter(l);
    assert_eq!(old.frame(0.1, &mut g), [Told::NotEntered(Why::Version)]);
    assert_eq!((old.place.members().len(), a.place.members().len()), (0, 1), "and does not stay in it");
    b.place.enter(l);
    assert!(matches!(b.frame(0.1, &mut g)[..], [Told::Entered { .. }]) && a.place.members().len() == 2);
}

#[test]
fn nobody_has_escaped_in_no_time() {
    assert_eq!([(0, 40), (40, 0), (40, 30), (0, 0)].map(|(a, b)| Count::Fastest.best(a, b)), [40, 40, 30, 0]);
}

/// The rows of the table in `steam/README.md` that begins with this heading.
fn table(head: &str) -> Vec<Vec<String>> {
    let text = include_str!("../../../steam/README.md");
    text.lines().skip_while(|l| !l.starts_with(head)).skip(2).take_while(|l| l.starts_with('|')).map(|l| l.trim_matches('|').split('|').map(|c| c.trim().trim_matches('`').to_string()).collect()).collect()
}
/// What the owner types into Steam's pages from the paper is what the program sends.
#[test]
fn the_paper_names_what_the_program_sends() {
    let deeds: Vec<Vec<String>> = Deed::ALL.iter().map(|d| { let (name, what, api) = d.info(); vec![api.into(), name.into(), what.trim_end_matches('.').into()] }).collect();
    assert_eq!(table("| API name | Display name"), deeds);
    let counts: Vec<Vec<String>> = Count::ALL.iter().map(|c| { let (api, what) = c.info(); vec![api.into(), "INT".into(), what.into()] }).collect();
    assert_eq!(table("| Stat"), counts);
    let mut api: Vec<&str> = Deed::ALL.iter().map(|d| d.info().2).chain(Count::ALL.iter().map(|c| c.info().0)).collect();
    api.sort();
    let all = api.len();
    api.dedup();
    assert!(api.len() == all && api.iter().all(|a| a.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')), "{api:?}");
}

#[test]
fn friends_can_read_what_one_is_doing() {
    let words = include_str!("../../../steam/rich_presence.vdf");
    let line = |t: &str| words.lines().map(str::trim).find(|l| l.starts_with(&format!("\"{t}\""))).unwrap_or_else(|| panic!("{t} has no words"));
    for d in [Doing::Title, Doing::Above, Doing::Below { floor: 2, gems: 5, party: 1 }, Doing::Below { floor: 2, gems: 5, party: 3 }, Doing::Crown, Doing::Lab] {
        assert!(Doing::TOKENS.contains(&d.token()));
        let mut said = line(d.token()).to_string();
        for (k, v) in d.fills() { said = said.replace(&format!("%{k}%"), &v); }
        assert!(!said.contains('%'), "nobody fills in {said}");
    }
}

/// The shop's words say how many there are of what the program has a list of.
#[test]
fn the_shop_counts_as_the_program_does() {
    use gem_core::data::{Family, Item, Pair, Relic};
    let hidden_items = Item::ALL.iter().filter(|i| i.info().family != Family::Throw).count();
    let shop = include_str!("../../../steam/STORE.md");
    for (n, word, want) in [(Deed::ALL.len(), 22, "Twenty-two deeds"), (hidden_items, 13, "Thirteen items"), (hidden_items, 13, "Thirteen kinds of thing"), (gem_core::Delver::ALL.len(), 5, "Five delvers"), (Relic::ALL.len(), 6, "Six relics"), (Pair::ALL.len(), 3, "three pairs of them"), (gem_core::tuning::FLOORS as usize, 3, "Three floors")] {
        assert!(n == word && shop.contains(want), "{want}: the program has {n}");
    }
    let page = &shop[..shop.find("## Content survey").unwrap()];
    assert!(!page.contains("Verified"), "that is Valve's word to give");
    let short: String = page.lines().filter_map(|l| l.strip_prefix("> ")).collect::<Vec<_>>().join(" ");
    assert!(short.len() <= 300, "{} letters", short.len());
}

#[test]
fn the_crystal_brings_a_friend_into_the_live_courtyard_and_sends_them_home() { crossing(false); }

#[test]
fn the_public_courtyard_waits_for_the_owners_permission() { crossing(true); }

fn crossing(public: bool) {
    use gem_core::{Input, Phase, courtyard_ward::{COURTYARD_SOCKET, LANDING_PADS}};
    use gem_dungeon::{friends::Friends, game::{Ask, Hands}};
    use gem_ui::{Device, Party, Press};

    fn frame(g: &mut Game, desk: &mut Desk, friends: &mut Friends, use_: bool, action: Option<Party>) {
        let dt = 1. / 60.;
        g.frame(dt, &Hands {
            input: Input { use_, ..Input::default() }, look: (0., 0.), press: Press::default(), device: Device::Keyboard,
            ui: (640., 360.), to_ui: &|x, y, _| (x, y), key_name: &|_| String::new(),
        });
        if let Some(p) = action { g.asks.push(Ask::Party(p)); }
        let told = desk.frame(dt, g);
        friends.frame(&told, desk, g);
    }

    let town = Town::default();
    let atlas = gem_art::Atlas::load();
    let [mut a, mut b] = [41, 97].map(|seed| {
        let mut g = Game::new(&atlas, Store::Nowhere);
        g.hub = true;
        g.start(Delver::ALL[0], Some(seed));
        let w = g.world.as_mut().unwrap();
        w.phase = Phase::Play;
        let (x, y) = COURTYARD_SOCKET;
        let z = w.floor.ground_at(x, y);
        (w.player.x, w.player.y, w.player.px, w.player.py, w.player.z, w.player.pz, w.player.stood) = (x, y, x, y, z, z, (x, y));
        assert!(w.at_courtyard_socket(), "seed {seed} should have a reachable socket");
        g.view.yaw = 0.;
        g
    });
    let [mut ad, mut bd] = ["A", "B"].map(|name| Desk::new(Box::new(town.person(name)), "same"));
    let [mut af, mut bf] = [Friends::default(), Friends::default()];

    frame(&mut a, &mut ad, &mut af, false, None);
    frame(&mut a, &mut ad, &mut af, true, None);
    assert!(a.ui.channel.shown, "near={} can_host={} can_visit={}", a.ui.channel.near, a.ui.channel.can_host, a.ui.channel.can_visit);
    if public { frame(&mut a, &mut ad, &mut af, false, Some(Party::CourtyardAccess)); }
    frame(&mut a, &mut ad, &mut af, false, Some(Party::Socket));
    for _ in 0..15 { frame(&mut a, &mut ad, &mut af, false, None); }
    assert!(a.ui.channel.open && a.hosts_courtyard());
    assert_eq!(a.world.as_ref().unwrap().seed, 41);

    frame(&mut b, &mut bd, &mut bf, false, None);
    frame(&mut b, &mut bd, &mut bf, true, None);
    let sign = b.ui.channel.runes.iter().find(|r| r.knock == public).expect("the socket has a sign");
    let lobby = sign.lobby;
    frame(&mut b, &mut bd, &mut bf, false, Some(Party::Cross(lobby)));
    if public {
        for _ in 0..120 {
            frame(&mut a, &mut ad, &mut af, false, None);
            frame(&mut b, &mut bd, &mut bf, false, None);
            if b.ui.channel.waiting && !a.ui.channel.knocks.is_empty() { break; }
        }
        assert!(b.ui.channel.waiting && b.world.is_none());
        assert_eq!(a.world.as_ref().map(|w| w.seats()), Some(1));
        let knock = &a.ui.channel.knocks[0];
        assert_eq!(knock.name, "B");
        let id = knock.id;
        frame(&mut a, &mut ad, &mut af, false, Some(Party::AnswerKnock(id, true)));
    }
    let mut crossings = [0; 2];
    for _ in 0..420 {
        frame(&mut a, &mut ad, &mut af, false, None);
        frame(&mut b, &mut bd, &mut bf, false, None);
        crossings[0] += a.events.iter().filter(|e| e.crossing().is_some()).count();
        crossings[1] += b.events.iter().filter(|e| e.crossing().is_some()).count();
        if b.party.is_some() && !b.ui.channel.crossing && crossings == [1, 1] { break; }
    }

    let w = b.world.as_ref().expect("the visitor reached the courtyard");
    assert_eq!(w.seed, 41, "{}", b.ui.channel.note);
    assert!(LANDING_PADS.contains(&(w.player.x, w.player.y)));
    assert!(!b.ui.channel.shown);
    assert_eq!(crossings, [1, 1], "the same crossing plays once for each side");
    frame(&mut b, &mut bd, &mut bf, false, Some(Party::Leave));
    assert_eq!(b.world.as_ref().map(|w| w.seed), Some(97));
    assert!(b.party.is_none() && bd.place.members().is_empty());
    frame(&mut a, &mut ad, &mut af, false, Some(Party::Socket));
    for _ in 0..120 {
        frame(&mut a, &mut ad, &mut af, false, None);
        if a.party.is_none() { break; }
    }
    assert!(a.party.is_none() && ad.place.members().is_empty());
    assert_eq!(a.world.as_ref().map(|w| (w.seed, w.seats())), Some((41, 1)));
}
