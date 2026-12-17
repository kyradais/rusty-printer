//! The finding of the server on the network.
//!
//! The client sends one datagram of UDP to the port of the discovery, and the server answers
//! with who it is (BLUEPRINT §5.8).
//!
//! The answer is open to everybody on the network, so it says the identity of the server, its
//! name and the port of its API, and nothing else. It never says anything about the
//! printers, the profiles, the clients, the jobs or the PIN.

use std::net::UdpSocket;

use serde::{Deserialize, Serialize};

/// The port of the discovery of the servers.
pub const DISCOVERY_PORT: u16 = 47632;

/// The text that goes into the datagram of the discovery.
pub const DISCOVER_TEXT: &str = "RUSTY-DISCOVER";

/// What the server answers when it is found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovered {
    /// The identity of the server. It never changes.
    pub server_id: String,
    /// The name the admin gave to the server.
    pub name: String,
    /// The port of the API of the server.
    pub api_port: u16,
}

/// The listener of the discovery.
///
/// It listens on the port of the discovery and answers every datagram that says the text of
/// the discovery. The answer goes back to the address the datagram came from, and not to the
/// broadcast address, because the client that asked is the one that needs the answer.
pub struct Discovery {
    /// The socket that listens.
    socket: UdpSocket,
    /// The identity of the server.
    server_id: String,
    /// The name of the server.
    name: String,
    /// The port of the API of the server.
    api_port: u16,
}

impl Discovery {
    /// Make the listener on a port.
    pub fn bind(
        port: u16,
        server_id: impl Into<String>,
        name: impl Into<String>,
        api_port: u16,
    ) -> std::io::Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", port))?;
        socket.set_broadcast(true)?;
        Ok(Self {
            socket,
            server_id: server_id.into(),
            name: name.into(),
            api_port,
        })
    }

    /// The port the listener is on.
    pub fn port(&self) -> u16 {
        self.socket.local_addr().map(|a| a.port()).unwrap_or(0)
    }

    /// Answer one datagram.
    ///
    /// A datagram that is not the text of the discovery is ignored, so nothing on the network
    /// can make the server answer.
    pub fn answer_one(&self) -> std::io::Result<bool> {
        let mut buffer = [0u8; 512];
        let (count, from) = self.socket.recv_from(&mut buffer)?;
        if String::from_utf8_lossy(&buffer[..count]).trim() != DISCOVER_TEXT {
            return Ok(false);
        }
        let answer = Discovered {
            server_id: self.server_id.clone(),
            name: self.name.clone(),
            api_port: self.api_port,
        };
        let text = serde_json::to_string(&answer).map_err(std::io::Error::other)?;
        self.socket.send_to(text.as_bytes(), from)?;
        Ok(true)
    }

    /// Answer the datagrams until the end of the world.
    pub fn run(self) {
        loop {
            if let Err(e) = self.answer_one() {
                // A datagram that cannot be read is not a reason to stop the server.
                if e.kind() == std::io::ErrorKind::WouldBlock {
                    continue;
                }
                eprintln!("the discovery fails: {e}");
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }
}

/// Start the listener of the discovery in a thread of its own.
pub fn spawn(
    port: u16,
    server_id: impl Into<String>,
    name: impl Into<String>,
    api_port: u16,
) -> Option<std::thread::JoinHandle<()>> {
    let listener = match Discovery::bind(port, server_id, name, api_port) {
        Ok(listener) => listener,
        Err(e) => {
            // The discovery is a comfort and not a need: a server whose discovery port is
            // taken still serves the clients that know its address.
            eprintln!("the discovery cannot listen on the port {port}: {e}");
            return None;
        }
    };
    Some(std::thread::spawn(move || listener.run()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_the_server_carries_nothing_that_is_secret() {
        let answer = Discovered {
            server_id: "abc".into(),
            name: "the server".into(),
            api_port: 47631,
        };
        let text = serde_json::to_string(&answer).expect("the answer serialises");
        for word in ["token", "pin", "printer", "job", "client", "profile"] {
            assert!(
                !text.to_lowercase().contains(word),
                "the answer should not talk about the {word}: {text}"
            );
        }
    }

    #[test]
    fn the_text_of_the_discovery_is_the_one_of_the_blueprint() {
        assert_eq!(DISCOVER_TEXT, "RUSTY-DISCOVER");
        assert_eq!(DISCOVERY_PORT, 47632);
    }

    #[test]
    fn the_listener_answers_the_text_of_the_discovery() {
        let listener = Discovery::bind(0, "abc", "the server", 47631).expect("the listener binds");
        let port = listener.port();

        let client = UdpSocket::bind("127.0.0.1:0").expect("the client binds");
        client
            .send_to(DISCOVER_TEXT.as_bytes(), ("127.0.0.1", port))
            .expect("the datagram goes out");

        assert!(
            listener.answer_one().expect("the datagram is read"),
            "the server answers"
        );

        let mut buffer = [0u8; 512];
        let (count, _) = client
            .recv_from(&mut buffer)
            .expect("the answer comes back");
        let text = String::from_utf8_lossy(&buffer[..count]).to_string();
        let answer: Discovered = serde_json::from_str(&text).expect("the answer is JSON");
        assert_eq!(answer.server_id, "abc");
        assert_eq!(answer.name, "the server");
        assert_eq!(answer.api_port, 47631);
    }

    #[test]
    fn a_datagram_that_is_not_the_text_of_the_discovery_is_ignored() {
        let listener = Discovery::bind(0, "abc", "the server", 47631).expect("the listener binds");
        let port = listener.port();

        let client = UdpSocket::bind("127.0.0.1:0").expect("the client binds");
        client
            .send_to(b"something else", ("127.0.0.1", port))
            .expect("the datagram goes out");

        assert!(
            !listener.answer_one().expect("the datagram is read"),
            "the server does not answer a datagram that is not the discovery"
        );
    }
}
