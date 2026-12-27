//! Death Match, as Hailey's: only bombs hurt. Taking one primes it in your colour; thrown, it goes
//! off on the first ship or hard knock, or when its fuse is out. Whoever is in the blast is out for
//! a moment, and that is a point to whoever threw it, or one less for being caught in your own.
//! First to ten. The big one reaches much further, and there is seldom one. The EMP hurts nobody:
//! it stops the engines and beams of all the others near it.

use glam::Vec2;

use super::{Rules, Seen, What};
use crate::flight::{HZ, RADIUS};
use crate::sim::Event;

const ENOUGH: u32 = 10;
/// Ticks a ship is out.
const BACK: u32 = 5 * HZ / 2;
/// Ticks an EMP stops an engine.
const STOPPED: u32 = 5 * HZ / 2;
/// Ticks from being let go of until it goes off by itself.
const FUSE: u32 = 3 * HZ;
/// Ticks after it is let go of before a touch sets it off: it has to leave its own thrower.
const SAFE: u32 = 7;
/// A knock hard enough.
const HARD: f32 = 2.5;
const TOUCH: f32 = RADIUS + 0.5;

/// What a bomb does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    /// Ships whose middles are nearer than this are out, or stopped.
    pub reach: f32,
    /// Everything nearer than this is pushed, this fast at the middle.
    pub wind: f32,
    pub push: f32,
    /// Ticks until there is another.
    pub(super) again: u32,
}

pub fn blast(what: What) -> Blast {
    let (reach, wind, push, again) = match what {
        What::BigBomb => (4.6, 9.0, 13.0, 16 * HZ),
        What::Emp => (7.0, 0.0, 0.0, 14 * HZ),
        What::Charge => (2.8, 5.0, 9.0, 2 * HZ),
        _ => (2.1, 4.5, 8.0, 3 * HZ),
    };
    Blast {
        reach,
        wind,
        push,
        again,
    }
}

impl Rules {
    pub(super) fn bombs(&mut self, seen: &Seen, events: &mut Vec<Event>) {
        for out in &mut self.out {
            *out = out.saturating_sub(1);
        }
        for i in 0..self.lots.len() {
            let lot = self.lots[i];
            let (Some(by), None, true) = (lot.last, seen.holders[i], lot.is_loose()) else {
                continue;
            };
            let at = seen.things[i].at;
            let touches = |who: usize| self.is_in(who) && seen.ships[who].at.distance(at) < TOUCH;
            let hit = lot.idle > SAFE && (0..self.out.len()).any(touches);
            if hit || (lot.idle > SAFE && seen.knocks[i] > HARD) || lot.idle > FUSE {
                self.go_off(i, at, by, seen, events);
                if self.is_over() {
                    return;
                }
            }
        }
    }

    fn go_off(&mut self, i: usize, at: Vec2, by: usize, seen: &Seen, events: &mut Vec<Event>) {
        let what = self.lots[i].what;
        let blast = blast(what);
        self.lots[i].gone = blast.again;
        events.push(Event::Blast { at, what, by });
        for who in 0..self.out.len() {
            if !self.is_in(who) || seen.ships[who].at.distance(at) > blast.reach {
                continue;
            }
            if what == What::Emp {
                if who != by {
                    self.dead[who] = STOPPED;
                }
                continue;
            }
            (self.out[who], self.dead[who]) = (BACK, 0);
            events.push(Event::Out { who, by: Some(by) });
            let side = self.mode.side(by);
            if self.is_foe(by, who) {
                self.point(side, by, 1, events);
            } else {
                self.scores[side] = self.scores[side].saturating_sub(1);
            }
        }
        if self.scores.iter().any(|s| *s >= ENOUGH) {
            self.left = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Table, AWAY};
    use super::super::{Field, Lot};
    use super::*;
    use crate::mode::Mode;

    fn yard(what: What) -> Table {
        let lots = vec![Lot::new(what, AWAY)];
        Table::new(Mode::Bombs, 3, lots, Field::default())
    }

    /// Ship 0 has it, lets go, and `after` ticks later it is at the middle and knocked so hard.
    fn thrown(t: &mut Table, ships: [Vec2; 3], after: u32, knock: f32) -> Vec<Event> {
        t.tick(&[(AWAY, Some(0))]);
        (0..after).for_each(|_| assert!(t.tick(&[(AWAY, None)]).is_empty()));
        t.tick_all(&ships, &[(Vec2::ZERO, None)], knock)
    }

    const NEAR: Vec2 = Vec2::new(1.8, 0.0);

    #[test]
    fn it_goes_off_on_a_hard_knock_and_that_is_a_point_each() {
        let mut t = yard(What::Bomb);
        let events = thrown(&mut t, [AWAY, NEAR, -NEAR], 20, 6.0);
        assert!(matches!(events[0], Event::Blast { by: 0, .. }));
        assert_eq!(
            (t.0.scores[0], t.0.is_in(1), t.0.is_in(2)),
            (2, false, false)
        );
        assert!(t.0.lots[0].gone > 0 && !t.0.may_take(1, 0, None));
        (0..BACK).for_each(|_| drop(t.tick(&[(AWAY, None)])));
        assert!(t.0.is_in(1), "back again");
        (0..4 * HZ).for_each(|_| drop(t.tick(&[(AWAY, None)])));
        assert!(t.0.lots[0].hung && t.0.lots[0].gone == 0);
    }

    #[test]
    fn a_soft_knock_does_nothing_and_a_touch_or_the_fuse_does() {
        let mut t = yard(What::Bomb);
        assert!(thrown(&mut t, [AWAY; 3], 20, 1.0).is_empty());
        let mut t = yard(What::Bomb);
        assert!(!thrown(&mut t, [AWAY, Vec2::X, AWAY], 20, 0.0).is_empty());
        let mut t = yard(What::Bomb);
        assert!(!thrown(&mut t, [AWAY; 3], FUSE, 0.0).is_empty());
        // One nobody has primed is only heavy.
        let mut t = yard(What::Bomb);
        assert!(t
            .tick_all(&[Vec2::ZERO; 3], &[(Vec2::ZERO, None)], 9.0)
            .is_empty());
    }

    #[test]
    fn your_own_costs_you_one_and_an_emp_only_stops_the_others() {
        let mut t = yard(What::Bomb);
        t.0.scores = vec![4, 0, 0];
        thrown(&mut t, [NEAR, AWAY, AWAY], 20, 6.0);
        assert_eq!(t.0.scores, [3, 0, 0]);
        let mut t = yard(What::Emp);
        thrown(&mut t, [NEAR, NEAR * 3.0, AWAY], 20, 6.0);
        assert_eq!((t.0.dead[0], t.0.dead[1] > 0, t.0.dead[2]), (0, true, 0));
        assert!(t.0.out.iter().all(|o| *o == 0));
    }

    #[test]
    fn ten_wins() {
        let mut t = yard(What::BigBomb);
        t.0.scores = vec![9, 0, 0];
        thrown(&mut t, [AWAY, NEAR, AWAY], 20, 6.0);
        assert!(t.0.is_over() && t.0.leader() == Some(0));
    }
}
