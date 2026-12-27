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
//! - `via x y`: a way round that the second ship of a side may take: not the shortest.
//! - `zone x y ...`: the outline of where the ball earns the bonus; `ring x y`: the ring round it.
//! - `light x y z  reach strength  r g b`: a lamp in the cavern, for the picture only.

use glam::{Vec2, Vec3};

use crate::mode::Mode;
use crate::rules::Lot;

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
    pub zone: Outline,
    pub ring: Option<Vec2>,
    pub lights: Vec<Light>,
}

const ROUND_ONE: &str = include_str!("../levels/round_one.arena");
const TWIN_FURNACES: &str = include_str!("../levels/twin_furnaces.arena");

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
        };
        Arena::read(text).expect("a level that ships with the game reads")
    }

    /// What is loose in it at the start.
    pub fn lots(&self, mode: Mode) -> Vec<Lot> {
        match mode {
            Mode::KeepAway => vec![Lot::at(self.ball, None)],
            Mode::Flag => (self.cores.iter().enumerate())
                .map(|(side, home)| Lot::at(*home, Some(side)))
                .collect(),
        }
    }

    /// Reads a level, or says which line is wrong.
    pub fn read(text: &str) -> Result<Arena, String> {
        let mut arena = Arena::default();
        let mut has_ball = false;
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
                    n.chunks_exact(2).map(|p| Vec2::new(p[0], p[1])).collect(),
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
                "ball" => (arena.ball, has_ball) = (point()?, true),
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
        match () {
            _ if arena.rocks.is_empty() => Err("a level needs rock".into()),
            _ if arena.starts.is_empty() => Err("a level needs somewhere to start".into()),
            _ if !has_ball && arena.cores.is_empty() => Err("a level needs a ball or cores".into()),
            _ => Ok(arena),
        }
    }

    /// Every solid outline: rock, pads and lamps.
    pub fn solids(&self) -> impl Iterator<Item = &Outline> {
        let fixtures = self.pads.iter().chain(&self.lamps).map(|f| &f.outline);
        self.rocks.iter().chain(fixtures)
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
    fn a_bad_line_is_named() {
        let said = Arena::read("name x\nrock 0 0 1 z").unwrap_err();
        assert!(said.starts_with("line 2: rock"), "{said}");
        assert!(Arena::read("rock 0 0 1 0 1 1\nstart 0 5").is_err());
    }

    #[test]
    fn depth_is_signed() {
        let square = [(0., 0.), (2., 0.), (2., 2.), (0., 2.)].map(|(x, y)| Vec2::new(x, y));
        assert_eq!(depth(&square, Vec2::new(1.0, 0.5)), 0.5);
        assert_eq!(depth(&square, Vec2::new(3.0, 1.0)), -1.0);
    }
}
