//! The shared sandbox. One thread moves the world on, and one for each player
//! takes their requests and sends them what changed in their view.

use std::collections::HashMap;
use std::env;
use std::io::{ErrorKind, Result};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sand_core::map::shared;
use sand_core::protocol::{Request, encode_chunk, in_view, push_chunk};
use sand_core::world::World;
use tungstenite::handshake::server::{ErrorResponse, Request as Upgrade, Response};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message, WebSocket};

const PORT: u16 = 8081;
const PLAYERS: usize = 16;
const TICK: Duration = Duration::from_micros(16_667);
const SEND_EVERY: Duration = Duration::from_millis(50);
/// Pours allowed a second, a little over one a tick.
const PAINTS: u32 = 90;
/// A page says where it looks at least this often, or is gone.
const SILENCE: Duration = Duration::from_secs(30);

type Shared = Arc<Mutex<World>>;

fn main() -> Result<()> {
    // For the container's healthcheck.
    if env::args().nth(1).is_some_and(|arg| arg == "check") {
        return TcpStream::connect(("127.0.0.1", PORT)).map(drop);
    }
    let listener = TcpListener::bind(("0.0.0.0", PORT))?;
    serve(&listener, env::var("SAND_ORIGIN").ok().as_deref());
    Ok(())
}

fn serve(listener: &TcpListener, origin: Option<&str>) {
    let world: Shared = Arc::new(Mutex::new(shared()));
    simulate(Arc::clone(&world));
    let players = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming().flatten() {
        if players.fetch_add(1, Ordering::SeqCst) >= PLAYERS {
            players.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let (world, players, origin) = (
            Arc::clone(&world),
            Arc::clone(&players),
            origin.map(String::from),
        );
        thread::spawn(move || {
            // A player leaving, or sending nonsense, only ends their thread.
            let _ = play(stream, &world, origin.as_deref());
            players.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

fn lock(world: &Shared) -> MutexGuard<'_, World> {
    world.lock().unwrap_or_else(PoisonError::into_inner)
}

fn simulate(world: Shared) {
    thread::spawn(move || {
        let mut next = Instant::now();
        loop {
            lock(&world).step();
            next += TICK;
            if let Some(wait) = next.checked_duration_since(Instant::now()) {
                thread::sleep(wait);
            } else {
                // Too slow: run slower rather than fall further behind.
                next = Instant::now();
                thread::yield_now();
            }
        }
    });
}

fn accept(stream: TcpStream, origin: Option<&str>) -> Option<WebSocket<TcpStream>> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .ok()?;
    let check = |request: &Upgrade, response: Response| {
        let from = request
            .headers()
            .get("origin")
            .and_then(|v| v.to_str().ok());
        if origin.is_none_or(|allowed| from == Some(allowed)) {
            Ok(response)
        } else {
            let mut refusal = ErrorResponse::new(None);
            *refusal.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
            Err(refusal)
        }
    };
    // Requests are a few bytes.
    let config = WebSocketConfig::default()
        .max_message_size(Some(16))
        .max_frame_size(Some(16));
    let socket = tungstenite::accept_hdr_with_config(stream, check, Some(config)).ok()?;
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(10)))
        .ok()?;
    Some(socket)
}

fn play(stream: TcpStream, world: &Shared, origin: Option<&str>) -> tungstenite::Result<()> {
    let Some(mut socket) = accept(stream, origin) else {
        return Ok(());
    };
    let mut view = None;
    // What this player last got of each chunk in view.
    let mut sent: HashMap<(u16, u16), Vec<u8>> = HashMap::new();
    let (mut heard, mut sent_at) = (Instant::now(), Instant::now());
    let (mut second, mut paints) = (Instant::now(), 0);

    while heard.elapsed() < SILENCE {
        match socket.read() {
            Ok(Message::Binary(bytes)) => {
                heard = Instant::now();
                match Request::decode(&bytes) {
                    Some(Request::Look {
                        x,
                        y,
                        width,
                        height,
                    }) => {
                        let chunks = in_view(x, y, (width, height));
                        sent.retain(|at, _| chunks.contains(at));
                        view = Some(chunks);
                    }
                    Some(Request::Paint {
                        x,
                        y,
                        radius,
                        material,
                    }) => {
                        if second.elapsed() >= Duration::from_secs(1) {
                            (second, paints) = (Instant::now(), 0);
                        }
                        if paints < PAINTS {
                            paints += 1;
                            lock(world).paint(x.into(), y.into(), radius.into(), material);
                        }
                    }
                    None => return Ok(()),
                }
            }
            Ok(Message::Close(_)) => return Ok(()),
            // Pings are answered by the library.
            Ok(_) => {}
            Err(Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(error) => return Err(error),
        }

        if let Some(chunks) = &view
            && sent_at.elapsed() >= SEND_EVERY
        {
            sent_at = Instant::now();
            let now: Vec<_> = {
                let world = lock(world);
                chunks
                    .iter()
                    .map(|&(column, row)| ((column, row), encode_chunk(&world, column, row)))
                    .collect()
            };
            let mut message = Vec::new();
            for (at, runs) in now {
                if sent.get(&at) != Some(&runs) {
                    push_chunk(&mut message, at.0, at.1, &runs);
                    sent.insert(at, runs);
                }
            }
            if !message.is_empty() {
                socket.send(Message::binary(message))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};
    use std::thread;
    use std::time::{Duration, Instant};

    use sand_core::protocol::{Request, decode_chunks};
    use sand_core::world::Material;
    use tungstenite::client::IntoClientRequest;
    use tungstenite::{Message, WebSocket};

    use super::serve;

    fn start(origin: Option<&str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let origin = origin.map(String::from);
        thread::spawn(move || serve(&listener, origin.as_deref()));
        address
    }

    fn join(address: &str, origin: &str) -> Option<WebSocket<TcpStream>> {
        let mut request = format!("ws://{address}/").into_client_request().unwrap();
        request
            .headers_mut()
            .insert("origin", origin.parse().unwrap());
        let stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        tungstenite::client(request, stream)
            .ok()
            .map(|(socket, _)| socket)
    }

    fn send(socket: &mut WebSocket<TcpStream>, request: Request) {
        socket.send(Message::binary(request.encode())).unwrap();
    }

    #[test]
    fn players_see_what_each_other_pours() {
        let address = start(None);
        let mut one = join(&address, "a").unwrap();
        let mut two = join(&address, "b").unwrap();
        send(
            &mut two,
            Request::Look {
                x: 0,
                y: 0,
                width: 480,
                height: 480,
            },
        );
        send(
            &mut one,
            Request::Paint {
                x: 16,
                y: 16,
                radius: 3,
                material: Material::Wall,
            },
        );
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(5), "no wall seen");
            let message = two.read().unwrap().into_data();
            let seen = decode_chunks(&message).iter().any(|update| {
                (update.column, update.row) == (0, 0)
                    && update.cells.iter().any(|c| c[0] == Material::Wall as u8)
            });
            if seen {
                break;
            }
        }
    }

    #[test]
    fn only_the_page_may_connect() {
        let address = start(Some("https://example.com"));
        assert!(join(&address, "https://example.com").is_some());
        assert!(join(&address, "https://elsewhere.example").is_none());
    }
}
