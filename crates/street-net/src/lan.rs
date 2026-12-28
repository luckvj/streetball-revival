//! Finding matches on the same network without typing anything: a hosting
//! game broadcasts a small beacon once a second on [`LAN_PORT`], and the
//! Online page lists the beacons it hears.

use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    time::Duration,
};

/// The UDP port beacons go to (the match server's port plus one).
pub const LAN_PORT: u16 = crate::DEFAULT_PORT + 1;

const BEACON_MAGIC: &[u8; 6] = b"NBS2LB";
const MAX_TEXT: usize = 32;
const MAX_PACKETS_PER_UPDATE: usize = 64;
const MAX_HEARD: usize = 64;
const MAX_HEARD_PER_IP: usize = 4;

/// What a beacon says about a hosted match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beacon {
    /// The protocol version the host speaks ([`crate::VERSION`]).
    pub version: u8,
    /// The match server's port on the beacon's sender.
    pub port: u16,
    /// People seated, and how many seats the host opened (2 or 6).
    pub people: u8,
    pub capacity: u8,
    /// The match has started (late joiners still get a free seat).
    pub started: bool,
    /// Who is hosting, and the match's name on the server.
    pub host: String,
    pub match_name: String,
    /// The host's join code, when it has one (empty if not): a joiner who
    /// typed it joins over the network instead.
    pub code: String,
}

impl Beacon {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = BEACON_MAGIC.to_vec();
        out.push(self.version);
        out.extend(self.port.to_le_bytes());
        out.extend([self.people, self.capacity, u8::from(self.started)]);
        for s in [&self.host, &self.match_name, &self.code] {
            let end = s
                .char_indices()
                .take_while(|&(i, c)| i + c.len_utf8() <= MAX_TEXT)
                .last()
                .map_or(0, |(i, c)| i + c.len_utf8());
            let bytes = &s.as_bytes()[..end];
            out.push(bytes.len() as u8);
            out.extend(bytes);
        }
        out
    }

    pub fn decode(data: &[u8]) -> Option<Self> {
        let rest = data.strip_prefix(BEACON_MAGIC)?;
        let (&[version, p0, p1, people, capacity, started], rest) = rest.split_first_chunk()?;
        let port = u16::from_le_bytes([p0, p1]);
        if port == 0 || started > 1 || capacity == 0 || people > capacity {
            return None;
        }
        let mut rest = rest;
        let mut text = || -> Option<String> {
            let (&len, tail) = rest.split_first()?;
            let len = usize::from(len);
            if len > MAX_TEXT {
                return None;
            }
            let s = String::from_utf8_lossy(tail.get(..len)?).into_owned();
            rest = &tail[len..];
            Some(s)
        };
        let host = text()?;
        let match_name = text()?;
        let code = text()?;
        if !rest.is_empty() {
            return None;
        }
        Some(Self {
            version,
            port,
            people,
            capacity,
            started: started != 0,
            host,
            match_name,
            code,
        })
    }
}

/// Sends a hosting game's beacon.
pub struct Announcer {
    socket: UdpSocket,
    sent: Option<Duration>,
}

impl Announcer {
    pub fn new() -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.set_broadcast(true)?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, sent: None })
    }

    /// Broadcast `beacon` if a second has passed since the last.
    pub fn update(&mut self, now: Duration, beacon: &Beacon) {
        if self
            .sent
            .is_some_and(|t| now.saturating_sub(t) < Duration::from_secs(1))
        {
            return;
        }
        self.sent = Some(now);
        let to = SocketAddrV4::new(Ipv4Addr::BROADCAST, LAN_PORT);
        let _ = self.socket.send_to(&beacon.encode(), to);
    }
}

/// Listens for beacons and keeps the matches heard lately.
pub struct Finder {
    socket: UdpSocket,
    heard: HashMap<SocketAddr, (Beacon, Duration)>,
}

impl Finder {
    /// Listen on [`LAN_PORT`]. Fails when another game on this machine
    /// already listens there.
    pub fn new() -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, LAN_PORT))?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            heard: HashMap::new(),
        })
    }

    /// Read the beacons waiting; forget matches silent for three seconds.
    pub fn update(&mut self, now: Duration) {
        self.heard
            .retain(|_, (_, at)| now.saturating_sub(*at) < Duration::from_secs(3));
        let mut buf = [0u8; 256];
        let mut packets = 0usize;
        let mut resets = 0usize;
        while packets < MAX_PACKETS_PER_UPDATE && resets < MAX_PACKETS_PER_UPDATE {
            match self.socket.recv_from(&mut buf) {
                Ok((n, from)) => {
                    packets += 1;
                    if let Some(beacon) = Beacon::decode(&buf[..n]) {
                        let server = SocketAddr::new(from.ip(), beacon.port);
                        self.record(server, beacon, now);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {
                    resets += 1;
                    continue;
                }
                Err(_) => break,
            }
        }
    }

    fn record(&mut self, server: SocketAddr, beacon: Beacon, now: Duration) {
        if let Some(entry) = self.heard.get_mut(&server) {
            *entry = (beacon, now);
            return;
        }
        if self.heard.len() >= MAX_HEARD {
            return;
        }
        let per_ip = self
            .heard
            .keys()
            .filter(|addr| addr.ip() == server.ip())
            .count();
        if per_ip >= MAX_HEARD_PER_IP {
            return;
        }
        self.heard.insert(server, (beacon, now));
    }

    /// The matches heard, each with its server's address, by host name.
    pub fn matches(&self) -> Vec<(SocketAddr, Beacon)> {
        let mut out: Vec<(SocketAddr, Beacon)> = self
            .heard
            .iter()
            .map(|(addr, (beacon, _))| (*addr, beacon.clone()))
            .collect();
        out.sort_by(|a, b| a.1.host.cmp(&b.1.host).then(a.0.cmp(&b.0)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beacons_round_trip_and_reject_noise() {
        let beacon = Beacon {
            version: crate::VERSION,
            port: crate::DEFAULT_PORT,
            people: 1,
            capacity: 6,
            started: false,
            host: "Player".into(),
            match_name: "street".into(),
            code: "7QK3-M2X".into(),
        };
        assert_eq!(Beacon::decode(&beacon.encode()), Some(beacon.clone()));
        assert_eq!(Beacon::decode(b"hello"), None);
        let bytes = beacon.encode();
        assert_eq!(Beacon::decode(&bytes[..bytes.len() - 1]), None);
        // Long names are cut on UTF-8 char boundaries, not refused.
        let long = Beacon {
            host: "x".repeat(100),
            ..beacon.clone()
        };
        assert_eq!(Beacon::decode(&long.encode()).unwrap().host.len(), 32);
        let multibyte = Beacon {
            host: format!("{}é", "a".repeat(31)),
            ..beacon.clone()
        };
        assert_eq!(
            Beacon::decode(&multibyte.encode()).unwrap().host,
            "a".repeat(31)
        );

        let mut bad_port = beacon.clone();
        bad_port.port = 0;
        assert_eq!(Beacon::decode(&bad_port.encode()), None);

        let mut bad_started = beacon.encode();
        bad_started[BEACON_MAGIC.len() + 5] = 2;
        assert_eq!(Beacon::decode(&bad_started), None);

        let mut zero_cap = beacon.clone();
        zero_cap.people = 0;
        zero_cap.capacity = 0;
        assert_eq!(Beacon::decode(&zero_cap.encode()), None);

        let mut overfull = beacon.clone();
        overfull.people = 3;
        overfull.capacity = 2;
        assert_eq!(Beacon::decode(&overfull.encode()), None);

        let mut trailing = beacon.encode();
        trailing.push(0);
        assert_eq!(Beacon::decode(&trailing), None);

        // Text field longer than 32 bytes is rejected even when bytes exist.
        let mut long_text = BEACON_MAGIC.to_vec();
        long_text.extend([crate::VERSION, 1, 1, 1, 2, 0, 33]);
        long_text.extend(std::iter::repeat_n(b'a', 33));
        long_text.extend([0, 0]);
        assert_eq!(Beacon::decode(&long_text), None);
    }

    #[test]
    fn finder_caps_total_and_per_ip_entries() {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut finder = Finder {
            socket,
            heard: HashMap::new(),
        };
        let beacon = Beacon {
            version: crate::VERSION,
            port: crate::DEFAULT_PORT,
            people: 1,
            capacity: 2,
            started: false,
            host: "Host".into(),
            match_name: "m".into(),
            code: String::new(),
        };
        let now = Duration::from_secs(1);
        let same_ip = Ipv4Addr::new(10, 0, 0, 1);
        for port in 1..=10u16 {
            finder.record(SocketAddr::new(same_ip.into(), port), beacon.clone(), now);
        }
        assert_eq!(finder.heard.len(), MAX_HEARD_PER_IP);
        // Existing entry refreshes in place even at per-IP cap.
        let mut updated = beacon.clone();
        updated.people = 2;
        finder.record(SocketAddr::new(same_ip.into(), 1), updated, now);
        assert_eq!(
            finder.heard[&SocketAddr::new(same_ip.into(), 1)].0.people,
            2
        );

        for i in 2..=100u8 {
            let ip = Ipv4Addr::new(10, 0, 1, i);
            finder.record(SocketAddr::new(ip.into(), 7375), beacon.clone(), now);
        }
        assert_eq!(finder.heard.len(), MAX_HEARD);
    }
}
