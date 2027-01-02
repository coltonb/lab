//! The shared sandbox. One thread moves the world on while anyone is there, and
//! one for each player takes their requests, sends them the world, and then what
//! was poured in it and where the others are looking.

// A panic takes the shared world away from everyone, so handle the error.
#![warn(clippy::unwrap_used, clippy::indexing_slicing)]

mod metrics;

use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, VecDeque};
use std::env;
use std::fs::{self, File};
use std::hash::{BuildHasher, Hasher};
use std::io::{ErrorKind, Result, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, Thread};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flate2::Compression;
use flate2::write::GzEncoder;
use metrics::{Metrics, Pouring, Turned};
use sand_core::map::{CELLS, SETTLING, SIZE, generate, settle};
use sand_core::protocol::{
    CHECKED, MAX_REQUEST, Player, Pour, Request, WORLD, digest, hello, players, push_digest,
    push_pour, snapshot, update,
};
use sand_core::save::{load, save};
use sand_core::world::{BLOCK, Frozen, Material, World};
use tungstenite::handshake::server::{ErrorResponse, Request as Upgrade, Response};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Bytes, Error, Message, WebSocket};

const PORT: u16 = 8081;
/// Where the metrics are scraped. nginx doesn't pass this one on.
const METRICS_PORT: u16 = 8082;
const PLAYERS: usize = 16;
const TICK: Duration = Duration::from_micros(16_667);
const SEND_EVERY: Duration = Duration::from_millis(50);
/// How many ticks apart players are told how far the world has got, with a
/// digest of some of it: `SEND_EVERY`'s worth.
const CHECK_EVERY: u32 = 3;
/// The ticks' worth of pours kept for players who haven't been sent them: more
/// than it takes to send the world over a slow connection.
const LOG_TICKS: u32 = 3600;
/// A player who asks for the world again waits until this long after the last.
const WORLD_EVERY: Duration = Duration::from_secs(5);
/// A copy of the world this many ticks old is new enough to send again.
const FRESH: u32 = 60;
/// How often, at most, to log that ticks are running over.
const REPORT_EVERY: Duration = Duration::from_secs(60);
/// Pours allowed a second, a little over one a tick.
const PAINTS: u32 = 90;
/// The blocks that one building may work for each pour it counts as, more than
/// any line across a view.
const BLOCKS_A_POUR: u32 = 1000;
/// With ticks taking longer than this to simulate, only erasing is allowed until
/// things settle. Half a tick, to leave room for sending, and for the pages that
/// run the same world on slower devices.
const BUSY: Duration = TICK.checked_div(2).unwrap();
/// How often the world is written to `SAND_WORLD`.
const SAVE_EVERY: Duration = Duration::from_secs(30);
/// A page says where it looks at least this often, or is gone.
const SILENCE: Duration = Duration::from_secs(30);
/// One who hasn't for this long isn't shown to the others: their connection has
/// likely dropped, and they may be back on another.
const QUIET: Duration = Duration::from_secs(12);

type Shared = Arc<Mutex<Game>>;

/// Who is playing, by a number for each connection. Apart from the game, so that
/// ticks don't wait for it.
type Roster = Arc<Mutex<BTreeMap<u64, Player>>>;

/// One connection's place in the roster, left when dropped, even by a panic.
struct Listed {
    roster: Roster,
    key: u64,
}

impl Listed {
    fn new(roster: &Roster) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            roster: Arc::clone(roster),
            key: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Say where this one looks, if they are to be shown, and get the others.
    fn others(&self, me: Option<Player>) -> Vec<Player> {
        let mut roster = lock(&self.roster);
        match me {
            Some(me) => roster.insert(self.key, me),
            None => roster.remove(&self.key),
        };
        let others = roster.iter().filter(|&(&key, _)| key != self.key);
        others.map(|(_, player)| player.clone()).collect()
    }
}

impl Drop for Listed {
    fn drop(&mut self) {
        lock(&self.roster).remove(&self.key);
    }
}

/// The cell in the middle of a view, kept in the world.
fn middle((x, y, width, height): View) -> (u16, u16) {
    let within =
        |from: u16, length: u16, cells: u16| from.saturating_add(length / 2).min(cells - 1);
    (within(x, width, CELLS.0), within(y, height, CELLS.1))
}

/// The world, and the pours lately made in it for players to repeat.
struct Game {
    world: World,
    /// How long a tick has lately taken to simulate.
    load: Duration,
    /// The last digest taken, for all the players to be sent.
    check: Option<Check>,
    pours: VecDeque<Pour>,
    /// How many pours have been dropped from the front of `pours`.
    dropped: u64,
    /// The last copy made of the world, to share between players who join
    /// together. It has a lock of its own, taken before the game's, so that only
    /// one is made at a time, and ticks don't wait for it to be compressed.
    copy: Arc<Mutex<Option<Snapshot>>>,
}

/// A digest of some of the chunks, taken once for all the players.
#[derive(Clone, Copy)]
struct Check {
    tick: u32,
    /// How many pours had been made by then.
    pours: u64,
    /// The first chunk in it.
    first: u16,
    digest: u32,
}

/// The world at one tick, as the message that sends it.
#[derive(Clone)]
struct Snapshot {
    tick: u32,
    /// How many pours had been made in it.
    pours: u64,
    message: Bytes,
}

impl Game {
    fn new(world: World) -> Self {
        Self {
            world,
            load: Duration::ZERO,
            check: None,
            pours: VecDeque::new(),
            dropped: 0,
            copy: Arc::default(),
        }
    }

    /// Simulate a tick, and keep an average of how long they take, so that one
    /// slow one doesn't count for much. Returns how long this one took.
    fn step(&mut self) -> Duration {
        let started = Instant::now();
        self.world.step();
        if self.world.tick().is_multiple_of(CHECK_EVERY) {
            self.check();
        }
        let took = started.elapsed();
        self.took(took);
        took
    }

    /// Take the digest of the next chunks, for the players to check.
    fn check(&mut self) {
        let first = self
            .check
            .map_or(0, |last| (last.first + CHECKED) % (SIZE.0 * SIZE.1));
        self.check = Some(Check {
            tick: self.world.tick(),
            pours: self.all_pours(),
            first,
            digest: digest(&self.world, first),
        });
    }

    fn took(&mut self, time: Duration) {
        self.load = (self.load * 15 + time) / 16;
    }

    fn pour(&mut self, from: (u16, u16), to: (u16, u16), radius: u8, material: Material) {
        let cell = |(x, y): (u16, u16)| (x.into(), y.into());
        let nth = self
            .world
            .stroke(cell(from), cell(to), radius.into(), material);
        self.log(nth, from, to, radius, material);
    }

    fn build(&mut self, from: (u16, u16), to: (u16, u16), material: Material) {
        let cell = |(x, y): (u16, u16)| (x.into(), y.into());
        let nth = self.world.build(cell(from), cell(to), material);
        self.log(nth, from, to, 0, material);
    }

    /// Keep a pour just made, for players to repeat.
    fn log(
        &mut self,
        nth: u16,
        (x, y): (u16, u16),
        to: (u16, u16),
        radius: u8,
        material: Material,
    ) {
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
            to,
            radius,
            material,
        });
    }

    fn all_pours(&self) -> u64 {
        self.dropped + self.pours.len() as u64
    }
}

/// A copy of the world no more than `FRESH` ticks old.
fn copy_of(game: &Shared) -> Result<Snapshot> {
    let copy = Arc::clone(&lock(game).copy);
    let mut last = copy.lock().unwrap_or_else(PoisonError::into_inner);
    let (bytes, tick, pours) = {
        let game = lock(game);
        let tick = game.world.tick();
        if let Some(last) = &*last
            && tick.wrapping_sub(last.tick) <= FRESH
            && last.pours >= game.dropped
        {
            return Ok(last.clone());
        }
        (snapshot(&game.world), tick, game.all_pours())
    };
    let mut gzip = GzEncoder::new(vec![WORLD], Compression::fast());
    gzip.write_all(&bytes)?;
    let new = Snapshot {
        tick,
        pours,
        message: gzip.finish()?.into(),
    };
    *last = Some(new.clone());
    Ok(new)
}

/// What a player has been sent.
#[derive(Default)]
struct Sent {
    /// How many pours, once they have the world.
    pours: Option<u64>,
    /// The tick they have been told of.
    tick: u32,
    /// When they were last sent the world.
    world_at: Option<Instant>,
}

impl Sent {
    /// The next message for a player: the world if they haven't got it, and
    /// otherwise what happened up to the last digest. Nothing while they have to
    /// wait for the world, or for a new digest.
    fn message(&mut self, game: &Shared) -> Result<Option<Bytes>> {
        let dropped = lock(game).dropped;
        let Some(seen) = self.pours.filter(|&seen| seen >= dropped) else {
            if (self.world_at).is_some_and(|at| at.elapsed() < WORLD_EVERY) {
                return Ok(None);
            }
            let copy = copy_of(game)?;
            (self.pours, self.world_at) = (Some(copy.pours), Some(Instant::now()));
            self.tick = copy.tick;
            return Ok(Some(copy.message));
        };
        let game = lock(game);
        // Not one from before what they have.
        let Some(check) = game
            .check
            .filter(|check| check.tick > self.tick && check.pours >= seen)
        else {
            return Ok(None);
        };
        let mut message = update(check.tick);
        let at =
            |pours: u64| usize::try_from(pours.saturating_sub(game.dropped)).unwrap_or(usize::MAX);
        for pour in game.pours.range(at(seen)..at(check.pours)) {
            push_pour(&mut message, pour);
        }
        push_digest(&mut message, check.first, check.digest);
        (self.pours, self.tick) = (Some(check.pours), check.tick);
        Ok(Some(message.into()))
    }
}

fn main() -> Result<()> {
    // For the container's healthcheck.
    if env::args().nth(1).is_some_and(|arg| arg == "check") {
        return TcpStream::connect(("127.0.0.1", PORT)).map(drop);
    }
    let metrics = Metrics::new();
    metrics.serve(TcpListener::bind(("0.0.0.0", METRICS_PORT))?)?;
    let file = env::var_os("SAND_WORLD").map(PathBuf::from);
    let world: Shared = Arc::new(Mutex::new(Game::new(open(file.as_deref(), new_world)?)));
    // Only now, as the healthcheck passes as soon as the port is bound.
    let listener = TcpListener::bind(("0.0.0.0", PORT))?;
    if let Some(file) = file {
        keep(Arc::clone(&world), file, metrics.clone());
    }
    let origin = env::var("SAND_ORIGIN").ok();
    serve(&listener, origin.as_deref(), &world, &metrics);
    Ok(())
}

/// Where a player is looking: the top left cell, and the size.
type View = (u16, u16, u16, u16);

/// A world no one has seen, settled. That takes a while, so the healthcheck in
/// the Dockerfile allows for it.
fn new_world() -> World {
    // The standard library's only source of random numbers.
    let random = RandomState::new().build_hasher().finish();
    // Any 32 of its bits will do.
    let [a, b, c, d, ..] = random.to_le_bytes();
    let mut world = generate(u32::from_le_bytes([a, b, c, d]));
    settle(&mut world, SETTLING);
    world
}

/// The world saved in `file`, or one from `new` if there is no file yet. What is
/// there is never lost: a file that isn't a saved world is moved aside, and one
/// that can't be read stops the server, before it saves over it.
fn open(file: Option<&Path>, new: fn() -> World) -> Result<World> {
    let Some(file) = file else {
        return Ok(new());
    };
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(new()),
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
    Ok(new())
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
/// leaves the last one. The world is only locked while it is copied into
/// `frozen`, as encoding it takes much longer.
fn write(world: &Shared, frozen: &mut Frozen, file: &Path) -> Result<()> {
    lock(world).world.freeze(frozen);
    let bytes = save(frozen);
    let next = file.with_extension("next");
    let mut out = File::create(&next)?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    fs::rename(next, file)
}

fn keep(world: Shared, file: PathBuf, metrics: Metrics) {
    thread::spawn(move || {
        // Kept from one save to the next, so as not to allocate it each time.
        let mut frozen = Frozen::default();
        // The tick and the pours as last saved.
        let mut kept = None;
        loop {
            thread::sleep(SAVE_EVERY);
            let now = {
                let game = lock(&world);
                (game.world.tick(), game.all_pours())
            };
            if kept == Some(now) {
                continue;
            }
            let started = Instant::now();
            let saved = write(&world, &mut frozen, &file);
            metrics.saved(started.elapsed(), saved.is_ok());
            match saved {
                Ok(()) => kept = Some(now),
                Err(error) => eprintln!("could not save to {}: {error}", file.display()),
            }
        }
    });
}

fn serve(listener: &TcpListener, origin: Option<&str>, world: &Shared, metrics: &Metrics) {
    let players = Arc::new(AtomicUsize::new(0));
    let simulation = simulate(Arc::clone(world), Arc::clone(&players), metrics.clone());
    let roster = Roster::default();
    for stream in listener.incoming().flatten() {
        // The healthcheck connects from this machine, and says nothing.
        let local = stream.peer_addr().is_ok_and(|from| from.ip().is_loopback());
        let Some(seat) = Seat::take(&players) else {
            if !local {
                metrics.turned_away(Turned::Full);
                eprintln!("refused a player: all {PLAYERS} seats are taken");
            }
            continue;
        };
        let (world, origin) = (Arc::clone(world), origin.map(String::from));
        let (players, roster) = (Arc::clone(&players), Arc::clone(&roster));
        let (metrics, simulation) = (metrics.clone(), simulation.clone());
        thread::spawn(move || {
            let _seat = seat;
            let socket = match accept(stream, origin.as_deref()) {
                Ok(socket) => socket,
                Err(why) => {
                    if !local {
                        metrics.turned_away(Turned::Handshake);
                        eprintln!("refused a connection: {why}");
                    }
                    return;
                }
            };
            simulation.unpark();
            eprintln!("a player joined, making {}", players.load(Ordering::SeqCst));
            let _playing = metrics.playing();
            // A player leaving, or sending nonsense, only ends their thread.
            match play(socket, &world, &roster, &metrics) {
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

/// Whether to pour, or why not: only where the player is looking, and not while
/// busy.
fn allowed(
    game: &Game,
    view: Option<View>,
    x: u16,
    y: u16,
    material: Material,
) -> std::result::Result<(), Pouring> {
    let seen = |from: u16, at: u16, length: u16| at >= from && at - from < length;
    if !view.is_some_and(|(left, top, width, height)| seen(left, x, width) && seen(top, y, height))
    {
        return Err(Pouring::Unseen);
    }
    let erasing = material == Material::Empty || material.is_deconstruction();
    if erasing || game.load <= BUSY {
        Ok(())
    } else {
        Err(Pouring::Busy)
    }
}

/// How many pours a building counts as: a large rectangle takes long, for the
/// server and for every page that repeats it.
fn cost((x, y): (u16, u16), (to_x, to_y): (u16, u16)) -> u32 {
    let blocks = |from: u16, to: u16| u32::from(from.abs_diff(to)) / BLOCK.unsigned_abs() + 1;
    1 + blocks(x, to_x) * blocks(y, to_y) / BLOCKS_A_POUR
}

/// Pour or build, if both ends of it are allowed.
fn act(
    world: &Shared,
    view: Option<View>,
    ends: [(u16, u16); 2],
    material: Material,
    make: impl FnOnce(&mut Game),
) -> std::result::Result<(), Pouring> {
    let mut game = lock(world);
    for (x, y) in ends {
        allowed(&game, view, x, y, material)?;
    }
    make(&mut game);
    Ok(())
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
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

/// Move the world on while any seat is taken. With no one there it stands still,
/// to spare the CPU, until the thread returned is unparked.
fn simulate(world: Shared, players: Arc<AtomicUsize>, metrics: Metrics) -> Thread {
    let simulation = thread::spawn(move || {
        let mut next = Instant::now();
        let mut late = Late::new();
        loop {
            while players.load(Ordering::SeqCst) == 0 {
                thread::park();
                // The time asleep isn't to be caught up on.
                next = Instant::now();
            }
            let took = lock(&world).step();
            metrics.ticked(took);
            next += TICK;
            let now = Instant::now();
            if let Some(wait) = next.checked_duration_since(now) {
                thread::sleep(wait);
            } else {
                // Too slow: run slower rather than fall further behind.
                late.add(now - next);
                metrics.ran_late();
                next = now;
                thread::yield_now();
            }
            if let Some(report) = late.report() {
                eprintln!("{report}");
            }
        }
    });
    let handle = simulation.thread().clone();
    // It only ends by panicking. A frozen world would still look healthy, so
    // exit, and let the container be restarted.
    thread::spawn(move || {
        let _ = simulation.join();
        process::exit(1);
    });
    handle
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
        .max_message_size(Some(MAX_REQUEST))
        .max_frame_size(Some(MAX_REQUEST));
    let socket = tungstenite::accept_hdr_with_config(stream, check, Some(config))
        .map_err(|error| error.to_string())?;
    limit(socket.get_ref(), Duration::from_millis(10))?;
    Ok(socket)
}

fn play(
    mut socket: WebSocket<TcpStream>,
    world: &Shared,
    roster: &Roster,
    metrics: &Metrics,
) -> tungstenite::Result<()> {
    socket.send(Message::binary(hello().to_vec()))?;
    let mut view = None;
    let mut sent = Sent::default();
    let listed = Listed::new(roster);
    let mut name = None;
    // The others, as this player was last told of them.
    let mut told = Vec::new();
    let (mut heard, mut sent_at) = (Instant::now(), Instant::now());
    let (mut second, mut paints) = (Instant::now(), 0_u32);
    // Whether there is room for another pour or building this second.
    let mut another = move |cost: u32| {
        if second.elapsed() >= Duration::from_secs(1) {
            (second, paints) = (Instant::now(), 0);
        }
        paints = paints.saturating_add(cost);
        (paints <= PAINTS).then_some(()).ok_or(Pouring::TooFast)
    };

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
                        view = Some((x, y, width, height));
                    }
                    Some(Request::Paint {
                        x,
                        y,
                        to_x,
                        to_y,
                        radius,
                        material,
                    }) => {
                        let ends = [(x, y), (to_x, to_y)];
                        metrics.acted(another(1).and_then(|()| {
                            act(world, view, ends, material, |game| {
                                game.pour(ends[0], ends[1], radius, material);
                            })
                        }));
                    }
                    Some(Request::Build {
                        x,
                        y,
                        to_x,
                        to_y,
                        material,
                    }) => {
                        let ends = [(x, y), (to_x, to_y)];
                        metrics.acted(another(cost(ends[0], ends[1])).and_then(|()| {
                            act(world, view, ends, material, |game| {
                                game.build(ends[0], ends[1], material);
                            })
                        }));
                    }
                    Some(Request::Reload) => sent.pours = None,
                    // One name a connection.
                    Some(Request::Name { id, name: new }) if name.is_none() => {
                        name = Some((id, new));
                    }
                    Some(Request::Name { .. }) | None => {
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

        if let Some(view) = view
            && sent_at.elapsed() >= SEND_EVERY
        {
            sent_at = Instant::now();
            // However often a page says where it looks, the others are told of
            // it only this often.
            let me = name.as_ref().filter(|_| heard.elapsed() < QUIET);
            let others = listed.others(me.map(|(id, name)| {
                let (x, y) = middle(view);
                let (id, name) = (*id, name.clone());
                Player { id, x, y, name }
            }));
            if others != told {
                socket.send(Message::binary(players(&others)))?;
                told = others;
            }
        }

        // Looked for every time round, so as to send each digest as it is taken.
        // Sent even with no pours: it says how far the world has got.
        let had_world = sent.world_at.is_some();
        if view.is_some()
            && let Some(message) = sent.message(world)?
        {
            if had_world && message.first() == Some(&WORLD) {
                metrics.resent();
            }
            socket.send(Message::binary(message))?;
            // Sending the world can take a while, with nothing read.
            heard = heard.max(Instant::now());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use flate2::read::GzDecoder;
    use sand_core::protocol::{
        MAX_VIEW, Player, Record, Request, WORLD, decode_players, decode_update, load_snapshot,
    };
    use sand_core::world::{Frozen, Material, World};
    use tungstenite::client::IntoClientRequest;
    use tungstenite::{Message, WebSocket};

    use sand_core::map::generate;

    use super::metrics::{Metrics, Pouring};
    use super::{Game, PAINTS, Sent, TICK, WORLD_EVERY, allowed, cost, lock, open, serve, write};

    fn start(origin: Option<&str>) -> String {
        start_measured(origin, Metrics::new())
    }

    fn start_measured(origin: Option<&str>, metrics: Metrics) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let origin = origin.map(String::from);
        let world = Arc::new(Mutex::new(Game::new(generate(0))));
        thread::spawn(move || serve(&listener, origin.as_deref(), &world, &metrics));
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

    fn send(socket: &mut WebSocket<TcpStream>, request: &Request) {
        socket.send(Message::binary(request.encode())).unwrap();
    }

    #[test]
    fn players_see_what_each_other_pours() {
        let address = start(None);
        let mut one = join(&address, "a").unwrap();
        let mut two = join(&address, "b").unwrap();
        send(
            &mut two,
            &Request::Look {
                x: 0,
                y: 0,
                width: 480,
                height: 480,
            },
        );
        send(
            &mut one,
            &Request::Look {
                x: 0,
                y: 0,
                width: 200,
                height: 240,
            },
        );
        send(
            &mut one,
            &Request::Paint {
                x: 16,
                y: 16,
                to_x: 16,
                to_y: 16,
                radius: 3,
                material: Material::Wall,
            },
        );
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(5), "no pour seen");
            let message = two.read().unwrap().into_data();
            // As a pour to repeat, or in the world, if it was made before that
            // was copied.
            let seen = if message.first() == Some(&WORLD) {
                opened(&message)
                    .exact(0, 0)
                    .any(|c| c.code == Material::Wall as u16)
            } else {
                let records = decode_update(&message).map_or_else(Vec::new, |(_, r)| r);
                records.iter().any(
                    |record| matches!(record, Record::Pour(pour) if (pour.x, pour.y) == (16, 16)),
                )
            };
            if seen {
                break;
            }
        }
    }

    #[test]
    fn the_world_waits_for_players() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let world = Arc::new(Mutex::new(Game::new(generate(0))));
        let served = Arc::clone(&world);
        thread::spawn(move || serve(&listener, None, &served, &Metrics::new()));
        let tick = || lock(&world).world.tick();
        // Long enough for several ticks, were any made.
        let stands_still = || {
            let from = tick();
            thread::sleep(TICK * 6);
            tick() == from
        };
        let until = |done: &dyn Fn() -> bool| {
            let started = Instant::now();
            while !done() {
                assert!(started.elapsed() < Duration::from_secs(5));
                thread::sleep(TICK);
            }
        };
        assert!(stands_still());
        // The second time, to see that it wakes again.
        for _ in 0..2 {
            let socket = join(&address, "a").unwrap();
            let joined_at = tick();
            until(&|| tick() > joined_at + 1);
            drop(socket);
            until(&stands_still);
        }
    }

    /// The next list of the other players that a socket is sent.
    fn others(socket: &mut WebSocket<TcpStream>) -> Vec<Player> {
        let started = Instant::now();
        loop {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "no players told of"
            );
            if let Some(others) = decode_players(&socket.read().unwrap().into_data()) {
                return others;
            }
        }
    }

    #[test]
    fn players_see_where_each_other_looks() {
        let address = start(None);
        let mut one = join(&address, "a").unwrap();
        let mut two = join(&address, "b").unwrap();
        let look = |x| Request::Look {
            x,
            y: 100,
            width: 200,
            height: 240,
        };
        let name = |id, name: &str| Request::Name {
            id,
            name: name.into(),
        };
        let seen = |id, x, y, name: &str| Player {
            id,
            x,
            y,
            name: name.into(),
        };
        send(&mut one, &name(1, "Ada"));
        send(&mut one, &look(0));
        send(&mut two, &name(2, "Bo"));
        send(&mut two, &look(40));
        assert_eq!(others(&mut one), [seen(2, 140, 220, "Bo")]);
        assert_eq!(others(&mut two), [seen(1, 100, 220, "Ada")]);
        // Kept in the world, wherever the page says it looks.
        send(&mut two, &look(u16::MAX));
        assert_eq!(others(&mut one), [seen(2, 2047, 220, "Bo")]);
        // A second name is nonsense, so drops them, and the others are told.
        send(&mut two, &name(2, "Cy"));
        assert_eq!(others(&mut one), []);
    }

    /// The world in a message that sends it.
    fn opened(message: &[u8]) -> World {
        let mut bytes = Vec::new();
        GzDecoder::new(&message[1..])
            .read_to_end(&mut bytes)
            .unwrap();
        let mut world = generate(0);
        load_snapshot(&mut world, &bytes).unwrap();
        world
    }

    #[test]
    fn the_world_is_sent_once_and_then_what_happens() {
        let game = Arc::new(Mutex::new(Game::new(generate(0))));
        lock(&game).pour((100, 100), (100, 100), 3, Material::Wall);
        let mut sent = Sent::default();
        let first = sent.message(&game).unwrap().unwrap();
        assert!(
            opened(&first)
                .exact(3, 3)
                .any(|c| c.code == Material::Wall as u16)
        );
        // Nothing more until there is another digest.
        assert_eq!(sent.message(&game).unwrap(), None);
        // Only pours made since are told of, wherever they are.
        lock(&game).world.step();
        lock(&game).pour((1900, 900), (1900, 900), 3, Material::Wall);
        lock(&game).check();
        let next = sent.message(&game).unwrap().unwrap();
        let (tick, records) = decode_update(&next).unwrap();
        assert_eq!(tick, 1);
        assert!(matches!(
            records[..],
            [Record::Pour(pour), Record::Digest { first: 0, .. }] if pour.x == 1900
        ));
        // Asking for the world again has to wait.
        sent.pours = None;
        assert_eq!(sent.message(&game).unwrap(), None);
        // Another player soon after gets the same copy, and what came after it.
        let mut other = Sent::default();
        assert_eq!(other.message(&game).unwrap().unwrap(), first);
        let (_, records) = decode_update(&other.message(&game).unwrap().unwrap()).unwrap();
        assert!(matches!(records[0], Record::Pour(pour) if pour.x == 1900));
    }

    #[test]
    fn pours_only_in_view_and_while_calm() {
        let mut game = Game::new(generate(0));
        let view = Some((100, 100, 200, 240));
        assert!(allowed(&game, view, 100, 339, Material::Sand).is_ok());
        assert_eq!(
            allowed(&game, view, 300, 100, Material::Sand),
            Err(Pouring::Unseen)
        );
        assert!(allowed(&game, None, 100, 100, Material::Sand).is_err());
        // One slow tick is nothing, but many are.
        game.took(TICK);
        assert!(allowed(&game, view, 100, 100, Material::Sand).is_ok());
        for _ in 0..100 {
            game.took(TICK);
        }
        assert_eq!(
            allowed(&game, view, 100, 100, Material::Sand),
            Err(Pouring::Busy)
        );
        assert!(allowed(&game, view, 100, 100, Material::Empty).is_ok());
    }

    #[test]
    fn the_world_outlives_the_server() {
        let file = std::env::temp_dir().join(format!("sand-{}", std::process::id()));
        let mut world = generate(0);
        world.paint(100, 100, 3, Material::Wall);
        let world = Arc::new(Mutex::new(Game::new(world)));
        write(&world, &mut Frozen::default(), &file).unwrap();
        let back = open(Some(&file), || generate(0)).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(back.exact(3, 3).any(|c| c.code == Material::Wall as u16));
    }

    #[test]
    fn a_file_that_is_no_world_is_kept() {
        let dir = std::env::temp_dir().join(format!("sand-aside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("world-1");
        std::fs::write(&file, b"another format").unwrap();
        open(Some(&file), || generate(0)).unwrap();
        assert!(!file.exists());
        let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(std::fs::read(kept[0].path()).unwrap(), b"another format");
        // No file at all is a new world, and one that can't be read is an error.
        assert!(open(Some(&file), || generate(0)).is_ok());
        assert!(open(Some(&dir), || generate(0)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_metrics_are_scraped() {
        let metrics = Metrics::new();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let scrape_at = listener.local_addr().unwrap();
        metrics.serve(listener).unwrap();
        let address = start_measured(None, metrics);
        let mut one = join(&address, "a").unwrap();
        // Out of view, then asked for the world again.
        let look = Request::Look {
            x: 0,
            y: 0,
            width: 200,
            height: 240,
        };
        send(&mut one, &look);
        send(
            &mut one,
            &Request::Paint {
                x: 900,
                y: 16,
                to_x: 900,
                to_y: 16,
                radius: 3,
                material: Material::Wall,
            },
        );
        send(&mut one, &Request::Reload);
        // The world is sent again only after a while.
        let wait = Some(WORLD_EVERY * 2);
        one.get_ref().set_read_timeout(wait).unwrap();
        let mut worlds = 0;
        while worlds < 2 {
            worlds += u32::from(one.read().unwrap().into_data().first() == Some(&WORLD));
        }
        let scraped = || {
            let mut stream = TcpStream::connect(scrape_at).unwrap();
            stream.write_all(b"GET /metrics HTTP/1.0\r\n\r\n").unwrap();
            let mut text = String::new();
            stream.read_to_string(&mut text).unwrap();
            text
        };
        let text = scraped();
        for line in [
            "sand_players 1",
            "sand_refused_connections_total{reason=\"Handshake\"} 0",
            "sand_refused_pours_total{reason=\"Unseen\"} 1",
            "sand_world_resends_total 1",
            "sand_save_failures_total 0",
            "sand_save_seconds_count 0",
        ] {
            assert!(text.lines().any(|l| l == line), "no {line} in {text}");
        }
        assert!(!text.contains("sand_tick_seconds_count 0"), "{text}");
    }

    #[test]
    fn large_rectangles_count_for_more() {
        // A line, however long, is one pour, as the page builds them.
        assert_eq!(cost((0, 0), (MAX_VIEW - 1, 0)), 1);
        let all = cost((0, 0), (MAX_VIEW - 1, MAX_VIEW - 1));
        assert!(all > 10 && all < PAINTS);
    }

    #[test]
    fn only_the_page_may_connect() {
        let address = start(Some("https://example.com"));
        assert!(join(&address, "https://example.com").is_some());
        assert!(join(&address, "https://elsewhere.example").is_none());
    }
}
