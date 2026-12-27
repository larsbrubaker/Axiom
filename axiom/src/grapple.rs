//! The grapple: a stiff beam from a ship to a loose thing, as Hailey had it. It takes hold of the
//! best thing in reach, eases to its own length, and from then on ship and thing swing round each
//! other by their weights. Swirling the stick winds them up: gravity lets go, drift stops, and
//! they spin faster and faster. Letting go throws the thing, harder than it was going; wound up
//! and pushing somewhere, it waits for the moment the thing is headed that way.
//!
//! Ours adds one thing: holding the button winds too, since a tilted phone or a swipe cannot
//! swirl. `sim` says who holds what; here is what a beam does in a tick.

use glam::Vec2;

use crate::flight::{DT, GRAVITY, MASS};

/// How far it reaches, and how long it likes to be, centre to centre.
pub const REACH: f32 = 2.4;
const LENGTH: f32 = 1.95;
/// A push within this of a thing's direction points at it: the cosine of 45 degrees.
const AIM: f32 = 0.707;

/// Samples of the stick a swirl is read from: half a second.
pub const SAMPLES: usize = 30;
/// What the sum over them is measured against, and how much of that is a swirl.
const FULL_SWIRL: f32 = 13.0;
const SWIRL: f32 = 0.26;

/// Turning at this much of the fastest it can be wound, a throw is aimed, if the push is more
/// than half.
const AIMED: f32 = 0.9;
const AIMED_PUSH: f32 = 0.5;

/// What a thing that can be grappled weighs and how it takes to being wound up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub radius: f32,
    pub mass: f32,
    pub bounce: f32,
    /// Turning slower than this, radians a second, a swirl does nothing yet.
    pub wind_from: f32,
    /// And it winds no faster than this.
    pub wind_to: f32,
    pub wind_force: f32,
    /// How turning is resisted: below `wind_from`, above it, and above it against a swirl.
    pub resist: [f32; 3],
    /// How quickly the pair's drift stops while winding, a second.
    pub settle: f32,
    /// What a throw adds, as a share of the speed.
    pub kick: f32,
}

/// Keep Away's ball.
pub const KEEP_AWAY_BALL: Kind = Kind {
    radius: 0.34,
    mass: std::f32::consts::PI * 0.34 * 0.34,
    bounce: 0.455,
    wind_from: 2.9,
    wind_to: 12.56,
    wind_force: 8.0,
    resist: [0.16, 0.03, 1.8],
    settle: 3.0,
    kick: 0.5048,
};

/// A side's core: nearly as heavy as a ship, so it is slow to haul and does not fly far.
pub const CORE: Kind = Kind {
    radius: 0.46,
    mass: 0.85,
    bounce: 0.25,
    wind_to: 10.0,
    kick: 0.3,
    ..KEEP_AWAY_BALL
};

pub const BOMB: Kind = Kind {
    radius: 0.38,
    bounce: 0.3,
    ..KEEP_AWAY_BALL
};

pub const BIG_BOMB: Kind = Kind {
    radius: 0.62,
    mass: 0.8,
    bounce: 0.2,
    wind_to: 10.0,
    ..KEEP_AWAY_BALL
};

/// Light and easily broken.
pub const CRYSTAL: Kind = Kind {
    radius: 0.42,
    bounce: 0.2,
    ..KEEP_AWAY_BALL
};

/// What breaks gates: heavy, and it can be thrown hard.
pub const RAM: Kind = Kind {
    radius: 0.52,
    mass: 0.75,
    bounce: 0.25,
    wind_to: 10.5,
    wind_force: 9.0,
    kick: 0.5,
    ..KEEP_AWAY_BALL
};

pub const EMBER: Kind = Kind {
    radius: 0.40,
    bounce: 0.1,
    ..KEEP_AWAY_BALL
};

/// Power for a dead lamp.
pub const CELL: Kind = Kind {
    radius: 0.44,
    mass: 0.55,
    bounce: 0.25,
    ..KEEP_AWAY_BALL
};

/// The mine's heart: heavier than a ship, so that it is flown as much by it as with it.
pub const HEART: Kind = Kind {
    radius: 0.74,
    mass: 1.35,
    bounce: 0.15,
    wind_to: 7.0,
    kick: 0.2,
    ..KEEP_AWAY_BALL
};

pub const BOCTOPUS: Kind = Kind {
    radius: 0.56,
    mass: 0.60,
    bounce: 0.3,
    wind_to: 10.5,
    kick: 0.5,
    ..KEEP_AWAY_BALL
};

/// A ship on another's beam. Two of a weight swing round each other.
pub const SHIP: Kind = Kind {
    radius: crate::flight::RADIUS,
    mass: MASS,
    bounce: crate::flight::BOUNCE,
    wind_to: 8.5,
    wind_force: 20.0,
    kick: 0.8,
    ..KEEP_AWAY_BALL
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moving {
    pub at: Vec2,
    pub v: Vec2,
}

/// The ship and the thing on its beam, seen from the ship.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    ship: Moving,
    thing: Moving,
    /// Toward the thing, and a quarter turn on from that.
    way: Vec2,
    side: Vec2,
    apart: f32,
}

impl Pair {
    pub fn new(ship: Moving, thing: Moving) -> Pair {
        let between = thing.at - ship.at;
        let way = between.try_normalize().unwrap_or(-Vec2::Y);
        Pair {
            ship,
            thing,
            way,
            side: way.perp(),
            apart: between.length().max(0.05),
        }
    }

    fn relative(&self) -> Vec2 {
        self.thing.v - self.ship.v
    }

    /// How fast the thing goes round the ship, radians a second, anticlockwise.
    pub fn turning(&self) -> f32 {
        self.relative().dot(self.side) / self.apart
    }

    /// The way to wind them that they go already, or that `push` suggests.
    pub fn way_round(&self, push: Vec2) -> f32 {
        match self.turning() {
            w if w.abs() > 0.4 => w.signum(),
            _ if self.way.perp_dot(push) < -0.1 => -1.0,
            _ => 1.0,
        }
    }

    /// The beam's pull on ship and thing this tick, as changes of velocity. `length` is the
    /// beam's, carried on.
    pub fn pull(&self, length: &mut f32, kind: &Kind) -> (Vec2, Vec2) {
        let soon = self.thing.at - self.ship.at + self.relative() * DT;
        let soon = soon.length();
        if *length > LENGTH && soon < *length {
            *length = soon.max(LENGTH);
        } else if *length < LENGTH && soon > *length {
            *length = soon.min(LENGTH);
        }
        self.share(self.way * (*length - soon) / DT, kind)
    }

    /// A change in how they move past each other, shared by weight so that the pair as a whole
    /// is not moved.
    fn share(&self, change: Vec2, kind: &Kind) -> (Vec2, Vec2) {
        let both = MASS + kind.mass;
        (-change * kind.mass / both, change * MASS / both)
    }

    /// The same force on each, opposite ways: a pure turn.
    fn twist(&self, force: f32, kind: &Kind) -> (Vec2, Vec2) {
        let f = self.side * force * DT;
        (-f / MASS, f / kind.mass)
    }

    /// What winding, and not winding, does. `swirl` is the way asked for (1 anticlockwise, -1, or
    /// 0 for neither); `held` when it is the button that asks, which needs no head start. Answers
    /// the changes of velocity, and the way they are really being wound.
    pub fn wind(&self, swirl: f32, held: bool, kind: &Kind) -> (Vec2, Vec2, f32) {
        let turning = self.turning();
        let fast = turning.abs() > kind.wind_from;
        let active = if swirl != 0.0 && (held || (fast && turning * swirl > 0.0)) {
            swirl
        } else {
            0.0
        };
        let resist = match fast {
            false => kind.resist[0],
            true if turning * swirl < 0.0 => kind.resist[2],
            true => kind.resist[1],
        };
        let past = turning * self.apart;
        let (mut ship, mut thing) = self.twist(-past * resist, kind);
        if active != 0.0 {
            let drift =
                (self.ship.v * MASS + self.thing.v * kind.mass) / (MASS + kind.mass) * kind.settle;
            let float = Vec2::Y * GRAVITY * DT - drift * DT;
            ship += float;
            thing += float;
            if turning * active < kind.wind_to {
                let (s, t) = self.twist(active * kind.wind_force, kind);
                ship += s;
                thing += t;
            }
        }
        (ship, thing, active)
    }

    /// Whether letting go now should wait and aim along `push`.
    pub fn aims(&self, push: Vec2, kind: &Kind) -> bool {
        self.turning().abs() > kind.wind_to * AIMED && push.length() > AIMED_PUSH
    }

    /// The thing's change of velocity when it is let go of at once: along the way it swings.
    pub fn toss(&self, kind: &Kind) -> Vec2 {
        self.side * self.relative().dot(self.side) * kind.kick
    }
}

/// A throw waiting for its moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aimed {
    pub toward: Vec2,
    /// Which way they were being wound, and go on being.
    pub swirl: f32,
    /// How the thing was going past the ship a tick ago.
    last: Vec2,
}

impl Aimed {
    pub fn new(pair: &Pair, toward: Vec2, swirl: f32) -> Aimed {
        Aimed {
            toward,
            swirl,
            last: pair.relative(),
        }
    }

    /// The thing's change of velocity if this is the moment: it has just swung past the aim, or
    /// something has knocked the spin out of it.
    pub fn moment(&mut self, pair: &Pair, kind: &Kind) -> Option<Vec2> {
        let (old, now) = (self.last, pair.relative());
        let past = old.perp_dot(self.toward) * self.toward.perp_dot(now) >= 0.0;
        self.last = now;
        let now =
            (past && old.dot(self.toward) > 0.0) || pair.turning().abs() <= kind.wind_to * AIMED;
        now.then_some(pair.thing.v * kind.kick)
    }
}

/// Which of `things` a ship at `at` pushing along `push` takes hold of: the one nearest the line
/// it points along, or pointing at nothing, the nearest.
pub fn best(at: Vec2, push: Vec2, things: impl Iterator<Item = Vec2>) -> Option<usize> {
    let mut found: Option<(bool, f32, usize)> = None;
    for (i, thing) in things.enumerate() {
        let to = thing - at;
        let away = to.length();
        if away > REACH {
            continue;
        }
        let aim = push.try_normalize().filter(|p| to.dot(*p) >= AIM * away);
        let score = aim.map_or(away, |p| to.perp_dot(p).abs());
        let better = found.is_none_or(|(aimed, s, _)| match (aim.is_some(), aimed) {
            (true, false) => true,
            (false, true) => false,
            _ => score < s,
        });
        if better {
            found = Some((aim.is_some(), score, i));
        }
    }
    found.map(|(_, _, i)| i)
}

/// The way a stick is being swirled, 1 anticlockwise, -1 clockwise or 0, from its last samples,
/// the oldest at `oldest`: the area it swept, later sweeps counting more.
pub fn swirl(samples: &[Vec2; SAMPLES], oldest: usize) -> f32 {
    let at = |i: usize| samples[(oldest + i) % SAMPLES];
    let swept: f32 = (0..SAMPLES - 1)
        .map(|i| at(i).perp_dot(at(i + 1)) * (0.75 + 0.25 * i as f32 / (SAMPLES - 1) as f32))
        .sum();
    match (swept / FULL_SWIRL).clamp(-1.0, 1.0) {
        s if s > SWIRL => 1.0,
        s if s < -SWIRL => -1.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BALL: Kind = KEEP_AWAY_BALL;

    fn pair(at: Vec2, v: Vec2) -> Pair {
        Pair::new(Moving::default(), Moving { at, v })
    }

    #[test]
    fn it_takes_what_it_points_at_before_what_is_near() {
        let things = [
            Vec2::new(-0.9, 0.0),
            Vec2::new(1.8, 0.2),
            Vec2::new(3.0, 0.0),
        ];
        let of = |push| best(Vec2::ZERO, push, things.into_iter());
        assert_eq!(of(Vec2::X), Some(1));
        assert_eq!(of(Vec2::ZERO), Some(0));
        assert_eq!(of(Vec2::Y), Some(0));
        assert_eq!(best(Vec2::splat(9.0), Vec2::X, things.into_iter()), None);
    }

    #[test]
    fn a_circled_stick_is_a_swirl_and_a_steady_one_is_not() {
        let circle = |way: f32| {
            std::array::from_fn(|i| Vec2::from_angle(way * i as f32 * std::f32::consts::TAU / 30.0))
        };
        assert_eq!(swirl(&circle(1.0), 0), 1.0);
        assert_eq!(swirl(&circle(-1.0), 0), -1.0);
        assert_eq!(swirl(&[Vec2::X; SAMPLES], 7), 0.0);
    }

    #[test]
    fn the_beam_moves_neither_end_more_than_its_weight_says() {
        let p = pair(Vec2::X * 2.2, Vec2::X * 3.0);
        let (ship, thing) = p.pull(&mut 2.2, &BALL);
        let sum = ship * MASS + thing * BALL.mass;
        assert!(sum.length() < 1e-5 && thing.x < 0.0, "{ship} {thing}");
    }

    #[test]
    fn an_aimed_throw_waits_for_the_aim() {
        // Round anticlockwise at 13 radians a second, thrown at a point straight up.
        let at = |a: f32| {
            pair(
                Vec2::from_angle(a) * 1.95,
                Vec2::from_angle(a).perp() * 25.4,
            )
        };
        let first = at(-1.0);
        assert!(first.aims(Vec2::Y, &BALL));
        let mut aimed = Aimed::new(&first, Vec2::Y, 1.0);
        let mut a = -1.0f32;
        let kick = loop {
            a += 13.0 * DT;
            if let Some(kick) = aimed.moment(&at(a), &BALL) {
                break kick;
            }
            assert!(a < 1.0, "it never let go");
        };
        assert!(kick.y > 12.0 && kick.x.abs() < 3.0, "{kick}");
    }
}
