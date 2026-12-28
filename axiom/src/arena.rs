//! A place to play in, read from a text file in `levels/`, a thing on a line: metres, x right,
//! y up. Rock is polygons; everything else is where something stands. `scripts/import_level.py`
//! writes these files from the original's.
//!
//! - `name ...`
//! - `rock x y x y ...`: solid rock's outline. Pieces may overlap.
//! - `pad x y  x y ...`: a launch pad: where it stands, and its solid outline.
//! - `lamp x y  x y ...`: a projector, the same way.
//! - `start x y`: where a ship begins, on its pad. In seat order.
//! - `ball x y`: where the ball begins.
//! - `core x y`: a side's base, where its core hangs. In side order.
//! - `hoop x y`: the middle of a hoop to throw a ball down through; its rim is solid.
//! - `circle x y`: the middle of the ring nobody may touch.
//! - `bomb x y`, `big x y`, `emp x y`: where one hangs.
//! - `drop x y`: the furnace or the cooler, where a mission's things are brought.
//! - `crystal x y`, `ram x y`, `vent x y`: one to haul, the one to throw, where embers fall from.
//! - `cell x y`, `charge x y`, `heart x y`: a lamp's power, what blows gates up, the heavy one.
//! - `socket x y`: a dead lamp a cell belongs in. `beacon x y`: a place to fly through.
//! - `boctopus x y`: where one sleeps.
//! - `gate x y  x y ...`: a gate, like a pad.
//! - `via x y`: a way round that the second ship of a side may take: not the shortest.
//! - `zone x y ...`: the outline of where the ball earns the bonus; `ring x y`: the ring round it.
//! - `light x y z  reach strength  r g b`: a lamp in the cavern, for the picture only.

use glam::{Vec2, Vec3};

use crate::mode::Mode;
use crate::rules::{Field, Lot, What, RIM};

pub type Outline = Vec<Vec2>;

/// Something solid that is not rock.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub at: Vec2,
    pub outline: Outline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub at: Vec3,
    pub reach: f32,
    pub strength: f32,
    pub color: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arena {
    pub name: String,
    pub rocks: Vec<Outline>,
    pub pads: Vec<Fixture>,
    pub lamps: Vec<Fixture>,
    pub starts: Vec<Vec2>,
    pub ball: Vec2,
    pub cores: Vec<Vec2>,
    pub via: Option<Vec2>,
    pub hoop: Option<Vec2>,
    pub circle: Option<Vec2>,
    pub bombs: Vec<(What, Vec2)>,
    /// A mission's things, where they are brought, where embers fall from, and its gates.
    pub cargo: Vec<(What, Vec2)>,
    pub drop: Option<Vec2>,
    pub vents: Vec<Vec2>,
    pub sockets: Vec<Vec2>,
    pub beacons: Vec<Vec2>,
    pub gates: Vec<Fixture>,
    /// The two ends of the hoop's rim, as it is cut by the ships' plane.
    pub(crate) rim: Vec<Outline>,
    /// The rock all round it, where whatever is open runs out of level: four slabs.
    pub(crate) ends: Vec<Outline>,
    pub zone: Outline,
    pub ring: Option<Vec2>,
    pub lights: Vec<Light>,
}

/// All of a cavern is rock this near its outer edge, drawn and solid.
pub const WALL: f32 = 2.5;

/// The slabs round a box: from `WALL` inside it to well outside.
fn ends(low: Vec2, high: Vec2) -> Vec<Outline> {
    const THICK: f32 = 12.0;
    let (l, h) = (low + WALL, high - WALL);
    let (out_l, out_h) = (l - THICK, h + THICK);
    let slab = |a: Vec2, b: Vec2| vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)];
    vec![
        slab(out_l, Vec2::new(l.x, out_h.y)),
        slab(Vec2::new(h.x, out_l.y), out_h),
        slab(out_l, Vec2::new(out_h.x, l.y)),
        slab(Vec2::new(out_l.x, h.y), out_h),
    ]
}

const ROUND_ONE: &str = include_str!("../levels/round_one.arena");
const TWIN_FURNACES: &str = include_str!("../levels/twin_furnaces.arena");
const HIGH_COURT: &str = include_str!("../levels/high_court.arena");
const THE_CIRCLE: &str = include_str!("../levels/the_circle.arena");
const POWDER_KEEP: &str = include_str!("../levels/powder_keep.arena");

impl Arena {
    /// The first of the original's Keep Away arenas for four.
    pub fn round_one() -> Arena {
        Arena::read(ROUND_ONE).expect("a level that ships with the game reads")
    }

    /// Where a game is played.
    pub fn of(mode: Mode) -> Arena {
        let text = match mode {
            Mode::KeepAway => ROUND_ONE,
            Mode::Flag => TWIN_FURNACES,
            Mode::Hoops => HIGH_COURT,
            Mode::Sumo => THE_CIRCLE,
            Mode::Bombs => POWDER_KEEP,
            Mode::Mine(_) => mode.mission().map_or(ROUND_ONE, |m| m.level),
        };
        Arena::read(text).expect("a level that ships with the game reads")
    }

    /// What is loose in it at the start.
    pub fn lots(&self, mode: Mode) -> Vec<Lot> {
        /// Embers at a time.
        const EMBERS: usize = 3;
        let all = |things: &[(What, Vec2)]| things.iter().map(|b| Lot::new(b.0, b.1)).collect();
        match mode {
            Mode::Mine(_) => {
                let vents = self.vents.iter().take(EMBERS);
                let embers = vents.map(|at| Lot::new(What::Ember, *at));
                embers.chain(all(&self.cargo)).collect()
            }
            Mode::KeepAway | Mode::Hoops => vec![Lot::new(What::Ball, self.ball)],
            Mode::Sumo => Vec::new(),
            Mode::Bombs => all(&self.bombs),
            Mode::Flag => (self.cores.iter().enumerate())
                .map(|(side, home)| Lot::new(What::Core(side), *home))
                .collect(),
        }
    }

    /// The places in it the rules go by.
    pub fn field(&self) -> Field {
        Field {
            zone: self.zone.clone(),
            hoop: self.hoop,
            ring: self.circle,
            drop: self.drop,
            vents: self.vents.clone(),
            sockets: self.sockets.clone(),
            beacons: self.beacons.clone(),
            gates: self.gates.iter().map(|g| g.outline.clone()).collect(),
        }
    }

    /// Reads a level, or says which line is wrong.
    pub fn read(text: &str) -> Result<Arena, String> {
        let mut arena = Arena::default();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let wrong = |why: &str| format!("line {}: {word}: {why}", i + 1);
            if word == "name" {
                arena.name = rest.to_string();
                continue;
            }
            let n = rest
                .split_whitespace()
                .map(|n| n.parse::<f32>().ok().filter(|n| n.is_finite()))
                .collect::<Option<Vec<f32>>>()
                .ok_or_else(|| wrong("not all numbers"))?;
            let points = |n: &[f32]| -> Result<Outline, String> {
                if n.len() < 6 || !n.len().is_multiple_of(2) {
                    return Err(wrong("an outline is three or more points"));
                }
                Ok(anticlockwise(
                    n.as_chunks()
                        .0
                        .iter()
                        .map(|&[x, y]| Vec2::new(x, y))
                        .collect(),
                ))
            };
            let point = || match n[..] {
                [x, y] => Ok(Vec2::new(x, y)),
                _ => Err(wrong("a place is x and y")),
            };
            let fixture = || {
                let (at, rest) = n.split_at_checked(2).ok_or(wrong("a place is missing"))?;
                Ok::<_, String>(Fixture {
                    at: Vec2::new(at[0], at[1]),
                    outline: points(rest)?,
                })
            };
            match word {
                "rock" => arena.rocks.push(points(&n)?),
                "pad" => arena.pads.push(fixture()?),
                "lamp" => arena.lamps.push(fixture()?),
                "start" => arena.starts.push(point()?),
                "via" => arena.via = Some(point()?),
                "core" => arena.cores.push(point()?),
                "ball" => arena.ball = point()?,
                "hoop" => {
                    let at = point()?;
                    arena.hoop = Some(at);
                    arena.rim = [-RIM, RIM].map(|x| post(at + Vec2::X * x)).to_vec();
                }
                "circle" => arena.circle = Some(point()?),
                "bomb" => arena.bombs.push((What::Bomb, point()?)),
                "big" => arena.bombs.push((What::BigBomb, point()?)),
                "emp" => arena.bombs.push((What::Emp, point()?)),
                "crystal" => arena.cargo.push((What::Crystal, point()?)),
                "ram" => arena.cargo.push((What::Ram, point()?)),
                "cell" => arena.cargo.push((What::Cell, point()?)),
                "charge" => arena.cargo.push((What::Charge, point()?)),
                "heart" => arena.cargo.push((What::Heart, point()?)),
                "boctopus" => arena.cargo.push((What::Boctopus, point()?)),
                "socket" => arena.sockets.push(point()?),
                "beacon" => arena.beacons.push(point()?),
                "drop" => arena.drop = Some(point()?),
                "vent" => arena.vents.push(point()?),
                "gate" => arena.gates.push(fixture()?),
                "zone" => arena.zone = points(&n)?,
                "ring" => arena.ring = Some(point()?),
                "light" => match n[..] {
                    [x, y, z, reach, strength, r, g, b] => arena.lights.push(Light {
                        at: Vec3::new(x, y, z),
                        reach,
                        strength,
                        color: Vec3::new(r, g, b),
                    }),
                    _ => return Err(wrong("a light is eight numbers")),
                },
                _ => return Err(wrong("no such thing")),
            }
        }
        let (low, high) = arena.bounds();
        arena.ends = ends(low, high);
        match () {
            _ if arena.rocks.is_empty() => Err("a level needs rock".into()),
            _ if arena.starts.is_empty() => Err("a level needs somewhere to start".into()),
            _ => Ok(arena),
        }
    }

    /// Every solid outline: rock, the slabs round it, pads, lamps and a hoop's rim.
    pub fn solids(&self) -> impl Iterator<Item = &Outline> {
        let fixtures = self.pads.iter().chain(&self.lamps).map(|f| &f.outline);
        let rocks = self.rocks.iter().chain(&self.ends);
        rocks.chain(fixtures).chain(&self.rim)
    }

    /// Its middle, and how far its corners are from that.
    pub fn ground(&self) -> (Vec3, f32) {
        let (low, high) = self.bounds();
        (((low + high) / 2.0).extend(0.0), low.distance(high) / 2.0)
    }

    /// The corners of a box round all the rock.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let all = self.rocks.iter().flatten();
        all.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(low, high), p| {
            (low.min(*p), high.max(*p))
        })
    }

    /// How far `p` is into the rock (above 0) or from it (below 0).
    pub fn depth(&self, p: Vec2) -> f32 {
        let deepest = self.rocks.iter().map(|r| depth(r, p));
        deepest.fold(f32::NEG_INFINITY, f32::max)
    }
}

/// How far `p` is inside `outline` (above 0) or outside it (below 0).
pub fn depth(outline: &[Vec2], p: Vec2) -> f32 {
    let mut near = f32::INFINITY;
    let ends = outline.iter().zip(outline.iter().cycle().skip(1));
    for (a, b) in ends {
        let along = *b - *a;
        let t = ((p - *a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
        near = near.min(p.distance_squared(*a + along * t));
    }
    near.sqrt() * if inside(outline, p) { 1.0 } else { -1.0 }
}

pub fn inside(outline: &[Vec2], p: Vec2) -> bool {
    let ends = outline.iter().zip(outline.iter().cycle().skip(1));
    let crossings = ends.filter(|(a, b)| {
        (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
    });
    crossings.count() % 2 == 1
}

/// How thick a hoop's rim is, half across.
pub const POST: f32 = 0.15;

fn post(at: Vec2) -> Outline {
    const R: f32 = POST * std::f32::consts::FRAC_1_SQRT_2;
    let round = [(POST, 0.0), (R, R), (0.0, POST), (-R, R)].map(Vec2::from);
    let back = round.map(|p| -p);
    round.into_iter().chain(back).map(|p| at + p).collect()
}

/// The physics takes a loop's solid side from the way it winds.
fn anticlockwise(mut points: Outline) -> Outline {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    if ends.map(|(a, b)| a.perp_dot(*b)).sum::<f32>() < 0.0 {
        points.reverse();
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_level_is_whole() {
        let a = Arena::round_one();
        assert_eq!(a.name, "The Round One");
        assert_eq!((a.starts.len(), a.pads.len(), a.lamps.len()), (4, 4, 2));
        assert!(a.ring.is_some() && a.zone.len() >= 6 && a.lights.len() == 4);
        for at in a.starts.iter().chain([&a.ball]) {
            assert!(a.depth(*at) < -0.6, "{at} is in the open");
        }
        // The rock closes the arena: nothing gets out past it.
        assert!(a.depth(Vec2::new(-17.0, 0.0)) > 0.0 && a.depth(Vec2::new(0.0, 18.0)) > 0.0);
    }

    #[test]
    fn a_side_has_the_same_ground_as_the_other() {
        let a = Arena::of(Mode::Flag);
        assert_eq!((a.starts.len(), a.cores.len()), (4, 2));
        let there = |p: Vec2| Vec2::new(-p.x, p.y);
        assert!(a.cores[0].distance(there(a.cores[1])) < 0.01);
        assert!(a.starts[0].distance(there(a.starts[1])) < 0.01);
        for i in 0..4000 {
            let p = Vec2::new((i % 80) as f32 * 0.3, (i / 80) as f32 * 0.4 - 10.0);
            let (here, there) = (a.depth(p), a.depth(there(p)));
            assert!((here - there).abs() < 0.02, "{p}: {here} and {there}");
        }
        for at in a.starts.iter().chain(&a.cores) {
            assert!(a.depth(*at) < -0.7, "{at} is in the open");
        }
    }

    #[test]
    fn every_game_has_a_place_with_all_it_needs() {
        for mode in Mode::all() {
            let (a, lots) = (Arena::of(mode), Arena::of(mode).lots(mode));
            assert_eq!(a.starts.len(), 4, "{mode:?}");
            for at in a.starts.iter().chain(lots.iter().map(|l| &l.home)) {
                let mut depths = a.solids().map(|s| depth(s, *at));
                assert!(depths.all(|d| d < -0.45), "{mode:?}: {at} is in the open");
            }
            let field = a.field();
            let bare = mode == Mode::Sumo || !field.beacons.is_empty();
            assert!(!lots.is_empty() || bare, "{mode:?}");
            for at in field.sockets.iter().chain(&field.beacons) {
                assert!(a.depth(*at) < -1.0, "{mode:?}: {at} can be got to");
            }
            assert!(lots.iter().all(|l| l.home != Vec2::ZERO), "each says where");
            assert_eq!(field.hoop.is_some(), mode == Mode::Hoops);
            assert_eq!(field.ring.is_some(), mode == Mode::Sumo);
        }
    }

    #[test]
    fn a_bad_line_is_named() {
        let said = Arena::read("name x\nrock 0 0 1 z").unwrap_err();
        assert!(said.starts_with("line 2: rock"), "{said}");
        assert!(Arena::read("rock 0 0 1 0 1 1").is_err(), "nowhere to start");
        assert!(Arena::read("start 0 5").is_err(), "no rock");
        assert!(Arena::read("rock 0 0 1 0 1 1\nstart 0 5\nball 3").is_err());
    }

    #[test]
    fn depth_is_signed() {
        let square = [(0., 0.), (2., 0.), (2., 2.), (0., 2.)].map(|(x, y)| Vec2::new(x, y));
        assert_eq!(depth(&square, Vec2::new(1.0, 0.5)), 0.5);
        assert_eq!(depth(&square, Vec2::new(3.0, 1.0)), -1.0);
    }
}
