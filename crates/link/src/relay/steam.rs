//! Steam's sockets from one account to another, always by way of its relays. Whoever holds the client runs its callbacks once a
//! frame: without that no call comes through. Nothing is registered here, since the crate knows one closure for each callback.

use super::{Sockets, Stands};
use crate::tuning::MOST;
use steamworks::networking_sockets::{ListenSocket, NetConnection};
use steamworks::networking_types::{ListenSocketEvent, NetConnectionEnd, AppNetConnectionEnd, NetworkingConfigEntry, NetworkingConfigValue, NetworkingConnectionState, NetworkingIdentity, SendFlags};
use steamworks::{Client, SteamId};

/// The door the game is behind, on every machine.
const DOOR: i32 = 7;
/// Of `P2P_Transport_ICE_Enable`: no way but the relays, so that no address is ever told to the other side.
const RELAYS_ONLY: i32 = 0;

pub struct Steam { client: Client, listens: ListenSocket }
fn options() -> [NetworkingConfigEntry; 1] { [NetworkingConfigEntry::new_int32(NetworkingConfigValue::P2PTransportICEEnable, RELAYS_ONLY)] }

/// Looks for the way to the relays. That takes some seconds, so it is begun before anybody is called.
pub fn warm(client: &Client) { client.networking_utils().init_relay_network_access(); }

impl Steam {
    /// None when Steam gives no socket.
    pub fn new(client: Client) -> Option<Steam> {
        warm(&client);
        let listens = client.networking_sockets().create_listen_socket_p2p(DOOR, options()).ok()?;
        Some(Steam { client, listens })
    }
}
impl Sockets for Steam {
    type Call = NetConnection;
    fn call(&mut self, who: u64) -> Option<NetConnection> { self.client.networking_sockets().connect_p2p(NetworkingIdentity::new_steam_id(SteamId::from_raw(who)), DOOR, options()).ok() }
    fn called(&mut self, may: &dyn Fn(u64) -> bool) -> Option<(u64, NetConnection)> {
        while let Some(e) = self.listens.try_receive_event() { match e {
            ListenSocketEvent::Connecting(r) => {
                if r.remote().steam_id().is_some_and(|id| may(id.raw())) { let _ = r.accept(); } else { r.reject(NetConnectionEnd::App(AppNetConnectionEnd::generic_normal()), None); }
            }
            ListenSocketEvent::Connected(c) => if let Some(id) = c.remote().steam_id() { return Some((id.raw(), c.take_connection())); },
            // Seen when the call is asked how it stands.
            ListenSocketEvent::Disconnected(_) => {}
        } }
        None
    }
    fn stands(&self, call: &NetConnection) -> Stands {
        // Nobody else empties this, and it would grow.
        while call.try_receive_event().is_some() {}
        match call.info().ok().and_then(|i| i.state().ok()) {
            Some(NetworkingConnectionState::Connected) => Stands::Open,
            Some(NetworkingConnectionState::Connecting | NetworkingConnectionState::FindingRoute) => Stands::Rings,
            _ => Stands::Gone,
        }
    }
    fn send(&mut self, call: &NetConnection, bytes: &[u8]) { let _ = call.send_message(bytes, SendFlags::UNRELIABLE_NO_NAGLE); }
    fn hear(&mut self, call: &mut NetConnection, most: usize, into: &mut dyn FnMut(&[u8])) {
        for m in call.receive_messages(most).unwrap_or_default() { if m.data().len() <= MOST { into(m.data()); } }
    }
}
