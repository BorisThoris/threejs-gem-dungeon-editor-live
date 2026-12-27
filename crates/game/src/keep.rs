//! When a run is written down. A run left anywhere comes back as it was, so whoever closes the window in time could take back
//! what has just gone wrong: what one would take back is therefore written the moment it happens, and the rest now and then.

use gem_core::Ev;

/// Seconds of play between two writings when nothing much happens. What is lost when the machine stops is at most this.
pub const EVERY: f32 = 10.;
/// How long the world waits for whoever comes back into the middle of something, in seconds.
pub const BREATH: f32 = 0.8;

/// What nobody gets to do over. The one list of them: something new that is won, lost, spent or found out belongs here.
pub fn at_once(e: Ev) -> bool {
    use Ev::*;
    matches!(e,
        // What it cost.
        Hurt | Die | Pull | ThiefTakes | ThiefAway | Nick | Plated | Crack | Disarm | Thrown | WeaponLay
        // What was found, spent, drunk and read.
        | Gem | Vein | Key | Chest | ItemGet | ItemReady | Drink | Read | Rattle | WardSet | SnareSet | BombLit | Buy | Heal | RelicGet | WeaponGet | Charges | Mend | Rearm | Whet | ThiefCaught
        // What a room gave away, or did.
        | Unlock | PuzzleWon | PlateBad | GrateDrop | SpikesUp | Dart | SnareSprung | FlagCrack | ArenaStart | ArenaEnd | WallOpen | WallFall | RoofFall | Boom | SentryAlarm
        // How far one got.
        | Descend | FloorStart | WardenRout | WardenStagger | BossDead | DeedDone | Win | Lose)
}
