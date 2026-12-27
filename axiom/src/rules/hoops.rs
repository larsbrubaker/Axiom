//! Basketball, as Hailey's: one hoop for everybody. Taking the ball marks it yours, and it stays so
//! until it bounces off the ground or somebody else has it. Down through the hoop while it is
//! yours it scores: one from close by or on the beam, two from further out, three from far. First
//! to ten.

use glam::Vec2;

use super::{Field, Rules, Seen};
use crate::sim::Event;

/// Half the hoop's width, to the middle of its rim.
pub const RIM: f32 = 1.25;
/// Thrown from further from the hoop than these, a basket is worth two, or three.
const TWO: f32 = 6.0;
const THREE: f32 = 10.5;
const ENOUGH: u32 = 10;
/// A knock this hard, this far below the hoop, is a bounce off the ground.
const BOUNCE: f32 = 1.0;
const BELOW: f32 = 4.0;

impl Rules {
    pub(super) fn hoops(&mut self, seen: &Seen, field: &Field, events: &mut Vec<Event>) {
        let Some(hoop) = field.hoop else {
            return;
        };
        let (at, was) = (seen.things[0].at, self.was);
        self.was = at;
        if self.lots[0].hung {
            return;
        }
        if let Some(who) = seen.holders[0] {
            self.owner = Some(who);
            self.from = seen.ships[who].at;
        } else if seen.knocks[0] > BOUNCE && at.y < hoop.y - BELOW {
            self.owner = None;
        }
        let Some(who) = self.owner else {
            return;
        };
        // Where it crossed the rim's height, going down.
        if was.y < hoop.y || at.y >= hoop.y || was.distance(at) > RIM * 2.0 {
            return;
        }
        let across = was.lerp(at, (was.y - hoop.y) / (was.y - at.y)).x - hoop.x;
        if across.abs() >= RIM {
            return;
        }
        let points = match self.from.distance(hoop) {
            _ if seen.holders[0].is_some() => 1,
            far if far > THREE => 3,
            far if far > TWO => 2,
            _ => 1,
        };
        self.hang(0);
        self.owner = None;
        self.was = Vec2::INFINITY;
        self.point(self.mode.side(who), who, points, events);
        if self.scores[self.mode.side(who)] >= ENOUGH {
            self.left = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Table;
    use super::super::{Lot, What};
    use super::*;
    use crate::mode::Mode;

    const HOOP: Vec2 = Vec2::new(0.0, 5.0);

    fn court() -> Table {
        let field = Field {
            hoop: Some(HOOP),
            ..Field::default()
        };
        let ball = Lot::new(What::Ball, Vec2::new(0.0, -3.0));
        Table::new(Mode::Hoops, 2, vec![ball], field)
    }

    /// Ship 1 has the ball at `from`, and it goes down through the hoop from there.
    fn shoot(t: &mut Table, from: Vec2) -> Vec<Event> {
        t.tick_all(&[from; 2], &[(from, Some(1))], 0.0);
        t.tick(&[(HOOP + Vec2::new(0.4, 0.3), None)]);
        t.tick(&[(HOOP - Vec2::new(-0.4, 0.3), None)])
    }

    #[test]
    fn a_basket_is_worth_more_from_further() {
        for (from, points) in [(3.0, 1), (8.0, 2), (12.0, 3)] {
            let mut t = court();
            let events = shoot(&mut t, HOOP + Vec2::X * from);
            let point = Event::Point {
                side: 1,
                by: 1,
                points,
            };
            assert_eq!(events, [point]);
            assert!(t.0.lots[0].hung, "and the ball is back in the middle");
        }
    }

    #[test]
    fn up_through_it_or_past_it_is_nothing() {
        let mut t = court();
        t.tick_all(&[HOOP; 2], &[(HOOP - Vec2::Y, Some(0))], 0.0);
        assert!(t.tick(&[(HOOP + Vec2::Y, None)]).is_empty());
        assert!(t.tick(&[(HOOP + Vec2::new(1.5, 0.3), None)]).is_empty());
        assert!(t.tick(&[(HOOP + Vec2::new(1.5, -0.3), None)]).is_empty());
    }

    #[test]
    fn a_bounce_off_the_ground_makes_it_nobodys() {
        let mut t = court();
        t.tick(&[(Vec2::ZERO, Some(0))]);
        t.tick_all(&[HOOP; 2], &[(Vec2::new(3.0, 4.0), None)], 5.0);
        assert_eq!(t.0.owner, Some(0), "off the rim it is still theirs");
        t.tick_all(&[HOOP; 2], &[(Vec2::new(3.0, -6.0), None)], 5.0);
        assert_eq!(t.0.owner, None);
    }

    #[test]
    fn ten_wins() {
        let mut t = court();
        for _ in 0..4 {
            assert!(!t.0.is_over());
            shoot(&mut t, HOOP + Vec2::X * 12.0);
        }
        assert!(t.0.is_over() && t.0.leader() == Some(1));
    }
}
