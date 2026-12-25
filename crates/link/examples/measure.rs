//! What a party costs on the line and how late a press counts, for pings of 30, 80 and 150 ms and what is given besides:
//! `measure [PING ..]`. A ping is there and back; every way takes half of it. Everybody turns their head and walks all the time,
//! which is as much as a player can say.

#[path = "../tests/common/mod.rs"]
mod common;
use common::*;
use gem_core::Input;
use gem_link::wire::Bad;

/// What the network itself puts round every packet: IPv4 and UDP.
const ROUND: u64 = 28;

fn main() {
    let mut pings: Vec<f32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    if pings.is_empty() { pings = vec![1., 30., 80., 150.]; }
    println!("ping | uneven | lost | players | delay | press to step, host | guest | waits | host sends | guest sends");
    println!("  ms |     ms |    % |         | steps |    ms, usual (most) |  same | turns |       KB/s |        KB/s");
    for ping in pings { for (uneven, loses) in [(ping * 0.05, 0.), (ping * 0.1 + 5., 0.01), (ping * 0.2 + 15., 0.05)] { for guests in [1, 3] {
        let mut r = Rig::new(1, Bad { delay: ping / 2., uneven, loses, doubles: 0. }, Toy::new(58_818), guests);
        assert!(r.until(20., &mut fidgets, |r| r.all_play()));
        // It finds its delay first.
        r.run(40., &mut fidgets);
        let (n, from, waited) = (guests as usize + 1, r.now, r.all.iter().map(|m| m.waited).sum::<u32>());
        let sent: Vec<(u64, u64)> = (0..n as u16).map(|k| r.net.sent(k)).collect();
        let mut late: Vec<Vec<f64>> = vec![vec![]; n];
        let mut delay = 0.;
        for _ in 0..60 {
            // One press each, and then until their own world has heard of it.
            let had: Vec<usize> = r.all.iter().map(|m| m.world.as_ref().unwrap().lamps.iter().filter(|l| l.0 == m.s.seat()).count()).collect();
            let mut at = vec![None; n];
            let mut there = vec![false; n];
            while there.contains(&false) {
                let now = r.now;
                r.run(0.001, &mut |k, t, w| { let first = at[k as usize].is_none(); if first { at[k as usize] = Some(now); } Input { lamp: first, ..fidgets(k, t, w) } });
                for (k, m) in r.all.iter().enumerate() { if !there[k] && m.world.as_ref().unwrap().lamps.iter().filter(|l| l.0 == m.s.seat()).count() > had[k] { there[k] = true; late[k].push(r.now - at[k].unwrap()); } }
            }
            r.run(0.5, &mut fidgets);
            delay += r.all[0].s.delay() as f64 / 60.;
        }
        let took = (r.now - from) / 1000.;
        let rate = |k: usize| { let (a, b) = (r.net.sent(k as u16), sent[k]); ((a.1 - b.1 + (a.0 - b.0) * ROUND) as f64 / took / 1000., (a.1 - b.1) as f64 / took / 1000.) };
        let ms = |v: &[f64]| { let mut v = v.to_vec(); v.sort_by(f64::total_cmp); format!("{:.0} ({:.0})", v[v.len() / 2], v[v.len() - 1]) };
        let (h, g) = (rate(0), rate(1));
        println!("{ping:4.0} | {uneven:6.0} | {:4.0} | {n:7} | {delay:5.1} | {:>20} | {:>5} | {:5} | {:4.1} ({:.1}) | {:4.1} ({:.1})", loses * 100., ms(&late[0]), ms(&late[1..].concat()), r.all.iter().map(|m| m.waited).sum::<u32>() - waited, h.0, h.1, g.0, g.1);
    } } }
    println!("KB/s with what the network puts round every packet, and without it. Waits are of all machines together, in about 40 s.");
}
