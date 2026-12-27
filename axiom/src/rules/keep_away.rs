//! Keep Away, as Hailey's: one ball. Whoever last had it on their beam owns it, and scores for every
//! tick they do; thrown, it stays theirs two seconds more. While the ball someone owns is in the
//! bonus zone it earns ten times that again.

use super::{Field, Rules, Seen};
use crate::arena::inside;
use crate::flight::HZ;

/// How long a thrown ball is still its thrower's.
const LINGER: u32 = 2 * HZ;
const BONUS: u32 = 10;

impl Rules {
    pub(super) fn keep_away(&mut self, seen: &Seen, field: &Field) {
        // The ball hangs until somebody flies.
        self.lots[0].hung &= !self.running;
        if seen.holders[0].is_some() {
            (self.owner, self.linger) = (seen.holders[0], LINGER);
        } else if self.linger > 0 {
            self.linger -= 1;
        } else {
            self.owner = None;
        }
        let in_zone = inside(&field.zone, seen.things[0].at);
        self.bonus = in_zone && self.owner.is_some();
        if let Some(who) = self.owner.filter(|_| self.running) {
            self.scores[who] += 1 + if in_zone { BONUS } else { 0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Table, AWAY};
    use super::super::{Call, Lot, What};
    use super::*;
    use crate::mode::Mode;
    use crate::sim::Event;
    use glam::Vec2;

    /// The zone is a square round the origin.
    fn keep_away() -> Table {
        let zone = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(Vec2::from);
        let field = Field {
            zone: zone.to_vec(),
            ..Field::default()
        };
        Table::new(Mode::KeepAway, 2, vec![Lot::new(What::Ball, AWAY)], field)
    }

    #[test]
    fn a_thrown_ball_is_still_yours_for_two_seconds() {
        let mut t = keep_away();
        t.tick(&[(AWAY, Some(1))]);
        for _ in 0..LINGER {
            t.tick(&[(AWAY, None)]);
            assert_eq!(t.0.owner, Some(1));
        }
        t.tick(&[(AWAY, None)]);
        assert_eq!((t.0.owner, t.0.scores[1]), (None, 1 + LINGER));
    }

    #[test]
    fn the_zone_pays_ten_more_and_only_an_owned_ball_earns() {
        let mut t = keep_away();
        t.tick(&[(Vec2::ZERO, None)]);
        assert_eq!(t.0.scores, [0, 0]);
        t.tick(&[(Vec2::ZERO, Some(0))]);
        assert_eq!(t.0.scores, [11, 0]);
        assert_eq!(t.0.leader(), Some(0));
    }

    #[test]
    fn the_clock_waits_for_somebody_and_calls_the_last_seconds() {
        let mut t = keep_away();
        t.0.running = false;
        let length = Mode::KeepAway.length();
        assert!((0..600).all(|_| t.tick(&[(AWAY, None)]).is_empty()) && t.0.left == length);
        t.0.running = true;
        let calls: Vec<Event> = (0..length + 9)
            .flat_map(|_| t.tick(&[(AWAY, None)]))
            .collect();
        assert_eq!(calls.first(), Some(&Event::Call(Call::Bell)));
        assert_eq!(calls.last(), Some(&Event::Call(Call::Over)));
        let beeps = calls.iter().filter(|c| **c == Event::Call(Call::Beep));
        assert_eq!((beeps.count(), t.0.leader()), (5, None));
    }
}
