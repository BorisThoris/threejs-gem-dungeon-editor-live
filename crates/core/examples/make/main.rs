//! Sets up a new stuff, creature or room in every place it has to be named in, so that the compiler has nothing left to ask:
//!
//! ```text
//! cargo run -p gem_core --example make -- creature lamp_man                 from what the lab keeps in sheets/draft.txt
//! cargo run -p gem_core --example make -- creature lamp_man like Golem      from a figure or a creature the game has
//! cargo run -p gem_core --example make -- room wash_house                   from what the lab keeps in rooms/draft.txt
//! cargo run -p gem_core --example make -- stuff sea_brine like water        with everything water does
//! cargo run -p gem_core --example make -- bank 'lab1 ... row=iron,edge,9 meet=oil,iron,eat'   what a line of the lab changed
//! cargo run -p gem_core --example make -- where Water                       every line that names it
//! ```
//! With `--dry` it says what it would write and writes nothing. It does all of it or none.

mod edits;
use edits::{Done, Src};

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let dry = a.iter().any(|w| w == "--dry");
    a.retain(|w| w != "--dry");
    let mut s = Src::here();
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    let done: Result<Done, String> = match w[..] {
        ["creature", name] => s.creature(name, None), ["creature", name, "like", of] => s.creature(name, Some(of)),
        ["room", name] => s.room(name, None), ["room", name, "like", of] => s.room(name, Some(of)),
        ["stuff", name, "like", of] => s.stuff(name, of),
        ["bank", line] => s.bank(line),
        ["where", name] => { for l in s.places(name) { println!("{l}"); } return; }
        _ => Err("creature NAME [like FIGURE] | room NAME [like ROOM] | stuff NAME like STUFF | bank 'lab1 ...' | where NAME, and --dry".into()),
    };
    match done.and_then(|d| if dry { Ok(d) } else { s.write().map(|()| d) }) {
        Ok(d) => { for l in s.changed() { println!("{l}"); } println!("{}{}", if dry { "(nothing is written) " } else { "" }, d.0); }
        Err(e) => { eprintln!("Nothing is written: {e}"); std::process::exit(1); }
    }
}
