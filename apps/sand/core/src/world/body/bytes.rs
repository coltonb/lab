//! Bodies as bytes, for a saved world and for a page that joins. Every number is
//! kept exactly, so that a copy goes on just as the world it is of. Numbers are
//! little-endian: how good the drills are, how many bodies, then each.

use std::collections::BTreeMap;

use rapier2d::prelude::{Rotation, Vector};

use super::{Body, Drills, Kind};

pub(super) fn encode(bodies: &[Body], drills: Drills, out: &mut Vec<u8>) {
    out.extend(drills.bytes());
    push_count(out, bodies.len());
    for body in bodies {
        out.extend([body.kind as u8, body.setting, body.still]);
        out.extend(body.drilled.to_le_bytes());
        out.push(body.wait);
        for number in body.motion() {
            out.extend(number.to_le_bytes());
        }
        push_count(out, body.cells.len());
        for cell in &body.cells {
            out.extend(cell.x.to_le_bytes());
            out.extend(cell.y.to_le_bytes());
        }
        push_count(out, body.stamped.len());
        for (&at, &cell) in &body.stamped {
            push_count(out, at);
            push_count(out, cell);
        }
        out.push(u8::from(body.rests_on.is_some()));
        if let Some(under) = &body.rests_on {
            push_count(out, under.len());
            for &(x, y) in under {
                out.extend(x.to_le_bytes());
                out.extend(y.to_le_bytes());
            }
        }
    }
}

/// The bodies at the start of `bytes`, taken off it, for a grid of `places`
/// cells. Nothing if they aren't whole, or don't make sense. A count is never
/// trusted with more room than the bytes after it could fill.
pub(super) fn decode(bytes: &mut &[u8], places: usize) -> Option<(Vec<Body>, Drills)> {
    let drills = Drills::from_bytes(take(bytes)?)?;
    let bodies = (0..count(bytes)?)
        .map(|_| body(bytes, places))
        .collect::<Option<_>>()?;
    Some((bodies, drills))
}

fn body(bytes: &mut &[u8], places: usize) -> Option<Body> {
    let [kind, setting, still] = take(bytes)?;
    let kind = [Kind::Glass, Kind::Drill]
        .into_iter()
        .find(|&k| k as u8 == kind)?;
    let drilled = u16::from_le_bytes(take(bytes)?);
    let [wait] = take(bytes)?;
    let [x, y, re, im, vx, vy, spin, was_x, was_y, was_turn] = {
        let mut numbers = [0.0; 10];
        for slot in &mut numbers {
            *slot = number(bytes)?;
        }
        numbers
    };
    let cells: Vec<Vector> = (0..count(bytes)?)
        .map(|_| Some(Vector::new(number(bytes)?, number(bytes)?)))
        .collect::<Option<_>>()?;
    let stamped: BTreeMap<usize, usize> = (0..count(bytes)?)
        .map(|_| {
            let (at, cell) = (count(bytes)?, count(bytes)?);
            (at < places && cell < cells.len()).then_some((at, cell))
        })
        .collect::<Option<_>>()?;
    let rests_on = match take(bytes)? {
        [0] => None,
        [1] => Some(
            (0..count(bytes)?)
                .map(|_| Some((whole(bytes)?, whole(bytes)?)))
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    };
    if cells.is_empty() {
        return None;
    }
    let reach = Body::reach_of(&cells);
    Some(Body {
        kind,
        cells,
        at: Vector::new(x, y),
        turn: Rotation::from_cos_sin_unchecked(re, im),
        velocity: Vector::new(vx, vy),
        spin,
        still,
        was: (Vector::new(was_x, was_y), was_turn),
        rests_on,
        reach,
        setting,
        drilled,
        wait,
        stamped,
    })
}

/// A count or a place. A grid has far fewer than a `u32` counts.
fn push_count(out: &mut Vec<u8>, count: usize) {
    out.extend(u32::try_from(count).unwrap_or_default().to_le_bytes());
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (first, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*first)
}

fn count(bytes: &mut &[u8]) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(take(bytes)?)).ok()
}

fn whole(bytes: &mut &[u8]) -> Option<i32> {
    take(bytes).map(i32::from_le_bytes)
}

fn number(bytes: &mut &[u8]) -> Option<f32> {
    Some(f32::from_le_bytes(take(bytes)?)).filter(|number| number.is_finite())
}
