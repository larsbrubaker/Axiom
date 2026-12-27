//! Capture the Flag, ours: each side has a core, hung in its base. Take the other side's into your
//! own base while your own core is home, and that is a point. A core out of its base goes back when
//! its own side brings it there, or when nobody has touched it for ten seconds.

use glam::Vec2;

use super::{Rules, Seen};
use crate::flight::HZ;
use crate::sim::Event;

/// A core this near the middle of a base is in it, and so is one on the beam of a ship that near.
pub const BASE: f32 = 2.2;
/// A core nobody touches for this long goes home.
pub const ALONE: u32 = 10 * HZ;
/// Cores to bring home.
const RAIDS: u32 = 3;

impl Rules {
    pub(super) fn raid(&mut self, seen: &Seen, events: &mut Vec<Event>) {
        for i in 0..self.lots.len() {
            let lot = self.lots[i];
            let (Some(side), false) = (lot.side(), lot.hung) else {
                continue;
            };
            let holder = seen.holders[i].map(|h| self.mode.side(h));
            let carrier = seen.holders[i].map(|h| seen.ships[h].at);
            let is_in = |base: Vec2| {
                let near = |at: Vec2| at.distance(base) < BASE;
                near(seen.things[i].at) || carrier.is_some_and(near)
            };
            let home = is_in(lot.home) && holder.is_none_or(|h| h == side);
            if home || lot.idle > ALONE {
                self.hang(i);
                events.push(Event::Home(side));
                continue;
            }
            // In the other side's base, brought there by them.
            let other = 1 - side;
            let theirs = self.lots.iter().find(|l| l.side() == Some(other));
            // Only while their own core is home.
            let there = theirs.is_some_and(|l| l.hung && is_in(l.home));
            let by = lot.last.filter(|w| self.mode.side(*w) == other);
            if let (true, Some(by)) = (there, by) {
                self.hang(i);
                self.point(other, by, 1, events);
                if self.scores[other] >= RAIDS {
                    self.left = 0;
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Table, AWAY};
    use super::super::{Call, Field, Lot, What};
    use super::*;
    use crate::mode::Mode;

    const BASES: [Vec2; 2] = [Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0)];

    fn raid() -> Table {
        let lots = [0, 1].map(|side| Lot::new(What::Core(side), BASES[side]));
        Table::new(Mode::Flag, 4, lots.to_vec(), Field::default())
    }

    #[test]
    fn a_core_scores_only_while_your_own_is_home() {
        let mut t = raid();
        // Ship 0 has red's core, but red has blue's.
        t.tick(&[(AWAY, Some(1)), (AWAY, Some(0))]);
        assert!(t.tick(&[(AWAY, Some(1)), (BASES[0], Some(0))]).is_empty());
        // Its mate brings theirs back first.
        let events = t.tick(&[(BASES[0], Some(2)), (AWAY, Some(0))]);
        assert_eq!(events, [Event::Home(0)]);
        let events = t.tick(&[(BASES[0], None), (BASES[0], Some(0))]);
        let point = Event::Point {
            side: 0,
            by: 0,
            points: 1,
        };
        assert_eq!((events, &t.0.scores[..]), (vec![point], &[1, 0][..]));
        assert!(t.0.lots.iter().all(|l| l.hung));
    }

    #[test]
    fn three_raids_win_and_a_core_left_alone_goes_home() {
        let mut t = raid();
        t.tick(&[(BASES[0], None), (AWAY, Some(2))]);
        let mut home = 0;
        while !t.0.lots[1].hung {
            home += 1;
            t.tick(&[(BASES[0], None), (AWAY, None)]);
        }
        assert_eq!(home, ALONE + 1);
        let mut all = Vec::new();
        for _ in 0..RAIDS {
            all.extend(t.tick(&[(BASES[0], None), (BASES[0], Some(2))]));
        }
        assert_eq!(all.last(), Some(&Event::Call(Call::Over)));
        assert!(t.0.is_over() && t.0.leader() == Some(0));
    }

    #[test]
    fn nobody_takes_their_own_core_from_home_or_anything_off_a_mate() {
        let t = raid();
        assert!(!t.0.may_take(0, 0, None) && t.0.may_take(1, 0, None));
        assert!(!t.0.may_take(1, 0, Some(3)) && t.0.may_take(1, 0, Some(2)));
    }
}
