//! The finding of the servers on the network.
//!
//! The client sends one datagram of UDP to the port of the discovery, and every server that
//! hears it answers with who it is (BLUEPRINT §5.8).
//!
//! The datagram goes to the broadcast address of every network of the machine, because the
//! client does not know in which network the server is. The answer says the identity of the
//! server, its name and the port of its API, and nothing else: a server that is found by
//! anybody on the network must not say anything about its printers, its clients or its jobs.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The port of the discovery of the servers.
pub const DISCOVERY_PORT: u16 = 47632;

/// The text that goes into the datagram of the discovery.
pub const DISCOVER_TEXT: &str = "RUSTY-DISCOVER";

/// How long the client waits for the answers of the servers.
const WAIT: Duration = Duration::from_millis(1200);

/// What a server says when it is found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovered {
    /// The identity of the server. It never changes.
    pub server_id: String,
    /// The name the admin gave to the server.
    pub name: String,
    /// The port of the API of the server.
    pub api_port: u16,
    /// The address the answer came from.
    #[serde(default)]
    pub address: String,
}

impl Discovered {
    /// Whether the answer holds nothing that should not be in the open.
    ///
    /// The answer of the discovery goes over the network of everybody, so it must not carry
    /// the identity of the clients, the printers, the jobs or the token.
    pub fn is_clean(&self) -> bool {
        let text = format!(
            "{} {} {} {}",
            self.server_id, self.name, self.api_port, self.address
        )
        .to_lowercase();
        [
            "token", "pin", "printer", "job", "client", "queue", "profile",
        ]
        .iter()
        .all(|word| !text.contains(word))
    }
}

/// Find the servers on the network, on the default port.
pub fn discover() -> std::io::Result<Vec<Discovered>> {
    discover_on(DISCOVERY_PORT)
}

/// Find the servers on the network, and also on the addresses that are given.
///
/// The global broadcast address `255.255.255.255` is refused by a lot of the routers and of
/// the firewalls. The broadcast address of the network of the machine itself, like
/// `192.168.1.255`, goes through much more often, so it can be given by hand.
///
/// An address that is given by hand is also a place where the datagram goes to directly,
/// and not as a broadcast. The server answers the datagram to the machine that sent it, so
/// one server that is known by its address can be found even when the two machines are not
/// in the same network.
pub fn discover_with(port: u16, extra: &[std::net::Ipv4Addr]) -> std::io::Result<Vec<Discovered>> {
    let mut targets = broadcast_addresses(port);
    for address in extra {
        targets.push(SocketAddr::new(IpAddr::V4(*address), port));
    }
    discover_to(targets)
}

/// Find the servers on the network, on a port that is given.
///
/// The datagram goes to the broadcast address of every network that the machine is in, and
/// to the loopback for the server that runs on the same machine. The answers of the servers
/// come back, and the same server that answers twice is kept once.
pub fn discover_on(port: u16) -> std::io::Result<Vec<Discovered>> {
    discover_to(broadcast_addresses(port))
}

/// Find the servers on the network, with the addresses that the datagram goes to.
fn discover_to(targets: Vec<SocketAddr>) -> std::io::Result<Vec<Discovered>> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_read_timeout(Some(WAIT))?;
    socket.set_broadcast(true)?;

    for target in targets {
        // A network that is not there gives an error, and that is not a reason to stop.
        let _ = socket.send_to(DISCOVER_TEXT.as_bytes(), target);
    }

    let mut found: Vec<Discovered> = Vec::new();
    let mut buffer = [0u8; 2048];
    while let Ok((count, from)) = socket.recv_from(&mut buffer) {
        let text = String::from_utf8_lossy(&buffer[..count]).to_string();
        let Ok(mut entry) = serde_json::from_str::<Discovered>(&text) else {
            continue;
        };
        if entry.address.is_empty() {
            entry.address = from.ip().to_string();
        }
        if found.iter().all(|other| other.server_id != entry.server_id) {
            found.push(entry);
        }
    }

    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// The addresses the datagram of the discovery goes to.
///
/// The broadcast address of every network of the machine, and the loopback for the server
/// that runs on the same machine.
fn broadcast_addresses(port: u16) -> Vec<SocketAddr> {
    vec![
        SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), port),
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_the_discovery_is_the_one_of_the_blueprint() {
        assert_eq!(DISCOVER_TEXT, "RUSTY-DISCOVER");
        assert_eq!(DISCOVERY_PORT, 47632);
    }

    #[test]
    fn the_answer_of_the_server_carries_the_identity_the_name_and_the_port() {
        let text = r#"{"server_id":"abc","name":"Kasir Server","api_port":47631}"#;
        let entry: Discovered = serde_json::from_str(text).expect("the answer is read");
        assert_eq!(entry.server_id, "abc");
        assert_eq!(entry.name, "Kasir Server");
        assert_eq!(entry.api_port, 47631);
    }

    #[test]
    fn the_answer_of_the_discovery_holds_nothing_that_is_secret() {
        let entry = Discovered {
            server_id: "abc".into(),
            name: "the server".into(),
            api_port: 47631,
            address: "192.168.1.10".into(),
        };
        assert!(entry.is_clean(), "the answer holds nothing secret");
    }

    #[test]
    fn an_answer_that_talks_about_the_printers_is_not_clean() {
        let entry = Discovered {
            server_id: "abc".into(),
            name: "the printer of the office".into(),
            api_port: 47631,
            address: String::new(),
        };
        assert!(!entry.is_clean());
    }

    #[test]
    fn the_addresses_of_the_discovery_are_the_broadcast_and_the_loopback() {
        let targets = broadcast_addresses(DISCOVERY_PORT);
        assert!(targets
            .iter()
            .any(|t| t.ip() == IpAddr::V4(Ipv4Addr::BROADCAST)));
        assert!(targets
            .iter()
            .any(|t| t.ip() == IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(targets.iter().all(|t| t.port() == DISCOVERY_PORT));
    }
}
