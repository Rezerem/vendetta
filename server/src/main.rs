//! usage: server [PORT] [DIST] [ADDRESS]
//!
//! Listens on ADDRESS:PORT (127.0.0.1:8766 by default; 0.0.0.0: open to the network) for `/ws`; with DIST, also serves the built
//! page from that folder, so that one process is enough to play locally. In production a web
//! server serves the page and forwards `/ws` here.

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().map_or(8766, |p| p.parse().expect("PORT"));
    let dist = args.next().map(std::path::PathBuf::from);
    let address: std::net::IpAddr = args.next().map_or([127, 0, 0, 1].into(), |a| a.parse().expect("ADDRESS"));
    let listener = tokio::net::TcpListener::bind((address, port)).await.expect("bind");
    println!("listening on http://{}/", std::net::SocketAddr::new(address, port));
    server::serve(listener, dist).await.expect("serve");
}
