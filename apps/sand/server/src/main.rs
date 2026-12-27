//! The shared sandbox. One thread moves the world on, and one for each player
//! takes their requests and sends them what changed in their view.

use std::collections::{HashMap, VecDeque};
use std::env;
use std::fs::{self, File};
use std::io::{ErrorKind, Result, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{process, thread};

use sand_core::map::shared;
use sand_core::protocol::{
    Pour, Request, hello, in_view, push_chunk, push_digest, push_pour, update,
};
use sand_core::save::{load, save};
use sand_core::world::{CHUNK, Material, World};
use tungstenite::handshake::server::{ErrorResponse, Request as Upgrade, Response};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message, WebSocket};

const PORT: u16 = 8081;
const PLAYERS: usize = 16;
const TICK: Duration = Duration::from_micros(16_667);
const SEND_EVERY: Duration = Duration::from_millis(50);
/// How often a player is told what each changed chunk should look like.
const CHECK_EVERY: Duration = Duration::from_millis(500);
/// The ticks' worth of pours kept for players who haven't been sent them.
const LOG_TICKS: u32 = 600;
/// How often, at most, to log that ticks are running over.
const REPORT_EVERY: Duration = Duration::from_secs(60);
/// Pours allowed a second, a little over one a tick.
const PAINTS: u32 = 90;
/// With more chunks than this awake, the simulation is near its tick's time, so
/// only erasing is allowed until things settle.
const BUSY: usize = 256;
/// How often the world is written to `SAND_WORLD`.
const SAVE_EVERY: Duration = Duration::from_secs(30);
/// A page says where it looks at least this often, or is gone.
const SILENCE: Duration = Duration::from_secs(30);

type Shared = Arc<Mutex<Game>>;

/// The world, the pours lately made in it for players to repeat, and each
/// chunk's digest, to share between players until it changes.
struct Game {
    world: World,
    pours: VecDeque<Pour>,
    /// How many pours have been dropped from the front of `pours`.
    dropped: u64,
    digests: HashMap<(u16, u16), (u64, u32)>,
}

impl Game {
    fn new(world: World) -> Self {
        Self {
            world,
            pours: VecDeque::new(),
            dropped: 0,
            digests: HashMap::new(),
        }
    }

    fn pour(&mut self, x: u16, y: u16, radius: u8, material: Material) {
        let nth = self
            .world
            .paint(x.into(), y.into(), radius.into(), material);
        let tick = self.world.tick();
        while (self.pours.front()).is_some_and(|old| tick.wrapping_sub(old.tick) > LOG_TICKS) {
            self.pours.pop_front();
            self.dropped += 1;
        }
        self.pours.push_back(Pour {
            tick,
            nth,
            x,
            y,
            radius,
            material,
        });
    }

    fn digest(&mut self, at: (u16, u16)) -> u32 {
        let (column, row) = (usize::from(at.0), usize::from(at.1));
        let revision = self.world.revision(column, row);
        let digest = || (revision, self.world.digest(column, row));
        let kept = self.digests.entry(at).or_insert_with(digest);
        if kept.0 != revision {
            *kept = digest();
        }
        kept.1
    }
}

/// What a player has been sent.
#[derive(Default)]
struct Sent {
    /// The chunks they have, each with the revision they last heard of.
    chunks: HashMap<(u16, u16), u64>,
    /// How many pours there had been.
    pours: Option<u64>,
}

impl Sent {
    /// The next update for a player looking at `view`, which covers `chunks`.
    /// With `check`, it has a digest of each chunk that has changed.
    fn update(&mut self, game: &mut Game, chunks: &[(u16, u16)], check: bool) -> Vec<u8> {
        let mut message = update(game.world.tick());
        let all = game.dropped + game.pours.len() as u64;
        // A new player has nothing to pour into, and one who is very far behind
        // starts again.
        let seen = match self.pours {
            Some(seen) if seen >= game.dropped => seen,
            _ => {
                self.chunks.clear();
                all
            }
        };
        self.pours = Some(all);
        let skip = usize::try_from(seen - game.dropped).unwrap_or(usize::MAX);
        for pour in game.pours.iter().skip(skip) {
            if near(chunks, pour) {
                push_pour(&mut message, pour);
            }
        }
        for &at in chunks {
            let revision = game.world.revision(at.0.into(), at.1.into());
            match self.chunks.get_mut(&at) {
                None => {
                    push_chunk(&mut message, &game.world, at.0, at.1);
                    self.chunks.insert(at, revision);
                }
                Some(heard) if check && *heard != revision => {
                    *heard = revision;
                    push_digest(&mut message, at.0, at.1, game.digest(at));
                }
                Some(_) => {}
            }
        }
        message
    }
}

/// Whether a pour reaches any of `chunks`.
fn near(chunks: &[(u16, u16)], pour: &Pour) -> bool {
    let side = u16::try_from(CHUNK).unwrap_or(u16::MAX);
    let reach = u16::from(pour.radius);
    let span = |at: u16| at.saturating_sub(reach) / side..=at.saturating_add(reach) / side;
    chunks
        .iter()
        .any(|&(column, row)| span(pour.x).contains(&column) && span(pour.y).contains(&row))
}

fn main() -> Result<()> {
    // For the container's healthcheck.
    if env::args().nth(1).is_some_and(|arg| arg == "check") {
        return TcpStream::connect(("127.0.0.1", PORT)).map(drop);
    }
    let listener = TcpListener::bind(("0.0.0.0", PORT))?;
    let file = env::var_os("SAND_WORLD").map(PathBuf::from);
    let world: Shared = Arc::new(Mutex::new(Game::new(open(file.as_deref())?)));
    if let Some(file) = file {
        keep(Arc::clone(&world), file);
    }
    serve(&listener, env::var("SAND_ORIGIN").ok().as_deref(), &world);
    Ok(())
}

/// Where a player is looking: the top left cell, and the size.
type View = (u16, u16, u16, u16);

/// The world saved in `file`, or a new one if there is no file yet. What is
/// there is never lost: a file that isn't a saved world is moved aside, and one
/// that can't be read stops the server, before it saves over it.
fn open(file: Option<&Path>) -> Result<World> {
    let Some(file) = file else {
        return Ok(shared());
    };
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(shared()),
        Err(error) => {
            let message = format!("could not read {}: {error}", file.display());
            return Err(std::io::Error::new(error.kind(), message));
        }
    };
    if let Some(world) = load(&bytes) {
        return Ok(world);
    }
    let aside = set_aside(file)?;
    eprintln!(
        "{} is not a saved world, so kept it as {} and starting afresh",
        file.display(),
        aside.display()
    );
    Ok(shared())
}

/// Move `file` to a new name beside it, one not used before.
fn set_aside(file: &Path) -> Result<PathBuf> {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let aside = file.with_extension(format!("unreadable-{time}"));
    fs::rename(file, &aside)?;
    Ok(aside)
}

/// Write the world beside `file`, then swap it in, so that a crash part way
/// leaves the last one.
fn write(world: &Shared, file: &Path) -> Result<()> {
    let bytes = save(&lock(world).world);
    let next = file.with_extension("next");
    let mut out = File::create(&next)?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    fs::rename(next, file)
}

fn keep(world: Shared, file: PathBuf) {
    thread::spawn(move || {
        loop {
            thread::sleep(SAVE_EVERY);
            if let Err(error) = write(&world, &file) {
                eprintln!("could not save to {}: {error}", file.display());
            }
        }
    });
}

fn serve(listener: &TcpListener, origin: Option<&str>, world: &Shared) {
    simulate(Arc::clone(world));
    let players = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming().flatten() {
        // The healthcheck connects from this machine, and says nothing.
        let local = stream.peer_addr().is_ok_and(|from| from.ip().is_loopback());
        let Some(seat) = Seat::take(&players) else {
            if !local {
                eprintln!("refused a player: all {PLAYERS} seats are taken");
            }
            continue;
        };
        let (world, origin) = (Arc::clone(world), origin.map(String::from));
        let players = Arc::clone(&players);
        thread::spawn(move || {
            let _seat = seat;
            let socket = match accept(stream, origin.as_deref()) {
                Ok(socket) => socket,
                Err(why) => {
                    if !local {
                        eprintln!("refused a connection: {why}");
                    }
                    return;
                }
            };
            eprintln!("a player joined, making {}", players.load(Ordering::SeqCst));
            // A player leaving, or sending nonsense, only ends their thread.
            match play(socket, &world) {
                Ok(()) => eprintln!("a player left"),
                Err(error) => eprintln!("lost a player: {error}"),
            }
        });
    }
}

/// One of the `PLAYERS`, given back when dropped, even by a panic.
struct Seat(Arc<AtomicUsize>);

impl Seat {
    fn take(taken: &Arc<AtomicUsize>) -> Option<Self> {
        let seat = Self(Arc::clone(taken));
        (taken.fetch_add(1, Ordering::SeqCst) < PLAYERS).then_some(seat)
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Whether to pour: only where the player is looking, and not while busy.
fn allowed(world: &World, view: Option<View>, x: u16, y: u16, material: Material) -> bool {
    let seen = |from: u16, at: u16, length: u16| at >= from && at - from < length;
    view.is_some_and(|(left, top, width, height)| seen(left, x, width) && seen(top, y, height))
        && (material == Material::Empty || world.awake() <= BUSY)
}

fn lock(world: &Shared) -> MutexGuard<'_, Game> {
    world.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ticks that took too long, to log now and then rather than each.
struct Late {
    ticks: u32,
    worst: Duration,
    logged: Instant,
}

impl Late {
    fn new() -> Self {
        Self {
            ticks: 0,
            worst: Duration::ZERO,
            logged: Instant::now(),
        }
    }

    fn add(&mut self, over: Duration) {
        self.ticks += 1;
        self.worst = self.worst.max(over);
    }

    /// What to log, if there is anything and it is time.
    fn report(&mut self) -> Option<String> {
        if self.ticks == 0 || self.logged.elapsed() < REPORT_EVERY {
            return None;
        }
        let report = format!(
            "{} ticks ran over, the worst by {:?}",
            self.ticks, self.worst
        );
        *self = Self::new();
        Some(report)
    }
}

fn simulate(world: Shared) {
    let simulation = thread::spawn(move || {
        let mut next = Instant::now();
        let mut late = Late::new();
        loop {
            lock(&world).world.step();
            next += TICK;
            let now = Instant::now();
            if let Some(wait) = next.checked_duration_since(now) {
                thread::sleep(wait);
            } else {
                // Too slow: run slower rather than fall further behind.
                late.add(now - next);
                next = now;
                thread::yield_now();
            }
            if let Some(report) = late.report() {
                eprintln!("{report}");
            }
        }
    });
    // It only ends by panicking. A frozen world would still look healthy, so
    // exit, and let the container be restarted.
    thread::spawn(move || {
        let _ = simulation.join();
        process::exit(1);
    });
}

/// The connection as a WebSocket, or why not.
fn accept(
    stream: TcpStream,
    origin: Option<&str>,
) -> std::result::Result<WebSocket<TcpStream>, String> {
    let limit = |stream: &TcpStream, read| {
        stream
            .set_read_timeout(Some(read))
            .and_then(|()| stream.set_write_timeout(Some(Duration::from_secs(5))))
            .map_err(|error| error.to_string())
    };
    limit(&stream, Duration::from_secs(5))?;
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
    let socket = tungstenite::accept_hdr_with_config(stream, check, Some(config))
        .map_err(|error| error.to_string())?;
    limit(socket.get_ref(), Duration::from_millis(10))?;
    Ok(socket)
}

fn play(mut socket: WebSocket<TcpStream>, world: &Shared) -> tungstenite::Result<()> {
    socket.send(Message::binary(hello().to_vec()))?;
    let mut view = None;
    let mut chunks = Vec::new();
    let mut sent = Sent::default();
    let mut checked_at = Instant::now();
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
                        chunks = in_view(x, y, (width, height));
                        sent.chunks.retain(|at, _| chunks.contains(at));
                        view = Some((x, y, width, height));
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
                            let mut game = lock(world);
                            if allowed(&game.world, view, x, y, material) {
                                game.pour(x, y, radius, material);
                            }
                        }
                    }
                    Some(Request::Want { column, row }) => {
                        sent.chunks.remove(&(column, row));
                    }
                    Some(Request::Reload) => sent.chunks.clear(),
                    None => {
                        eprintln!("dropping a player who sent nonsense");
                        return Ok(());
                    }
                }
            }
            Ok(Message::Close(_)) => return Ok(()),
            // Pings are answered by the library.
            Ok(_) => {}
            Err(Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(error) => return Err(error),
        }

        if view.is_some() && sent_at.elapsed() >= SEND_EVERY {
            sent_at = Instant::now();
            let check = checked_at.elapsed() >= CHECK_EVERY;
            if check {
                checked_at = sent_at;
            }
            // Sent even with nothing in it: it says how far the world has got.
            let message = sent.update(&mut lock(world), &chunks, check);
            socket.send(Message::binary(message))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use sand_core::protocol::{Record, Request, decode_update};
    use sand_core::world::Material;
    use tungstenite::client::IntoClientRequest;
    use tungstenite::{Message, WebSocket};

    use sand_core::map::shared;

    use super::{Game, Sent, allowed, open, serve, write};

    fn start(origin: Option<&str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let origin = origin.map(String::from);
        let world = Arc::new(Mutex::new(Game::new(shared())));
        thread::spawn(move || serve(&listener, origin.as_deref(), &world));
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
            Request::Look {
                x: 0,
                y: 0,
                width: 200,
                height: 240,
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
            assert!(started.elapsed() < Duration::from_secs(5), "no pour seen");
            let message = two.read().unwrap().into_data();
            let records = decode_update(&message).map_or_else(Vec::new, |(_, records)| records);
            // As a pour to repeat, or in the chunk, if it was made before the
            // chunk was sent.
            let seen = records.iter().any(|record| match record {
                Record::Pour(pour) => (pour.x, pour.y) == (16, 16),
                Record::Chunk { cells, .. } => cells.iter().any(|c| c.0 == Material::Wall),
                Record::Digest { .. } => false,
            });
            if seen {
                break;
            }
        }
    }

    /// What an update has, as `p`ours, `c`hunks and `d`igests.
    fn kinds(message: &[u8]) -> String {
        let (_, records) = decode_update(message).unwrap();
        records
            .iter()
            .map(|record| match record {
                Record::Pour(_) => 'p',
                Record::Chunk { .. } => 'c',
                Record::Digest { .. } => 'd',
            })
            .collect()
    }

    #[test]
    fn a_chunk_is_sent_once_and_then_checked() {
        let mut game = Game::new(shared());
        let mut sent = Sent::default();
        let view = [(0, 0), (1, 0)];
        assert_eq!(kinds(&sent.update(&mut game, &view, true)), "cc");
        assert_eq!(kinds(&sent.update(&mut game, &view, true)), "");
        // A pour is repeated by the player, and the chunk it changed is checked
        // when that is due.
        game.pour(16, 16, 3, Material::Wall);
        game.pour(900, 900, 3, Material::Wall);
        assert_eq!(kinds(&sent.update(&mut game, &view, false)), "p");
        assert_eq!(kinds(&sent.update(&mut game, &view, true)), "d");
        assert_eq!(kinds(&sent.update(&mut game, &view, true)), "");
        // Asking for one again gets the chunk.
        sent.chunks.remove(&(1, 0));
        assert_eq!(kinds(&sent.update(&mut game, &view, true)), "c");
    }

    #[test]
    fn pours_only_in_view_and_while_calm() {
        let mut world = shared();
        let view = Some((100, 100, 200, 240));
        assert!(allowed(&world, view, 100, 339, Material::Sand));
        assert!(!allowed(&world, view, 300, 100, Material::Sand));
        assert!(!allowed(&world, None, 100, 100, Material::Sand));
        for x in (0..2048).step_by(32) {
            for y in (0..192).step_by(32) {
                world.paint(x + 16, y + 16, 4, Material::Water);
            }
        }
        world.step();
        assert!(!allowed(&world, view, 100, 100, Material::Sand));
        assert!(allowed(&world, view, 100, 100, Material::Empty));
    }

    #[test]
    fn the_world_outlives_the_server() {
        let file = std::env::temp_dir().join(format!("sand-{}", std::process::id()));
        let mut world = shared();
        world.paint(100, 100, 3, Material::Wall);
        let world = Arc::new(Mutex::new(Game::new(world)));
        write(&world, &file).unwrap();
        let back = open(Some(&file)).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(back.chunk(3, 3).any(|(m, _)| m == Material::Wall));
    }

    #[test]
    fn a_file_that_is_no_world_is_kept() {
        let dir = std::env::temp_dir().join(format!("sand-aside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("world-1");
        std::fs::write(&file, b"another format").unwrap();
        open(Some(&file)).unwrap();
        assert!(!file.exists());
        let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(std::fs::read(kept[0].path()).unwrap(), b"another format");
        // No file at all is a new world, and one that can't be read is an error.
        assert!(open(Some(&file)).is_ok());
        assert!(open(Some(&dir)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_the_page_may_connect() {
        let address = start(Some("https://example.com"));
        assert!(join(&address, "https://example.com").is_some());
        assert!(join(&address, "https://elsewhere.example").is_none());
    }
}
