//! The Tally Board speaks only to the HTTPS origin set when this program is built.

use gem_ui::market::{Delivery, Lot, Market, MarketAction, Order, Terms};
use serde_json::{Value, json};
use std::io::Read;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use steamworks as s;

const IDENTITY: &str = "gem-dungeon-ether-market";
const TICKET_WAIT: Duration = Duration::from_secs(8);
const ASK_WAIT: Duration = Duration::from_secs(12);
const ANSWER_BYTES: u64 = 128 * 1024;
const PAGES: usize = 3;
const MATERIALS: [&str; 5] = ["bone", "cloth", "iron", "stone", "wood"];
const OFFLINE: &str = "The Tally Board could not be reached.";
const STEAM: &str = "Steam could not prove who you are to the Tally Board.";
const RETRY: &str = "The answer was lost. Check the last request before sending a new one.";
const BAD_TALLY: &str = "The Tally Board sent an unreadable tally.";

pub(super) struct Client {
    origin: Option<String>,
    account: Option<u64>,
    view: Market,
    doing: Doing,
    bearer: Option<Session>,
    retry: Option<Command>,
}

enum Doing {
    Idle,
    Ticket { job: Job, handle: s::AuthTicket, until: Instant },
    Http { command: Option<Command>, handle: Option<s::AuthTicket>, answer: Receiver<Answer> },
}

struct Job { account: u64, command: Option<Command> }
#[derive(Clone)]
struct Command { id: String, data: Value }
struct Session { account: u64, bearer: String, expires: u64 }
struct Board { orders: Vec<Order>, wallet: Vec<Lot>, deliveries: Vec<Delivery>, more: bool }
struct Answer { session: Option<Session>, view: Option<Board>, note: &'static str, command: Outcome }

#[derive(Clone, Copy)]
enum Outcome { Unsent, Unknown, Answered }

impl Client {
    pub(super) fn new() -> Self {
        let origin = option_env!("GEM_MARKET_URL").and_then(origin);
        let view = Market { available: origin.is_some(), ..Default::default() };
        Self { origin, account: None, view, doing: Doing::Idle, bearer: None, retry: None }
    }

    pub(super) fn view(&self) -> &Market { &self.view }

    pub(super) fn start(&mut self, steam: &s::Client, action: MarketAction) {
        if !matches!(self.doing, Doing::Idle) { return; }
        let Some(origin) = self.origin.clone() else { return; };
        let user = steam.user();
        if !user.logged_on() { self.view.note = STEAM.into(); return; }
        let account = user.steam_id().raw();
        self.uses_account(account);
        let command = match self.prepares(action) {
            Ok(command) => command,
            Err(note) => { self.view.note = note.into(); return; }
        };
        let job = Job { account, command };
        self.view.note.clear();
        self.view.busy = true;
        if self.bearer.as_ref().is_some_and(|s| s.account == job.account && s.expires > now().saturating_add(5_000)) {
            self.sends(origin, job, None);
        } else {
            self.bearer = None;
            self.doing = Doing::Ticket { job, handle: user.authentication_session_ticket_for_webapi(IDENTITY), until: Instant::now() + TICKET_WAIT };
        }
    }

    fn uses_account(&mut self, account: u64) {
        if self.account == Some(account) { return; }
        self.account = Some(account);
        self.bearer = None;
        self.retry = None;
        self.view = Market { available: self.origin.is_some(), ..Default::default() };
    }

    fn prepares(&self, action: MarketAction) -> Result<Option<Command>, &'static str> {
        if action == MarketAction::Retry { return self.retry.clone().map(Some).ok_or("There is no unanswered request."); }
        let Some(data) = command(action).map_err(|_| "The offer is incomplete.")? else { return Ok(None); };
        if self.retry.is_some() { return Err(RETRY); }
        Ok(Some(Command { id: format!("{:016x}{:016x}", gem_link::dice(), gem_link::dice()), data }))
    }

    pub(super) fn ticket(&mut self, steam: &s::Client, answer: s::TicketForWebApiResponse) {
        if !matches!(&self.doing, Doing::Ticket { handle, .. } if *handle == answer.ticket_handle) { return; }
        let Doing::Ticket { job, handle, until } = std::mem::replace(&mut self.doing, Doing::Idle) else { return; };
        let ticket = usize::try_from(answer.ticket_len).ok().filter(|n| *n != 0).and_then(|n| answer.ticket.get(..n));
        if let Some((origin, ticket)) = self.origin.clone().zip(ticket).filter(|_| answer.result.is_ok() && Instant::now() < until) {
            self.sends(origin, job, Some((handle, ticket.to_vec())));
        } else {
            steam.user().cancel_authentication_ticket(handle);
            self.view.busy = false;
            self.view.note = STEAM.into();
        }
    }

    fn sends(&mut self, origin: String, job: Job, ticket: Option<(s::AuthTicket, Vec<u8>)>) {
        let session = self.bearer.take();
        let command = job.command.clone();
        let (handle, ticket) = ticket.map_or((None, None), |(h, t)| (Some(h), Some(t)));
        let (send, answer) = channel();
        // A failed spawn leaves an empty receiver and settles on the next frame.
        let _ = std::thread::Builder::new().name("tally-board".into()).spawn(move || {
            let _ = send.send(BoardHttp::new(origin).runs(job, session, ticket.as_deref()));
        });
        self.doing = Doing::Http { command, handle, answer };
    }

    pub(super) fn turn(&mut self, steam: &s::Client) {
        let outcome = match &self.doing {
            Doing::Idle => return,
            Doing::Ticket { until, .. } if Instant::now() >= *until => Answer { session: None, view: None, note: STEAM, command: Outcome::Unsent },
            Doing::Ticket { .. } => return,
            Doing::Http { command, answer, .. } => match answer.try_recv() {
                Ok(a) => a,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Answer { session: None, view: None, note: OFFLINE, command: if command.is_some() { Outcome::Unknown } else { Outcome::Unsent } },
            }
        };
        self.cancel_ticket(steam);
        let command = match std::mem::replace(&mut self.doing, Doing::Idle) { Doing::Http { command, .. } => command, _ => None };
        self.finishes(command, outcome);
    }

    fn finishes(&mut self, command: Option<Command>, outcome: Answer) {
        match outcome.command {
            Outcome::Unknown if command.is_some() => self.retry = command,
            Outcome::Answered if command.is_some() => self.retry = None,
            _ => {}
        }
        self.bearer = outcome.session;
        if let Some(b) = outcome.view { (self.view.orders, self.view.wallet, self.view.deliveries) = (b.orders, b.wallet, b.deliveries); }
        self.view.note = outcome.note.into();
        self.view.busy = false;
        self.view.retrying = self.retry.is_some();
    }

    pub(super) fn cancel_ticket(&self, steam: &s::Client) {
        let handle = match self.doing { Doing::Ticket { handle, .. } => Some(handle), Doing::Http { handle, .. } => handle, _ => None };
        if let Some(handle) = handle { steam.user().cancel_authentication_ticket(handle); }
    }
}

fn origin(s: &str) -> Option<String> {
    let uri: ureq::http::Uri = s.parse().ok()?;
    let authority = uri.authority()?;
    if uri.scheme_str() != Some("https") || authority.as_str().contains('@') || authority.host().is_empty()
        || uri.path_and_query().is_some_and(|p| p.as_str() != "/") || s.contains('#') { return None; }
    Some(format!("https://{authority}"))
}

struct BoardHttp { origin: String, http: ureq::Agent, until: Instant }
enum Place { Session, Orders(u64), Wallet(u64), Commands }
#[derive(Clone, Copy)]
enum Failed { Line, Status(u16), Data }

impl BoardHttp {
    fn new(origin: String) -> Self {
        let config = ureq::Agent::config_builder().https_only(true).max_redirects(0).proxy(None).http_status_as_error(false).build();
        Self { origin, http: ureq::Agent::new_with_config(config), until: Instant::now() + ASK_WAIT }
    }

    fn asks(&self, place: Place, session: Option<&Session>, body: Option<Value>) -> Result<Value, Failed> {
        let path = match place {
            Place::Session => "/v1/session".into(),
            Place::Orders(n) => format!("/v1/orders?after={n}"),
            Place::Wallet(n) => format!("/v1/wallet?after={n}"),
            Place::Commands => "/v1/commands".into(),
        };
        let remaining = self.until.checked_duration_since(Instant::now()).ok_or(Failed::Line)?;
        let url = format!("{}{path}", self.origin);
        let mut r = if let Some(body) = body {
            let mut r = self.http.post(&url).config().timeout_global(Some(remaining)).build().header("Content-Type", "application/json");
            if let Some(s) = session { r = r.header("Authorization", format!("Bearer {}", s.bearer)); }
            r.send(body.to_string().as_bytes())
        } else {
            let s = session.ok_or(Failed::Data)?;
            self.http.get(&url).config().timeout_global(Some(remaining)).build().header("Authorization", format!("Bearer {}", s.bearer)).call()
        }.map_err(|_| Failed::Line)?;
        let code = r.status().as_u16();
        if !(200..300).contains(&code) { return Err(Failed::Status(code)); }
        let mut answer = Vec::new();
        r.body_mut().with_config().limit(ANSWER_BYTES).reader().read_to_end(&mut answer).map_err(|_| Failed::Data)?;
        serde_json::from_slice(&answer).map_err(|_| Failed::Data)
    }

    fn authenticates(&self, ticket: &[u8], account: u64) -> Result<Session, Failed> {
        use std::fmt::Write as _;
        let mut hex = String::with_capacity(ticket.len() * 2);
        for b in ticket { let _ = write!(hex, "{b:02x}"); }
        let response = self.asks(Place::Session, None, Some(json!({ "ticket": hex })))?;
        if response["account"].as_str().and_then(|s| s.parse().ok()) != Some(account) { return Err(Failed::Data); }
        let bearer = response["token"].as_str().filter(|s| !s.is_empty() && s.len() <= 512
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))).ok_or(Failed::Data)?;
        let expires = response["expiresAt"].as_u64().filter(|v| *v > now()).ok_or(Failed::Data)?;
        Ok(Session { account, bearer: bearer.into(), expires })
    }

    fn runs(&self, job: Job, session: Option<Session>, ticket: Option<&[u8]>) -> Answer {
        let session = match session.or_else(|| ticket.and_then(|t| self.authenticates(t, job.account).ok())) {
            Some(s) => s,
            None => return Answer { session: None, view: None, note: STEAM, command: Outcome::Unsent },
        };
        let mut done = Outcome::Unsent;
        if let Some(c) = job.command {
            let mut data = c.data;
            data["requestId"] = Value::String(c.id);
            match self.asks(Place::Commands, Some(&session), Some(data)) {
                Ok(v) if id(&v["transactionId"]).is_some() => done = Outcome::Answered,
                Err(Failed::Status(401)) => return Answer { session: None, view: None, note: "The Tally Board needs to hear from Steam again.", command: Outcome::Unsent },
                Err(Failed::Status(429)) => return Answer { session: Some(session), view: None, note: "The Tally Board is busy. Try again shortly.", command: Outcome::Unsent },
                Err(Failed::Status(400 | 403 | 404 | 409)) => return Answer { session: Some(session), view: None, note: "The Tally Board refused the change. Read the current tally and try again.", command: Outcome::Answered },
                _ => return Answer { session: Some(session), view: None, note: RETRY, command: Outcome::Unknown },
            }
        }
        match self.board(&session) {
            Ok(board) => {
                let note = if board.more { "Only the first pages of the tally are shown." } else if matches!(done, Outcome::Answered) { "The Board has recorded the change." } else { "" };
                Answer { session: Some(session), view: Some(board), note, command: done }
            }
            Err(err) => {
                let note = if matches!(done, Outcome::Answered) { "The Board recorded the change. Refresh to see the new tally." }
                    else if matches!(err, Failed::Data) { BAD_TALLY } else { OFFLINE };
                Answer { session: (!matches!(err, Failed::Status(401))).then_some(session), view: None, note, command: done }
            }
        }
    }

    fn board(&self, session: &Session) -> Result<Board, Failed> {
        let (mut orders, mut wallet, mut deliveries, mut more) = (vec![], vec![], vec![], false);
        for wallets in [false, true] {
            let mut after = 0;
            for page in 0..PAGES {
                let places = if wallets { Place::Wallet(after) } else { Place::Orders(after) };
                let all = self.asks(places, Some(session), None)?;
                if wallets {
                    if page == 0 {
                        let balances = all["balances"].as_object().ok_or(Failed::Data)?;
                        for material in MATERIALS {
                            let Some(n) = balances.get(material) else { continue; };
                            let grains = n.as_u64().and_then(|v| u32::try_from(v).ok()).ok_or(Failed::Data)?;
                            if grains > 0 { wallet.push(Lot { material: material.into(), grains }); }
                        }
                    }
                    deliveries.extend(rows(&all["deliveries"], delivery)?);
                } else { orders.extend(rows(&all["orders"], order)?); }
                if all["nextAfter"].is_null() { break; }
                after = all["nextAfter"].as_u64().filter(|n| *n > after).ok_or(Failed::Data)?;
                if page + 1 == PAGES { more = true; }
            }
        }
        Ok(Board { orders, wallet, deliveries, more })
    }
}

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
fn id(v: &Value) -> Option<&str> { v.as_str().filter(|s| uuid(s)) }
fn uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_digit() || (b'a'..=b'f').contains(&b) })
}
fn kind(s: &str) -> bool { matches!(s, "consignment" | "wanted") }
fn fits(lot: &Lot) -> bool { MATERIALS.contains(&lot.material.as_str()) && (1..=600).contains(&lot.grains) }
fn lot(v: &Value) -> Option<Lot> {
    let lot = Lot { material: v["material"].as_str()?.into(), grains: u32::try_from(v["grains"].as_u64()?).ok()? };
    fits(&lot).then_some(lot)
}
fn terms(v: &Value) -> Option<Terms> {
    let label = v["kind"].as_str().filter(|s| kind(s))?;
    (v["version"].as_u64()? == 1).then_some(())?;
    Some(Terms { version: 1, kind: label.into(), give: lot(&v["give"])?, want: lot(&v["want"])? })
}
fn order(v: &Value) -> Option<Order> { Some(Order { id: id(&v["id"])?.into(), mine: v["mine"].as_bool()?, terms: terms(&v["terms"])? }) }
fn delivery(v: &Value) -> Option<Delivery> { Some(Delivery { id: id(&v["id"])?.into(), lot: lot(v)? }) }
fn rows<T>(v: &Value, read: fn(&Value) -> Option<T>) -> Result<Vec<T>, Failed> {
    v.as_array().filter(|all| all.len() <= 128).and_then(|all| all.iter().map(read).collect()).ok_or(Failed::Data)
}

fn command(action: MarketAction) -> Result<Option<Value>, ()> {
    let parcel = |l: &Lot| json!({ "material": l.material, "grains": l.grains });
    let terms = |t: &Terms| (t.version == 1 && kind(&t.kind) && fits(&t.give) && fits(&t.want))
        .then(|| json!({ "version": t.version, "kind": t.kind, "give": parcel(&t.give), "want": parcel(&t.want) })).ok_or(());
    let c = match action {
        MarketAction::Refresh => return Ok(None),
        MarketAction::Post { kind: label, give, want } if kind(&label) && fits(&give) && fits(&want) => {
            json!({ "op": "post", "kind": label, "give": parcel(&give), "want": parcel(&want) })
        }
        MarketAction::Claim { id, terms: t } if uuid(&id) => json!({ "op": "claim", "orderId": id, "terms": terms(&t)? }),
        MarketAction::Revoke { id, terms: t } if uuid(&id) => json!({ "op": "revoke", "orderId": id, "terms": terms(&t)? }),
        MarketAction::Collect(id) if uuid(&id) => json!({ "op": "collect", "deliveryId": id }),
        _ => return Err(()),
    };
    Ok(Some(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tally_reads_only_a_configured_https_origin() {
        assert_eq!(origin("https://tally.example/").as_deref(), Some("https://tally.example"));
        for bad in ["http://tally.example", "https://a@b", "https://a/path", "https://a/?q", "https://a/#b", "https:///"] {
            assert!(origin(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_claim_carries_the_exact_terms_the_guest_saw() {
        let signed = json!({ "version": 1, "kind": "consignment", "give": {"material": "wood", "grains": 7}, "want": {"material": "stone", "grains": 12} });
        let id = "39d9e155-642f-48fa-993c-4aaaeb8c9bbc";
        let claim = command(MarketAction::Claim { id: id.into(), terms: terms(&signed).unwrap() });
        assert_eq!(claim.unwrap(), Some(json!({ "op": "claim", "orderId": id, "terms": signed })));
        assert!(command(MarketAction::Collect("https://other.example".into())).is_err());
    }

    #[test]
    fn a_lost_collection_can_be_checked_after_refresh_hides_it() {
        let id = "39d9e155-642f-48fa-993c-4aaaeb8c9bbc";
        let mut client = Client::new();
        let sent = client.prepares(MarketAction::Collect(id.into())).unwrap().unwrap();
        client.finishes(Some(sent.clone()), Answer { session: None, view: None, note: RETRY, command: Outcome::Unknown });
        assert!(client.view().retrying);
        assert!(client.prepares(MarketAction::Refresh).unwrap().is_none());
        client.finishes(None, Answer {
            session: None, view: Some(Board { orders: vec![], wallet: vec![], deliveries: vec![], more: false }), note: "", command: Outcome::Unsent,
        });
        assert!(client.view().deliveries.is_empty() && client.view().retrying);
        assert!(client.prepares(MarketAction::Collect(id.into())).is_err());
        let repeated = client.prepares(MarketAction::Retry).unwrap().unwrap();
        assert_eq!((&repeated.id, &repeated.data), (&sent.id, &sent.data));
        client.finishes(Some(repeated), Answer { session: None, view: None, note: "", command: Outcome::Answered });
        assert!(!client.view().retrying && client.prepares(MarketAction::Retry).is_err());
    }

    #[test]
    fn switching_steam_accounts_clears_the_previous_accounts_board_and_retry() {
        let mut client = Client::new();
        client.uses_account(31);
        let id = "39d9e155-642f-48fa-993c-4aaaeb8c9bbc";
        let sent = client.prepares(MarketAction::Collect(id.into())).unwrap().unwrap();
        client.finishes(Some(sent), Answer {
            session: None, view: Some(Board { orders: vec![], wallet: vec![Lot { material: "wood".into(), grains: 3 }], deliveries: vec![], more: false }),
            note: RETRY, command: Outcome::Unknown,
        });
        client.uses_account(31);
        assert!(client.view().retrying && !client.view().wallet.is_empty());
        client.uses_account(32);
        assert!(!client.view().retrying && client.view().wallet.is_empty());
        assert!(client.prepares(MarketAction::Retry).is_err());
    }

}
