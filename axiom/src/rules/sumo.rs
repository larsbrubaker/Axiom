//! Sumo, as Hailey's: a ring, and whoever touches it is out. Ships take hold of each other here, so
//! it is won by throwing people as much as by shoving them, and one thrown hard tumbles. The last one in has the round, and the
//! first to three rounds the game. Ours shrinks the ring as a round goes on, so none lasts.

use super::{Field, Rules, Seen};
use crate::flight::{HZ, RADIUS};
use crate::sim::Event;

const ROUNDS: u32 = 3;
/// Ticks everyone is held before a round, and after one is won.
const READY: u32 = 2 * HZ;
const AFTER: u32 = 2 * HZ;
/// The ring's radius: at first, for how long, how fast it closes a second, and at last.
const WIDE: f32 = 9.4;
const OPEN: u32 = 8 * HZ;
const CLOSING: f32 = 0.24;
const TIGHT: f32 = 2.0;

/// The ring's radius so many ticks into a round.
pub fn ring(round: u32) -> f32 {
    let closed = round.saturating_sub(OPEN) as f32 / HZ as f32 * CLOSING;
    (WIDE - closed).max(TIGHT)
}

/// Out for the rest of the round.
const REST: u32 = u32::MAX;

impl Rules {
    pub(super) fn sumo(&mut self, seen: &Seen, field: &Field, events: &mut Vec<Event>) {
        let Some(middle) = field.ring else {
            return;
        };
        if !self.running {
            return;
        }
        if self.ready > 0 {
            self.ready -= 1;
            return;
        }
        let standing = |out: &[u32]| (0..out.len()).filter(|i| out[*i] == 0).count();
        // Won already, and what is left of its time: `bonus` marks that it is.
        if self.bonus {
            self.linger -= 1;
            if self.linger == 0 {
                self.next_round();
            }
            return;
        }
        self.round += 1;
        let before = standing(&self.out);
        for (who, ship) in seen.ships.iter().enumerate() {
            if self.is_in(who) && ship.at.distance(middle) > ring(self.round) - RADIUS {
                self.out[who] = REST;
                events.push(Event::Out { who, by: None });
            }
        }
        let left = standing(&self.out);
        if left > 1 || (left == 1 && before == 1) {
            return;
        }
        // Everyone at once is a round for nobody.
        if let Some(who) = (0..self.out.len()).find(|i| self.is_in(*i)) {
            self.point(who, who, 1, events);
            if self.scores[who] >= ROUNDS {
                self.left = 0;
                return;
            }
        }
        (self.bonus, self.linger) = (true, AFTER);
    }

    fn next_round(&mut self) {
        self.out.fill(0);
        self.dead.fill(0);
        self.slips.fill(0);
        (self.bonus, self.fresh) = (false, true);
        (self.round, self.ready) = (0, READY);
        self.rounds += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Table;
    use super::*;
    use crate::mode::Mode;
    use glam::Vec2;

    fn dohyo(ships: usize) -> Table {
        let field = Field {
            ring: Some(Vec2::ZERO),
            ..Field::default()
        };
        Table::new(Mode::Sumo, ships, Vec::new(), field)
    }

    const IN: Vec2 = Vec2::ZERO;
    const OUT: Vec2 = Vec2::new(9.0, 0.0);

    #[test]
    fn the_last_one_in_has_the_round_and_three_win() {
        let mut t = dohyo(3);
        for round in 1..=ROUNDS {
            let events = t.tick_all(&[IN, OUT, IN], &[], 0.0);
            assert_eq!(events, [Event::Out { who: 1, by: None }]);
            // What becomes of a ship that is out is nothing to the round.
            assert!(t.tick_all(&[IN, OUT, IN], &[], 0.0).is_empty());
            let events = t.tick_all(&[OUT, OUT, IN], &[], 0.0);
            assert!(events
                .iter()
                .any(|e| matches!(e, Event::Point { by: 2, .. })));
            assert_eq!(t.0.scores, [0, 0, round]);
            while !t.0.is_over() && !t.0.fresh {
                t.tick_all(&[OUT, OUT, IN], &[], 0.0);
            }
            if round < ROUNDS {
                assert!(t.0.out.iter().all(|o| *o == 0) && t.0.ready > 0);
                (0..READY).for_each(|_| drop(t.tick_all(&[OUT; 3], &[], 0.0)));
                assert!(t.0.is_in(0), "nobody is out before it begins");
            }
        }
        assert!(t.0.is_over() && t.0.leader() == Some(2));
    }

    #[test]
    fn the_ring_closes_and_all_out_together_is_nobodys_round() {
        assert_eq!(ring(0), WIDE);
        assert!(ring(OPEN + 10 * HZ) < WIDE - 2.0 && ring(u32::MAX / 2) == TIGHT);
        let mut t = dohyo(2);
        t.tick_all(&[OUT; 2], &[], 0.0);
        assert_eq!((t.0.scores[0], t.0.scores[1], t.0.bonus), (0, 0, true));
    }
}
