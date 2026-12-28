//! Standing branches that meet again share the same tentative root movement.
use super::*;
use gem_matter::same::Alike;

#[path = "crowd_coupled.rs"]
mod coupled;
use coupled::{Face, Node};

#[derive(Clone, Copy)]
struct Edge { from: usize, block: Block }

struct Probe { k: usize, n: V, far: f32, hops: usize }

impl Pressure<'_> {
    fn body(&self, k: usize) -> &Mob { self.scene.iter().find(|&(key, _)| *key == k).unwrap().1 }
}

impl World {
    /// Record sweep witnesses from the original fitted poses. A speculative tail cannot hide the second incoming face.
    fn relay_faces(&self, drive: &Pressure<'_>, k: usize, omit: Option<usize>, path: &Path,
        originals: &mut [Option<Posed>], fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Vec<Edge>
    {
        let mut edges = vec![];
        let mut queue = vec![];
        let add = |from: usize, path: &Path, hops: usize, edges: &mut Vec<Edge>, queue: &mut Vec<Probe>| {
            for &block in &path.blocks {
                if edges.len() >= CHAIN_PASSES * PRESS_FACES { break; }
                let far = (path.available * block.slope - block.gap).smaller(drive.left[block.k]);
                if path.available * block.slope <= block.gap + SEAM
                    || edges.iter().any(|e| e.from == from && e.block.k == block.k) { continue; }
                edges.push(Edge { from, block });
                if hops > 0 && far > SEAM && drive.receiver(&block, drive.body(from), &[]).is_some()
                    && self.crowd_weight(drive.body(block.k)) > 0.
                    && !queue.iter().any(|q| q.k == block.k && q.n.dot(block.n) > 0.999
                        && q.far + SEAM >= far && q.hops >= hops - 1) {
                    queue.push(Probe { k: block.k, n: block.n, far, hops: hops - 1 });
                }
            }
        };
        add(k, path, CHAIN_PASSES - 1, &mut edges, &mut queue);
        let mut i = 0;
        while i < queue.len() && edges.len() < CHAIN_PASSES * PRESS_FACES {
            let Probe { k, n, far, hops } = queue[i];
            i += 1;
            let body = drive.body(k);
            let mut probe = body.clone();
            let old = originals[k].get_or_insert_with(|| Posed::of(self, body, pose, spare));
            // Only standing parts can extend the graph. The final trial still fits every body in the room.
            let peers = drive.scene.iter().copied().filter(|(peer, m)| {
                *peer != k && Some(*peer) != omit && m.limp.is_none() && super::super::stands_for_pressure(m)
            });
            let (_, path) = self.trace_standing::<false>(&mut probe, old, n, far, Step::of(k, body).radius, peers,
                true, &[], fitted, pose, spare);
            add(k, &path, hops, &mut edges, &mut queue);
        }
        edges
    }

    pub(super) fn coupled_pressure(&self, drive: &Pressure<'_>, k: usize, omit: Option<usize>, old: &Posed, dir: V, path: &Path, clear: f32,
        yielded: &mut Vec<Yielded>, fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2])
        -> Option<((f32, f32), Posed)>
    {
        // A fork cannot share a downstream receiver if room and the first immovable face stop the drive first.
        let reach = self.pressure_travel(drive, drive.body(k), path, &[]);
        if path.blocks.iter().filter(|b| reach * b.slope > b.gap + SEAM
            && drive.receiver(b, drive.body(k), &[]).is_some()).take(2).count() < 2 { return None; }
        let mut originals: Vec<_> = (0..fitted.len()).map(|_| None).collect();
        let edges = self.relay_faces(drive, k, omit, path, &mut originals, fitted, pose, spare);
        if !edges.iter().enumerate().any(|(i, e)| e.block.k != k && edges[..i].iter().any(|a| a.from != e.from && a.block.k == e.block.k)) {
            return None;
        }
        let mut keys = vec![k];
        for e in &edges {
            if !keys.contains(&e.block.k) { keys.push(e.block.k); }
        }
        let slot = |key| keys.iter().position(|&peer| peer == key).unwrap();
        let mut faces: Vec<_> = edges.iter().map(|e| Face {
            from: slot(e.from), to: slot(e.block.k), n: e.block.n, gap: e.block.gap, reaction: 0.,
        }).collect();

        let mut caps: Vec<_> = keys.iter().map(|&key| drive.left[key]).collect();
        caps[0] = path.available;
        let mut want = path.available;
        for _ in 0..CHAIN_PASSES {
            let mut nodes: Vec<_> = keys.iter().enumerate().map(|(i, &key)| {
                let body = drive.body(key);
                let free = i == 0 || edges.iter().any(|e| e.block.k == key && drive.receiver(&e.block, drive.body(e.from), &[]).is_some());
                Node { by: if i == 0 { dir * want } else { V::default() }, cap: caps[i],
                    axis: (i == 0).then_some(dir), weight: if free { self.crowd_weight(body) } else { 0. } }
            }).collect();
            if !coupled::solve(&mut nodes, &mut faces) {
                want *= 0.5;
                continue;
            }
            if nodes[0].by.dot(dir) <= clear + SEAM
                || nodes.iter().filter(|n| n.by.len() > SEAM).take(2).count() < 2 { return None; }
            let mut staged = Vec::new();
            let mut shortened = false;
            for (i, &key) in keys.iter().enumerate() {
                let by = nodes[i].by;
                let len = by.len();
                if len <= SEAM { continue; }
                let body = drive.body(key);
                let before = if key == k { old } else {
                    originals[key].get_or_insert_with(|| Posed::of(self, body, pose, spare))
                };
                let mut trial = body.clone();
                let peers = drive.scene.iter().copied().filter(|(peer, _)| {
                    *peer != key && !(key == k && Some(*peer) == omit)
                        && keys.iter().position(|other| other == peer).is_none_or(|j| nodes[j].by.len() <= SEAM)
                });
                let direction = by * (1. / len);
                let (fit, _) = self.standing_slide(&mut trial, before, direction, len, Step::of(key, body).radius,
                    peers, false, &[], fitted, pose, spare);
                let actual = V(trial.x - body.x, trial.y - body.y, 0.);
                if let Some(posed) = fit && (actual - by).len() <= SEAM {
                    staged.push(Yielded { k: key, posed, before: before.stand.clone(), body: trial });
                } else {
                    caps[i] = caps[i].smaller(actual.dot(direction).larger(0.)).smaller((len - SEAM).larger(0.));
                    shortened = true;
                }
            }
            if shortened { want = want.smaller(caps[0]); continue; }
            if self.relay_fits(&edges, &faces, &staged, k) {
                let head = staged.remove(0);
                yielded.extend(staged);
                return Some(((head.body.x, head.body.y), head.posed));
            }
            // When the fitted part changed shape, try again with less drive from the original pose.
            want = nodes[0].by.len() * 0.5;
        }
        None
    }

    fn relay_fits(&self, edges: &[Edge], faces: &[Face], staged: &[Yielded], head: usize) -> bool {
        if staged.len() < 2 { return false; }
        if staged.iter().enumerate().any(|(i, a)| staged[..i].iter().any(|b| {
            let by = (a.posed.stand.center - a.before.center) - (b.posed.stand.center - b.before.center);
            crossing_paths(&a.before, &a.posed.stand, &b.before, &b.posed.stand)
                || presses_further(&a.before, &a.posed.stand, &b.before, &b.posed.stand, by,
                    |z| self.crowd_clear(&a.body, &b.body, z))
        })) { return false; }

        // A face between two moving bodies has to account for the clearance it bought.
        let moving = |k| staged.iter().find(|s| s.k == k);
        if edges.iter().zip(faces).any(|(edge, face)| {
            face.reaction > SEAM && moving(edge.from).zip(moving(edge.block.k)).is_some_and(|(from, to)| {
                !reaches_shifted_peer(edge.block, &from.before, &from.posed.stand, to)
            })
        }) { return false; }

        // Every moved body needs a fitted load path from the initiating shove.
        let mut reached = vec![head];
        for _ in 0..staged.len() {
            let size = reached.len();
            for (edge, face) in edges.iter().zip(faces) {
                if face.reaction <= SEAM || !reached.contains(&edge.from) || reached.contains(&edge.block.k) { continue; }
                if moving(edge.block.k).is_some() { reached.push(edge.block.k); }
            }
            if size == reached.len() { break; }
        }
        reached.len() == staged.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;
    use crate::state::Mode;
    use crate::tuning::crowd::SEPARATE;

    #[test]
    fn two_fitted_paths_share_the_receivers_travel() {
        let mut world = World::lab(5);
        world.mobs.clear();
        world.floor.things.clear();
        world.lab_guard(10.5, 8.25, true);
        world.lab_beast(MobKind::Rat, 11.275, 7.99);
        world.lab_beast(MobKind::Rat, 11.2235, 8.51);
        world.lab_guard(11.62875, 8.23, true);
        let mut mobs = std::mem::take(&mut world.mobs);
        for m in &mut mobs { m.face = 0.; m.mode = Mode::Idle; m.since = 1.; }
        let head = &mobs[0];
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        let old = Posed::of(&world, head, &mut pose, &mut spare);
        let dir = V(1., 0., 0.);
        let far = SEPARATE;
        let mut advanced = vec![];
        for (tail_cap, order) in [(far, [0, 1, 2, 3]), (far, [3, 2, 1, 0]), (0.0025, [0, 1, 2, 3]), (0., [0, 1, 2, 3])] {
            let mut fitted: Vec<_> = (0..4).map(|_| None).collect();
            let mut probe = head.clone();
            let scene: Vec<_> = order.into_iter().map(|i| (i, &mobs[i])).collect();
            let peers = scene.iter().copied().filter(|(k, _)| *k != 0);
            let (_, path) = world.standing_slide(&mut probe, &old, dir, far, Step::of(0, head).radius,
                peers, true, &[], &mut fitted, &mut pose, &mut spare);
            assert_eq!(path.blocks.len(), 2);
            assert!(path.blocks.iter().all(|b| b.k == 1 || b.k == 2));
            let (mut moved, left) = (vec![], [far; 4]);
            let mut drive = Pressure { scene, left: &left, attempts: 0, ancestors: vec![0] };
            let edges = world.relay_faces(&drive, 0, None, &path, &mut [None, None, None, None], &mut fitted, &mut pose, &mut spare);
            assert!((1..=2).all(|k| edges.iter().any(|e| e.from == k && e.block.k == 3 && e.block.gap > SEAM)));
            let cap = [far, far, far, tail_cap];
            drive.left = &cap;
            let (at, _) = world.coupled_pressure(&drive, 0, None, &old, dir, &path, probe.x - head.x, &mut moved, &mut fitted, &mut pose, &mut spare)
                .unwrap_or_else(|| panic!("fitted trial at receiver cap {tail_cap}"));
            assert!(at.0 > probe.x + SEAM);
            assert_eq!(moved.iter().filter(|m| m.k == 3).count(), usize::from(tail_cap > 0.));
            let by = |k| moved.iter().find(|m| m.k == k).map_or(V::default(), |m| {
                V(m.body.x - mobs[k].x, m.body.y - mobs[k].y, 0.)
            });
            assert!(by(1).len() > SEAM && by(2).len() > SEAM);
            let tail_by = by(3);
            assert!(tail_by.len() <= tail_cap + SEAM);
            if tail_cap > 0. { assert!(tail_by.len() > SEAM); }
            advanced.push((at.0, [by(1), by(2), tail_by]));
        }
        assert_eq!(advanced[0], advanced[1]);
        assert!(advanced[0].0 > advanced[2].0 + SEAM);
        assert!(advanced[2].0 > advanced[3].0 + SEAM);
    }
}
