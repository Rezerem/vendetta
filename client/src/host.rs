//! The server of network games (see the `server` crate), in the game itself: it runs from the
//! first game created until the player stops it or closes the program.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::Mutex;
use tokio::runtime::Runtime;

/// Where the others look for it if they give no port (another one is taken if it is not free).
pub const PORT: u16 = 8766;

/// The server, all of whose connections end with its runtime, and its port.
static SERVER: Mutex<Option<(Runtime, u16)>> = Mutex::new(None);

/// Its port, if it runs.
pub fn port() -> Option<u16> {
    SERVER.lock().unwrap().as_ref().map(|s| s.1)
}

/// Starts it, open to the network, unless it runs already; its port.
pub fn start() -> std::io::Result<u16> {
    let mut server = SERVER.lock().unwrap();
    if let Some((_, port)) = &*server {
        return Ok(*port);
    }
    // (`VENDETTA_HOST`: another address than all of this computer's, for the tests)
    let ip = std::env::var("VENDETTA_HOST").ok().and_then(|a| a.parse().ok()).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let listener = TcpListener::bind((ip, PORT)).or_else(|_| TcpListener::bind((ip, 0)))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    let listener = {
        let _in = runtime.enter();
        tokio::net::TcpListener::from_std(listener)?
    };
    runtime.spawn(async move {
        if let Err(e) = server::serve(listener, None).await {
            eprintln!("server: {e}");
        }
    });
    *server = Some((runtime, port));
    Ok(port)
}

pub fn stop() {
    if let Some((runtime, _)) = SERVER.lock().unwrap().take() {
        runtime.shutdown_background();
    }
}

/// This computer's address on its network: the one it would go out by (nothing is sent).
pub fn address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(SocketAddr::from(([192, 0, 2, 1], 9))).ok()?;
    socket.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
}

/// An address as the player types it (`192.168.1.5`, `example.org:9000`), with its port.
pub fn with_port(text: &str) -> String {
    let text = text.trim();
    let text = text.split_once("://").map_or(text, |t| t.1).trim_end_matches('/');
    match text.parse::<IpAddr>() {
        Ok(ip) => SocketAddr::new(ip, PORT).to_string(),
        Err(_) if text.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) => text.to_owned(),
        Err(_) => format!("{text}:{PORT}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link;
    use std::time::{Duration, Instant};

    #[test]
    fn addresses_get_a_port() {
        assert_eq!(with_port(" 192.168.1.5 "), "192.168.1.5:8766");
        assert_eq!(with_port("192.168.1.5:9000"), "192.168.1.5:9000");
        assert_eq!(with_port("http://example.org/"), "example.org:8766");
        assert_eq!(with_port("fe80::1"), "[fe80::1]:8766");
    }

    fn wait<T>(mut f: impl FnMut() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(v) = f() {
                return v;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "nothing came");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The whole life of a connection: the lobby, the server gone, and nobody there.
    #[test]
    fn a_game_through_the_link() {
        // SAFETY: no other test reads the environment.
        unsafe { std::env::set_var("VENDETTA_HOST", "127.0.0.1") };
        let port = start().unwrap();
        assert_eq!(start().unwrap(), port);
        let address = format!("127.0.0.1:{port}");
        link::connect(&address, r#"{"t":"create","name":"Zoé","version":"1"}"#.into());
        let lobby: serde_json::Value = serde_json::from_str(&wait(link::receive)).unwrap();
        assert_eq!((&lobby["t"], &lobby["players"][0]["name"]), (&"lobby".into(), &"Zoé".into()));
        link::send(r#"{"t":"start"}"#.into());
        assert!(wait(link::receive).contains(r#""t":"start""#));
        // in a game, a lost connection is made again
        link::keep(format!(r#"{{"t":"rejoin","room":{},"token":{},"version":"1"}}"#, lobby["room"], lobby["token"]));
        stop();
        assert_eq!(wait(link::receive), r#"{"t":"closed"}"#);
        assert_eq!(link::failure(), None);
        // out of one, it is told
        link::connect(&address, r#"{"t":"create","name":"Zoé"}"#.into());
        assert_eq!(wait(link::failure), link::Failure::NoAnswer);
    }
}
