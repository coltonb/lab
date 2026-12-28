//! Glass is rigid: cells of it that touch fall as one piece, without turning,
//! and break into shards.

use super::Material::{Glass, Shards};
use super::motion::{CELL, FASTEST, GRAVITY};
use super::{Kind, World};

/// A piece landing this fast breaks all over.
const BREAKS: i8 = 2 * CELL;
/// Sets the numbers drawn for breaking apart from a cell's others.
const DRAWS: u32 = 0x4000_0000;
/// How fast shards fly, across at most, and up.
const FLY: (i8, i8) = (12, 8);

impl World {
    /// Turn a cell of glass into a flying shard.
    pub(super) fn shatter(&mut self, at: usize) {
        self.draw_for(at, DRAWS);
        self.set(at, Shards);
        let across = self.spray(FLY.0);
        self.cells[at].velocity = (across, -FLY.1);
    }

    /// Break the glass within a cell of `at`.
    pub(super) fn crack(&mut self, at: usize) {
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(other) = self.offset(at, dx, dy)
                    && self.cells[other].material == Glass
                {
                    self.shatter(other);
                }
            }
        }
    }

    /// Move each piece of glass that was looked at this tick.
    pub(super) fn drop_glass(&mut self) {
        let mut glass = std::mem::take(&mut self.glass);
        let mut reached = Vec::new();
        for &start in &glass {
            if self.seen[start] || self.cells[start].material != Glass {
                continue;
            }
            let piece = self.piece(start);
            reached.extend_from_slice(&piece);
            self.drop_piece(piece, &mut reached);
        }
        for at in reached {
            self.seen[at] = false;
        }
        glass.clear();
        self.glass = glass;
    }

    /// The glass joined to `start`, from the bottom up.
    fn piece(&mut self, start: usize) -> Vec<usize> {
        let mut piece = vec![start];
        self.seen[start] = true;
        let mut next = 0;
        while let Some(&at) = piece.get(next) {
            next += 1;
            for other in self.neighbours(at) {
                if !self.seen[other] && self.cells[other].material == Glass {
                    self.seen[other] = true;
                    piece.push(other);
                }
            }
        }
        piece.sort_unstable_by(|a, b| b.cmp(a));
        piece
    }

    /// Whether anything holds a piece up: a solid, a grain or the edge.
    fn held(&self, piece: &[usize]) -> bool {
        piece.iter().any(|&at| {
            self.offset(at, 0, 1).is_none_or(|below| {
                let under = self.cells[below].material;
                under != Glass && matches!(under.kind(), Kind::Solid | Kind::Grain)
            })
        })
    }

    /// Let a piece fall as far as its speed takes it, and break it if it lands
    /// hard.
    fn drop_piece(&mut self, mut piece: Vec<usize>, reached: &mut Vec<usize>) {
        let was = piece.iter().map(|&at| self.cells[at].velocity.1).max();
        let was = was.unwrap_or_default();
        let held = self.held(&piece);
        if held && was == 0 {
            return;
        }
        let speed = if was == 0 {
            CELL
        } else {
            was.saturating_add(GRAVITY).min(FASTEST)
        };
        let mut landed = held;
        for _ in 0..speed / CELL {
            if landed {
                break;
            }
            for at in &mut piece {
                // Falling, so there is a row below.
                let below = *at + self.width;
                self.swap(*at, below);
                *at = below;
                self.seen[below] = true;
                reached.push(below);
            }
            landed = self.held(&piece);
        }
        for &at in &piece {
            self.cells[at].velocity = (0, if landed { 0 } else { speed });
            self.wake(at);
        }
        if landed && speed >= BREAKS {
            for &at in &piece {
                self.shatter(at);
            }
        }
    }
}
