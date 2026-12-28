//! Local addresses and ports for the fakes. Each test file loads this file as
//! the module `local` at its root, also the test files of `denon-marantz`, so
//! that all fakes of one test binary share [`LEFT_PORTS`].

#![allow(dead_code, reason = "each test file uses a part of this")]
#![allow(clippy::unwrap_used, reason = "test code")]

use std::net::SocketAddr;
use std::sync::Mutex;

use tokio::net::{TcpListener, TcpSocket};

/// The address that the fakes listen on.
pub(crate) const LOOPBACK: &str = "127.0.0.1:0";

/// The IPv6 address that the fakes can listen on.
pub(crate) const LOOPBACK_V6: &str = "[::1]:0";

/// A local port that refuses connections. Test servers bind port 0 and get a
/// port from the ephemeral range, so no test can take this port.
pub(crate) const CLOSED_PORT: u16 = 1;

/// The ports that must stay closed, see [`port_left`] and [`refused_port`].
/// Their tests expect that such a port refuses each connect. Tests of one
/// binary run at the same time, so [`free_socket`] does not give one of them
/// to a fake of another test.
static LEFT_PORTS: Mutex<Vec<u16>> = Mutex::new(Vec::new());

/// `port` must stay closed: no fake gets it as a free port after this. Call
/// it before the listener of the port is dropped.
pub(crate) fn port_left(port: u16) {
    LEFT_PORTS.lock().unwrap().push(port);
}

/// If `port` is in [`LEFT_PORTS`].
pub(crate) fn must_stay_closed(port: u16) -> bool {
    LEFT_PORTS.lock().unwrap().contains(&port)
}

/// A socket that is bound to the address `bind` and does not listen. With
/// port 0, the port is a free one that is not in [`LEFT_PORTS`]. With another
/// port, the list is not checked: a test can open its own port again.
pub(crate) fn free_socket(bind: &str) -> TcpSocket {
    let address: SocketAddr = bind.parse().unwrap();
    loop {
        let socket = if address.is_ipv4() {
            TcpSocket::new_v4()
        } else {
            TcpSocket::new_v6()
        }
        .unwrap();
        // A port that the test names can have connections that are still
        // closing, see `reuse_address`.
        if address.port() != 0 {
            reuse_address(&socket);
        }
        socket.bind(address).unwrap();
        let port = socket.local_addr().unwrap().port();
        // A port of `LEFT_PORTS` is bound only until this check, and it does
        // not listen: its test expects that no connect succeeds.
        if address.port() != 0 || !must_stay_closed(port) {
            return socket;
        }
    }
}

/// As `TcpListener::bind` does on Unix: a later listener can bind the port
/// while connections of this one are still closing. On Windows, a socket with
/// this option can bind a port that is in use, so it is not set there.
pub(crate) fn reuse_address(socket: &TcpSocket) {
    #[cfg(not(windows))]
    socket.set_reuseaddr(true).unwrap();
    #[cfg(windows)]
    let _ = socket;
}

/// A listener on the address `bind`, see [`free_socket`].
#[allow(
    clippy::unused_async,
    reason = "the fakes call it like `TcpListener::bind`"
)]
pub(crate) async fn listener(bind: &str) -> TcpListener {
    let socket = free_socket(bind);
    reuse_address(&socket);
    socket.listen(1024).unwrap()
}

/// A free loopback port that refuses each connect: nothing is bound to it,
/// and no fake gets it as a free port, see [`LEFT_PORTS`]. The test can
/// start a fake on it later.
pub(crate) fn refused_port() -> u16 {
    let socket = free_socket(LOOPBACK);
    let port = socket.local_addr().unwrap().port();
    port_left(port);
    drop(socket);
    port
}
