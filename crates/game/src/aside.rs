//! A second copy of this program that does one thing and ends, for what a stranger has written: the rules were not made against whoever
//! writes something up by hand, and a fault in them ends the program. This one nobody misses, and the game goes on beside it.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// How much of an answer is read.
const SAYS: u64 = 400;

pub struct Aside { child: Child, since: Instant, patience: f32 }
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Done { Said(String), /// It fell over, or ate up what there is.
    Fell, Late }

/// This program, wherever it lies.
pub fn myself() -> PathBuf { std::env::var_os("GEM_DUNGEON_ASIDE").map(Into::into).or_else(|| std::env::current_exe().ok()).unwrap_or_default() }

impl Aside {
    /// The text goes in at the door; no answer is waited for longer than so many seconds.
    pub fn begin(by: &PathBuf, args: &[&str], text: String, patience: f32) -> std::io::Result<Aside> {
        let mut c = Command::new(by);
        c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        // No black window of its own.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        let mut child = c.spawn()?;
        // It reads as slowly as it likes; the game does not wait for it.
        if let Some(mut to) = child.stdin.take() { std::thread::spawn(move || { let _ = to.write_all(text.as_bytes()); }); }
        Ok(Aside { child, since: Instant::now(), patience })
    }
    /// Once a frame, until there is an answer.
    pub fn turn(&mut self) -> Option<Done> {
        match self.child.try_wait() {
            Ok(None) if self.since.elapsed().as_secs_f32() < self.patience => None,
            Ok(Some(how)) => {
                let mut said = vec![];
                if let Some(o) = &mut self.child.stdout { let _ = o.take(SAYS).read_to_end(&mut said); }
                Some(if how.success() { Done::Said(String::from_utf8_lossy(&said).trim().into()) } else { Done::Fell })
            }
            _ => Some(Done::Late),
        }
    }
}
impl Drop for Aside { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

/// The other side of it, before anything of the game is begun. True when that was all that was asked.
pub fn asked(args: &[String]) -> bool {
    let args: Vec<&str> = args.iter().map(|a| a.as_str()).collect();
    let text = |most: usize| { let mut t = String::new(); std::io::stdin().take(most as u64 + 1).read_to_string(&mut t).map(|_| t).unwrap_or_default() };
    let says = match args[..] {
        [crate::daily::ASKED, day, gems] => crate::daily::answer(day, gems, &text(crate::daily::LETTERS)).into(),
        [crate::workshop::ASKED, kind] => crate::workshop::answer(kind, &text(crate::workshop::LETTERS)),
        _ => return false,
    };
    println!("{says}");
    true
}
