//! The line through Steam: friends reach each other without opening a port, and nobody sees the other's address. Whoever holds
//! the client calls its `run_callbacks`; here it is only used.

use crate::line::{Line, Peer};
use crate::tuning::{HEARS, MOST};
use steamworks::networking_types::{NetworkingIdentity, SendFlags};
use steamworks::{Client, SteamId};
use std::collections::VecDeque;

/// The channel the game speaks on.
const CHANNEL: u32 = 7;

pub struct Relay { client: Client, come: VecDeque<(Peer, Vec<u8>)> }

/// Somebody by their SteamID.
pub fn peer(id: u64) -> Peer { Peer { at: id as u128, door: 0 } }

impl Relay {
    /// `may`: whose first word is listened to at all. Those in the same lobby, usually.
    pub fn new(client: Client, may: impl Fn(u64) -> bool + Send + 'static) -> Relay {
        client.networking_messages().session_request_callback(move |r| { if r.remote().steam_id().is_some_and(|id| may(id.raw())) { r.accept(); } else { r.reject(); } });
        Relay { client, come: VecDeque::new() }
    }
}
impl Line for Relay {
    fn send(&mut self, to: Peer, bytes: &[u8]) {
        let who = NetworkingIdentity::new_steam_id(SteamId::from_raw(to.at as u64));
        let _ = self.client.networking_messages().send_message_to_user(who, SendFlags::UNRELIABLE_NO_NAGLE | SendFlags::AUTO_RESTART_BROKEN_SESSION, bytes, CHANNEL);
    }
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<Peer> {
        if self.come.is_empty() {
            for m in self.client.networking_messages().receive_messages_on_channel(CHANNEL, HEARS) {
                let Some(id) = m.identity_peer().steam_id() else { continue };
                if m.data().len() <= MOST { self.come.push_back((peer(id.raw()), m.data().to_vec())); }
            }
        }
        let (from, bytes) = self.come.pop_front()?;
        *into = bytes;
        Some(from)
    }
}
