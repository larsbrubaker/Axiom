//! Finding the way round the rock, for a ship nobody is flying: the open part of an arena as
//! squares, and from any target the number of squares to it from everywhere.

use std::collections::VecDeque;

use glam::Vec2;

use crate::arena::Arena;
use crate::flight::RADIUS;

const CELL: f32 = 0.5;
/// As close to rock as the middle of a ship is sent.
const CLEAR: f32 = RADIUS + 0.12;

pub struct Nav {
    low: Vec2,
    across: usize,
    open: Vec<bool>,
}

/// Steps to one target from every square; far away where there is no way.
pub struct Way {
    steps: Vec<u16>,
}

const FAR: u16 = u16::MAX;

impl Nav {
    pub fn new(arena: &Arena) -> Nav {
        let (low, high) = arena.bounds();
        let size = ((high - low) / CELL).ceil();
        let (across, down) = (size.x as usize, size.y as usize);
        let solids: Vec<_> = arena.solids().collect();
        let open = (0..across * down)
            .map(|i| {
                let at = low + (Vec2::new((i % across) as f32, (i / across) as f32) + 0.5) * CELL;
                let mut depths = solids.iter().map(|s| crate::arena::depth(s, at));
                depths.all(|d| d < -CLEAR)
            })
            .collect();
        Nav { low, across, open }
    }

    fn middle(&self, i: usize) -> Vec2 {
        let cell = Vec2::new((i % self.across) as f32, (i / self.across) as f32);
        self.low + (cell + 0.5) * CELL
    }

    /// The open square nearest `p`, of those within a few.
    fn cell(&self, p: Vec2) -> Option<usize> {
        let c = ((p - self.low) / CELL).floor();
        let (x, y) = (c.x as i32, c.y as i32);
        let near = (-3..=3).flat_map(|dy| (-3..=3).map(move |dx| (x + dx, y + dy)));
        near.filter(|(x, y)| *x >= 0 && *y >= 0 && (*x as usize) < self.across)
            .map(|(x, y)| y as usize * self.across + x as usize)
            .filter(|i| self.open.get(*i) == Some(&true))
            .min_by(|a, b| {
                let d = |i: usize| self.middle(i).distance_squared(p);
                d(*a).total_cmp(&d(*b))
            })
    }

    fn beside(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (w, x) = (self.across, i % self.across);
        let all = [
            (x + 1 < w).then_some(i + 1),
            (x > 0).then(|| i - 1),
            Some(i + w),
            i.checked_sub(w),
        ];
        let all = all.into_iter().flatten();
        all.filter(|j| self.open.get(*j) == Some(&true))
    }

    pub fn way(&self, to: Vec2) -> Way {
        let mut steps = vec![FAR; self.open.len()];
        let mut queue = VecDeque::new();
        if let Some(i) = self.cell(to) {
            steps[i] = 0;
            queue.push_back(i);
        }
        while let Some(i) = queue.pop_front() {
            for j in self.beside(i) {
                if steps[j] == FAR {
                    steps[j] = steps[i] + 1;
                    queue.push_back(j);
                }
            }
        }
        Way { steps }
    }

    /// Where to head from `at`: some squares along the way, or the target once it is that near.
    pub fn next(&self, way: &Way, at: Vec2, to: Vec2) -> Vec2 {
        const AHEAD: usize = 5;
        let Some(mut i) = self.cell(at) else {
            return to;
        };
        for _ in 0..AHEAD {
            match self.beside(i).min_by_key(|j| way.steps[*j]) {
                Some(j) if way.steps[j] < way.steps[i] => i = j,
                _ => return to,
            }
        }
        self.middle(i)
    }

    /// Whether a ship could fly straight from one place to another.
    pub fn sees(&self, a: Vec2, b: Vec2) -> bool {
        let bits = (a.distance(b) / CELL * 1.5).ceil().max(1.0) as usize;
        (0..=bits).all(|i| {
            let p = (a.lerp(b, i as f32 / bits as f32) - self.low) / CELL;
            let i = p.y as usize * self.across + p.x as usize;
            p.min_element() >= 0.0
                && (p.x as usize) < self.across
                && self.open.get(i) == Some(&true)
        })
    }

    /// Whether there is a way from one place to another at all.
    pub fn joins(&self, a: Vec2, b: Vec2) -> bool {
        let way = self.way(b);
        self.cell(a).is_some_and(|i| way.steps[i] != FAR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everywhere_that_matters_can_be_flown_to() {
        let arena = Arena::round_one();
        let nav = Nav::new(&arena);
        let zone = arena.zone.iter().sum::<Vec2>() / arena.zone.len() as f32;
        for start in &arena.starts {
            assert!(nav.joins(*start, arena.ball) && nav.joins(*start, zone));
        }
        // Not through the rock.
        assert!(!nav.joins(arena.ball, Vec2::new(-18.0, 0.0)));
    }
}
