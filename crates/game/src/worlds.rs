//! The worlds somebody keeps on this machine. Each has a run of its own and a place above of its own, with its village and its locker; what
//! one has done and learnt goes with them from one to the next. The one that was played last stands first, and is the one gone on with.
//!
//! The first keeps its run and its place where they were before there was more than one, so nobody has to bring anything over.

use crate::store::Store;
use gem_core::World;
use gem_core::rng::Rng;

const HEAD: &str = "worlds1";
const KEY: &str = "worlds";
const HOW: [&str; 16] = ["Quiet", "Crooked", "Hollow", "Drowned", "Lantern", "Bitter", "Sunken", "Thorn", "Amber", "Restless", "Salt", "Hungry", "Pale", "Iron", "Mossy", "Last"];
const WHAT: [&str; 16] = ["Stair", "Orchard", "Kettle", "Mile", "Harbour", "Lodge", "Meadow", "Bell", "Acre", "Ferry", "Hearth", "Furrow", "Well", "Gate", "Hill", "Cellar"];

/// One of them. `counted`: how many gems of its run are in the records already. `note`: where its run stands, or nothing if there is none.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept { id: u32, pub counted: i32, pub name: String, pub note: String }
/// Never empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Worlds(Vec<Kept>);

/// Where a run stands, in a line.
pub fn stands(w: &World) -> String { format!("{}, {} {}", w.place().0, w.player.lives, if w.player.lives == 1 { "life" } else { "lives" }) }
pub fn note(w: &World) -> String { format!("{}: {}", w.delver.info().name, stands(w)) }

impl Kept {
    fn key(&self, what: &str) -> String { if self.id == 1 { what.into() } else { format!("{what}-{}", self.id) } }
    /// Nobody has done anything there yet.
    fn untouched(&self, store: &Store) -> bool { ["run", "above"].iter().all(|k| store.get(&self.key(k)).is_empty()) }
    fn clear(&self, store: &Store) -> bool { ["run", "above"].iter().all(|k| store.put(&self.key(k), "")) }
}

impl Worlds {
    pub fn read(store: &Store) -> Worlds {
        let text = store.get(KEY);
        let mut lines = text.lines();
        let mut all: Vec<Kept> = vec![];
        if lines.next() == Some(HEAD) {
            for l in lines {
                let [id, counted, name, note] = l.split('\t').collect::<Vec<_>>()[..] else { continue };
                let (Ok(id), Ok(counted)) = (id.parse(), counted.parse()) else { continue };
                if id > 0 && all.iter().all(|k| k.id != id) { all.push(Kept { id, counted, name: name.into(), note: note.into() }); }
            }
        }
        if all.is_empty() { all.push(Kept { id: 1, counted: 0, name: "The Old Stair".into(), note: String::new() }); }
        Worlds(all)
    }
    pub fn write(&self, store: &Store) -> bool {
        let lines: Vec<String> = self.0.iter().map(|k| format!("{}\t{}\t{}\t{}", k.id, k.counted, k.name, k.note)).collect();
        store.put(KEY, &format!("{HEAD}\n{}", lines.join("\n")))
    }
    pub fn all(&self) -> &[Kept] { &self.0 }
    /// The one that is played, or would be.
    pub fn here(&mut self) -> &mut Kept { &mut self.0[0] }
    /// Where its run is kept, and its place above.
    pub fn run(&self) -> String { self.0[0].key("run") }
    pub fn above(&self) -> String { self.0[0].key("above") }
    pub fn choose(&mut self, i: usize) { if i < self.0.len() { let k = self.0.remove(i); self.0.insert(0, k); } }
    /// Another one stands first. One in which nobody has done anything yet is as good as new.
    pub fn found(&mut self, store: &Store, seed: u32) {
        if let Some(i) = self.0.iter().position(|k| k.untouched(store)) { return self.choose(i); }
        let mut dice = Rng::named(seed, "the name of a world");
        let mut name = String::new();
        for _ in 0..99 {
            name = format!("The {} {}", dice.pick(&HOW), dice.pick(&WHAT));
            if self.0.iter().all(|k| k.name != name) { break; }
        }
        let k = Kept { id: self.0.iter().map(|k| k.id).max().unwrap_or(0) + 1, counted: 0, name, note: String::new() };
        // Something may be left of one that was there before.
        k.clear(store);
        self.0.insert(0, k);
    }
    /// Takes one away with all that is in it, and says whether that could be done. Its things go first: if the program stops half way,
    /// there is an empty world in the list and not a full one that nobody can see.
    pub fn delete(&mut self, store: &Store, i: usize, seed: u32) -> bool {
        if i >= self.0.len() || !self.0[i].clear(store) { return false; }
        self.0.remove(i);
        if self.0.is_empty() { self.found(store, seed); }
        self.write(store)
    }
}
