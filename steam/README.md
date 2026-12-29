# Shipping to Steam

A list to go through from top to bottom. The first part only the owner can do. Nothing here has ever been run against Steam: what a signed-in
client is needed for is written and compiled, and part 6 says how to try it. Look at the linked page before relying on a number; they
were read on 24 December 2026.

## 1. What only the owner can do, in this order

| # | What | How long | Where |
| --- | --- | --- | --- |
| 1 | Pay the fee for this game: $100, not refunded, credited back once it has earned $1,000. The partner account is there already; its one app credit went to another game | minutes, and it starts the 21 days of step 9 | [App fee](https://partner.steamgames.com/doc/gettingstarted/appfee) |
| 2 | See that contracts, bank, tax and identity stand for this account | nothing, if they do; days, if not | [Onboarding](https://partner.steamgames.com/doc/gettingstarted/onboarding) |
| 3 | Look whether the name "Gem Dungeon" is free on Steam. Nobody has looked | minutes; settle it before any art is made | the shop's own search |
| 4 | Create the app. Write down the **app ID** and the **depot IDs** for Windows and Linux, and put them in place of every `REPLACE_*` in `steam/*.vdf` | minutes | [Steamworks](https://partner.steamgames.com) |
| 5 | Say where music, art and texts come from, and answer the two surveys. A draft of both is in `STORE.md` | an hour | [Content survey](https://partner.steamgames.com/doc/gettingstarted/contentsurvey) |
| 6 | Price, release date, and the shop's pictures (part 7) | | |
| 7 | Hand in the store page | 3 to 5 working days; hand it in 7 before it is needed. A link to another shop gets it sent back | [Releasing](https://partner.steamgames.com/doc/store/releasing) |
| 8 | Make "Coming soon" public | at least 2 weeks before release; the date is fixed for the last 2 | [Coming soon](https://partner.steamgames.com/doc/store/coming_soon) |
| 9 | Hand in the build. Say in the notes how a reviewer gets to what the page promises | plan for 14 working days. Release is 21 days after step 1 at the earliest | [Review](https://partner.steamgames.com/doc/store/review_process) |
| 10 | Press Release, and confirm it on the phone | | |

For trying things out the owner also needs a second Steam account on a second machine, with a key for the game, and a Steam Deck.

## 2. Building

One command for a released version, in the Linux VM, with its commit:

```
node scripts/release-steam.mjs <commit>
```

It lays that commit out by itself, builds Windows and Linux, looks at both, begins the Linux game once, starts the Windows game in a window station where nobody
sees or hears it, and puts `gem-dungeon-<version>-<platform>.zip`, `SHA256SUMS` and a `KEEP` that names the commit into
`D:\agent-work\gem-dungeon\<date>-steam-packages`. It uploads nothing, writes over no zip that is there, and writes none at all if one of the two is not as it
should be. `--dry` says what it would do, `--no-try` leaves the start on Windows out.

One platform by itself, from what lies in the checkout, with the result in `release/<platform>/`:

| Platform | Command | Where | Launch executable |
| --- | --- | --- | --- |
| Windows | `node scripts/package-steam.mjs windows` | Windows, or Linux with the 64-bit libraries of MSVC in `~/msvc64` | `Gem Dungeon.exe` |
| Linux and Steam Deck | `node scripts/package-steam.mjs linux` | Linux | `gem-dungeon` |
| macOS | `node scripts/package-steam.mjs macos` | only on a Mac | `Gem Dungeon.app` |

**macOS is not in the first release.** The bundle, its rights and its signature are written and have never been run. It needs a Mac, an Apple
developer account ($99 a year) and [notarizing](https://partner.steamgames.com/doc/store/application/platforms); then put a name for it in place
of `REPLACE_BUNDLE_ID` in `Info.plist` and take the comment off its line in `app_build.vdf`.

The executable carries all its art and sound. Beside it lie Steam's library and `licences.txt`. **`steam_appid.txt` must never ship:** with it the
game would start without Steam.

## 3. Uploading

In the browser: one zip for each depot, from the folder above. Or by steamcmd, out of `release/`.

Install [steamcmd](https://developer.valvesoftware.com/wiki/SteamCMD), then from this directory:

```
steamcmd +login <partner-account> +run_app_build "$(pwd)/app_build.vdf" +quit
```

The build lands on the branch `closedtest`, which has to be made first, with its password (Steamworks > SteamPipe > Builds). Promote it to `default` on the same page once
part 6 has been gone through on it.

## 4. Settings in Steamworks

Nothing of this counts until **Publish** has been pressed.

1. **Installation > General.** One launch option for each platform, the executable above, no arguments. The game opens in a window and remembers whether it was
   last fullscreen; F11 toggles.
2. **Installation > Linux Runtime.** Steam Linux Runtime **4.0**. A build made on Ubuntu 24.04 wants a newer C library than 3.0 has; the packaging
   script says which.
3. **Cloud.** Off twice: `cloud::ON` in `crates/game/src/cloud.rs` is false, so the game keeps no save there whatever this page says, and for the first round of testing it says 0 bytes and 0 files. It has never met Steam. When it is to be tried, set `ON`, and give each user 64 MB and 20 files here. **No Auto-Cloud paths:** the game writes its cloud itself, because it asks the player before one of two runs is lost,
   and Auto-Cloud on the same files would undo that. Settings stay on their machine.
4. **Steam Input.** The template **Gamepad**. Every menu works from the pad.
5. **Community > Rich Presence.** Upload `rich_presence.vdf`.
6. **Stats & Achievements.** Part 5. The boards of the daily dungeon make themselves, one a day and version.
7. **Workshop**, when it is wanted. Tick "Enable ISteamUGC for file transfer"; visibility "Developers Only" until it has been tried;
   [everybody only after its own checklist](https://partner.steamgames.com/doc/features/workshop/implementation).

## 5. Achievements and statistics

The game has twenty-two deeds. `Deed::info` in `crates/core/src/data.rs` is the list, with the Steam API name of each. Create these in
**Steamworks > Stats & Achievements**, by hand or on its page Bulk Import: `achievements-definitions.csv` first, then
`achievements-localization.csv`. Compare their first line with what the page exports itself. Each wants two icons, earned and unearned, 256x256.

| API name | Display name | What it is for |
| --- | --- | --- |
| `ESCAPE` | Out | Climb out of the dungeon with anything at all |
| `HAUL_FIFTEEN` | Worth the Walk | Get out with fifteen gems or more |
| `WARDEN_ROUTED` | It Bleeds | Rout the Warden on the floor's own spikes |
| `SNARE_SPRUNG` | Wire Work | Catch the Warden in a snare you set yourself |
| `THIEF_CAUGHT` | Not Today | Catch the Cutpurse with your gem still on it |
| `NEST_EMPTIED` | Reclaimed | Walk to the nest and take back what was stolen |
| `BAR_BROKEN` | Shut Out | Leave the Warden beating on a door you barred |
| `FLOOR_UNLIT` | Dark Runner | Take a whole floor without ever raising the lantern |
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

What is earned while Steam is away is sent the next time it is there. The lab, `--autoplay` and `--inspect` never start Steam.

## 6. To be tried with a signed-in client

None of this has been run. To begin without the shop, build with `--features steam`, put the app ID in a `steam_appid.txt` beside the executable, and
start it with the client running. Without it everything is played by a stand-in (`crates/game/src/platform/alone.rs`), which the tests use.

| Try | Needs | Right when |
| --- | --- | --- |
| Starting with Steam, without it, and with it but offline | one account | the game plays the same each time |
| A deed done offline, then a start with Steam | one | it is unlocked |
| The friends list | two | it says "On floor 2 with 7 gems", not "#Below" |
| Records and a run on two machines | one, two machines, and `cloud::ON` | records of both are there; of two runs the game asks which |
| Cloud switched off | one | it plays, and nothing is asked |
| The dungeon of the day, to its end | two | both are on the board, and each sees a star beside the other after a while |
| Inviting, joining with the game open, joining with it closed | two | both stand on the page "Play with a friend", and after "Go down" in one dungeon |
| In a live courtyard, face the Ether socket, seat the crystal and visit by the golden rune | two, separate networks | The host stays in their existing yard. The guest takes shape on a clear stone and goes home to their own yard on leaving |
| Access modes at the socket | two, plus a third account for a public request | Invite-only stays unlisted, Friends shows a rune, and a public knock gets no world until the owner allows it. Removing the crystal cancels a waiting knock |
| Steam overlay invite with the game open and closed | two | The same crossing works after consent, and Cancel or a stale invitation returns the traveller to their prior world |
| Playing together for ten minutes, one leaves, the other goes on | two, with the same build; Windows and Linux may play together | nobody waits longer than a moment, and whoever was left leads |
| Two PCs in one house without Steam: Play with a friend, Open a game here, and at the other Type an address | none | both stand on the page; Windows asks once, at the PC that opens the game, whether it may be reached, and has to be told yes for the kind of network the PC is in: many a home network is marked as a public one |
| A creature from the Workshop | one | "By others" shows it beside "Who goes down?", and it is met in the lab |
| The overlay over a run | one | the game waits |

A creature or room for the Workshop is a folder with `creature.txt` or `room.txt` in it (like those in `crates/matter/sheets` and `crates/core/rooms`) and is
uploaded with `steamcmd +login <account> +workshop_build_item "$(pwd)/workshop_item.vdf" +quit`. The game has no button for that. Whoever uploads must have accepted the
Workshop's agreement, or nobody sees their item.

What a stranger's file may do: it is one text of 16 KB at most, nothing else in the folder is opened, no link is followed, and there is nothing in it that could be carried
out. A program beside the game builds it and lives with it for half a minute before the game takes it in. It is only met in the lab, which counts for no
record, no deed, no save and no board.

### The closed test, click by click

1. After the fee: **Create new app**, a game, "Gem Dungeon". Note the app ID; its first depot is one higher.
2. **SteamPipe > Depots.** First depot "Gem Dungeon Windows", system Windows, all languages, 64-bit. **Add new depot** "Gem Dungeon Linux", system Linux + SteamOS. Save.
3. **Installation > General.** Install folder `Gem Dungeon`. Launch option 1: `Gem Dungeon.exe`, no arguments, Launch (Default), Windows. Launch option 2: `gem-dungeon`, no
   arguments, Launch (Default), Linux + SteamOS. Save.
4. **Installation > Linux Runtime.** Steam Linux Runtime 4.0.
5. **All Associated Packages.** Both depots have to be in the package "Developer Comp", or a tester has nothing to download; in the beta-testing and the store package too.
6. **Application > Steam Cloud.** First round: byte quota 0, files 0, so that nobody's saves hang on what has never been tried; the board of the day
   has no entries then, for tapes go through the cloud. Second round, with a build in which `cloud::ON` is true: 67108864 and 20. Leave Auto-Cloud empty in both. "Developers only" may stay ticked if it is offered.
7. **Stats & Achievements.** The six statistics by hand (part 5), then the two files under Bulk Import. Icons can wait; the game does not need them.
8. **Community > Rich Presence.** Upload `rich_presence.vdf`. **Steam Input:** template Gamepad.
9. **Publish.** Look at the list of differences, then publish it. That makes nothing public: the store page and the release are other buttons.
10. **SteamPipe > Builds.** Upload the zip of each depot, if this page offers it, and commit both as one build. Otherwise the upload of part 3.
11. The same page: **Create new app branch** `closedtest`, with the password the owner chose, *before* a build is live on it. Then set the build live on `closedtest`.
    Leave `default` empty, or testers do not need the password.
12. A tester: Library > Gem Dungeon > Properties > Betas > type the password > choose `closedtest`.

Who can test, and when:

| Way | From when | For |
| --- | --- | --- |
| Users & Permissions: add them to the partner group, with no rights but this app | at once | one to a few trusted friends. They are in the company's group: take them out afterwards |
| Keys of the kind "release state override" | asked for three weeks after the app was created at the earliest, if nothing was released yet; each request is looked at | a few friends, the clean way |
| [Playtest](https://partner.steamgames.com/doc/features/playtest) | an app of its own with a small review and capsule pictures. Signing up needs a public store page; keys for it do not | strangers, later |

## 7. The store page

Words are in `STORE.md`. The pictures, all still to be made
([store](https://partner.steamgames.com/doc/store/assets/standard), [library](https://partner.steamgames.com/doc/store/assets/libraryassets)):

| Picture | Size |
| --- | --- |
| Header capsule | 920x430 |
| Small capsule | 462x174 |
| Main capsule | 1232x706 |
| Vertical capsule | 748x896 |
| Library capsule | 600x900 |
| Library hero | 3840x1240 |
| Library logo | 1280x720 |
| Library header | 920x430 |
| Five screenshots | 1920x1080: `cargo run -p gem_dungeon --release --example capture -- shot out.png --seed N --at S` |
| Trailer | 30 to 60 s: the same tool's `film` |

A demo is an app of its own, free, once the main page is public ([demos](https://partner.steamgames.com/doc/store/application/demos)). So is a
[playtest](https://partner.steamgames.com/doc/features/playtest), the best way to try playing together with strangers. The next
[Next Fest](https://partner.steamgames.com/doc/marketing/upcoming_events) is 14 to 21 June 2027, once for each game.

## 8. Steam Deck, point by point

["Verified"](https://partner.steamgames.com/doc/steamdeck/compat) is Valve's word to give, after the build review and by itself. Until then the page does not say it.

| Asked for | Here | Known from |
| --- | --- | --- |
| Everything by pad, without setting anything up | Every menu, and the seed has a pad of digits | tests of the interface |
| The buttons of the pad in hand | Xbox, PlayStation, Nintendo and Deck names; keys are never shown to a pad | a test that draws every screen at 640x400 |
| Letters of 9 pixels at least, 12 advised, at 1280x800 | Small letters are 5 high and drawn twice as large: 10. "Interface size" makes them larger | arithmetic; **to be seen on one** |
| 1280x800 filled | exactly twice 640x400 | the same test |
| 30 frames a second | | **only on a real one** |
| No launcher, no warnings | there is none | |
| Sleeping and waking | a run pauses when the machine slept, the window lost the focus, the pad went or the overlay came | a test of the clock; **the sleep itself only on a real one** |
| Quitting cleanly | saves are written as one goes, and once more on the way out | **only on a real one** |
| Text entry | digits by the game's own pad | |
| Runs on SteamOS | the Linux build | **only on a real one** |
