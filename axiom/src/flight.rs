//! How a ship flies, as Hailey's Gyrosphere did (`HaileysShip.cpp`, at 60 ticks a second, its
//! pixels as centimetres). A push is thrust in that direction. Two assists make it answer like a
//! hand rather than a rocket: the boost gives extra thrust against whatever way it is still going,
//! and the flywheel, a heavy wheel that turns to face the push, takes away sideways drift and
//! trades speed with the ship along it. Each answers with a change of velocity for the tick; the
//! physics moves the ship. No trigonometry: turns are fixed steps.

use glam::Vec2;

pub const HZ: u32 = 60;
pub const DT: f32 = 1.0 / HZ as f32;

pub const RADIUS: f32 = 0.6;
/// A square metre of anything weighs 1.
pub const MASS: f32 = std::f32::consts::PI * RADIUS * RADIUS;
/// How much of its speed off a wall it keeps.
pub const BOUNCE: f32 = 0.4225;
pub const GRAVITY: f32 = 3.0;
pub const THRUST: f32 = 12.0;
/// How much of its own turning is left after a tick: e^(-1/60).
pub const SPIN_KEPT: f32 = 0.983_471_45;

/// The share of the speed the wrong way that the boost takes in a tick: 1 - e^(-3.5/60).
const BOOST: f32 = 0.056_664_5;
/// The most the flywheel changes the ship's speed in a tick, each way.
const GRIP: f32 = 0.05;
/// The flywheel's furthest turn in a tick, a sixtieth of a circle: its cosine and sine.
const TURN: Vec2 = Vec2::new(0.994_521_9, 0.104_528_46);
/// Facing nearly away from where it is wanted, it flips instead: the cosine of 0.8 of a half turn.
const FLIP: f32 = -0.809_017;

/// The change of velocity this tick for a ship moving at `v` and pushed by `push` (no longer than
/// 1), gravity left out. `wheel` is the flywheel's velocity, carried from tick to tick. The
/// engine is off while it is `winding` something up: then the stick is for that.
pub fn fly(wheel: &mut Vec2, push: Vec2, v: Vec2, winding: bool) -> Vec2 {
    let steadied = turn_wheel(wheel, push, v);
    if winding {
        steadied
    } else {
        steadied + thrust(push, v)
    }
}

fn thrust(push: Vec2, v: Vec2) -> Vec2 {
    let gain = push * THRUST * DT;
    let Some(way) = push.try_normalize() else {
        return Vec2::ZERO;
    };
    let forward = gain.length() + v.dot(way);
    gain - way * BOOST * forward.min(0.0)
}

fn turn_wheel(wheel: &mut Vec2, push: Vec2, v: Vec2) -> Vec2 {
    let mut speed = wheel.length();
    let mut facing = wheel.try_normalize().unwrap_or(-Vec2::Y);
    if let Some(wanted) = push.try_normalize().or(v.try_normalize()) {
        facing = turned(facing, wanted);
    }
    let side = facing.perp();
    let drift = -side * v.dot(side).clamp(-GRIP, GRIP);
    let traded = (speed - v.dot(facing)).clamp(-GRIP, GRIP) / 2.0;
    speed -= traded;
    *wheel = facing * speed;
    drift + facing * traded
}

/// `from` turned toward `to` by no more than a tick's turn.
pub(crate) fn turned(from: Vec2, to: Vec2) -> Vec2 {
    let near = from.dot(to);
    if !(FLIP..TURN.x).contains(&near) {
        return to;
    }
    let step = Vec2::new(TURN.x, TURN.y.copysign(from.perp_dot(to)));
    step.rotate(from).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flies in open space for some ticks and answers the velocity.
    fn after(ticks: u32, push: Vec2, mut v: Vec2) -> Vec2 {
        let mut wheel = Vec2::ZERO;
        for _ in 0..ticks {
            v += fly(&mut wheel, push, v, false) - Vec2::Y * GRAVITY * DT;
        }
        v
    }

    #[test]
    fn a_level_push_flies_level() {
        // It sinks while the wheel comes round to the push, a quarter turn in a quarter of a
        // second; from then on the wheel's hold on sideways drift is exactly gravity's pull.
        let (round, later) = (
            after(20, Vec2::X, Vec2::ZERO),
            after(60, Vec2::X, Vec2::ZERO),
        );
        assert!(round.y > -GRAVITY / 4.0, "{round}");
        assert!((later.y - round.y).abs() < 0.01, "{round} {later}");
        assert!(later.x > 9.0 && later.x < 12.5, "{later}");
    }

    #[test]
    fn left_alone_it_sinks_slower_than_a_stone() {
        let v = after(60, Vec2::ZERO, Vec2::ZERO);
        assert!(v.y < -0.5 && v.y > -GRAVITY, "{v}");
    }

    #[test]
    fn pushing_back_stops_it_sooner_than_it_got_going() {
        let mut v = Vec2::new(12.0, 0.0);
        let mut wheel = v;
        let mut ticks = 0;
        while v.x > 0.0 {
            v += fly(&mut wheel, -Vec2::X, v, false);
            ticks += 1;
        }
        assert!((20..45).contains(&ticks), "{ticks}");
    }

    #[test]
    fn the_wheel_turns_a_step_at_a_time_and_flips() {
        let a = turned(Vec2::X, Vec2::Y);
        assert!((a.y - TURN.y).abs() < 1e-6 && a.x > 0.99);
        assert_eq!(turned(Vec2::X, -Vec2::X), -Vec2::X);
        assert_eq!(
            turned(Vec2::X, Vec2::new(0.999, 0.01)),
            Vec2::new(0.999, 0.01)
        );
    }
}
