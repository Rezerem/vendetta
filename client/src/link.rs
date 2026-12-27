//! The connection to the server of a network game, natively (the page holds the browser's): in
//! a thread of its own, which the lobby (`menu::multi`), then the game (`net.rs`), talk to
//! through these functions. Once a game has started, a lost connection is made again by itself.

use futures_util::{SinkExt, StreamExt};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::Message;

/// How long a server has to answer.
const PATIENCE: Duration = Duration::from_secs(6);
/// Seconds between two tries to come back, at most.
const LONGEST: u64 = 15;

/// Why there is no connection anymore (before a game).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Failure {
    NoAnswer,
    Lost,
}

struct State {
    /// The number of the last connection asked for: the ones before are over.
    turn: u64,
    out: Option<UnboundedSender<String>>,
    inbox: VecDeque<String>,
    failure: Option<Failure>,
    /// In a game: what to say to take one's place back.
    back: Option<String>,
}

static STATE: Mutex<State> = Mutex::new(State { turn: 0, out: None, inbox: VecDeque::new(), failure: None, back: None });

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(&mut STATE.lock().unwrap())
}

/// Ends the connection there is.
pub fn close() -> u64 {
    state(|s| {
        *s = State { turn: s.turn + 1, out: None, inbox: VecDeque::new(), failure: None, back: None };
        s.turn
    })
}

/// Connects to a server (`host:port`), and says `first`.
pub fn connect(address: &str, first: String) {
    let turn = close();
    let url = format!("ws://{address}/ws");
    std::thread::spawn(move || match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime.block_on(stay(turn, &url, first)),
        Err(_) => state(|s| {
            if s.turn == turn {
                s.failure = Some(Failure::NoAnswer);
            }
        }),
    });
}

pub fn send(text: String) {
    state(|s| {
        if let Some(out) = &s.out {
            let _ = out.send(text);
        }
    });
}

/// The next message from the server.
pub fn receive() -> Option<String> {
    state(|s| s.inbox.pop_front())
}

/// Whether the connection failed, since last asked.
pub fn failure() -> Option<Failure> {
    state(|s| s.failure.take())
}

/// The game starts: from now on a lost connection is made again, saying `back`.
pub fn keep(back: String) {
    state(|s| s.back = Some(back));
}

/// Connects, and again as long as a game needs it.
async fn stay(turn: u64, url: &str, mut say: String) {
    let mut wait = 1;
    loop {
        let heard = talk(turn, url, say).await;
        let back = state(|s| {
            if s.turn != turn {
                return None;
            }
            s.out = None;
            if s.back.is_some() {
                if heard {
                    s.inbox.push_back(r#"{"t":"closed"}"#.to_owned());
                }
            } else {
                s.failure = Some(if heard { Failure::Lost } else { Failure::NoAnswer });
            }
            s.back.clone()
        });
        let Some(back) = back else { return };
        say = back;
        wait = if heard { 1 } else { (wait * 2).min(LONGEST) };
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

/// One connection, until it ends; whether the server said anything.
async fn talk(turn: u64, url: &str, first: String) -> bool {
    // (orders are small messages that must leave at once)
    let connected = tokio::time::timeout(PATIENCE, tokio_tungstenite::connect_async_with_config(url, None, true)).await;
    let Ok(Ok((mut socket, _))) = connected else { return false };
    let (out, mut orders) = unbounded_channel();
    let ours = state(|s| {
        if s.turn == turn {
            s.out = Some(out);
        }
        s.turn == turn
    });
    if !ours || socket.send(Message::Text(first.into())).await.is_err() {
        return false;
    }
    let mut heard = false;
    loop {
        tokio::select! {
            order = orders.recv() => {
                // (none: another connection took over)
                let Some(text) = order else {
                    let _ = socket.close(None).await;
                    return heard;
                };
                if socket.send(Message::Text(text.into())).await.is_err() {
                    return heard;
                }
            }
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    heard = true;
                    state(|s| {
                        if s.turn == turn {
                            s.inbox.push_back(text.as_str().to_owned());
                        }
                    });
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return heard,
                Some(Ok(_)) => {}
            }
        }
    }
}
