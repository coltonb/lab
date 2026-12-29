//! What the server measures, and serves for Prometheus to scrape.

use std::io::{Error, Result};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use prometheus_client::encoding::{EncodeLabelValue, text};
use prometheus_client::metrics::counter::Counter;
use prometheus_client::metrics::family::Family;
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::metrics::histogram::Histogram;
use prometheus_client::registry::{Registry, Unit};
use tiny_http::{Header, Response, Server};

/// Why a connection was refused.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
pub enum Turned {
    Full,
    /// From another website, or not a WebSocket.
    Handshake,
}

/// Why a pour or a building was refused.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, EncodeLabelValue)]
pub enum Pouring {
    TooFast,
    Unseen,
    Busy,
}

/// A refusal's one label.
type Why<T> = [(&'static str, T); 1];

fn why<T>(reason: T) -> Why<T> {
    [("reason", reason)]
}

/// Cheap to clone: every copy counts in the same place.
#[derive(Clone)]
pub struct Metrics {
    registry: Arc<Registry>,
    tick: Histogram,
    late: Counter,
    players: Gauge,
    turned_away: Family<Why<Turned>, Counter>,
    refused: Family<Why<Pouring>, Counter>,
    resent: Counter,
    save: Histogram,
    save_failures: Counter,
}

/// One player in the count, until dropped, even by a panic.
pub struct Playing(Gauge);

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.dec();
    }
}

impl Metrics {
    pub fn new() -> Self {
        // In seconds, close together around half a tick and a whole one.
        let tick = Histogram::new([
            0.001, 0.002, 0.004, 0.006, 0.008, 0.01, 0.012, 0.0167, 0.025, 0.05, 0.1,
        ]);
        let save = Histogram::new([0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0]);
        let (late, resent, save_failures) =
            (Counter::default(), Counter::default(), Counter::default());
        let players = Gauge::default();
        let turned_away = Family::<Why<Turned>, Counter>::default();
        let refused = Family::<Why<Pouring>, Counter>::default();
        // Listed from the start, so that none reads as missing rather than 0.
        for reason in [Turned::Full, Turned::Handshake] {
            drop(turned_away.get_or_create(&why(reason)));
        }
        for reason in [Pouring::TooFast, Pouring::Unseen, Pouring::Busy] {
            drop(refused.get_or_create(&why(reason)));
        }

        let mut registry = Registry::with_prefix("sand");
        registry.register_with_unit(
            "tick",
            "Time to simulate a tick",
            Unit::Seconds,
            tick.clone(),
        );
        registry.register("late_ticks", "Ticks that ran over", late.clone());
        registry.register("players", "Players connected", players.clone());
        registry.register(
            "refused_connections",
            "Connections refused",
            turned_away.clone(),
        );
        registry.register(
            "refused_pours",
            "Pours and buildings refused",
            refused.clone(),
        );
        registry.register(
            "world_resends",
            "Worlds sent again, to a page whose copy differed or fell behind",
            resent.clone(),
        );
        registry.register_with_unit(
            "save",
            "Time to save the world",
            Unit::Seconds,
            save.clone(),
        );
        registry.register(
            "save_failures",
            "Saves of the world that failed",
            save_failures.clone(),
        );

        Self {
            registry: Arc::new(registry),
            tick,
            late,
            players,
            turned_away,
            refused,
            resent,
            save,
            save_failures,
        }
    }

    pub fn ticked(&self, took: Duration) {
        self.tick.observe(took.as_secs_f64());
    }

    pub fn ran_late(&self) {
        self.late.inc();
    }

    pub fn playing(&self) -> Playing {
        self.players.inc();
        Playing(self.players.clone())
    }

    pub fn turned_away(&self, reason: Turned) {
        self.turned_away.get_or_create(&why(reason)).inc();
    }

    /// Count a pour or a building, if it was refused.
    pub fn acted(&self, done: std::result::Result<(), Pouring>) {
        if let Err(reason) = done {
            self.refused.get_or_create(&why(reason)).inc();
        }
    }

    pub fn resent(&self) {
        self.resent.inc();
    }

    pub fn saved(&self, took: Duration, ok: bool) {
        self.save.observe(took.as_secs_f64());
        if !ok {
            self.save_failures.inc();
        }
    }

    /// Answer scrapes of `/metrics` on `listener`, from a thread of its own.
    pub fn serve(&self, listener: TcpListener) -> Result<()> {
        let server = Server::from_listener(listener, None).map_err(Error::other)?;
        let registry = Arc::clone(&self.registry);
        let kind = "application/openmetrics-text; version=1.0.0; charset=utf-8";
        let header = Header::from_bytes("Content-Type", kind)
            .map_err(|()| Error::other("bad content type"))?;
        thread::spawn(move || {
            for request in server.incoming_requests() {
                let mut body = String::new();
                let response = if request.url() != "/metrics" {
                    Response::from_string(body).with_status_code(404)
                } else if text::encode(&mut body, &registry).is_err() {
                    Response::from_string(String::new()).with_status_code(500)
                } else {
                    Response::from_string(body).with_header(header.clone())
                };
                // A scraper that left gets nothing, and will ask again.
                let _ = request.respond(response);
            }
        });
        Ok(())
    }
}
