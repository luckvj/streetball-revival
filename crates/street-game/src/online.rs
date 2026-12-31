//! Online play: a match on a `street-net` server, hosted in this game or
//! run on its own (`street-server`).
//!
//! Every machine plays the match on its own disc's data: the referee (this
//! game when it hosts, or `street-server --vol2`) and every client install
//! the disc's animations, gait records and staged gamebreakers under the
//! match's own values, as a match played alone does (`setup.rs`,
//! `street-net`'s `disc`), so an online match plays the same rules. Only
//! digests and pads cross the network: the join carries this disc's
//! digest, and a server whose disc data differs refuses it.
//!
//! The one who creates the match loads it from their own disc first and
//! hands the server its setup: court, teams, line-ups, the world at tick 0
//! (the match's own values, not the disc's tables) and its roster
//! (`roster.rs`: the roster mod and `roster.json` as data, checked against
//! the online rules first). Everyone else gets that setup on joining,
//! checks the roster and the world against it, plays that roster for the
//! match over their own disc (names, team lists, moves, looks), loads the
//! same court and players, and takes the world as sent (so ratings and
//! rules are the creator's). The server refuses a setup whose roster breaks
//! the rules or whose world does not hold it. The lobby lists the seats;
//! the match starts once everyone seated is ready.
//!
//! In the match, [`net_step`] stands in for the offline stepping: each tick
//! it sends this machine's pads, steps the rollback session, and shows its
//! predicted world. A pad goes out raw (the pass button left in on defence;
//! the match turns it into a switch, `street-net`'s `game.rs`). The match
//! runs the game's replays too, on every machine, so a replay holds the
//! gameplay everywhere at once while the server's clock runs on; this game
//! shows its own drawing of the updates replayed (`tape.rs`). Nothing
//! pauses online.
//!
//! A game that hosts runs its server on a thread of its own, so the
//! server's ticks and the frames it sends keep time whatever this game's
//! frame rate does. What a rollback moves (a player, the ball) is eased
//! out over a few updates rather than jumped ([`Smooth`]).

use std::{
    net::{SocketAddr, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use bevy::prelude::*;
use street_net::{
    Client, ClientConfig, ClientEvent, CloseReason, DEFAULT_PORT, Join, Joiner, Refusal, Server,
    ServerConfig, Status, UdpTransport,
};
use street_sim::{Input, Phase};

use crate::{
    Screen,
    controls::{Control, Seat},
    game::{Sim, Stats, TickEvents, note_events},
    menu::{self, MenuInput},
    setup::{self, Disc, PlayerNames, TEAM_SIZE, TeamNames},
};

/// How to go online.
#[derive(Clone, Debug)]
pub struct OnlineArgs {
    /// Host the server in this game, on this port.
    pub host: Option<u16>,
    /// The server to join (`host[:port]`), when not hosting.
    pub server: Option<String>,
    /// Create the match if the server has none by that name (hosting does).
    pub create: bool,
    pub match_name: String,
    pub name: String,
    /// 0 home, 1 away, or `None` for whichever has room.
    pub side: Option<u8>,
    /// Ready as soon as the match is loaded (for scripted runs).
    pub ready: bool,
    /// The computer plays this machine's seats (for testing).
    pub bot: bool,
    /// Pads like a person's, made up (for testing the netcode: the
    /// computer's pad never changes, so it never proves a guess wrong).
    pub mash: bool,
    /// Half the round trip of input delay instead of all of it
    /// ([`ClientConfig::steady`]).
    pub responsive: bool,
    pub spectate: bool,
    /// People a hosted match seats: 2 or 6.
    pub people: u8,
}

impl Default for OnlineArgs {
    fn default() -> Self {
        Self {
            host: None,
            server: None,
            create: false,
            match_name: "street".into(),
            name: std::env::var("USERNAME")
                .or_else(|_| std::env::var("USER"))
                .unwrap_or_else(|_| "Player".into()),
            side: None,
            ready: false,
            bot: false,
            mash: false,
            responsive: false,
            spectate: false,
            people: 6,
        }
    }
}

/// The Online page's choices (`menu.rs`'s `Page::Online`).
#[derive(Clone, Debug)]
pub struct OnlineForm {
    /// The join code (or an address) to join, as typed.
    pub server: String,
    pub name: String,
    pub side: Option<u8>,
    /// Host was picked: the match being chosen is for hosting.
    pub hosting: bool,
    /// People the hosted match seats: 2 (one on one) or 6 (three on three).
    pub people: u8,
    pub spectate: bool,
    pub match_name: String,
    pub matches: Vec<street_net::protocol::MatchInfo>,
    pub answered: bool,
    /// Matches hosted on this network, heard by [`LanFinder`].
    pub lan: Vec<(SocketAddr, street_net::lan::Beacon)>,
    /// The network's match the Join On Network row offers (left and right
    /// go through them).
    pub lan_pick: usize,
}

impl Default for OnlineForm {
    fn default() -> Self {
        let args = OnlineArgs::default();
        Self {
            server: String::new(),
            name: args.name,
            side: None,
            hosting: false,
            people: 6,
            spectate: false,
            match_name: args.match_name,
            matches: Vec::new(),
            answered: false,
            lan: Vec::new(),
            lan_pick: 0,
        }
    }
}

/// The Online page's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Host a match for this many people (2 or 6).
    Host(u8),
    /// Join the `k`th match found on this network.
    Lan(usize),
    /// Type a join code (or address); joins once typed.
    Code,
    Name,
    Spectate,
    Browse,
}

/// The Main Menu's layout (class 3) the page is drawn on holds six rows.
pub const ROWS: usize = 6;

impl OnlineForm {
    /// The rows, top to bottom, on the Main Menu's six: hosting, the
    /// network's match (when one is heard), a code, a server's matches,
    /// the name, watching (when there is room). Circle backs out, as on
    /// Play It; the side is picked in the lobby.
    pub fn row_list(&self) -> Vec<Row> {
        let mut rows = vec![Row::Host(2), Row::Host(6)];
        if !self.lan.is_empty() {
            rows.push(Row::Lan(self.lan_pick.min(self.lan.len() - 1)));
        }
        rows.extend([Row::Code, Row::Browse, Row::Name, Row::Spectate]);
        rows.truncate(ROWS);
        rows
    }

    pub fn row(&self, k: usize) -> Row {
        self.row_list().get(k).copied().unwrap_or(Row::Host(2))
    }

    pub fn rows(&self) -> Vec<String> {
        self.row_list()
            .iter()
            .map(|row| match *row {
                Row::Host(2) => "Host 1 vs 1".into(),
                Row::Host(_) => "Host 3 vs 3".into(),
                Row::Lan(_) => "Join On Network".into(),
                Row::Code => "Join With Code".into(),
                Row::Name => "Change Name".into(),
                Row::Spectate if self.spectate => "Watch Only: On".into(),
                Row::Spectate => "Watch Only: Off".into(),
                Row::Browse => "Server Matches".into(),
            })
            .collect()
    }

    /// The help line for row `k`, with what the row stands for now (the
    /// network's match, the code typed, the name).
    pub fn help(&self, k: usize) -> String {
        match self.row(k) {
            Row::Host(2) if self.spectate => {
                "Host for two others and watch (Watch Only is on).".into()
            }
            Row::Host(_) if self.spectate => {
                "Host for up to six others and watch (Watch Only is on).".into()
            }
            Row::Host(2) => "Play one other person online.".into(),
            Row::Host(_) => "Up to six people, three a side.".into(),
            Row::Lan(i) => {
                let (_, b) = &self.lan[i];
                let size = if b.capacity <= 2 { "1 vs 1" } else { "3 vs 3" };
                let more = if self.lan.len() > 1 {
                    " Left/Right for others."
                } else {
                    ""
                };
                format!(
                    "{}'s {size}, {} of {} in.{more}",
                    b.host, b.people, b.capacity
                )
            }
            Row::Code if self.server.trim().is_empty() => {
                "Type the code the host sees to join.".into()
            }
            Row::Code => format!("Join {}.", self.server.trim()),
            Row::Name => format!("Your name online: {}.", self.name),
            Row::Spectate => {
                "Watch without playing; hosting, the others play on equal terms.".into()
            }
            Row::Browse => "The matches on the server typed under Join With Code.".into(),
        }
    }

    /// Left or right on row `k`.
    pub fn step(&mut self, k: usize, step: i32) {
        match self.row(k) {
            Row::Spectate => self.spectate = !self.spectate,
            Row::Lan(_) if !self.lan.is_empty() => {
                let n = self.lan.len() as i32;
                self.lan_pick = (self.lan_pick as i32 + step).rem_euclid(n) as usize;
            }
            _ => {}
        }
    }

    /// Going online from the menus: hosting on the default port, or
    /// joining the typed code. A code whose host is on this network joins
    /// over the network (home routers often can't loop back to
    /// themselves).
    pub fn args(&self, host: bool) -> OnlineArgs {
        let typed = self.server.trim();
        let server = self
            .lan
            .iter()
            .find(|(_, b)| !typed.is_empty() && same_code(&b.code, typed))
            .map_or_else(|| typed.to_owned(), |(addr, _)| addr.to_string());
        OnlineArgs {
            host: host.then_some(DEFAULT_PORT),
            server: (!host).then_some(server),
            name: self.name.clone(),
            side: if host {
                self.side.or(Some(0))
            } else {
                self.side
            },
            people: self.people,
            match_name: self.match_name.clone(),
            spectate: self.spectate,
            ..OnlineArgs::default()
        }
    }

    /// Joining the `k`th match found on this network.
    pub fn args_lan(&self, k: usize) -> Option<OnlineArgs> {
        let (addr, beacon) = self.lan.get(k)?;
        Some(OnlineArgs {
            server: Some(addr.to_string()),
            name: self.name.clone(),
            side: self.side,
            match_name: beacon.match_name.clone(),
            spectate: self.spectate,
            ..OnlineArgs::default()
        })
    }
}

/// Two join codes the same, however typed.
fn same_code(a: &str, b: &str) -> bool {
    !a.is_empty()
        && street_net::code::decode(a).is_some()
        && street_net::code::decode(a) == street_net::code::decode(b)
}

/// Listens for matches hosted on this network while the Online page is
/// up (only then: one listener a machine, and a hosting game on this
/// machine mustn't hold it).
#[derive(Resource)]
pub(crate) struct LanFinder {
    finder: Option<street_net::lan::Finder>,
    start: Instant,
}

impl Default for LanFinder {
    fn default() -> Self {
        Self {
            finder: None,
            start: Instant::now(),
        }
    }
}

fn find_lan(mut finder: ResMut<LanFinder>, mut menus: ResMut<menu::Menus>) {
    if menus.top().0 != menu::Page::Online {
        finder.finder = None;
        return;
    }
    if finder.finder.is_none() {
        // Another game on this machine may be listening already; it then
        // has the list, and this one joins by code.
        finder.finder = street_net::lan::Finder::new()
            .map_err(|e| warn!("online: not listening for matches on this network: {e}"))
            .ok();
    }
    let now = finder.start.elapsed();
    let Some(f) = &mut finder.finder else { return };
    f.update(now);
    let found: Vec<_> = f
        .matches()
        .into_iter()
        .filter(|(_, b)| b.version == street_net::VERSION && b.people < b.capacity)
        .collect();
    if found != menus.online.lan {
        info!("online: on this network: {found:?}");
        menus.online.lan = found;
    }
}

/// A join code, or `host[:port]` with the port defaulting to
/// [`DEFAULT_PORT`].
pub fn resolve(server: &str) -> Result<SocketAddr, String> {
    if let Some(addr) = street_net::code::decode(server) {
        return Ok(SocketAddr::V4(addr));
    }
    let with_port = if server
        .rsplit_once(':')
        .is_some_and(|(_, p)| p.parse::<u16>().is_ok())
    {
        server.to_owned()
    } else {
        format!("{server}:{DEFAULT_PORT}")
    };
    with_port
        .to_socket_addrs()
        .map_err(|e| format!("{server}: {e}"))?
        .find(SocketAddr::is_ipv4)
        .ok_or_else(|| format!("{server}: no address"))
}

/// What identifies a loaded match: court, teams and line-ups.
type Key = (String, [usize; 2], [[usize; TEAM_SIZE]; 2]);

fn key(s: &setup::MatchSetup) -> Key {
    (s.court.to_ascii_uppercase(), s.teams, s.lineups)
}

/// Whether the loaded match (`loaded`, its actor order `actors`) is
/// `want`: the same setup, or a server's (in actor order) of the one loaded.
fn has_loaded(
    loaded: &Option<Key>,
    actors: Option<[[usize; TEAM_SIZE]; 2]>,
    want: &setup::MatchSetup,
) -> bool {
    let k = key(want);
    loaded.as_ref().is_some_and(|l| {
        *l == k || (want.actor_order && (&l.0, l.1) == (&k.0, k.1) && actors == Some(k.2))
    })
}

/// A hosted server on a thread of its own, updated every millisecond. In
/// the game's frame loop it ran its ticks and sent its frames at this
/// machine's frame rate, in bursts, and every other machine's pads missed
/// their ticks whenever a frame ran long.
struct HostThread {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl HostThread {
    fn start(mut server: Server, start: Instant) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::Builder::new()
            .name("street-server".into())
            .spawn(move || {
                while !flag.load(Ordering::Relaxed) {
                    for e in server.update(start.elapsed()) {
                        info!("server: {e:?}");
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                // The last pads and leaves in, then the closing out.
                server.update(start.elapsed());
                server.shutdown();
            })
            .map_err(|e| error!("online: no thread for the server: {e}"))
            .ok();
        Self { stop, handle }
    }

    /// Close the server: everyone still in hears it shut down.
    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for HostThread {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// What rollbacks moved ([`street_net::Correction`]), eased out: each
/// update draws the players and a free ball this much off the prediction,
/// shrinking by [`EASE`] a tick.
#[derive(Default)]
struct Smooth {
    players: Vec<[f32; 2]>,
    ball: [f32; 3],
    /// Corrections eased and snapped (players' and the ball's), and the
    /// longest, for the periodic log.
    eased: u32,
    snapped: u32,
    longest: f32,
    /// Events handed to sound and effects, and events confirmed, for the
    /// periodic log (they should agree but for a guess's undone few).
    handed: u64,
    confirmed: u64,
    /// Fixed updates that drew no new tick (the picture held) and that ran
    /// two or more (it skipped), for the periodic log: the clock's nudges
    /// make a few; many would be stutter.
    held: u64,
    doubled: u64,
}

/// What is left of an eased correction after a tick (half gone in about
/// 90 ms).
const EASE: f32 = 0.88;
/// Corrections longer than this are shown at once (a restart, an inbound,
/// a resync's jump). A player runs 13 units a second, so a guess wrong for
/// a fifth of a second is off by about 5 at worst: eased, not jumped.
const SNAP: f32 = 10.0;

impl Smooth {
    /// Ease by `ticks`, add `correction`, and draw `world` off by what is
    /// left.
    fn update(
        &mut self,
        correction: Option<street_net::Correction>,
        world: &mut street_sim::World,
        ticks: u32,
    ) {
        let keep = EASE.powi(ticks as i32);
        for o in &mut self.players {
            o[0] *= keep;
            o[1] *= keep;
        }
        for v in &mut self.ball {
            *v *= keep;
        }
        if let Some(c) = correction {
            self.players.resize(c.players.len(), [0.0; 2]);
            for (o, d) in self.players.iter_mut().zip(&c.players) {
                o[0] += d[0];
                o[1] += d[1];
                let length = o[0].hypot(o[1]);
                if d[0] != 0.0 || d[1] != 0.0 {
                    self.longest = self.longest.max(length);
                    if length > SNAP {
                        self.snapped += 1;
                    } else {
                        self.eased += 1;
                    }
                }
                if length > SNAP {
                    *o = [0.0; 2];
                }
            }
            for k in 0..3 {
                self.ball[k] += c.ball[k];
            }
            if self.ball.iter().map(|v| v * v).sum::<f32>().sqrt() > SNAP {
                self.ball = [0.0; 3];
            }
        }
        for (p, o) in world.players.iter_mut().zip(&self.players) {
            p.position[0] += o[0];
            p.position[1] += o[1];
        }
        // A held ball goes with its holder (the simulation's place for it
        // is his, as a dribble or a script's hand holds it).
        if let street_sim::BallState::Held(h) = world.ball.state {
            self.ball = [0.0; 3];
            if let Some(o) = self.players.get(h) {
                world.ball.position[0] += o[0];
                world.ball.position[2] += o[1];
            }
        } else {
            for k in 0..3 {
                world.ball.position[k] += self.ball[k];
            }
        }
    }
}

/// The connection, while online.
#[derive(Resource)]
pub struct Online {
    start: Instant,
    client: Option<Client>,
    server: Option<HostThread>,
    /// Rollbacks' corrections, eased out of the drawn world.
    smooth: Smooth,
    addr: SocketAddr,
    join: Join,
    /// This game's disc: the hosted server's referee and the client play on it.
    disc: std::sync::Arc<street_net::Disc>,
    create: bool,
    hosting: Option<u16>,
    /// This machine's address on its network, for others to join.
    lan: Option<std::net::IpAddr>,
    /// The match last loaded from the disc, and its line-ups in the
    /// world's actor order ([`setup::ActorLineups`]).
    loaded: Option<Key>,
    actors: Option<[[usize; TEAM_SIZE]; 2]>,
    /// The loaded match took the server's world and seats.
    synced: bool,
    ready: bool,
    auto_ready: bool,
    bot: bool,
    mash: bool,
    responsive: bool,
    /// What the client reported since the last look.
    events: Vec<ClientEvent>,
    /// This machine voted to replay the finished round.
    rematch: bool,
    /// People the hosted match seats (2 or 6).
    people: u8,
    /// Hosting: the router opening our port, and the beacon others on this
    /// network see.
    reach: Option<crate::reach::Reach>,
    announcer: Option<street_net::lan::Announcer>,
    /// The setup this game sent to create the match.
    sent: Option<street_net::MatchSetup>,
    /// The match is picked in the lobby (`lobby.rs`), not ready-made
    /// (scripted runs with `--ready` play the setup they came with).
    lobby_flow: bool,
    /// Where this machine stands in the lobby, what it picks there, and
    /// the controller that set its side.
    pub(crate) stage: crate::lobby::Stage,
    duties: crate::lobby::Duties,
    device: crate::controls::Device,
    /// The host copied its join code (Ctrl+C) to send to friends.
    copied: bool,
}

impl Online {
    /// Go online as `args` says: bind the server if hosting, and get ready
    /// to join (the join goes out from the lobby). A hosted server
    /// referees on `disc`, this game's own, and checks rosters against
    /// `original` (the disc's tables).
    pub fn new(
        args: &OnlineArgs,
        original: Option<&crate::roster::Original>,
        disc: std::sync::Arc<street_net::Disc>,
    ) -> Result<Self, String> {
        let (server, addr) = match (args.host, &args.server) {
            (Some(port), _) => {
                let transport = UdpTransport::bind(("0.0.0.0", port))
                    .map_err(|e| format!("cannot host on port {port}: {e}"))?;
                let server = Server::new(
                    Box::new(transport),
                    ServerConfig {
                        // As patient as the clients (loading can stall a
                        // game for seconds).
                        timeout: Duration::from_secs(10),
                        seats_per_side: usize::from(args.people / 2).clamp(1, 3),
                        rosters: original.map(|o| o.for_server()).unwrap_or_default(),
                        ..ServerConfig::default()
                    },
                    disc.clone(),
                );
                (Some(server), SocketAddr::from(([127, 0, 0, 1], port)))
            }
            (None, Some(s)) => (None, resolve(s)?),
            (None, None) => return Err("neither hosting nor joining".into()),
        };
        let lan = args.host.and_then(|_| lan_address());
        let start = Instant::now();
        Ok(Self {
            start,
            client: None,
            server: server.map(|s| HostThread::start(s, start)),
            smooth: Smooth::default(),
            addr,
            join: Join {
                match_name: args.match_name.clone(),
                players: if args.spectate {
                    Vec::new()
                } else {
                    vec![Joiner {
                        name: args.name.clone(),
                        team: args.side,
                    }]
                },
                create: None,
                disc: disc.digest(),
            },
            disc,
            create: args.create || args.host.is_some(),
            hosting: args.host,
            lan,
            loaded: None,
            actors: None,
            synced: false,
            ready: false,
            auto_ready: args.ready,
            bot: args.bot,
            mash: args.mash,
            responsive: args.responsive,
            events: Vec::new(),
            rematch: false,
            people: args.people,
            reach: args
                .host
                .filter(|_| !args.bot && !args.mash)
                .map(|port| crate::reach::Reach::start(port, lan)),
            announcer: args
                .host
                .and_then(|_| street_net::lan::Announcer::new().ok()),
            sent: None,
            // A host that only watches still runs the lobby: it makes the
            // match.
            lobby_flow: !args.ready && !(args.spectate && args.host.is_none()),
            stage: crate::lobby::Stage::default(),
            duties: Default::default(),
            device: crate::controls::Device::Keyboard,
            copied: false,
        })
    }

    /// The connection to the match, once joining.
    pub fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    /// Whether this game makes the match (and so plays its own roster).
    pub fn creates(&self) -> bool {
        self.create
    }

    /// The join code friends type, once the router has answered.
    pub fn code(&self) -> Option<String> {
        self.reach.as_ref()?.outcome.as_ref()?.code()
    }

    /// Stop hosting: leave, close the server and the router's port (the
    /// handle of the router's closing, if it was open).
    fn shut(&mut self) -> Option<std::thread::JoinHandle<()>> {
        if let Some(client) = &mut self.client {
            client.leave();
        }
        if let Some(server) = &mut self.server {
            server.shutdown();
        }
        self.reach.take().and_then(|r| r.close())
    }

    /// Vote to replay the finished round. One vote covers this machine's
    /// seats; [`Online::rematch_voted`] says whether it went out.
    pub fn request_rematch(&mut self) -> bool {
        if let Some(client) = &mut self.client
            && client.request_rematch()
        {
            self.rematch = true;
        }
        self.rematch
    }

    /// Whether this machine has a seat and the match is still there to
    /// replay (and so may vote for a rematch).
    pub fn can_rematch(&self) -> bool {
        self.client
            .as_ref()
            .is_some_and(|c| !c.seats().is_empty() && c.status() == street_net::Status::Playing)
    }

    /// Whether this machine voted to replay the round.
    pub fn rematch_voted(&self) -> bool {
        self.rematch
    }

    /// Whether this game loads its own match before joining (it creates the
    /// match), rather than waiting for the server's.
    pub fn loads_first(&self) -> bool {
        self.create
    }

    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

/// The address this machine reaches the network from (a UDP "connect"
/// picks the route without sending anything).
fn lan_address() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// The match set up for play online.
pub fn is_online(online: Option<Res<Online>>) -> bool {
    online.is_some()
}

/// After the disc load: note what was loaded. Returns whether the game is
/// online (and so goes to the lobby rather than straight into the match).
pub(crate) fn mark_loaded(world: &mut World) -> bool {
    let k = key(world.resource::<setup::MatchSetup>());
    let actors = world.get_resource::<setup::ActorLineups>().map(|a| a.0);
    match world.get_resource_mut::<Online>() {
        Some(mut online) => {
            online.loaded = Some(k);
            online.actors = actors;
            online.synced = false;
            true
        }
        None => false,
    }
}

/// Our setup as the server's, for creating the match.
fn net_setup(
    s: &setup::MatchSetup,
    actors: &[[usize; TEAM_SIZE]; 2],
    world: &street_sim::World,
    teams: [u16; 2],
    looks: &crate::net_looks::NetLooks,
    roster_data: Vec<u8>,
) -> street_net::MatchSetup {
    street_net::MatchSetup {
        court: s.court.clone(),
        teams,
        // World player k is roster k (the server checks each against its
        // record).
        roster: actors.iter().flatten().map(|&r| r as u16).collect(),
        seed: s.seed,
        seat_teams: [0, 1, 0, 1, 0, 1],
        world: world.clone(),
        extra: looks.encode(),
        roster_data,
        intro: 0,
    }
}

/// The world as an online match plays it: each player's ratings straight
/// from its record, as `setup.rs` makes them but without the story crew's
/// Gym development (a match against other people plays the roster as it
/// is, and the server holds the world to it), the cheat codes applied.
fn plain_world(
    world: &street_sim::World,
    lineup: &[street_assets::db::Player],
    cheats: &crate::cheats::Settings,
) -> street_sim::World {
    let mut w = world.clone();
    for (p, r) in w.players.iter_mut().zip(lineup) {
        let mut ratings = setup::ratings(r, &[0; 9]);
        cheats.apply_ratings(&mut ratings);
        p.ratings = ratings;
        p.weight = r.weight_lb.max(1) as u16;
    }
    if let Some(gait) = &w.gait {
        let mut gait = (**gait).clone();
        for (profile, p) in gait.profiles.iter_mut().zip(&w.players) {
            profile.handles = (p.ratings.handles * 99.0).round() as i32;
        }
        w.gait = Some(std::sync::Arc::new(gait));
    }
    w
}

/// The server's setup as a match to load from our disc.
fn local_setup(
    net: &street_net::MatchSetup,
    disc: &Disc,
    looks: Option<&crate::net_looks::NetLooks>,
) -> Result<setup::MatchSetup, String> {
    if net.court.is_empty() {
        return Err("The server has no match by that name.".into());
    }
    if net.roster.len() != 2 * TEAM_SIZE || net.world.players.len() != 2 * TEAM_SIZE {
        return Err("The match is not three on three.".into());
    }
    let teams = net.teams.map(usize::from);
    if teams.iter().any(|&t| t >= disc.teams.len()) {
        return Err("The match has a team this disc does not.".into());
    }
    let record = |k: usize| usize::from(net.roster[k]);
    if (0..net.roster.len())
        .any(|k| !setup::player_allowed(record(k), disc.players.len(), true, looks))
    {
        return Err("The match has a player this disc does not.".into());
    }
    Ok(setup::MatchSetup {
        teams,
        lineups: std::array::from_fn(|t| std::array::from_fn(|k| record(t * TEAM_SIZE + k))),
        court: net.court.clone(),
        rules: net.world.rules,
        seed: net.seed,
        demo: false,
        watch: false,
        seats: Vec::new(),
        users: Vec::new(),
        online: true,
        // The server's world was built in its actors' order.
        actor_order: true,
    })
}

/// The people at this machine: one seat per seat the server gave us, on
/// every controller, each starting on the lowest-numbered teammate (as the
/// match seats them).
fn control_for(client: &Client, net: &street_net::MatchSetup) -> Control {
    let w = &net.world;
    let mut seats: Vec<Seat> = Vec::new();
    for &seat in client.seats() {
        let team = usize::from(net.seat_teams[usize::from(seat)]);
        let taken: Vec<usize> = seats.iter().map(|s| s.player).collect();
        let player = (0..w.players.len())
            .find(|&j| w.team_of(j) == team && !taken.contains(&j))
            .unwrap_or(0);
        // Numbered by the match's seat, so every machine shows a person
        // in the same colour.
        seats.push(Seat {
            number: usize::from(seat),
            device: None,
            team,
            player,
            pad: Input::default(),
            raw: Input::default(),
            physical_buttons: None,
            edges: street_sim::input::ButtonEdges::default(),
        });
    }
    Control {
        seats,
        demo: false,
        remote: Vec::new(),
    }
}

pub struct OnlinePlugin;

#[derive(Resource)]
pub(crate) struct MatchBrowser {
    pub browser: street_net::Browser,
    start: Instant,
}
impl MatchBrowser {
    pub fn new(server: &str) -> Result<Self, String> {
        let addr = resolve(server)?;
        let socket = UdpTransport::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
        Ok(Self {
            browser: street_net::Browser::new(Box::new(socket), addr),
            start: Instant::now(),
        })
    }
}
fn browse(mut browser: Option<ResMut<MatchBrowser>>, mut menus: ResMut<menu::Menus>) {
    if let Some(b) = browser.as_mut() {
        let now = b.start.elapsed();
        b.browser.update(now);
        menus.online.matches = b.browser.matches().to_vec();
        menus.online.answered = b.browser.answered();
    }
}

impl Plugin for OnlinePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LanFinder>()
            .add_systems(OnEnter(Screen::Lobby), spawn_lobby)
            .add_systems(Update, (browse, find_lan).run_if(in_state(Screen::Menu)))
            .add_systems(OnEnter(Screen::Returning), shut_online_on_return)
            .add_systems(OnEnter(Screen::Menu), go_offline)
            .add_systems(
                Update,
                (start_from_menu, back_to_lobby).run_if(in_state(Screen::Menu)),
            )
            .add_systems(Last, leave_on_exit.run_if(is_online))
            .add_systems(
                Update,
                (
                    pump.run_if(is_online),
                    (lobby, copy_code).run_if(in_state(Screen::Lobby)),
                    watch.run_if(in_state(Screen::Playing)).run_if(is_online),
                )
                    .chain(),
            );
    }
}

fn spawn_lobby(
    mut commands: Commands,
    art: Option<Res<crate::art::Art>>,
    online: Option<Res<Online>>,
) {
    commands.spawn((
        Camera2d,
        Camera {
            clear_color: ClearColorConfig::Custom(Color::srgb(0.04, 0.04, 0.07)),
            ..default()
        },
        DespawnOnExit(Screen::Lobby),
    ));
    // User Setup's backdrop behind the lobby's columns (`lobby_page`); the
    // options backdrop behind a scripted match's list ([`lobby`]).
    let backdrop = if online.is_some_and(|o| o.lobby_flow) {
        crate::users::BACKDROP
    } else {
        crate::art::backdrop::OPTIONS
    };
    if let Some(art) = art {
        commands.spawn((
            ImageNode::new(art.backdrop(backdrop)).with_mode(NodeImageMode::Stretch),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            DespawnOnExit(Screen::Lobby),
        ));
    }
}

/// The server (if hosting) and the client, once a frame.
fn pump(mut online: ResMut<Online>) {
    let now = online.now();
    if let Some(reach) = &mut online.reach {
        let waiting = reach.outcome.is_none();
        if let Some(outcome) = reach.poll()
            && waiting
        {
            info!("online: router: {outcome:?}");
        }
    }
    let beacon = online.hosting.map(|port| street_net::lan::Beacon {
        version: street_net::VERSION,
        port,
        people: online.client.as_ref().map_or(0, |c| c.lobby().len()) as u8,
        capacity: online.people,
        started: online
            .client
            .as_ref()
            .is_some_and(|c| c.status() == Status::Playing),
        host: online
            .join
            .players
            .first()
            .map_or_else(|| "Someone".into(), |p| p.name.clone()),
        match_name: online.join.match_name.clone(),
        code: online.code().unwrap_or_default(),
    });
    if let (Some(announcer), Some(beacon)) = (&mut online.announcer, beacon) {
        announcer.update(now, &beacon);
    }
    if let Some(client) = &mut online.client {
        let events = client.update(now);
        for e in &events {
            info!("online: {e:?}");
            if matches!(e, ClientEvent::Started { .. }) {
                info!(
                    "online: input delay {}, round trip {:?}",
                    client.session().map_or(0, |s| s.config().input_delay),
                    client.rtt()
                );
            }
        }
        online.events.extend(events);
    }
}

/// Closing the game leaves the match at once, rather than after the
/// server's timeout (the computer takes over our players).
fn leave_on_exit(mut exit: MessageReader<bevy::app::AppExit>, mut online: ResMut<Online>) {
    if exit.read().next().is_none() {
        return;
    }
    // The router's port closes before the game does (a few seconds at
    // most: the router search times out).
    if let Some(closing) = online.shut() {
        let _ = closing.join();
    }
}

/// Host or Join on the Online page: go online, to the disc load (hosting)
/// or the lobby (joining).
fn start_from_menu(
    mut commands: Commands,
    mut menus: ResMut<menu::Menus>,
    mut setup: ResMut<setup::MatchSetup>,
    mut message: ResMut<menu::Message>,
    mut next: ResMut<NextState<Screen>>,
    (original, host_check, clips): (
        Option<Res<crate::roster::Original>>,
        Option<Res<crate::roster::HostCheck>>,
        Option<Res<crate::setup::GameClips>>,
    ),
) {
    let Some(args) = menus.go_online.take() else {
        return;
    };
    // Hosting plays this game's roster: only a legal one goes online.
    if (args.host.is_some() || args.create)
        && let Some(Err(why)) = host_check.as_deref().map(|c| &c.0)
    {
        message.0 = why.clone();
        return;
    }
    let Some(clips) = clips else {
        message.0 = "The disc's animations are not loaded.".into();
        return;
    };
    match Online::new(&args, original.as_deref(), clips.sim.clone()) {
        Ok(online) => {
            next.set(if online.loads_first() {
                Screen::Loading
            } else {
                Screen::Lobby
            });
            commands.insert_resource(online);
            setup.online = true;
            setup.seats.clear();
            setup.users.clear();
            setup.demo = false;
        }
        Err(why) => message.0 = why,
    }
}

/// Picking for the lobby on the menus: done (the menus set
/// `online_picked`), or backed out past the first page, back to the
/// lobby. Preserves `ClientEvent::Setup` while still connected so the lobby
/// handles a setup that arrived during picking.
fn take_picking_end_reason(
    events: &mut Vec<ClientEvent>,
    original: Option<&crate::roster::Original>,
) -> Option<String> {
    let mut reason = None;
    let mut kept = Vec::new();
    for e in std::mem::take(events) {
        match e {
            ClientEvent::Closed(r) if reason.is_none() => reason = Some(closed(r).to_owned()),
            ClientEvent::TimedOut if reason.is_none() => {
                reason = Some("Lost the connection to the server.".into());
            }
            ClientEvent::Refused(r) if reason.is_none() => {
                reason = Some(original.map_or_else(
                    || "The server turned the match down.".into(),
                    |o| refusal(r, o),
                ));
            }
            ClientEvent::Setup { .. } => kept.push(e),
            _ => {}
        }
    }
    if reason.is_none() {
        *events = kept;
    }
    reason
}

#[allow(clippy::too_many_arguments)]
fn back_to_lobby(
    mut commands: Commands,
    online: Option<ResMut<Online>>,
    mut menus: ResMut<menu::Menus>,
    mut message: ResMut<menu::Message>,
    mut next: ResMut<NextState<Screen>>,
    (mut setup, mut disc, save, original, remote): (
        ResMut<setup::MatchSetup>,
        ResMut<Disc>,
        Res<crate::story::Save>,
        Option<Res<crate::roster::Original>>,
        Option<Res<crate::net_looks::NetLooks>>,
    ),
) {
    let Some(mut online) = online else {
        return;
    };
    if online.stage != crate::lobby::Stage::Picking {
        return;
    }
    if let Some(why) = take_picking_end_reason(&mut online.events, original.as_deref()) {
        message.0 = why;
        menus.reset_to_online();
        setup.online = false;
        setup.actor_order = false;
        setup.seats.clear();
        online.stage = crate::lobby::Stage::Sides;
        if let Err(e) = crate::roster::leave_shared(&mut disc, &save.story) {
            warn!("roster: back to this game's own: {e}");
        }
        let _ = online.shut();
        commands.remove_resource::<Online>();
        commands.remove_resource::<crate::net_looks::NetLooks>();
        return;
    }
    mirror_picks(
        &online,
        &mut menus,
        &mut setup,
        &disc,
        &save.story,
        remote.as_deref(),
    );
    if menus.online_picked {
        next.set(Screen::Lobby);
    } else if menus.top().0 == menu::Page::Online {
        // Backed out: set a side again.
        menus.online_pick = None;
        menus.online_picked = false;
        menus.online_others = [None; 2];
        setup.seats.clear();
        online.stage = crate::lobby::Stage::Sides;
        next.set(Screen::Lobby);
    }
}

/// While this machine picks, the sides other machines pick for: whose they
/// are, and their team and three once in (`Menus::mirror_side`), so both
/// screens show the other side as it stands.
fn mirror_picks(
    online: &Online,
    menus: &mut menu::Menus,
    setup: &mut setup::MatchSetup,
    disc: &Disc,
    story: &street_sim::story::Story,
    remote: Option<&crate::net_looks::NetLooks>,
) {
    let Some(client) = online.client.as_ref() else {
        return;
    };
    let lobby = client.lobby();
    for side in 0..2usize {
        if online.duties.sides.contains(&side) {
            continue;
        }
        let first = lobby
            .iter()
            .filter(|e| usize::from(e.team) == side)
            .min_by_key(|e| e.seat);
        let Some(first) = first else {
            menus.online_others[side] = None;
            continue;
        };
        let pick = crate::lobby::decode(&first.pick)
            .1
            .into_iter()
            .find(|p| p.side == side)
            .filter(|p| {
                p.team < disc.teams.len()
                    && p.lineup
                        .iter()
                        .all(|&r| crate::setup::player_allowed(r, disc.players.len(), true, remote))
            });
        let picked = pick.is_some();
        if let Some(pick) = pick
            && (setup.teams[side], setup.lineups[side]) != (pick.team, pick.lineup)
        {
            menus.mirror_side(pick, setup, disc, story);
        }
        menus.online_others[side] = Some((usize::from(first.seat), picked));
    }
}

/// Leaving an online match via `Screen::Returning` shuts down the connection
/// immediately rather than waiting for the return load screen to finish.
/// `setup.online` stays set until `go_offline` on `Screen::Menu` so
/// `game::spawn_return` skips the post-game memory card save online.
fn shut_online_on_return(mut commands: Commands, online: Option<ResMut<Online>>) {
    let Some(mut online) = online else {
        return;
    };
    let _ = online.shut();
    commands.remove_resource::<Online>();
    commands.remove_resource::<crate::net_looks::NetLooks>();
}

/// Clears online lobby/picking state from `menus` and `setup` when leaving
/// online play or backing out of picking (preserving offline `setup.seats`).
fn clear_online_menu_and_seats(
    setup: &mut setup::MatchSetup,
    menus: &mut menu::Menus,
    has_online: bool,
) {
    let was_online = has_online
        || setup.online
        || menus.online_pick.is_some()
        || menus.online_picked
        || menus.online_others.iter().any(Option::is_some);
    setup.online = false;
    setup.actor_order = false;
    if was_online {
        setup.seats.clear();
    }
    menus.online.hosting = false;
    menus.online_pick = None;
    menus.online_picked = false;
    menus.online_others = [None; 2];
}

/// Leave the match and stop hosting; back to this game's own roster.
fn go_offline(
    mut commands: Commands,
    online: Option<ResMut<Online>>,
    mut setup: ResMut<setup::MatchSetup>,
    mut menus: ResMut<menu::Menus>,
    (mut disc, save): (ResMut<Disc>, Res<crate::story::Save>),
) {
    // Picking a lobby's teams on the menus is still online.
    if online
        .as_ref()
        .is_some_and(|o| o.stage == crate::lobby::Stage::Picking)
    {
        return;
    }
    clear_online_menu_and_seats(&mut setup, &mut menus, online.is_some());
    if let Err(e) = crate::roster::leave_shared(&mut disc, &save.story) {
        warn!("roster: back to this game's own: {e}");
    }
    let Some(mut online) = online else {
        return;
    };
    let _ = online.shut();
    commands.remove_resource::<Online>();
    commands.remove_resource::<crate::net_looks::NetLooks>();
}

/// Back to the menus, saying why.
fn fail(message: &mut menu::Message, next: &mut NextState<Screen>, why: String) {
    if why.is_empty() {
        info!("online: left for the menus");
    } else {
        warn!("online: {why}");
    }
    message.0 = why;
    next.set(Screen::Menu);
}

fn refusal(r: Refusal, original: &crate::roster::Original) -> String {
    let text = match r {
        Refusal::Version => "The server runs another version of the game.",
        Refusal::Full => "That side is full.",
        Refusal::Busy => "The server is hosting as many matches as it will.",
        Refusal::Invalid => "The server turned the match down.",
        Refusal::Roster => {
            "The server refused the match's roster: it breaks the online rules \
             (sizes, ratings or moves), or the match does not play it."
        }
        Refusal::Disc => {
            "This disc's data differs from the server's (another region's disc, or a \
             modded one): every player in a match plays the same disc."
        }
        Refusal::NoMatch => "The server has no match by that name.",
        Refusal::RosterMod => {
            return format!(
                "This server doesn't have the {} roster mod this match is built on \
                 (its operator adds it with street-server --roster-db).",
                original
                    .mod_id()
                    .map_or_else(|| "same".into(), |id| street_assets::roster_share::hex(&id))
            );
        }
    };
    text.into()
}

fn closed(r: CloseReason) -> &'static str {
    match r {
        CloseReason::Over => "The match is over.",
        CloseReason::TimedOut => "The server stopped hearing from this game.",
        CloseReason::Shutdown => "The server shut down.",
        CloseReason::Fault => {
            "This match stopped because of an internal error. Other matches remain available."
        }
    }
}

/// The match this game creates, as the server takes it: the loaded
/// `world` made plain, the roster as data, the looks, checked as a server
/// would check it (saying why not).
#[allow(clippy::too_many_arguments)]
fn creation(
    setup: &setup::MatchSetup,
    actors: &[[usize; TEAM_SIZE]; 2],
    world: &street_sim::World,
    disc: &mut Disc,
    original: &crate::roster::Original,
    save: &crate::story::Save,
    cheats: &crate::cheats::Settings,
    options: Option<&crate::options::Options>,
    intros: Option<&crate::setup::GameClips>,
) -> Result<street_net::MatchSetup, String> {
    let mut team_names = [String::new(), String::new()];
    let mut team_nicks = [String::new(), String::new()];
    for side in 0..2 {
        let t = disc
            .teams
            .get(setup.teams[side])
            .ok_or_else(|| format!("Cannot go online: invalid team {}", setup.teams[side]))?;
        team_names[side] = t.city.clone();
        team_nicks[side] = t.nickname.clone();
    }
    let looks = crate::net_looks::NetLooks {
        cheats: cheats.clone(),
        ballers: save
            .story
            .ballers
            .iter()
            .filter(|b| setup.lineups.iter().flatten().any(|&r| r == b.record()))
            .cloned()
            .collect(),
        teams: [
            (team_names[0].clone(), team_nicks[0].clone()),
            (team_names[1].clone(), team_nicks[1].clone()),
        ],
    };
    let teams = setup.teams.map(|t| {
        if t < disc.base_teams {
            t as u16
        } else {
            disc.teams[t].logo.clamp(0, disc.base_teams as i16 - 1) as u16
        }
    });
    // The roster goes along as data, with the line-up's records as the
    // world was made from them (its actors' slot order, `FUN_00189f70`).
    let mut lineup: Vec<street_assets::db::Player> = Vec::with_capacity(6);
    for &r in actors.iter().flatten() {
        let p = disc
            .players
            .get(r)
            .ok_or_else(|| format!("Cannot go online: invalid player {r}"))?;
        lineup.push(p.clone());
    }
    let roster_data = crate::roster::match_roster(disc, original, &lineup)
        .map_err(|why| format!("Cannot go online: {why}"))?;
    let mut world = plain_world(world, &lineup, &looks.cheats);
    // The match plays its creator's Replays option, as its rules (every
    // machine runs the replays: street-net's `Match`).
    world.replays = options.map_or(1, |o| o.0.replays);
    let mut net = net_setup(setup, actors, &world, teams, &looks, roster_data);
    // The intros every machine plays, drawn from the seed: how long the
    // match holds for them.
    if let Some(clips) = intros {
        let picks = crate::intro::picks(
            setup,
            disc,
            &mut crate::intro::Variety::default(),
            &mut crate::intro::seeded(setup.seed),
        );
        let parts = crate::intro::parts(setup, &world, clips, picks);
        net.intro = crate::intro::ticks(parts).min(u32::from(street_net::game::MAX_INTRO)) as u16;
        info!("online: the intros hold the match {} updates", net.intro);
    }
    // What a server would refuse is refused here, saying why.
    street_net::roster::check_setup(&net, &original.0)
        .map_err(|why| crate::roster::refusal(&why.reasons()))?;
    Ok(net)
}

/// Whether `net` matches the full match setup this game sent, including teams,
/// seat assignments, looks (`extra`), intro hold, and serialized world state.
fn same_sent_setup(sent: &street_net::MatchSetup, net: &street_net::MatchSetup) -> bool {
    (
        &sent.court,
        sent.teams,
        &sent.roster,
        sent.seed,
        sent.seat_teams,
        &sent.extra,
        &sent.roster_data,
        sent.intro,
    ) == (
        &net.court,
        net.teams,
        &net.roster,
        net.seed,
        net.seat_teams,
        &net.extra,
        &net.roster_data,
        net.intro,
    ) && sent.world.to_snapshot() == net.world.to_snapshot()
}

/// Safe player display name for match logs, supporting remote career stars
/// past `players.len()` via `NetLooks::ballers`.
fn player_log_name(
    record: usize,
    players: &[street_assets::db::Player],
    looks: Option<&crate::net_looks::NetLooks>,
) -> String {
    if let Some(b) = looks.and_then(|l| l.ballers.iter().find(|b| b.record() == record)) {
        let name = format!("{} {}", b.first_name.trim(), b.last_name.trim())
            .trim()
            .to_owned();
        if !name.is_empty() {
            return name;
        }
    }
    players
        .get(record)
        .map(street_assets::db::Player::name)
        .unwrap_or_else(|| format!("#{record}"))
}

/// Display name for a team in the lobby, preferring `NetLooks::teams` (which
/// carries created team names) over the fallback base team record.
fn lobby_team_name(
    side: usize,
    team_id: u16,
    looks: Option<&crate::net_looks::NetLooks>,
    teams: &[street_assets::db::Team],
) -> String {
    if let Some((city, nickname)) = looks
        .and_then(|l| l.teams.get(side))
        .filter(|(_, name)| !name.is_empty())
    {
        return if city.is_empty() {
            nickname.clone()
        } else {
            format!("{city} {nickname}")
        };
    }
    teams
        .get(usize::from(team_id))
        .map_or_else(|| "?".into(), street_assets::db::Team::full_name)
}

/// Validates both composed sides from the lobby before the creator builds the
/// match, so an invalid remote pick aborts cleanly instead of silently keeping
/// the host's stale side.
fn validate_composed_picks(
    teams: [usize; 2],
    lineups: [[usize; TEAM_SIZE]; 2],
    team_count: usize,
    player_count: usize,
    remote: Option<&crate::net_looks::NetLooks>,
) -> Result<(), String> {
    for side in 0..2 {
        if teams[side] >= team_count {
            return Err("A player in the lobby picked a team this disc does not have.".into());
        }
        if !lineups[side]
            .iter()
            .all(|&r| crate::setup::player_allowed(r, player_count, true, remote))
        {
            return Err("A player in the lobby picked a player this disc does not have.".into());
        }
    }
    Ok(())
}

/// Help text when UPnP failed but STUN found a public address.
fn closed_router_help(hosting: Option<u16>, public: std::net::SocketAddrV4) -> String {
    let port = hosting.unwrap_or_else(|| public.port());
    format!("Your router would not open the game (UPnP). Online friends need UDP {port} forwarded.")
}

/// The lobby: join, load the server's match if it is not ours, then wait
/// for everyone to be ready.
fn lobby(
    mut commands: Commands,
    mut online: ResMut<Online>,
    mut menus: ResMut<menu::Menus>,
    mut setup: ResMut<setup::MatchSetup>,
    (mut disc, original): (ResMut<Disc>, Res<crate::roster::Original>),
    (save, cheats, options, remote): (
        Res<crate::story::Save>,
        Res<crate::cheats::Settings>,
        Option<Res<crate::options::Options>>,
        Option<Res<crate::net_looks::NetLooks>>,
    ),
    sim: Option<ResMut<Sim>>,
    (clips, intros_on): (
        Option<Res<crate::setup::GameClips>>,
        Option<Res<crate::intro::Enabled>>,
    ),
    mut stats: Option<ResMut<crate::game::Stats>>,
    mut running: ResMut<crate::story::Running>,
    input: MenuInput,
    mut message: ResMut<menu::Message>,
    mut next: ResMut<NextState<Screen>>,
    (look, mut labels, mut images, mut slots): (
        Option<Res<crate::look::Look>>,
        ResMut<crate::look::Labels>,
        ResMut<Assets<Image>>,
        Query<(
            &crate::look::Slot,
            &mut ImageNode,
            &mut Node,
            &mut Visibility,
        )>,
    ),
) {
    // The intros go along unless this game leaves them out (scripted runs).
    let intros = clips.as_deref().filter(|_| intros_on.is_some_and(|e| e.0));
    // Join: the creator brings its loaded match along.
    if online.client.is_none() {
        let create = match (&sim, online.create) {
            (Some(sim), true) => {
                let actors = online.actors.unwrap_or(setup.lineups);
                match creation(
                    &setup,
                    &actors,
                    &sim.world,
                    &mut disc,
                    &original,
                    &save,
                    &cheats,
                    options.as_deref(),
                    intros,
                ) {
                    Ok(net) => {
                        online.sent = Some(net.clone());
                        Some(net)
                    }
                    Err(why) => return fail(&mut message, &mut next, why),
                }
            }
            _ => None,
        };
        let transport = match UdpTransport::bind("0.0.0.0:0") {
            Ok(t) => t,
            Err(e) => return fail(&mut message, &mut next, format!("Cannot go online: {e}")),
        };
        let mut join = online.join.clone();
        join.create = create;
        if join.create.is_some() {
            let whole = street_net::Message::Join(join.clone()).encode().len();
            info!(
                "online: creating the match: {whole} bytes in {} datagrams",
                whole.div_ceil(street_net::protocol::MAX_DATAGRAM - 7)
            );
        }
        let addr = online.addr;
        online.client = Some(Client::new(
            Box::new(transport),
            addr,
            join,
            ClientConfig {
                // Loading and a first frame's shaders can stall a game for
                // seconds; be patient before calling the server gone.
                timeout: Duration::from_secs(10),
                steady: !online.responsive,
                ..ClientConfig::default()
            },
            online.disc.clone(),
        ));
        return;
    }
    for e in std::mem::take(&mut online.events) {
        match e {
            ClientEvent::Refused(r) => return fail(&mut message, &mut next, refusal(r, &original)),
            ClientEvent::Closed(r) => return fail(&mut message, &mut next, closed(r).into()),
            ClientEvent::TimedOut => {
                return fail(&mut message, &mut next, "No answer from the server.".into());
            }
            // The match as everyone picked it: load it.
            ClientEvent::Setup { version } => {
                info!("online: the lobby's match, version {version}");
                online.synced = false;
                online.ready = false;
            }
            _ => {}
        }
    }
    let synced_before = online.synced;
    let online = &mut *online;
    let client = online.client.as_mut().expect("joined above");
    // Before the match is picked, the lobby (`lobby.rs`).
    if online.lobby_flow && client.setup_version() == 0 && client.status() == Status::Lobby {
        let view = LobbyView {
            look: look.as_deref(),
            labels: &mut labels,
            images: &mut images,
        };
        match decide(
            online,
            &mut menus,
            &mut setup,
            &input,
            &mut next,
            sim.as_deref().map(|s| &s.world),
            (
                &mut disc,
                &original,
                &save,
                &cheats,
                options.as_deref(),
                remote.as_deref(),
            ),
            intros,
            view,
        ) {
            Ok(pieces) => crate::look::show(&mut commands, &mut slots, &pieces, Screen::Lobby),
            Err(why) => fail(&mut message, &mut next, why),
        }
        return;
    }
    // Seated: load the server's match unless it is the one loaded.
    if let Some(net) = client.setup().cloned()
        && !online.synced
    {
        let looks = match crate::net_looks::NetLooks::decode(&net.extra) {
            Ok(looks) => looks,
            Err(why) => return fail(&mut message, &mut next, why),
        };
        // Someone else's match: check its roster and world, and play its
        // roster (`roster.rs`). Ours is the roster this game plays.
        let ours = online
            .sent
            .as_ref()
            .is_some_and(|sent| same_sent_setup(sent, &net));
        if !ours && let Err(why) = crate::roster::play_shared(&mut disc, &original, &net) {
            return fail(&mut message, &mut next, why);
        }
        let want = match local_setup(&net, &disc, Some(&looks)) {
            Ok(w) => w,
            Err(why) => return fail(&mut message, &mut next, why),
        };
        if !has_loaded(&online.loaded, online.actors, &want) {
            commands.insert_resource(looks);
            commands.insert_resource(want);
            next.set(Screen::Loading);
            return;
        }
        if let Some(mut sim) = sim {
            sim.world = net.world.clone();
            let names: Vec<String> = want
                .lineups
                .iter()
                .flatten()
                .map(|&r| player_log_name(r, &disc.players, Some(&looks)))
                .collect();
            info!(
                "online: {} vs {}: {}",
                lobby_team_name(0, net.teams[0], Some(&looks), &disc.teams),
                lobby_team_name(1, net.teams[1], Some(&looks), &disc.teams),
                names.join(", ")
            );
            commands.insert_resource(control_for(client, &net));
            // A replayed round counts from scratch again.
            if let Some(stats) = &mut stats {
                **stats = crate::game::Stats::new(net.world.players.len());
            }
            online.synced = true;
            running.0 = None;
        }
        commands.insert_resource(looks);
    }
    // `--ready`: whoever made the match waits for someone to play. Through
    // the lobby, everyone is ready once the picked match is loaded.
    if online.synced
        && !online.ready
        && ((online.auto_ready && (!online.create || client.lobby().len() >= 2))
            || (online.lobby_flow && client.setup_version() > 0))
    {
        online.ready = true;
        client.set_ready(true);
    }
    if online.synced && synced_before && !online.lobby_flow && input.confirm() {
        online.ready = !online.ready;
        client.set_ready(online.ready);
    }
    if input.back() {
        return fail(&mut message, &mut next, String::new());
    }
    if online.synced && client.status() == Status::Playing {
        next.set(Screen::Playing);
    }

    // Through the lobby, its page to the end (`lobby_page`).
    if online.lobby_flow {
        let lobby = client.lobby().to_vec();
        let mine = client.seats().to_vec();
        let view = LobbyView {
            look: look.as_deref(),
            labels: &mut labels,
            images: &mut images,
        };
        let pieces = lobby_page(online, &lobby, &mine, view);
        crate::look::show(&mut commands, &mut slots, &pieces, Screen::Lobby);
        return;
    }
    // The page, in the menus' own fonts: the join code as the title, the
    // match, everyone seated, and what happens next.
    let code = online
        .reach
        .as_ref()
        .and_then(|r| r.outcome.as_ref()?.code());
    let title = match (&online.hosting, &code) {
        (Some(_), Some(code)) => format!("Code  {code}"),
        (Some(_), None) => "Hosting".to_owned(),
        (None, _) => "Online Match".to_owned(),
    };
    let mut rows: Vec<String> = Vec::new();
    if let Some(net) = client.setup()
        && !net.court.is_empty()
    {
        let decoded = crate::net_looks::NetLooks::decode(&net.extra).ok();
        let looks = decoded.as_ref().or(remote.as_deref());
        rows.push(format!(
            "{} vs {} at {}",
            lobby_team_name(0, net.teams[0], looks, &disc.teams),
            lobby_team_name(1, net.teams[1], looks, &disc.teams),
            disc.court_name(&net.court)
        ));
    }
    let seated = client.lobby();
    for s in seated {
        let ours = client.seats().contains(&s.seat);
        rows.push(format!(
            "{}P  {}  {}{}  {}",
            s.seat + 1,
            if s.team == 0 { "Home" } else { "Away" },
            s.name,
            if ours { " (you)" } else { "" },
            if s.ready { "READY" } else { "..." },
        ));
    }
    if online.hosting.is_some() {
        // For joining by address (a VPN, or a router that loops back).
        if let Some(ip) = online.lan {
            rows.push(format!("Address on your network: {ip}"));
        }
        let size = if online.people <= 2 {
            "1 vs 1"
        } else {
            "3 vs 3"
        };
        rows.push(format!(
            "{size}: {} of {} joined, the computer plays the rest",
            seated.len().min(usize::from(online.people)),
            online.people
        ));
    }
    let reach = online.reach.as_ref().and_then(|r| r.outcome.clone());
    let help = match client.status() {
        Status::Joining => "Joining...".to_owned(),
        _ if !online.synced => "Loading the match...".to_owned(),
        _ if online.reach.is_some() && reach.is_none() => {
            "Opening your router for friends online...".to_owned()
        }
        _ if online.ready => "Ready. Waiting for everyone else.".to_owned(),
        _ => match reach {
            Some(crate::reach::Outcome::Open { .. }) => {
                "Friends type the code under Online, Join With Code. Press Enter when ready.".into()
            }
            Some(crate::reach::Outcome::Closed {
                public: Some(public),
            }) => closed_router_help(online.hosting, public),
            Some(crate::reach::Outcome::Closed { public: None })
            | Some(crate::reach::Outcome::Shared) => {
                "Only your own network can join this match. Let a friend host instead.".into()
            }
            None => "Press Cross / A / Enter when ready.".into(),
        },
    };
    let mut keys = "Enter: ready    Esc: leave".to_owned();
    if code.is_some() {
        keys += if online.copied {
            "    Code copied"
        } else {
            "    Ctrl+C: copy code"
        };
    }
    if let Some(rtt) = client.rtt() {
        keys += &format!("    Ping {} ms", rtt.as_millis());
    }
    if let Some(look) = look.as_deref() {
        let view = crate::look::View {
            style: crate::look::Style::List,
            title: &title,
            warm: false,
            items: &rows,
            cursor: usize::MAX,
            help: &help,
            keys: &keys,
            left: crate::look::LIST_X,
            ticks: 0,
        };
        let pieces = crate::look::build(&view, look, &mut labels, &mut images);
        crate::look::show(&mut commands, &mut slots, &pieces, Screen::Lobby);
    }
}

/// What the lobby's page draws with.
struct LobbyView<'a> {
    look: Option<&'a crate::look::Look>,
    labels: &'a mut crate::look::Labels,
    images: &'a mut Assets<Image>,
}

/// The lobby before the match is picked (`lobby.rs`): sides, then each
/// side's picks on the menus, then the creator builds the match.
#[allow(clippy::too_many_arguments)]
fn decide(
    online: &mut Online,
    menus: &mut menu::Menus,
    setup: &mut setup::MatchSetup,
    input: &MenuInput,
    next: &mut NextState<Screen>,
    world: Option<&street_sim::World>,
    (disc, original, save, cheats, options, remote): (
        &mut Disc,
        &crate::roster::Original,
        &crate::story::Save,
        &crate::cheats::Settings,
        Option<&crate::options::Options>,
        Option<&crate::net_looks::NetLooks>,
    ),
    intros: Option<&crate::setup::GameClips>,
    view: LobbyView,
) -> Result<Vec<crate::look::Piece>, String> {
    use crate::lobby::{self, SidePick, Stage};
    let creator = online.create;
    let Some(client) = online.client.as_mut() else {
        return Ok(Vec::new());
    };
    let lobby: Vec<street_net::SeatEntry> = client.lobby().to_vec();
    let mine: Vec<u8> = client.seats().to_vec();
    // Back from the menus with this machine's picks.
    if online.stage == Stage::Picking && menus.online_picked {
        menus.online_picked = false;
        menus.online_pick = None;
        setup.seats.clear();
        online.stage = Stage::Picked;
    }
    // A host that only watches has no side to choose; it picks the court
    // and the rules once both sides have someone to play them.
    if creator && mine.is_empty() && online.stage == Stage::Sides {
        online.stage = Stage::SidesDone;
    }
    let both_sides = (0..2u8).all(|side| lobby.iter().any(|e| e.team == side));
    match online.stage {
        Stage::Sides => {
            // The side chooser: up for AWAY, down for HOME (`FUN_00245b88`).
            if input.up() {
                client.choose_side(1);
            } else if input.down() {
                client.choose_side(0);
            }
            if input.confirm() && !mine.is_empty() {
                online.device = input
                    .confirmed_by()
                    .unwrap_or(crate::controls::Device::Keyboard);
                online.stage = Stage::SidesDone;
            } else if input.back() {
                return Err(String::new());
            }
        }
        // A host that only watches has no side to go back to.
        Stage::SidesDone if input.back() && mine.is_empty() && creator => {
            return Err(String::new());
        }
        Stage::SidesDone if input.back() => online.stage = Stage::Sides,
        Stage::Picked | Stage::Building | Stage::Proposed if input.back() => {
            return Err(String::new());
        }
        _ => {}
    }
    // Everyone's side set: each side's first person picks.
    if online.stage == Stage::SidesDone
        && lobby::everyone_at(&lobby, 1)
        && (!mine.is_empty() || both_sides)
    {
        let duties = lobby::duties(&lobby, &mine, creator);
        online.duties = duties.clone();
        if duties.sides.is_empty() && !duties.court {
            online.stage = Stage::Picked;
        } else {
            online.stage = Stage::Picking;
            setup.seats = duties
                .sides
                .first()
                .map(|&s| vec![(online.device, s)])
                .unwrap_or_default();
            menus.online_picked = false;
            menus.begin_online_pick(duties, setup, disc, &save.story);
            next.set(Screen::Menu);
        }
    }
    // What this machine shows the lobby.
    let picks: Vec<SidePick> = if online.stage.shown() >= 3 {
        online
            .duties
            .sides
            .iter()
            .map(|&side| SidePick {
                side,
                team: setup.teams[side],
                lineup: setup.lineups[side],
            })
            .collect()
    } else {
        Vec::new()
    };
    client.set_pick(lobby::encode(online.stage, &picks));
    // The creator, with every side picked: build the match and load it,
    // then hand it to the server.
    if creator
        && online.stage == Stage::Picked
        && let Some((teams, lineups)) = lobby::compose(&lobby, &mine, (setup.teams, setup.lineups))
    {
        validate_composed_picks(teams, lineups, disc.teams.len(), disc.players.len(), remote)?;
        setup.teams = teams;
        setup.lineups = lineups;
        setup.seats.clear();
        online.stage = Stage::Building;
        next.set(Screen::Loading);
        return Ok(Vec::new());
    }
    if online.stage == Stage::Building
        && let Some(world) = world
        && online.loaded.as_ref() == Some(&key(setup))
    {
        let actors = online.actors.unwrap_or(setup.lineups);
        let net = creation(
            setup, &actors, world, disc, original, save, cheats, options, intros,
        )?;
        online.sent = Some(net.clone());
        if let Some(client) = online.client.as_mut() {
            client.propose_setup(net);
        }
        online.stage = Stage::Proposed;
    }
    Ok(lobby_page(online, &lobby, &mine, view))
}

/// The lobby's page: User Setup's look (layout 11), a column per person by
/// seat in their colour, the side chooser while they choose, "Ready" under
/// their side once set; the join code and ping small along the bottom.
fn lobby_page(
    online: &Online,
    lobby: &[street_net::SeatEntry],
    mine: &[u8],
    view: LobbyView,
) -> Vec<crate::look::Piece> {
    use crate::lobby::{self, Stage};
    let Some(look) = view.look else {
        return Vec::new();
    };
    let mut people: Vec<&street_net::SeatEntry> = lobby.iter().collect();
    people.sort_by_key(|e| e.seat);
    let all_set = lobby::everyone_at(lobby, 1);
    let columns: Vec<crate::users::Column> = people
        .iter()
        .map(|e| {
            let side = usize::from(e.team);
            if lobby::stage_of(e) == 0 {
                crate::users::Column::Sides { side: Some(side) }
            } else {
                crate::users::Column::Ready { side, go: all_set }
            }
        })
        .collect();
    let numbers: Vec<usize> = people.iter().map(|e| usize::from(e.seat)).collect();
    let places = crate::users::places(&numbers);
    let lit = people.iter().position(|e| mine.contains(&e.seat));
    let title = look
        .text("entername.txt", 0)
        .unwrap_or("User Setup")
        .to_owned();
    let picking: Vec<&str> = people
        .iter()
        .filter(|e| lobby::stage_of(e) == 2)
        .map(|e| e.name.as_str())
        .collect();
    let picked = online
        .client
        .as_ref()
        .is_some_and(|c| c.setup_version() > 0);
    let help = match online.stage {
        _ if picked && online.ready => "Ready. Waiting for everyone else.".to_owned(),
        _ if picked => "Loading the match...".to_owned(),
        Stage::Sides => "Choose a side: up for AWAY, down for HOME. Cross when set.".to_owned(),
        Stage::SidesDone => "Waiting for everyone to choose a side.".to_owned(),
        _ if !picking.is_empty() => format!("{} picking...", picking.join(", ")),
        Stage::Building | Stage::Proposed => "Loading the match...".to_owned(),
        _ => "Waiting for the other side's picks.".to_owned(),
    };
    // The host's join code (or why there is none) under the help: User
    // Setup's layout draws the original's button legends, not the keys.
    let help = match hosting_line(online) {
        Some(line) => format!(
            "{help}
{line}"
        ),
        None => help,
    };
    let client = online.client.as_ref();
    let mut keys = Vec::new();
    if let Some(rtt) = client.and_then(|c| c.rtt()) {
        keys.push(format!("Ping {} ms", rtt.as_millis()));
    }
    let keys = keys.join("    ");
    let page = crate::look::View {
        style: crate::look::Style::Screen(11),
        title: &title,
        warm: false,
        items: &[],
        cursor: usize::MAX,
        help: &help,
        keys: &keys,
        left: crate::look::LIST_X,
        ticks: 0,
    };
    let mut pieces = crate::look::build(&page, look, view.labels, view.images);
    pieces.extend(crate::users::pieces_in(
        look,
        view.labels,
        view.images,
        &columns,
        &places,
        lit,
        0,
    ));
    pieces
}

/// Ctrl+C in the lobby: the host's join code onto the clipboard, to paste
/// to friends.
fn copy_code(
    keys: Res<ButtonInput<KeyCode>>,
    online: Option<ResMut<Online>>,
    clipboard: Option<ResMut<Clipboard>>,
) {
    let (Some(mut online), Some(mut clipboard)) = (online, clipboard) else {
        return;
    };
    if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        && keys.just_pressed(KeyCode::KeyC)
        && let Some(code) = online.code()
    {
        match clipboard.set_text(code) {
            Ok(()) => online.copied = true,
            Err(e) => warn!("online: the join code wasn't copied: {e:?}"),
        }
    }
}

/// The host's line on the lobby: the join code friends type, or what the
/// router said when there is none, and this machine's address on its own
/// network.
fn hosting_line(online: &Online) -> Option<String> {
    use crate::reach::Outcome;
    online.hosting?;
    let mut network = online
        .lan
        .map(|ip| format!("    Network {ip}"))
        .unwrap_or_default();
    if online.code().is_some() {
        let copy = if online.copied {
            "  (copied)"
        } else {
            "  Ctrl+C: copy"
        };
        network.insert_str(0, copy);
    }
    let reach = online.reach.as_ref().map(|r| r.outcome.as_ref());
    Some(match reach {
        Some(None) => format!("Getting your join code...{network}"),
        Some(Some(Outcome::Open { public })) => {
            format!("Join code {}{network}", street_net::code::encode(*public))
        }
        Some(Some(Outcome::Closed {
            public: Some(public),
        })) => format!(
            "Join code {} (forward UDP {} on your router){network}",
            street_net::code::encode(*public),
            public.port()
        ),
        _ => format!("No join code: only your own network can join{network}"),
    })
}

/// In the match: the connection dropping ends it, unless it is over anyway.
fn watch(
    mut online: ResMut<Online>,
    sim: Res<Sim>,
    mut message: ResMut<menu::Message>,
    mut next: ResMut<NextState<Screen>>,
) {
    let over = matches!(sim.world.phase, Phase::Over { .. });
    for e in std::mem::take(&mut online.events) {
        let why = match e {
            ClientEvent::Closed(r) if !over => closed(r),
            ClientEvent::TimedOut if !over => "Lost the connection to the server.",
            ClientEvent::Resynced { tick } => {
                warn!("online: resynced with the server at tick {tick}");
                online.smooth.players.clear();
                online.smooth.ball = [0.0; 3];
                continue;
            }
            // Everyone voted to replay: back to the lobby for the new
            // round, which re-syncs the world and starts again.
            ClientEvent::Restarted { round } => {
                info!("online: the match restarts, round {round}");
                online.rematch = false;
                online.synced = false;
                online.smooth = Smooth::default();
                next.set(Screen::Lobby);
                continue;
            }
            _ => continue,
        };
        message.0 = why.into();
        next.set(Screen::Menu);
    }
}

/// A made-up person's pad for `seat` at `tick`, on `raw`'s camera: the
/// stick held a while in one of eight ways (or let go), and now and then a
/// button tapped or held, as a person plays.
fn mashed(raw: Input, seat: u8, tick: u64) -> Input {
    let hash = |x: u64| {
        let mut h = x.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (u64::from(seat) << 56);
        h ^= h >> 31;
        h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^ (h >> 29)
    };
    // The stick changes every 12 to 40 updates.
    let mut start = 0;
    let mut hold = 0;
    while start + hold <= tick {
        start += hold;
        hold = 12 + hash(start) % 29;
    }
    let way = hash(start ^ 0x5157) % 10;
    let stick = match way {
        8 | 9 => [0, 0],
        w => {
            let a = w as f32 * std::f32::consts::FRAC_PI_4;
            [(a.cos() * 127.0) as i8, (a.sin() * 127.0) as i8]
        }
    };
    let press = hash((tick / 8) ^ 0xb077) % 24;
    let buttons = match press {
        0 => street_sim::button::SHOOT,
        1 => street_sim::button::PASS,
        2 => street_sim::button::TRICK,
        3 => street_sim::button::JUMP,
        4 | 5 => street_sim::button::R1,
        _ => 0,
    };
    Input {
        stick,
        buttons,
        ..raw
    }
}

/// One fixed update online: the ticks due, each with this machine's pads,
/// and the predicted world shown. The box score counts confirmed ticks
/// only.
pub fn net_step(
    mut online: ResMut<Online>,
    mut sim: ResMut<Sim>,
    mut control: ResMut<Control>,
    mut tick_events: ResMut<TickEvents>,
    mut stats: ResMut<Stats>,
    names: Res<PlayerNames>,
    teams: Res<TeamNames>,
    intro: Option<ResMut<crate::intro::MatchIntro>>,
) {
    tick_events.events.clear();
    tick_events.replay = false;
    let online = &mut *online;
    let (bot, mash) = (online.bot, online.mash);
    let Some(client) = online.client.as_mut() else {
        return;
    };
    tick_events.replay = client
        .session()
        .is_some_and(|s| s.current().replays.holds_world());
    // This runs on the fixed 60 Hz update, which is the clock.
    let due = client.ticks_due_fixed();
    if client.status() == Status::Playing {
        match due {
            0 => online.smooth.held += 1,
            1 => {}
            _ => online.smooth.doubled += 1,
        }
    }
    if due == 0 {
        return;
    }
    let seats = client.seats().to_vec();
    for _ in 0..due {
        for (k, &seat) in seats.iter().enumerate() {
            let pad = match (control.seats.get(k), client.world()) {
                (Some(s), Some(w)) if bot => street_sim::ai::input(w, s.player),
                (Some(s), _) if mash => {
                    mashed(s.raw, seat, client.session().map_or(0, |s| s.tick()))
                }
                (Some(s), _) => s.raw,
                _ => Input::default(),
            };
            client.add_local_input(seat, pad);
        }
        client.advance();
    }
    // Each predicted tick's events once, a rollback's re-run included (the
    // other side's shot that the guess missed sounds late, not never).
    let events = client.take_events();
    online.smooth.handed += events.len() as u64;
    let correction = client.take_correction();
    if let (Some(s), Some(rtt)) = (client.stats(), client.rtt())
        && client
            .session()
            .is_some_and(|s| s.tick() % 1800 < u64::from(due))
    {
        let smooth = &mut online.smooth;
        info!(
            "online: rtt {rtt:?}, lead {}, delay {}, {s:?}, corrections eased {} snapped {} longest {:.2}, events handed {} confirmed {}, updates held {} doubled {}",
            client.lead_target(),
            client.session().map_or(0, |s| s.config().input_delay),
            smooth.eased,
            smooth.snapped,
            smooth.longest,
            smooth.handed,
            smooth.confirmed,
            smooth.held,
            smooth.doubled
        );
        smooth.longest = 0.0;
    }
    let Some(m) = client.session().map(|s| s.current()) else {
        return;
    };
    // The intro shows the updates the match has held for it; it ends when
    // the match's hold does (run out, or someone's Cross).
    if let Some(mut intro) = intro
        && intro.current.is_some()
    {
        let length = client.setup().map_or(0, |s| s.intro);
        if m.intro_hold == 0 {
            intro.end();
        } else {
            intro.follow(u32::from(length - m.intro_hold.min(length)));
        }
    }
    sim.world = m.world.clone();
    // A replay holds the gameplay (the match's, on every machine), and a
    // staged script's end after its replay.
    tick_events.replay = m.replays.holds_world();
    for (k, &seat) in seats.iter().enumerate() {
        if let (Some(s), Some(player)) = (
            control.seats.get_mut(k),
            m.seats.get(usize::from(seat)).and_then(|s| s.player),
        ) {
            s.player = usize::from(player);
        }
    }
    // Everyone at the other machines, for the HUD's bars and the markers.
    control.remote = m
        .seats
        .iter()
        .enumerate()
        .filter(|&(k, _)| !seats.contains(&(k as u8)))
        .filter_map(|(k, s)| {
            Some(crate::controls::Remote {
                number: k,
                team: usize::from(s.team),
                player: usize::from(s.player?),
            })
        })
        .collect();
    // Sounds and effects go with the prediction; the box score and the
    // play-by-play wait for what the server confirms.
    tick_events.events = events;
    for (_, events) in client.take_confirmed_events() {
        online.smooth.confirmed += events.len() as u64;
        note_events(&mut sim, &mut stats, events, &names, &teams);
    }
    if let Some(confirmed) = client.session().map(|s| s.confirmed()) {
        stats.sync(&confirmed.world.stats);
    }
    online.smooth.update(correction, &mut sim.world, due);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_match_goes_online_in_its_actor_order_and_loads_back_as_sent() {
        // The away three (100, 101, 102) take their actors' slots as 101,
        // 102, 100 (`FUN_00189f70`); the match went online in the order
        // picked, and the host's own roster check refused it.
        let Some(path) = std::env::var_os("STREET_ISO") else {
            return;
        };
        let open = || street_assets::iso::Iso::open(&path).unwrap();
        let mut disc = Disc::load(open()).unwrap();
        let original = crate::roster::Original::read(&mut disc).unwrap();
        let mut setup = setup::MatchSetup::new(&disc, 0, 1);
        setup.online = true;
        let mut world = World::new();
        world.insert_resource(disc);
        world.insert_resource(setup.clone());
        setup::load_match(&mut world).unwrap();
        let actors = world.resource::<setup::ActorLineups>().0;
        assert_ne!(actors, setup.lineups, "the line-up keeps its slots");
        let built = world.resource::<crate::game::Sim>().world.clone();
        let save = crate::story::Save {
            path: Default::default(),
            story: Default::default(),
            last_error: None,
        };
        let net = creation(
            &setup,
            &actors,
            &built,
            &mut world.resource_mut::<Disc>(),
            &original,
            &save,
            &Default::default(),
            None,
            None,
        )
        .unwrap();
        let roster: Vec<u16> = actors.iter().flatten().map(|&r| r as u16).collect();
        assert_eq!(net.roster, roster);
        // A joiner loads the server's line-ups as they come.
        let want = local_setup(&net, world.resource::<Disc>(), None).unwrap();
        assert!(want.actor_order);
        assert!(has_loaded(&Some(key(&setup)), Some(actors), &want));
        let mut joiner = World::new();
        joiner.insert_resource(Disc::load(open()).unwrap());
        joiner.insert_resource(want.clone());
        setup::load_match(&mut joiner).unwrap();
        assert_eq!(joiner.resource::<setup::ActorLineups>().0, want.lineups);
        let weights =
            |w: &street_sim::World| w.players.iter().map(|p| p.weight).collect::<Vec<_>>();
        assert_eq!(
            weights(&joiner.resource::<crate::game::Sim>().world),
            weights(&net.world)
        );
    }

    #[test]
    fn a_server_address_gets_the_default_port() {
        assert_eq!(
            resolve("127.0.0.1").unwrap(),
            SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT))
        );
        assert_eq!(
            resolve("127.0.0.1:9000").unwrap(),
            SocketAddr::from(([127, 0, 0, 1], 9000))
        );
    }

    #[test]
    fn the_page_fits_the_main_menus_six_rows_and_hosts_at_home() {
        let mut form = OnlineForm {
            server: " 10.0.0.2 ".into(),
            ..Default::default()
        };
        assert_eq!(
            form.row_list(),
            [
                Row::Host(2),
                Row::Host(6),
                Row::Code,
                Row::Browse,
                Row::Name,
                Row::Spectate
            ]
        );
        assert!(form.help(2).contains("10.0.0.2"));
        form.step(5, 1);
        assert!(form.spectate);
        let join = form.args(false);
        assert_eq!(join.server.as_deref(), Some("10.0.0.2"));
        assert_eq!(join.host, None);
        let host = form.args(true);
        assert_eq!((host.host, host.side), (Some(DEFAULT_PORT), Some(0)));
    }

    #[test]
    fn codes_join_and_a_code_on_this_network_joins_over_it() {
        let public = std::net::SocketAddrV4::new([203, 0, 113, 5].into(), DEFAULT_PORT);
        let code = street_net::code::encode(public);
        assert_eq!(resolve(&code).unwrap(), SocketAddr::V4(public));
        let mut form = OnlineForm {
            server: code.to_lowercase(),
            ..Default::default()
        };
        assert_eq!(
            form.args(false).server.as_deref(),
            Some(&*code.to_lowercase())
        );
        // The host's beacon carries the same code: join it on the network.
        let lan: SocketAddr = ([192, 168, 1, 20], DEFAULT_PORT).into();
        form.lan.push((
            lan,
            street_net::lan::Beacon {
                version: street_net::VERSION,
                port: DEFAULT_PORT,
                people: 1,
                capacity: 2,
                started: false,
                host: "Player".into(),
                match_name: "street".into(),
                code: code.clone(),
            },
        ));
        assert_eq!(form.args(false).server, Some(lan.to_string()));
        // The network's match is a row of its own, between hosting and the
        // code.
        assert_eq!(
            form.row_list()[..4],
            [Row::Host(2), Row::Host(6), Row::Lan(0), Row::Code]
        );
        assert_eq!(form.args_lan(0).unwrap().server, Some(lan.to_string()));
        assert!(form.help(2).contains("Player"));
        assert!(form.row_list().len() <= ROWS);
    }

    #[test]
    fn a_setup_goes_to_the_server_and_back() {
        let net = street_net::MatchSetup::standard(Default::default(), 7);
        let mine = setup::MatchSetup {
            teams: [3, 9],
            lineups: [[1, 2, 3], [4, 5, 6]],
            court: "RUCKER".into(),
            rules: net.world.rules,
            seed: 7,
            demo: false,
            watch: false,
            seats: Vec::new(),
            users: Vec::new(),
            online: true,
            actor_order: false,
        };
        // The roster goes in the world's actor order.
        let actors = [[2, 1, 3], [6, 4, 5]];
        let there = net_setup(
            &mine,
            &actors,
            &net.world,
            [3, 9],
            &Default::default(),
            vec![1],
        );
        assert_eq!(there.roster, vec![2, 1, 3, 6, 4, 5]);
        assert_eq!(there.teams, [3, 9]);
        assert_eq!(there.court, "RUCKER");
        assert_eq!(there.roster_data, vec![1]);
    }

    #[test]
    fn a_rollbacks_move_is_eased_out_and_a_held_ball_goes_with_its_holder() {
        let world = street_net::MatchSetup::standard(Default::default(), 1).world;
        let mut smooth = Smooth::default();
        let correction = |p0: [f32; 2], ball: [f32; 3]| {
            let mut players = vec![[0.0; 2]; world.players.len()];
            players[0] = p0;
            players[1] = [SNAP + 1.0, 0.0]; // a jump: shown at once
            Some(street_net::Correction { players, ball })
        };
        let mut w = world.clone();
        w.ball.state = street_sim::BallState::Loose;
        smooth.update(correction([1.0, 0.0], [0.0, 0.5, 0.0]), &mut w, 1);
        assert_eq!(w.players[0].position[0], world.players[0].position[0] + 1.0);
        assert_eq!(w.players[1].position, world.players[1].position);
        assert_eq!(w.ball.position[1], world.ball.position[1] + 0.5);
        // A tick on: eased by EASE.
        let mut w = world.clone();
        w.ball.state = street_sim::BallState::Held(0);
        smooth.update(None, &mut w, 1);
        let dx = w.players[0].position[0] - world.players[0].position[0];
        assert!((dx - EASE).abs() < 1e-6);
        // Held, the ball moves with its holder and keeps no offset of its own.
        assert!((w.ball.position[0] - world.ball.position[0] - EASE).abs() < 1e-6);
        assert_eq!(w.ball.position[1], world.ball.position[1]);
        assert_eq!(smooth.ball, [0.0; 3]);
    }

    #[test]
    fn an_online_world_plays_the_records_as_they_are() {
        let mut world = street_net::MatchSetup::standard(Default::default(), 1).world;
        let mut record = street_assets::roster_share::blank(3);
        record.ratings = [80; 11];
        record.height_in = 82;
        let lineup = vec![record; 6];
        // The crew's Gym development in the world is left out.
        world.players[0].ratings.dunks = 1.0;
        let w = plain_world(&world, &lineup, &Default::default());
        for p in &w.players {
            assert_eq!(p.ratings.dunks, 80.0 / 99.0);
            assert_eq!(p.ratings.reach, street_sim::player::reach_for_height(82.0));
        }
    }

    #[test]
    fn picking_disconnect_reason_and_menu_reset() {
        let mut events = vec![
            ClientEvent::Lobby(Vec::new()),
            ClientEvent::Closed(CloseReason::Shutdown),
        ];
        assert_eq!(
            take_picking_end_reason(&mut events, None).as_deref(),
            Some("The server shut down.")
        );
        assert!(events.is_empty());

        let mut timeout = vec![ClientEvent::TimedOut];
        assert_eq!(
            take_picking_end_reason(&mut timeout, None).as_deref(),
            Some("Lost the connection to the server.")
        );

        let mut refused = vec![ClientEvent::Refused(Refusal::Roster)];
        assert!(take_picking_end_reason(&mut refused, None).is_some());

        let mut menus = menu::Menus::default();
        menus.online_picked = true;
        menus.online_pick = Some(crate::lobby::Duties::default());
        menus.online.hosting = true;
        menus.reset_to_online();
        assert!(!menus.online_picked);
        assert!(menus.online_pick.is_none());
        assert!(!menus.online.hosting);
        assert_eq!(menus.top().0, menu::Page::Online);
    }

    #[test]
    fn take_picking_end_reason_preserves_setup_event_while_connected() {
        let mut events = vec![
            ClientEvent::Lobby(Vec::new()),
            ClientEvent::Setup { version: 3 },
        ];
        assert!(take_picking_end_reason(&mut events, None).is_none());
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], ClientEvent::Setup { version: 3 }));

        events.push(ClientEvent::TimedOut);
        assert!(take_picking_end_reason(&mut events, None).is_some());
        assert!(events.is_empty());
    }

    #[test]
    fn player_log_name_and_lobby_team_name_and_closed_router_port() {
        let template = usize::from(street_sim::story::BALLER_RECORDS);
        let remote_record = template + 10;
        let baller = street_sim::story::CreatedBaller {
            slot: 10,
            first_name: "Street".into(),
            last_name: "Legend".into(),
            ..Default::default()
        };
        let looks = crate::net_looks::NetLooks {
            ballers: vec![baller],
            teams: [
                ("The".into(), "Rucker Crew".into()),
                (String::new(), String::new()),
            ],
            ..Default::default()
        };
        // Out-of-bounds remote career star does not panic.
        assert_eq!(
            player_log_name(remote_record, &[], Some(&looks)),
            "Street Legend"
        );
        assert_eq!(
            player_log_name(remote_record + 1, &[], Some(&looks)),
            format!("#{}", remote_record + 1)
        );
        let local = street_assets::roster_share::blank(0);
        assert_eq!(
            player_log_name(0, std::slice::from_ref(&local), None),
            local.name()
        );

        let base_team = street_assets::db::Team {
            index: 0,
            name: "Philadelphia 76ers".into(),
            city: "Philadelphia".into(),
            nickname: "76ers".into(),
            roster: Vec::new(),
            logo: 0,
        };
        assert_eq!(
            lobby_team_name(0, 0, Some(&looks), std::slice::from_ref(&base_team)),
            "The Rucker Crew"
        );
        assert_eq!(
            lobby_team_name(1, 0, Some(&looks), std::slice::from_ref(&base_team)),
            "Philadelphia 76ers"
        );
        assert_eq!(lobby_team_name(1, 99, None, &[base_team]), "?");

        let public = std::net::SocketAddrV4::new([203, 0, 113, 5].into(), 8123);
        assert!(closed_router_help(Some(9001), public).contains("UDP 9001"));
        assert!(closed_router_help(None, public).contains("UDP 8123"));
    }

    #[test]
    fn same_sent_setup_checks_every_field_and_validate_composed_picks_uses_remote() {
        let base = street_net::MatchSetup::standard(Default::default(), 7);
        assert!(same_sent_setup(&base, &base));

        let mut diff_teams = base.clone();
        diff_teams.teams = [1, 2];
        assert!(!same_sent_setup(&base, &diff_teams));

        let mut diff_seats = base.clone();
        diff_seats.seat_teams[0] = 1;
        assert!(!same_sent_setup(&base, &diff_seats));

        let mut diff_extra = base.clone();
        diff_extra.extra = vec![1, 2, 3];
        assert!(!same_sent_setup(&base, &diff_extra));

        let mut diff_intro = base.clone();
        diff_intro.intro = 120;
        assert!(!same_sent_setup(&base, &diff_intro));

        let mut diff_world = base.clone();
        diff_world.world.rules.shot_clock = Some(12.0);
        assert!(!same_sent_setup(&base, &diff_world));

        // validate_composed_picks rejects invalid team/player and allows remote star via NetLooks.
        let template = usize::from(street_sim::story::BALLER_RECORDS);
        let remote_record = template + 10;
        let baller = street_sim::story::CreatedBaller {
            slot: 10,
            ..Default::default()
        };
        let looks = crate::net_looks::NetLooks {
            ballers: vec![baller],
            ..Default::default()
        };
        assert!(
            validate_composed_picks([0, 99], [[0, 1, 2], [3, 4, 5]], 30, template + 1, None)
                .is_err()
        );
        assert!(
            validate_composed_picks(
                [0, 1],
                [[0, 1, 2], [remote_record, 4, 5]],
                30,
                template + 1,
                None
            )
            .is_err()
        );
        assert!(
            validate_composed_picks(
                [0, 1],
                [[0, 1, 2], [remote_record, 4, 5]],
                30,
                template + 1,
                Some(&looks)
            )
            .is_ok()
        );
    }

    #[test]
    fn watch_resets_smooth_counters_on_restarted_and_return_shuts_online() {
        let args = OnlineArgs {
            server: Some("127.0.0.1:7375".into()),
            ..OnlineArgs::default()
        };
        let mut online = Online::new(&args, None, Arc::new(street_net::Disc::stand_ins())).unwrap();
        online.rematch = true;
        online.synced = true;
        online.smooth = Smooth {
            players: vec![[1.0, 2.0]],
            ball: [3.0, 4.0, 5.0],
            eased: 7,
            snapped: 2,
            longest: 4.5,
            handed: 100,
            confirmed: 99,
            held: 5,
            doubled: 3,
        };
        online.events.push(ClientEvent::Restarted { round: 2 });

        let world = street_net::MatchSetup::standard(Default::default(), 1).world;
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<Screen>()
            .insert_resource(online)
            .insert_resource(Sim {
                world,
                inputs: Vec::new(),
                call: String::new(),
                pass_style: Vec::new(),
            })
            .init_resource::<menu::Message>()
            .add_systems(Update, watch);
        app.update();
        let after = app.world().resource::<Online>();
        assert!(!after.rematch);
        assert!(!after.synced);
        assert!(after.smooth.players.is_empty());
        assert_eq!(after.smooth.ball, [0.0; 3]);
        assert_eq!(after.smooth.eased, 0);
        assert_eq!(after.smooth.snapped, 0);
        assert_eq!(after.smooth.longest, 0.0);
        assert_eq!(after.smooth.handed, 0);
        assert_eq!(after.smooth.confirmed, 0);
        assert_eq!(after.smooth.held, 0);
        assert_eq!(after.smooth.doubled, 0);

        // OnEnter(Screen::Returning) shuts down Online and removes NetLooks.
        let mut ret_app = App::new();
        ret_app
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<Screen>()
            .insert_resource(
                Online::new(&args, None, Arc::new(street_net::Disc::stand_ins())).unwrap(),
            )
            .insert_resource(crate::net_looks::NetLooks::default())
            .add_systems(OnEnter(Screen::Returning), shut_online_on_return);
        ret_app
            .world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::Returning);
        ret_app.update();
        assert!(!ret_app.world().contains_resource::<Online>());
        assert!(
            !ret_app
                .world()
                .contains_resource::<crate::net_looks::NetLooks>()
        );

        // clear_online_menu_and_seats clears seats & picking state after online,
        // while preserving local offline seats.
        let mut setup = setup::MatchSetup {
            teams: [0, 1],
            lineups: [[0, 1, 2], [3, 4, 5]],
            court: "RUCKER".into(),
            rules: Default::default(),
            seed: 1,
            demo: false,
            watch: false,
            seats: vec![(crate::controls::Device::Keyboard, 0)],
            users: Vec::new(),
            online: true,
            actor_order: true,
        };
        let mut menus = menu::Menus::default();
        menus.online.hosting = true;
        menus.online_pick = Some(crate::lobby::Duties::default());
        menus.online_picked = true;
        menus.online_others = [Some((0, true)), Some((1, false))];
        clear_online_menu_and_seats(&mut setup, &mut menus, true);
        assert!(!setup.online);
        assert!(!setup.actor_order);
        assert!(setup.seats.is_empty());
        assert!(!menus.online.hosting);
        assert!(menus.online_pick.is_none());
        assert!(!menus.online_picked);
        assert_eq!(menus.online_others, [None; 2]);

        // Offline entry preserves local seats.
        setup.seats = vec![(crate::controls::Device::Keyboard, 1)];
        clear_online_menu_and_seats(&mut setup, &mut menus, false);
        assert_eq!(setup.seats, vec![(crate::controls::Device::Keyboard, 1)]);
    }

    #[test]
    fn watch_resynced_clears_smoothing_offsets_but_keeps_log_counters() {
        let args = OnlineArgs {
            server: Some("127.0.0.1:7375".into()),
            ..OnlineArgs::default()
        };
        let mut online = Online::new(&args, None, Arc::new(street_net::Disc::stand_ins())).unwrap();
        online.smooth = Smooth {
            players: vec![[1.5, -2.5]],
            ball: [0.5, 1.0, -0.5],
            eased: 7,
            snapped: 2,
            longest: 4.5,
            handed: 100,
            confirmed: 99,
            held: 5,
            doubled: 3,
        };
        online.events.push(ClientEvent::Resynced { tick: 42 });

        let world = street_net::MatchSetup::standard(Default::default(), 1).world;
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<Screen>()
            .insert_resource(online)
            .insert_resource(Sim {
                world,
                inputs: Vec::new(),
                call: String::new(),
                pass_style: Vec::new(),
            })
            .init_resource::<menu::Message>()
            .add_systems(Update, watch);
        app.update();

        let after = app.world().resource::<Online>();
        assert!(after.smooth.players.is_empty());
        assert_eq!(after.smooth.ball, [0.0; 3]);
        assert_eq!(after.smooth.eased, 7);
        assert_eq!(after.smooth.snapped, 2);
        assert_eq!(after.smooth.longest, 4.5);
        assert_eq!(after.smooth.handed, 100);
        assert_eq!(after.smooth.confirmed, 99);
        assert_eq!(after.smooth.held, 5);
        assert_eq!(after.smooth.doubled, 3);
    }

    fn send_msg(
        ep: &mut street_net::MemoryTransport,
        to: SocketAddr,
        msg: &street_net::Message,
        transfer_id: &mut u16,
    ) {
        use street_net::Transport;
        *transfer_id = transfer_id.wrapping_add(1);
        for gram in msg.datagrams(*transfer_id) {
            ep.send(to, &gram);
        }
    }

    #[test]
    fn net_step_preserves_replay_hold_when_due_is_zero() {
        let net = street_net::MemoryNetwork::new(street_net::Conditions::default(), 1);
        let server_addr: SocketAddr = ([127, 0, 0, 1], DEFAULT_PORT).into();
        let client_addr: SocketAddr = ([127, 0, 0, 1], 5101).into();
        let mut server_ep = net.endpoint(server_addr);
        let disc = Arc::new(street_net::Disc::stand_ins());
        let mut setup = street_net::MatchSetup::standard(Default::default(), 1);
        setup.world.phase = Phase::Live;
        setup.world.replays = 2; // Manual: keep our explicit replay span uninterrupted
        let mut client = street_net::Client::new(
            Box::new(net.endpoint(client_addr)),
            server_addr,
            street_net::Join {
                match_name: "m".into(),
                create: Some(setup.clone()),
                disc: disc.digest(),
                players: vec![street_net::Joiner {
                    name: "p".into(),
                    team: Some(0),
                }],
            },
            street_net::ClientConfig {
                session: street_net::SessionConfig {
                    input_delay: 0,
                    ..Default::default()
                },
                ..Default::default()
            },
            disc.clone(),
        );
        let mut xfer = 0u16;
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::Welcome {
                seats: vec![0],
                setup: setup.clone(),
                setup_version: 0,
            },
            &mut xfer,
        );
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::Start { tick: 0 },
            &mut xfer,
        );
        // Build a Match actively inside a ~129-tick replay hold (`holds_world() == true`).
        let mut held_match = setup.start();
        for _ in 0..120 {
            held_match.step(&street_net::Frame::default());
        }
        held_match.replays.manager.request(
            street_sim::replay::INSTANT_SPEED,
            120,
            0,
            street_sim::replay::mode::SHOT,
            street_sim::replay::Gates::default(),
        );
        held_match.step(&street_net::Frame::default());
        assert!(held_match.replays.holds_world());
        let state_tick = held_match.tick();
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::State {
                tick: state_tick,
                state: held_match.to_snapshot(),
            },
            &mut xfer,
        );
        net.set_time(Duration::from_millis(20));
        client.update(Duration::from_millis(20));
        assert_eq!(client.status(), Status::Playing);
        assert_eq!(client.session().unwrap().tick(), state_tick);
        assert!(client.session().unwrap().current().replays.holds_world());

        // Advance 55 predicted ticks past `State`'s `settle_ticks()` (rtt_ticks 6 + 45 = 51)
        // `lead_guard` while staying inside the ~129-tick replay hold, then report high
        // lead (+8) so `rate = 0.94` causes the next `ticks_due_fixed()` inside `net_step`
        // to return 0.
        for _ in 0..55 {
            assert!(client.advance().is_some());
        }
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::Frames {
                first: state_tick,
                frames: Vec::new(),
                ack: state_tick,
                heard: state_tick,
                lead: 8,
            },
            &mut xfer,
        );
        net.set_time(Duration::from_millis(30));
        client.update(Duration::from_millis(30));
        assert!(client.session().unwrap().current().replays.holds_world());

        let args = OnlineArgs {
            server: Some("127.0.0.1:7375".into()),
            ..OnlineArgs::default()
        };
        let mut online = Online::new(&args, None, disc).unwrap();
        online.client = Some(client);

        let world = setup.world.clone();
        let n = world.players.len();
        let control = Control::new(&[], false, &world);
        let mut app = App::new();
        app.insert_resource(online)
            .insert_resource(Sim {
                world,
                inputs: vec![Input::default(); n],
                call: String::new(),
                pass_style: vec![street_sim::PassStyle::Normal; n],
            })
            .insert_resource(control)
            .insert_resource(TickEvents::default())
            .insert_resource(Stats::new(n))
            .insert_resource(PlayerNames(vec!["P".into(); n]))
            .insert_resource(TeamNames(
                ["H".into(), "A".into()],
                ["HC".into(), "AC".into()],
            ))
            .add_systems(Update, net_step);
        app.update();

        assert_eq!(app.world().resource::<Online>().smooth.held, 1);
        assert!(
            app.world().resource::<TickEvents>().replay,
            "due == 0 fixed tick mid-replay must keep tick_events.replay true"
        );
    }

    #[test]
    fn net_step_syncs_box_score_stats_from_confirmed_not_predicted() {
        let net = street_net::MemoryNetwork::new(street_net::Conditions::default(), 2);
        let server_addr: SocketAddr = ([127, 0, 0, 1], DEFAULT_PORT).into();
        let client_addr: SocketAddr = ([127, 0, 0, 1], 5102).into();
        let mut server_ep = net.endpoint(server_addr);
        let disc = Arc::new(street_net::Disc::stand_ins());

        // Set up a shot falling directly through hoop 0: stays above rim on tick 0,
        // scores 2 points on tick 1. Player 3 has 0 turbo so seat 1's turbo block on
        // tick 0 emits a confirmed `Event::NoTurbo`, forcing `note_events` to run.
        let mut setup = street_net::MatchSetup::standard(Default::default(), 1);
        setup.world.phase = Phase::Live;
        setup.world.replays = 2; // Manual: no automatic replay delay
        let rim = setup.world.hoops[0].rim;
        setup.world.ball.position = [rim[0], rim[1] + 0.55, rim[2]];
        setup.world.ball.velocity = [0.0, -25.0, 0.0];
        setup.world.ball.state = street_sim::BallState::Shot;
        setup.world.ball.shot = Some(street_sim::Shot {
            shooter: 0,
            hoop: 0,
            made: true,
            points: 2,
            gamebreaker: 0,
            layup: false,
            tried: 0,
            slam: None,
        });
        setup.world.set_turbo(3, 0.0);

        let mut truth = setup.start();
        let mut f0 = street_net::Frame::default();
        f0.seats[0] = Some(Input::default());
        f0.seats[1] =
            Some(Input::default().with(street_sim::button::JUMP | street_sim::button::R1));
        truth.step(&f0);
        assert_eq!(truth.world.stats.players[0][street_sim::stats::POINTS], 0);
        let mut f1 = street_net::Frame::default();
        f1.seats[0] = Some(Input::default());
        f1.seats[1] = Some(Input::default());
        truth.step(&f1);
        assert_eq!(
            truth.world.stats.players[0][street_sim::stats::POINTS],
            2,
            "shot must score on tick 1"
        );

        let mut client = street_net::Client::new(
            Box::new(net.endpoint(client_addr)),
            server_addr,
            street_net::Join {
                match_name: "m".into(),
                create: Some(setup.clone()),
                disc: disc.digest(),
                players: vec![street_net::Joiner {
                    name: "p".into(),
                    team: Some(0),
                }],
            },
            street_net::ClientConfig {
                session: street_net::SessionConfig {
                    input_delay: 0,
                    ..Default::default()
                },
                ..Default::default()
            },
            disc.clone(),
        );
        let mut xfer = 0u16;
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::Welcome {
                seats: vec![0],
                setup: setup.clone(),
                setup_version: 0,
            },
            &mut xfer,
        );
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::Start { tick: 0 },
            &mut xfer,
        );
        net.set_time(Duration::from_millis(10));
        client.update(Duration::from_millis(10));
        // Advance client through tick 0 (predicted tick -> 1), then confirm tick 0 only.
        client.add_local_input(0, Input::default());
        client.advance();
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::Frames {
                first: 0,
                frames: vec![f0],
                ack: 1,
                heard: 0,
                lead: i16::MAX,
            },
            &mut xfer,
        );
        net.set_time(Duration::from_millis(20));
        client.update(Duration::from_millis(20));

        let args = OnlineArgs {
            server: Some("127.0.0.1:7375".into()),
            ..OnlineArgs::default()
        };
        let mut online = Online::new(&args, None, disc).unwrap();
        online.client = Some(client);

        let world = setup.world.clone();
        let n = world.players.len();
        let control = Control::new(&[], false, &world);
        let mut app = App::new();
        app.insert_resource(online)
            .insert_resource(Sim {
                world,
                inputs: vec![Input::default(); n],
                call: String::new(),
                pass_style: vec![street_sim::PassStyle::Normal; n],
            })
            .insert_resource(control)
            .insert_resource(TickEvents::default())
            .insert_resource(Stats::new(n))
            .insert_resource(PlayerNames(vec!["P".into(); n]))
            .insert_resource(TeamNames(
                ["H".into(), "A".into()],
                ["HC".into(), "AC".into()],
            ))
            .add_systems(Update, net_step);

        // net_step advances prediction to tick 2 (scoring the predicted basket on tick 1)
        // while only tick 0 is confirmed (emitting confirmed NoTurbo -> note_events runs).
        app.update();
        assert_eq!(
            app.world().resource::<Sim>().world.stats.players[0][street_sim::stats::POINTS],
            2,
            "predicted sim.world holds the unconfirmed basket"
        );
        assert_eq!(
            app.world().resource::<Stats>().points[0],
            0,
            "box-score Stats must not include a predicted-only basket"
        );

        // Once tick 1 is confirmed, the next net_step reflects the confirmed basket in Stats.
        send_msg(
            &mut server_ep,
            client_addr,
            &street_net::Message::Frames {
                first: 1,
                frames: vec![f1],
                ack: 2,
                heard: 1,
                lead: i16::MAX,
            },
            &mut xfer,
        );
        net.set_time(Duration::from_millis(30));
        app.world_mut()
            .resource_mut::<Online>()
            .client
            .as_mut()
            .unwrap()
            .update(Duration::from_millis(30));
        app.update();
        assert_eq!(app.world().resource::<Stats>().points[0], 2);
    }
}
