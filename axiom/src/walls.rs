//! An arena's solid outlines as plain lines, for whoever has to see or feel their way: whether one
//! place can be seen from another, and which way the nearest wall is. A gate that has given way is
//! not there. The same everywhere, so the simulation may ask.

use glam::Vec2;

use crate::arena::{Arena, Outline};

#[derive(Clone, Debug, Default)]
pub struct Walls {
    fixed: Vec<[Vec2; 2]>,
    gates: Vec<Vec<[Vec2; 2]>>,
}

fn lines(outline: &Outline) -> impl Iterator<Item = [Vec2; 2]> + '_ {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(a, b)| [*a, *b])
}

impl Walls {
    pub fn new(arena: &Arena) -> Walls {
        Walls {
            fixed: arena.solids().flat_map(lines).collect(),
            gates: (arena.gates.iter())
                .map(|g| lines(&g.outline).collect())
                .collect(),
        }
    }

    /// Those there are, `gates` saying what each gate still stands.
    fn all<'a>(&'a self, gates: &'a [u32]) -> impl Iterator<Item = &'a [Vec2; 2]> {
        let stands = |i: usize| gates.get(i).is_some_and(|left| *left > 0);
        let shut = self.gates.iter().enumerate();
        let shut = shut.filter(move |(i, _)| stands(*i)).flat_map(|(_, g)| g);
        self.fixed.iter().chain(shut)
    }

    /// Where a line from `a` to `b` first meets a wall, if it does.
    pub fn hit(&self, a: Vec2, b: Vec2, gates: &[u32]) -> Option<Vec2> {
        let r = b - a;
        let meets = |[p, q]: &[Vec2; 2]| {
            let (s, off) = (*q - *p, *p - a);
            let across = r.perp_dot(s);
            if across == 0.0 {
                return None;
            }
            let (t, u) = (off.perp_dot(s) / across, off.perp_dot(r) / across);
            ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
        };
        let first = self.all(gates).filter_map(meets).min_by(f32::total_cmp);
        first.map(|t| a + r * t)
    }

    /// From the nearest wall to `p`.
    pub fn off(&self, p: Vec2, gates: &[u32]) -> Vec2 {
        let from = |[a, b]: &[Vec2; 2]| {
            let along = *b - *a;
            let t = (p - *a).dot(along) / along.length_squared().max(1e-12);
            p - (*a + along * t.clamp(0.0, 1.0))
        };
        let all = self.all(gates).map(from);
        let near = all.min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        near.unwrap_or(Vec2::INFINITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::Fixture;

    #[test]
    fn a_wall_is_in_the_way_and_a_burst_gate_is_not() {
        let square = |x: f32| {
            [(x, -2.0), (x + 1.0, -2.0), (x + 1.0, 2.0), (x, 2.0)]
                .map(Vec2::from)
                .to_vec()
        };
        let arena = Arena {
            rocks: vec![square(8.0)],
            gates: vec![Fixture {
                at: Vec2::X * 4.5,
                outline: square(4.0),
            }],
            ..Arena::default()
        };
        let walls = Walls::new(&arena);
        let far = Vec2::X * 20.0;
        assert_eq!(walls.hit(Vec2::ZERO, far, &[9]), Some(Vec2::X * 4.0));
        assert_eq!(walls.hit(Vec2::ZERO, far, &[0]), Some(Vec2::X * 8.0));
        assert_eq!(walls.hit(Vec2::ZERO, Vec2::X * 7.0, &[0]), None);
        assert_eq!(walls.off(Vec2::X * 3.0, &[9]), -Vec2::X);
        assert_eq!(walls.off(Vec2::X * 3.0, &[0]), -Vec2::X * 5.0);
    }
}
