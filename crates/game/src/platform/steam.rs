//! Steam, through the crate `steamworks`. Everything here needs its client running with somebody signed in; without one `start` is None and
//! the game plays the same.
//!
//! Traps of the crate, read in the source of 0.13.1:
//! - An answer's closure runs while the crate holds the lock on all of them: asking for anything in it hangs the game. Ours only push to a channel.
//! - There is one closure for each kind of callback, and a second takes the place of the first. So nobody registers any here: `turn` calls
//!   `process_callbacks` once a frame and looks at what comes. `NetConnectionStatusChanged` belongs to the crate's own sockets.
//! - The closure given to the keyboard is thrown away before the keyboard closes. That it has closed is heard in `turn` as well.
//! - Answers to raw calls are dropped by the dispatcher: a raw call that has one needs a way of its own to fetch it.
//! - An invitation whose text is not UTF-8 makes the crate panic. Only friends can send one.

use super::*;
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use steamworks as s;
use steamworks::CallbackResult as Heard;

mod market;

pub struct Steam {
    client: s::Client, me: Who, lobby: Option<s::LobbyId>, /// Answers to what was asked, which come in the middle of `turn`.
    send: Sender<(u32, Answer)>, answers: Receiver<(u32, Answer)>, /// Goes up with every wish for a lobby, or for none: an answer to an older one is not wanted any more.
    wish: u32, /// To be told at the next turn.
    owed: Vec<Told>, host: Who, doing: Option<Doing>, deeds: Vec<Deed>, counts: Vec<(Count, i32)>, /// A line is being written on the screen.
    writing: bool, /// Why the last lobby was not entered. The answer itself does not say.
    refused: Option<Why>, /// Tapes on their way, and since when.
    coming: Vec<(TapeId, std::time::Instant)>,
    courts: Vec<gem_ui::Rune>, finds_courts: bool,
    market: market::Client,
}
enum Answer { Opened(Result<s::LobbyId, s::SteamError>), Entered(Result<s::LobbyId, ()>), Courts(Vec<s::LobbyId>),
    /// A board was found, for writing on it or for reading.
    Board(For, Option<s::Leaderboard>), Shared(i32, String, Option<u64>), Written(s::Leaderboard, u64, bool), Entries(Option<Vec<s::LeaderboardEntry>>) }
#[derive(Clone, Copy)]
enum For { Writing(i32, u64), Reading }
/// The file a tape is shared from. Steam keeps what was shared for as long as an entry holds on to it.
const TAPE: &str = "today-tape.txt";
/// Seconds until a tape that does not come is given up.
const SLOW: f32 = 60.;

fn who(id: s::SteamId) -> Who { Who(id.raw()) }

impl Steam {
    /// None when Steam is not running, or does not know this game; the game does not mind.
    pub fn start(asked: Option<Join>) -> Option<Steam> {
        let client = s::Client::init().ok()?;
        // Only to be told which pad it is. Its frames are run in `turn`.
        client.input().init(true);
        let (send, answers) = channel();
        let me = who(client.user().steam_id());
        Some(Steam { client, me, lobby: None, send, answers, wish: 0, owed: asked.map(|j| Told::Asked(j, None)).into_iter().collect(), host: me, doing: None, deeds: vec![], counts: vec![], writing: false, refused: None, coming: vec![], courts: vec![], finds_courts: false, market: market::Client::new() })
    }
    /// For the line between the players, which has calls of its own. `turn` is what runs them: nobody else may.
    pub fn client(&self) -> s::Client { self.client.clone() }

    fn answer(&mut self, wish: u32, a: Answer, told: &mut Vec<Told>) {
        if wish != self.wish && matches!(a, Answer::Opened(_) | Answer::Entered(_)) {
            // It took so long that the player has gone elsewhere, and must not sit in it unawares.
            if let Answer::Opened(Ok(l)) | Answer::Entered(Ok(l)) = a && self.lobby != Some(l) { self.client.matchmaking().leave_lobby(l); }
            return;
        }
        match a {
            Answer::Courts(all) => {
                self.finds_courts = false;
                let matchmaking = self.client.matchmaking();
                self.courts = all.into_iter().filter_map(|l| {
                    let lobby = l.raw();
                    let owner = matchmaking.lobby_data(l, "leads")?.parse().ok()?;
                    if owner == 0 || Some(l) == self.lobby { return None; }
                    let data = matchmaking.lobby_data(l, "courtyard-open")?;
                    let (above, places) = data.split_once(' ')?;
                    let (above, places) = (above == "1", places.parse::<u32>().ok()?.min(4));
                    let name = matchmaking.lobby_data(l, "courtyard-name").map(|n| fit(&n)).filter(|n| !n.is_empty()).unwrap_or_else(|| "A courtyard".into());
                    Some(gem_ui::Rune { lobby, owner, name, places, above, knock: true })
                }).collect();
            }
            Answer::Opened(Ok(l)) => { self.lobby = Some(l); self.host = self.me; told.push(Told::Opened(LobbyId(l.raw()))); }
            Answer::Opened(Err(e)) => told.push(Told::NotOpened(match e { s::SteamError::NoConnection | s::SteamError::Timeout | s::SteamError::IOFailure => Why::NoLine, e => Why::Other(e.to_string()) })),
            Answer::Entered(Ok(l)) => { self.lobby = Some(l); self.host = who(self.client.matchmaking().lobby_owner(l)); told.push(Told::Entered { lobby: LobbyId(l.raw()), host: self.host }); }
            Answer::Shared(score, board, Some(tape)) => self.find(&board, For::Writing(score, tape)),
            Answer::Board(For::Writing(score, tape), Some(b)) => {
                let (to, of) = (self.send.clone(), b.clone());
                self.client.user_stats().upload_leaderboard_score(&b, s::UploadScoreMethod::KeepBest, score, &[(tape >> 32) as i32, tape as i32], move |r| { let _ = to.send((0, Answer::Written(of, tape, matches!(r, Ok(Some(w)) if w.was_changed)))); });
            }
            // Its answer is lost on the way, see above. Without it the tape is only kept as long as the file is.
            Answer::Written(b, tape, true) => unsafe { s::sys::SteamAPI_ISteamUserStats_AttachLeaderboardUGC(s::sys::SteamAPI_SteamUserStats_v013(), b.raw(), tape); },
            Answer::Board(For::Reading, Some(b)) => {
                let to = self.send.clone();
                self.client.user_stats().download_leaderboard_entries(&b, s::LeaderboardDataRequest::Global, 1, 10, 2, move |r| { let _ = to.send((0, Answer::Entries(r.ok()))); });
            }
            Answer::Board(For::Reading, None) | Answer::Entries(None) => told.push(Told::Scores(None)),
            Answer::Entries(Some(all)) => told.push(Told::Scores(Some(all.into_iter().map(|e| Score { who: who(e.user), place: e.global_rank.max(0) as u32, score: e.score, tape: match e.details[..] { [a, b] => Some(TapeId((a as u32 as u64) << 32 | b as u32 as u64)), _ => None } }).collect()))),
            Answer::Shared(.., None) | Answer::Board(For::Writing(..), None) | Answer::Written(.., false) => {}
            Answer::Entered(Err(())) => told.push(Told::NotEntered(self.refused.take().unwrap_or(Why::Gone))),
        }
    }
}

impl Steam {
    /// Whether a file can be handed to Steam at all: its owner may have switched that off, for this game or for all.
    fn shares(&self) -> bool { let r = self.client.remote_storage(); r.is_cloud_enabled_for_account() && r.is_cloud_enabled_for_app() }
    fn find(&self, board: &str, what: For) {
        let to = self.send.clone();
        self.client.user_stats().find_or_create_leaderboard(board, s::LeaderboardSortMethod::Descending, s::LeaderboardDisplayType::Numeric, move |r| { let _ = to.send((0, Answer::Board(what, r.ok().flatten()))); });
    }
    /// The crate has no way to fetch a shared file. The answer to the raw call is lost, so it is watched until all of it has come.
    fn fetched(&mut self) -> Vec<Told> {
        let storage = unsafe { s::sys::SteamAPI_SteamRemoteStorage_v016() };
        let mut told = vec![];
        self.coming.retain(|(id, since)| {
            let (mut got, mut all) = (0, 0);
            let knows = unsafe { s::sys::SteamAPI_ISteamRemoteStorage_GetUGCDownloadProgress(storage, id.0, &mut got, &mut all) };
            // Whoever made it says how long it is: nothing longer than a tape is taken in.
            if all as i64 > daily::LETTERS as i64 || since.elapsed().as_secs_f32() > SLOW { told.push(Told::Tape(*id, None)); return false; }
            if !knows || all <= 0 || got < all { return true; }
            let mut bytes = vec![0u8; all as usize];
            let n = unsafe { s::sys::SteamAPI_ISteamRemoteStorage_UGCRead(storage, id.0, bytes.as_mut_ptr().cast(), all, 0, s::sys::EUGCReadAction::k_EUGCRead_Close) };
            told.push(Told::Tape(*id, if n == all { String::from_utf8(bytes).ok() } else { None }));
            false
        });
        told
    }
}

impl Platform for Steam {
    fn market_do(&mut self, action: gem_ui::market::MarketAction) { self.market.start(&self.client, action); }
    fn market_view(&self) -> Option<&gem_ui::market::Market> { Some(self.market.view()) }

    fn turn(&mut self) -> Vec<Told> {
        let mut told = std::mem::take(&mut self.owed);
        self.client.input().run_frame();
        let mut heard = vec![];
        self.client.process_callbacks(|c| heard.push(c));
        for c in &heard { if let Heard::LobbyEnter(e) = c { self.refused = match e.chat_room_enter_response {
            s::ChatRoomEnterResponse::Success => None,
            s::ChatRoomEnterResponse::Full => Some(Why::Full),
            s::ChatRoomEnterResponse::NotAllowed => Some(Why::Shut),
            s::ChatRoomEnterResponse::DoesntExist => Some(Why::Gone),
            r => Some(Why::Other(format!("{r:?}"))),
        }; } }
        while let Ok((wish, a)) = self.answers.try_recv() { self.answer(wish, a, &mut told); }
        for c in heard { match c {
            Heard::TicketForWebApiResponse(ticket) => self.market.ticket(&self.client, ticket),
            Heard::GameLobbyJoinRequested(j) => told.push(Told::Asked(Join::Lobby(LobbyId(j.lobby_steam_id.raw())), Some(who(j.friend_steam_id)))),
            Heard::GameRichPresenceJoinRequested(s::GameRichPresenceJoinRequested { friend_steam_id: by, connect }) => if let Some(j) = join_in(&connect.split(' ').map(String::from).collect::<Vec<_>>()) { told.push(Told::Asked(j, Some(who(by)).filter(|w| w.0 != 0))); },
            Heard::LobbyChatUpdate(u) if Some(u.lobby) == self.lobby && who(u.user_changed) != self.me => {
                let w = who(u.user_changed);
                told.push(if matches!(u.member_state_change, s::ChatMemberStateChange::Entered) { Told::Came(w) } else { Told::Went(w) });
            }
            Heard::GameOverlayActivated(o) => told.push(Told::Covered(o.active)),
            Heard::GamepadTextInputDismissed(d) if self.writing => { self.writing = false; told.push(Told::Typed(self.client.utils().get_entered_gamepad_text_input(&d))); }
            _ => {}
        } }
        self.market.turn(&self.client);
        if let Some(l) = self.lobby {
            let host = who(self.client.matchmaking().lobby_owner(l));
            if host != self.host && host.0 != 0 { self.host = host; told.push(Told::Host(host)); }
        }
        told.extend(self.fetched());
        told
    }
    fn me(&self) -> Who { self.me }
    fn name(&self, w: Who) -> String {
        let f = self.client.friends();
        fit(&if w == self.me { f.name() } else { f.get_friend(s::SteamId::from_raw(w.0)).name() })
    }

    fn open(&mut self, places: u8) { self.open_courtyard(places, gem_ui::CourtyardAccess::Friends); }
    fn open_courtyard(&mut self, places: u8, access: gem_ui::CourtyardAccess) {
        self.leave();
        use gem_ui::CourtyardAccess::*;
        let kind = match access { Invite => s::LobbyType::Private, Friends => s::LobbyType::FriendsOnly, Knock => s::LobbyType::Public };
        let (to, wish) = (self.send.clone(), self.wish);
        self.client.matchmaking().create_lobby(kind, places.max(1) as u32, move |r| { let _ = to.send((wish, Answer::Opened(r))); });
    }
    fn enter(&mut self, lobby: LobbyId) {
        let l = s::LobbyId::from_raw(lobby.0);
        if self.lobby == Some(l) { return; }
        self.leave();
        let (to, wish) = (self.send.clone(), self.wish);
        self.client.matchmaking().join_lobby(l, move |r| { let _ = to.send((wish, Answer::Entered(r))); });
    }
    fn leave(&mut self) { self.wish += 1; if let Some(l) = self.lobby.take() { self.client.matchmaking().leave_lobby(l); } }
    fn members(&self) -> Vec<Who> { self.lobby.map(|l| self.client.matchmaking().lobby_members(l).into_iter().map(who).collect()).unwrap_or_default() }
    fn joinable(&mut self, yes: bool) { if let Some(l) = self.lobby { self.client.matchmaking().set_lobby_joinable(l, yes); } }
    fn note(&mut self, key: &str, value: &str) { if let Some(l) = self.lobby { self.client.matchmaking().set_lobby_data(l, key, value); } }
    fn noted(&self, key: &str) -> Option<String> { self.client.matchmaking().lobby_data(self.lobby?, key).filter(|v| !v.is_empty()) }
    fn can_invite(&self) -> bool { true }
    fn invite(&mut self) { if let Some(l) = self.lobby { self.client.friends().activate_invite_dialog(l); } }

    fn find_courtyards(&mut self, rules: &str) {
        use s::{DistanceFilter, LobbyKey, LobbyListFilter, StringFilter, StringFilterKind};
        if self.finds_courts { return; }
        let matching = vec![StringFilter(LobbyKey::new("courtyard"), "knock", StringFilterKind::Equal), StringFilter(LobbyKey::new("rules"), rules, StringFilterKind::Equal)];
        self.finds_courts = true;
        let send = self.send.clone();
        let mm = self.client.matchmaking();
        mm.set_lobby_list_filter(LobbyListFilter { string: Some(matching), open_slots: Some(1), distance: Some(DistanceFilter::Far), count: Some(18), ..Default::default() })
            .request_lobby_list(move |r| { let _ = send.send((0, Answer::Courts(r.unwrap_or_default()))); });
    }

    fn courtyard_signs(&self) -> Vec<gem_ui::Rune> {
        let app = self.client.utils().app_id();
        self.client.friends().get_friends(s::FriendFlags::IMMEDIATE).into_iter().filter_map(|friend| {
            let game = friend.game_played()?;
            if game.game.app_id() != app || game.lobby.raw() == 0 || Some(game.lobby) == self.lobby { return None; }
            let presence = friend.rich_presence("ether_courtyard")?;
            let mut fields = presence.split_whitespace();
            let lobby: u64 = fields.next()?.parse().ok()?;
            if lobby != game.lobby.raw() { return None; }
            let above = fields.next()? == "1";
            let places: u32 = fields.next()?.parse().ok()?;
            Some(gem_ui::Rune { lobby, owner: friend.id().raw(), name: fit(&friend.name()), places, above, knock: false })
        }).chain(self.courts.iter().filter(|r| self.lobby.is_none_or(|l| l.raw() != r.lobby)).cloned()).collect()
    }
    fn publish_courtyard(&mut self, state: Option<(bool, u32)>, access: gem_ui::CourtyardAccess) {
        if access == gem_ui::CourtyardAccess::Knock {
            let sign = state.map(|(above, places)| format!("{} {places}", above as u8)).unwrap_or_default();
            self.note("courtyard-open", &sign);
        }
        let state = state.filter(|_| access == gem_ui::CourtyardAccess::Friends);
        let f = self.client.friends();
        let route = self.lobby.zip(state);
        let sign = route.map(|(l, (above, places))| format!("{} {} {places}", l.raw(), above as u8));
        let connect = route.filter(|(_, (above, places))| *above && *places > 0).map(|(l, _)| format!("+connect_lobby {}", l.raw()));
        f.set_rich_presence("ether_courtyard", sign.as_deref());
        f.set_rich_presence("connect", connect.as_deref());
    }

    fn line(&self, guests: Guests) -> Option<Box<dyn gem_link::Line>> {
        use gem_link::relay::{Relay, steam};
        let (me, sockets) = (self.me, steam::Steam::new(self.client())?);
        Some(Box::new(Relay::new(sockets, move |w| w != me.0 && guests.lock().is_ok_and(|g| g.contains(&Who(w))))))
    }

    fn doing(&mut self, what: &Doing) {
        if self.doing.as_ref() == Some(what) { return; }
        let f = self.client.friends();
        for (k, v) in what.fills() { f.set_rich_presence(k, Some(&v)); }
        f.set_rich_presence("steam_display", Some(what.token()));
        self.doing = Some(what.clone());
    }
    fn deeds(&mut self, all: &[Deed]) {
        let stats = self.client.user_stats();
        let new: Vec<Deed> = all.iter().copied().filter(|d| !self.deeds.contains(d)).filter(|d| { let a = stats.achievement(d.info().2); a.get() == Ok(true) || a.set().is_ok() }).collect();
        if !new.is_empty() && stats.store_stats().is_ok() { self.deeds.extend(new); }
    }
    fn counts(&mut self, all: &[(Count, i32)]) {
        if self.counts == all { return; }
        let stats = self.client.user_stats();
        let ok = all.iter().all(|(c, n)| stats.get_stat_i32(c.info().0).is_ok_and(|was| c.best(was, *n) == was || stats.set_stat_i32(c.info().0, *n).is_ok()));
        if ok && stats.store_stats().is_ok() { self.counts = all.to_vec(); }
    }
    fn keeps(&self) -> bool { cloud::ON && self.shares() }
    fn kept(&self, name: &str) -> Option<String> {
        let f = self.client.remote_storage().file(&format!("{name}.txt"));
        let mut all = vec![];
        // What is there and cannot be read is not the same as nothing: it comes as something nobody understands, and is left alone.
        f.exists().then(|| if f.read().read_to_end(&mut all).is_ok() { String::from_utf8(all).unwrap_or_default() } else { String::new() })
    }
    fn keep(&mut self, name: &str, text: &str) -> bool {
        let mut f = self.client.remote_storage().file(&format!("{name}.txt")).write();
        let written = f.write_all(text.as_bytes()).is_ok();
        // It is only there once it is shut, and the crate does not say whether that went well.
        drop(f);
        written && self.kept(name).as_deref() == Some(text)
    }
    fn now(&self) -> u64 { self.client.utils().get_server_real_time() as u64 }
    fn others(&self) -> Vec<(u64, std::path::PathBuf)> {
        let u = self.client.ugc();
        u.subscribed_items(false).into_iter().filter(|i| { let s = u.item_state(*i); s.contains(s::ItemState::INSTALLED) && !s.intersects(s::ItemState::NEEDS_UPDATE | s::ItemState::DOWNLOADING) }).filter_map(|i| Some((i.0, u.item_install_info(i)?.folder.into()))).collect()
    }
    fn boards(&self) -> bool { true }
    fn score(&mut self, board: &str, score: i32, tape: &str) {
        // Shared files go through the cloud: whoever has switched that off is on the board without proof, so not at all.
        if tape.len() > daily::LETTERS || !self.shares() { return; }
        let mut f = self.client.remote_storage().file(TAPE).write();
        if f.write_all(tape.as_bytes()).is_err() { return; }
        drop(f);
        let (to, board) = (self.send.clone(), board.to_string());
        self.client.remote_storage().file(TAPE).share(move |r| { let _ = to.send((0, Answer::Shared(score, board, r.ok()))); });
    }
    fn scores(&mut self, board: &str) { self.find(board, For::Reading); }
    fn tape(&mut self, id: TapeId) {
        unsafe { s::sys::SteamAPI_ISteamRemoteStorage_UGCDownload(s::sys::SteamAPI_SteamRemoteStorage_v016(), id.0, 0); }
        self.coming.push((id, std::time::Instant::now()));
    }
    fn pad(&self) -> Option<PadKind> {
        let i = self.client.input();
        let first = *i.get_connected_controllers().first()?;
        Some(match i.get_input_type_for_handle(first) {
            s::InputType::PS3Controller | s::InputType::PS4Controller | s::InputType::PS5Controller => PadKind::Sony,
            s::InputType::SwitchProController | s::InputType::SwitchJoyConPair | s::InputType::SwitchJoyConSingle => PadKind::Nintendo,
            s::InputType::SteamDeckController | s::InputType::SteamController => PadKind::Deck,
            s::InputType::Unknown => return None,
            _ => PadKind::Xbox,
        })
    }
    fn write(&mut self, what: &str, now: &str, most: u32) -> bool {
        let clean = |t: &str| t.replace('\0', "");
        self.writing = self.client.utils().show_gamepad_text_input(s::GamepadTextInputMode::Normal, s::GamepadTextInputLineMode::SingleLine, &clean(what), most, Some(&clean(now)), |_| {});
        self.writing
    }
}

impl Drop for Steam {
    fn drop(&mut self) { self.market.cancel_ticket(&self.client); }
}
impl Drop for Steam { fn drop(&mut self) { self.leave(); self.client.friends().clear_rich_presence(); } }
