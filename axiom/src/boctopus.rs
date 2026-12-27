//! The Boctopus, Hailey's enemy that never got a level (`PropEnemy.cpp`, 2006), as it behaved:
//! it hangs asleep until a ship comes near. Then it goes for the nearest it can see, or to where it
//! last saw one, keeps its distance, turns to face it, and lashes out when that is near. On a beam
//! it goes limp, and stays so for a moment after. Its numbers are the full-grown one's, its pixels
//! as centimetres, but it is slower than a ship and rears up before it strikes, so that it can be
//! got away from.
//!
//! Ours: a lash knocks out the engine and whatever is on the beam. Hit hard by something thrown,
//! or thrown at a wall itself, it is dazed for much longer. It hunts only so far from where it
//! sleeps, and when it has struck it goes back there for a while: nobody is beaten without a rest.

use glam::Vec2;

use crate::flight::{turned, DT, GRAVITY, HZ};
use crate::grapple::Moving;
use crate::walls::Walls;

/// How far it sees, and from how near a ship wakes it.
const SIGHT: f32 = 18.0;
const WAKES: f32 = 7.5;
const SPEED: f32 = 4.6;
/// How hard it answers to where it wants to go, a second, and the most it can.
const EAGER: f32 = 4.0;
const STRONG: f32 = 14.0;
/// It goes after nobody further than this from its home.
const OWN: f32 = 12.0;
/// How near it keeps, middle to middle, and how much of that is near enough.
const CLOSE: f32 = 2.55;
const ENOUGH: f32 = 0.6;
/// Nearer a wall than this it is pushed off it.
const WALL: f32 = 1.4;
/// It rears from this near, strikes so long after, and that reaches this far.
const REARS: f32 = 3.0;
pub const WARNING: u32 = 26;
const LASH: f32 = 3.4;
/// Ticks it leaves everyone alone after a lash.
const REST: u32 = 8 * HZ;
/// Ticks it goes on looking where it last saw somebody.
const RECALLS: u32 = 5 * HZ;
/// Ticks it is limp after a beam, and dazed after a blow.
const LIMP: u32 = HZ * 4 / 5;
const DAZED: u32 = HZ * 9 / 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Boctopus {
    /// Which of the loose things it is.
    pub thing: usize,
    pub awake: bool,
    pub facing: Vec2,
    /// Where it last saw a ship, and ticks since.
    seen: Option<Vec2>,
    lost: u32,
    /// Ticks until it moves again, and whether that is from a blow.
    pub limp: u32,
    pub dazed: bool,
    /// Ticks since it reared, or 0; and until it may again.
    pub rearing: u32,
    rest: u32,
    /// Blows it has taken.
    pub hurt: u32,
}

/// What it knows this tick.
pub struct About<'a> {
    pub me: Moving,
    pub home: Vec2,
    /// On somebody's beam.
    pub held: bool,
    /// The ships that are there, by number.
    pub ships: &'a [(usize, Moving)],
    pub walls: &'a Walls,
    pub gates: &'a [u32],
}

/// What it does in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Does {
    /// The change of its velocity; none while it sleeps on its hook.
    pub change: Option<Vec2>,
    pub woke: bool,
    /// The ship it hit, and which way.
    pub hit: Option<(usize, Vec2)>,
}

impl Boctopus {
    pub fn new(thing: usize) -> Boctopus {
        Boctopus {
            thing,
            awake: false,
            facing: -Vec2::Y,
            seen: None,
            lost: 0,
            limp: 0,
            dazed: false,
            rearing: 0,
            rest: 0,
            hurt: 0,
        }
    }

    /// Whether it has struck and leaves everyone alone.
    pub fn is_resting(&self) -> bool {
        self.rest > 0
    }

    pub fn step(&mut self, about: &About) -> Does {
        let me = about.me;
        let sees = |at: Vec2| about.walls.hit(me.at, at, about.gates).is_none();
        let mut near: Vec<_> = (about.ships.iter())
            .map(|(who, ship)| (*who, ship.at, ship.at.distance(me.at)))
            .filter(|(_, at, far)| *far < SIGHT && at.distance(about.home) < OWN)
            .collect();
        near.sort_by(|a, b| a.2.total_cmp(&b.2));
        let prey = near.into_iter().find(|(_, at, _)| sees(*at));
        let mut does = Does::default();
        if !self.awake {
            if !about.held && prey.is_none_or(|p| p.2 > WAKES) {
                return does;
            }
            (self.awake, does.woke) = (true, true);
        }
        if about.held {
            (self.limp, self.rearing) = (self.limp.max(LIMP), 0);
            does.change = Some(-Vec2::Y * GRAVITY * DT);
            return does;
        }
        if self.limp > 0 {
            self.limp -= 1;
            self.dazed &= self.limp > 0;
            does.change = Some((-Vec2::Y * GRAVITY * 0.35 - me.v * 0.8) * DT);
            return does;
        }
        self.rest = self.rest.saturating_sub(1);
        let prey = prey.filter(|_| self.rest == 0);
        match prey {
            _ if self.rest > 0 => self.seen = None,
            Some((_, at, _)) => (self.seen, self.lost) = (Some(at), 0),
            None => self.lost += 1,
        }
        self.seen = self.seen.filter(|_| self.lost < RECALLS);
        let off = self.seen.unwrap_or(about.home) - me.at;
        let (far, way) = (off.length(), off.normalize_or(self.facing));
        let keep = match prey {
            Some(_) => CLOSE,
            None => 0.3,
        };
        let fast = if far > keep {
            SPEED.min((far - keep) * 2.5)
        } else {
            -((keep - ENOUGH - far).max(0.0) * 4.0).min(SPEED)
        };
        let wall = about.walls.off(me.at, about.gates);
        let shy = (WALL - wall.length()).max(0.0) * 5.0;
        let want = way * fast + wall.normalize_or_zero() * shy;
        does.change = Some(((want - me.v) * EAGER).clamp_length_max(STRONG) * DT);
        self.facing = turned(self.facing, way);
        self.lash(prey.map(|(who, at, far)| (who, at - me.at, far)), &mut does);
        does
    }

    /// Rears up, and strikes if whoever it was for is still there.
    fn lash(&mut self, prey: Option<(usize, Vec2, f32)>, does: &mut Does) {
        let before = |off: Vec2| self.facing.dot(off.normalize_or(self.facing)) > 0.5;
        let near = prey.filter(|p| p.2 < REARS && before(p.1));
        if self.rearing == 0 {
            self.rearing = u32::from(near.is_some());
            return;
        }
        self.rearing += 1;
        if self.rearing <= WARNING {
            return;
        }
        (self.rearing, self.rest) = (0, REST);
        let hit = prey.filter(|p| p.2 < LASH && before(p.1));
        does.hit = hit.map(|(who, off, _)| (who, off.normalize_or(Vec2::Y)));
    }

    /// Takes a blow. False if it is dazed from the last one.
    pub fn take(&mut self) -> bool {
        if self.dazed {
            return false;
        }
        self.hurt += 1;
        (self.awake, self.dazed, self.limp, self.rearing) = (true, true, DAZED, 0);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::Arena;

    fn still(at: Vec2) -> Moving {
        Moving { at, v: Vec2::ZERO }
    }

    /// It in the open, a ship standing somewhere, for some ticks: where it gets to, and whom it hit.
    fn run(b: &mut Boctopus, me: &mut Moving, ship: Vec2, ticks: u32, walls: &Walls) -> Vec<u32> {
        let mut hits = Vec::new();
        for t in 0..ticks {
            let does = b.step(&About {
                me: *me,
                home: Vec2::ZERO,
                held: false,
                ships: &[(0, still(ship))],
                walls,
                gates: &[],
            });
            me.v += does.change.unwrap_or_default();
            me.at += me.v * DT;
            hits.extend(does.hit.map(|_| t));
        }
        hits
    }

    #[test]
    fn it_sleeps_wakes_comes_and_lashes_out() {
        let (mut b, mut me) = (Boctopus::new(0), still(Vec2::ZERO));
        let open = Walls::default();
        assert!(run(&mut b, &mut me, Vec2::X * 9.0, 600, &open).is_empty());
        assert!(!b.awake && me.at == Vec2::ZERO, "too far off to wake it");
        let hits = run(&mut b, &mut me, Vec2::X * 6.0, 1500, &open);
        assert!(b.awake && hits.len() > 1, "{b:?} at {}", me.at);
        assert!(hits.windows(2).all(|h| h[1] - h[0] > REST));
    }

    #[test]
    fn whoever_leaves_in_time_is_not_hit() {
        let (mut b, mut me) = (Boctopus::new(0), still(Vec2::ZERO));
        let open = Walls::default();
        while b.rearing == 0 {
            run(&mut b, &mut me, Vec2::X * 5.0, 1, &open);
        }
        assert!(run(&mut b, &mut me, Vec2::X * 9.0, WARNING + 2, &open).is_empty());
        assert!(b.rest > 0, "it struck at nothing");
    }

    #[test]
    fn it_does_not_see_through_rock_and_goes_where_it_last_saw_you() {
        let wall = [(4.0, -9.0), (5.0, -9.0), (5.0, 9.0), (4.0, 9.0)].map(Vec2::from);
        let arena = Arena {
            rocks: vec![wall.to_vec()],
            ..Arena::default()
        };
        let walls = Walls::new(&arena);
        let (mut b, mut me) = (Boctopus::new(0), still(Vec2::ZERO));
        run(&mut b, &mut me, Vec2::X * 6.5, 60, &walls);
        assert!(!b.awake);
        run(&mut b, &mut me, Vec2::new(0.0, 7.0), 10, &walls);
        assert!(b.awake);
        run(&mut b, &mut me, Vec2::X * 9.0, 200, &walls);
        assert!(me.at.distance(Vec2::new(0.0, 7.0)) < 1.0, "{}", me.at);
        run(&mut b, &mut me, Vec2::X * 9.0, 600, &walls);
        assert!(me.at.length() < 1.0, "home again: {}", me.at);
    }

    #[test]
    fn a_blow_dazes_it_and_counts_once() {
        let mut b = Boctopus::new(0);
        assert!(b.take() && !b.take() && b.hurt == 1);
        let mut me = still(Vec2::ZERO);
        run(&mut b, &mut me, Vec2::X * 2.0, DAZED, &Walls::default());
        assert!(!b.dazed && b.take());
    }
}
