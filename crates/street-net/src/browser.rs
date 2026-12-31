//! Refresh the named matches on a server without occupying a seat.
use crate::{
    Message, Transport,
    protocol::{MatchInfo, Reassembly},
};
use std::{net::SocketAddr, time::Duration};

const MAX_PACKETS_PER_UPDATE: usize = 64;

pub struct Browser {
    transport: Box<dyn Transport>,
    server: SocketAddr,
    sent: Option<Duration>,
    id: u32,
    answered_current: bool,
    parts: Reassembly,
    matches: Vec<MatchInfo>,
    heard: bool,
}
impl Browser {
    pub fn new(transport: Box<dyn Transport>, server: SocketAddr) -> Self {
        Self {
            transport,
            server,
            sent: None,
            id: 0,
            answered_current: false,
            parts: Reassembly::default(),
            matches: Vec::new(),
            heard: false,
        }
    }
    pub fn update(&mut self, now: Duration) {
        if self
            .sent
            .is_none_or(|t| now.saturating_sub(t) >= Duration::from_secs(1))
        {
            if self.sent.is_none() || self.answered_current {
                self.id = self.id.wrapping_add(1);
                self.answered_current = false;
            }
            self.transport
                .send(self.server, &Message::List { id: self.id }.encode());
            self.sent = Some(now);
        }
        for _ in 0..MAX_PACKETS_PER_UPDATE {
            let Some((from, data)) = self.transport.recv() else {
                break;
            };
            if from != self.server {
                continue;
            }
            let Ok(mut message) = Message::decode(&data) else {
                continue;
            };
            if let Message::Part {
                id,
                index,
                count,
                bytes,
            } = message
            {
                let Some(whole) = self.parts.add_for(from, true, now, id, index, count, bytes)
                else {
                    continue;
                };
                let Ok(m) = Message::decode(&whole) else {
                    continue;
                };
                message = m;
            }
            if let Message::Matches { id, matches } = message
                && id == self.id
            {
                self.matches = matches;
                self.heard = true;
                self.answered_current = true;
            }
        }
    }
    pub fn matches(&self) -> &[MatchInfo] {
        &self.matches
    }
    pub fn answered(&self) -> bool {
        self.heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    struct FakeTransport {
        sent: Arc<Mutex<Vec<Vec<u8>>>>,
        incoming: VecDeque<(SocketAddr, Vec<u8>)>,
    }

    impl Transport for FakeTransport {
        fn send(&mut self, _to: SocketAddr, bytes: &[u8]) {
            self.sent.lock().unwrap().push(bytes.to_vec());
        }

        fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
            self.incoming.pop_front()
        }
    }

    #[test]
    fn preserves_id_on_retry_and_caps_packets_per_update() {
        let server: SocketAddr = "127.0.0.1:7375".parse().unwrap();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let mut incoming = VecDeque::new();
        for _ in 0..130 {
            incoming.push_back((server, b"bad".to_vec()));
        }
        incoming.push_back((
            server,
            Message::Matches {
                id: 1,
                matches: vec![MatchInfo {
                    name: "late".into(),
                    court: "court".into(),
                    players: 2,
                    started: false,
                    finished: false,
                }],
            }
            .encode(),
        ));
        let mut browser = Browser::new(
            Box::new(FakeTransport {
                sent: Arc::clone(&sent),
                incoming,
            }),
            server,
        );
        browser.update(Duration::from_secs(0));
        // Retry before any answer preserves id 1, and reads at most 64 packets.
        browser.update(Duration::from_secs(1));
        assert!(!browser.answered());
        {
            let sent = sent.lock().unwrap();
            assert_eq!(sent.len(), 2);
            assert_eq!(Message::decode(&sent[0]).unwrap(), Message::List { id: 1 });
            assert_eq!(Message::decode(&sent[1]).unwrap(), Message::List { id: 1 });
        }
        // Remaining 2 noise packets plus the late id=1 reply arrive on update 2.
        browser.update(Duration::from_secs(2));
        assert!(browser.answered());
        assert_eq!(browser.matches()[0].name, "late");
        // After receiving id=1, the next poll advances to id=2.
        browser.update(Duration::from_secs(3));
        let sent = sent.lock().unwrap();
        assert_eq!(
            Message::decode(sent.last().unwrap()).unwrap(),
            Message::List { id: 2 }
        );
    }
}
