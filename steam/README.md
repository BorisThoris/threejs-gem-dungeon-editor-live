# Shipping to Steam

Everything here is the mechanical side of a Steam release. It cannot be run
until the Steamworks side exists: an app ID, three depot IDs, and a partner
account with upload rights. Replace every `REPLACE_*` in the `.vdf` files
first.

## 1. What to upload

`cargo build -p gem_dungeon --profile ship --features steam`, then `node scripts/package-steam.mjs`, which puts the
executable, the Steam library it links and the licences into `release/<platform>/`. Each platform is built on itself.

| Platform | Upload from | Launch executable |
| --- | --- | --- |
| Windows | `release/windows/` | `Gem Dungeon.exe` |
| Linux (incl. Steam Deck) | `release/linux/` | `gem-dungeon` |
| macOS | `release/macos/` | `gem-dungeon` |

The executable carries all its art and sound; there are no other files.

## 2. Uploading

Install [steamcmd](https://developer.valvesoftware.com/wiki/SteamCMD), then
from this directory:

```
steamcmd +login <partner-account> +run_app_build "$(pwd)/app_build.vdf" +quit
```

`app_build.vdf` names the three depots; each `depot_*.vdf` says which
folder to upload. The build lands on the `internal` branch. Promote it to
`default` in the Steamworks build page once it has been tested.

## 3. Launch options (Steamworks > Installation > General)

One per platform, the executable above, no arguments. The game opens in a window and remembers whether it was last
fullscreen; F11 toggles.

## 4. Steam Deck

- Set the Steam Input template to **Gamepad**. Every menu works from the pad.
- 1280 x 800 is exactly twice the game's own 640 x 400, so pixels stay square.
- A seed is the one thing that asks for digits; Steam's on-screen keyboard covers it, and it is optional.
- Everything runs on the game's own clock, which stops when the window loses focus or the Deck sleeps.

## 5. Achievements

The game has twenty-two deeds and reports each the first time it is earned. `Deed::info` in `crates/core/src/data.rs` is
the list, with the Steam API name of each. Create these in **Steamworks > Stats & Achievements**:

| API name | Display name | What it is for |
| --- | --- | --- |
| `ESCAPE` | Out | Climb out of the dungeon with anything at all |
| `HAUL_FIFTEEN` | Worth the Walk | Get out with fifteen gems or more |
| `WARDEN_ROUTED` | It Bleeds | Rout the Warden on the floor's own spikes |
| `SNARE_SPRUNG` | Wire Work | Catch the Warden in a snare you set yourself |
| `THIEF_CAUGHT` | Not Today | Catch the Cutpurse with your gem still on it |
| `NEST_EMPTIED` | Reclaimed | Walk to the nest and take back what was stolen |
| `BAR_BROKEN` | Shut Out | Leave the Warden beating on a door you barred |
| `FLOOR_UNLIT` | Dark Runner | Take a whole floor without raising the lantern |
| `NO_LIVES_LOST` | Unspent | Escape without losing a single life |
| `ALL_DELVERS` | All Five | Escape the dungeon as every delver |
| `WALL_OPENED` | Behind the Wall | Open a room the map does not show |
| `WARDEN_BOMBED` | Fire and Iron | Rout the Warden with a bomb |
| `FLOOR_LAST_BREATH` | Last Breath | Leave a floor while it already knows where you are |
| `HARRIER_SPIKED` | Spiked | Bring the Harrier down on the floor's own spikes |
| `KEEPER_SLIPPED` | Past the Keeper | Take the last stairs while the Keeper kneels |
| `ALL_DRAUGHTS_KNOWN` | All Draughts Known | Name every potion and scroll in one run |
| `CROWN_BROKEN` | Uncrowned | Put down the Crown Warden |
| `ARMOUR_UNTOUCHED` | Not a Scratch | Put down somebody in armour whom no blade or ball of yours has touched |
| `THREE_MEETINGS` | Three Ways | Bring three different pairs of stuffs together in one fight |
| `CHARGE_TWO` | Good Conductor | Strike two at once with one charge through the wet, and not yourself |
| `FIRE_DOUSED` | Doused | Put a fire out with water you let loose |
| `SIX_TRIED` | Assayer | Try six different pairs of stuffs in one run |

Each also wants a 64x64 icon, earned and unearned.

And these statistics, on the same page, each with the default 0 and set by the client. `Count::info` in
`crates/game/src/platform/mod.rs` is the list; a test holds both tables to the program.

| Stat | Type | What it counts |
| --- | --- | --- |
| `RUNS` | INT | Runs begun |
| `ESCAPES` | INT | Escapes |
| `GEMS` | INT | Gems carried off, in all |
| `BEST_HAUL` | INT | Most gems in one escape |
| `DEEPEST` | INT | Deepest floor |
| `FASTEST` | INT | Fastest escape, in seconds |

They are sent by `crates/game/src/platform/steam.rs`, which is compiled in only with `--features steam` and does nothing when the
Steam client is not running. For testing outside Steam, put the app ID in a `steam_appid.txt` beside the executable.

## 6. Store page checklist

- Capsule art: header 460x215, small 231x87, main 616x353, vertical
  374x448, library 600x900 and 3840x1240 hero. Nothing exists yet.
- Five screenshots at 1920x1080: `cargo run -p gem_dungeon --release --example capture -- shot out.png --seed N --at S`.
- A 30-60 s trailer: the same tool's `film`.
- Short description, about-this-game copy, system requirements (any
  Direct3D 12 or Vulkan GPU; 1 GB RAM; 50 MB disk).
- Demo apps on Steam are separate app IDs attached to the main app.
