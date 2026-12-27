//! The mine's other jobs. A charge is lit by taking it: it goes off when its fuse is out, or thrown,
//! at the first hard knock, and brings down any gate in reach. A cell brought to a dead lamp lights
//! it. A beacon is lit by flying through it. And what lives down there is done for after enough
//! blows.

use super::mine::NEVER;
use super::{blast, Field, Rules, Seen, What};
use crate::arena::depth;
use crate::flight::HZ;
use crate::mission::Job;
use crate::sim::Event;

/// Ticks a charge burns.
pub const FUSE: u32 = 8 * HZ;
/// A knock that sets one off, once nobody has it.
const HARD: f32 = 2.5;
/// Ticks a charge stops the engine of a ship too near it.
const SHAKEN: u32 = HZ * 3 / 2;
/// How near its socket a cell must come, and a ship to a beacon.
const PLUG: f32 = 1.4;
const THROUGH: f32 = 1.5;
/// Blows a Boctopus takes.
pub const BLOWS: u32 = 3;

impl Rules {
    pub(super) fn charges(
        &mut self,
        seen: &Seen,
        field: &Field,
        counts: bool,
        events: &mut Vec<Event>,
    ) {
        for i in 0..self.lots.len() {
            let lot = self.lots[i];
            let (true, Some(by)) = (lot.what == What::Charge && lot.is_loose(), lot.last) else {
                continue;
            };
            self.lots[i].fuse += 1;
            let struck = seen.holders[i].is_none() && seen.knocks[i] > HARD;
            if !struck && self.lots[i].fuse < FUSE {
                continue;
            }
            let (at, what) = (seen.things[i].at, lot.what);
            let blast = blast(what);
            self.lots[i].gone = blast.again;
            events.push(Event::Blast { at, what, by });
            for (gate, outline) in field.gates.iter().enumerate() {
                if -depth(outline, at) < blast.reach {
                    self.batter(gate, u32::MAX, by, counts, events);
                }
            }
            for (ship, dead) in seen.ships.iter().zip(&mut self.dead) {
                if ship.at.distance(at) < blast.reach {
                    *dead = SHAKEN;
                }
            }
        }
    }

    pub(super) fn cells(&mut self, seen: &Seen, field: &Field, events: &mut Vec<Event>) {
        for i in 0..self.lots.len() {
            let lot = self.lots[i];
            let (true, Some(by)) = (lot.what == What::Cell && lot.is_loose(), lot.last) else {
                continue;
            };
            let at = seen.things[i].at;
            let dark = |(n, socket): (usize, &glam::Vec2)| {
                (!self.lit[n] && socket.distance(at) < PLUG).then_some(n)
            };
            if let Some(n) = field.sockets.iter().enumerate().find_map(dark) {
                self.lit[n] = true;
                self.lots[i].gone = NEVER;
                self.point(0, by, 1, events);
            }
        }
    }

    pub(super) fn beacons(&mut self, seen: &Seen, field: &Field, events: &mut Vec<Event>) {
        for (n, beacon) in field.beacons.iter().enumerate() {
            let n = field.sockets.len() + n;
            let through = |s: &crate::grapple::Moving| s.at.distance(*beacon) < THROUGH;
            if let (false, Some(by)) = (self.lit[n], seen.ships.iter().position(through)) {
                self.lit[n] = true;
                self.point(0, by, 1, events);
            }
        }
    }

    /// A Boctopus has taken its last blow, by a ship's doing, if this is where they are hunted.
    pub fn hunted(&mut self, thing: usize, blows: u32, by: usize, events: &mut Vec<Event>) {
        let hunt = (self.mode.mission()).is_some_and(|m| m.job == Job::Hunt);
        if hunt && blows >= BLOWS && self.lots[thing].gone == 0 {
            self.lots[thing].gone = NEVER;
            self.point(0, by, 1, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::super::tests::{Table, AWAY};
    use super::super::{Lot, GATE};
    use super::*;
    use crate::mode::Mode;

    fn table(job: Job, what: &[What]) -> Table {
        let square = [(9.0, -2.0), (10.0, -2.0), (10.0, 2.0), (9.0, 2.0)].map(Vec2::from);
        let field = Field {
            gates: vec![square.to_vec()],
            sockets: vec![Vec2::ZERO, Vec2::X * 5.0],
            beacons: vec![Vec2::Y * 20.0],
            ..Field::default()
        };
        let lots = what.iter().map(|w| Lot::new(*w, AWAY)).collect();
        let is = |m: &Mode| m.mission().is_some_and(|m| m.job == job);
        let mode = Mode::all().find(is).unwrap();
        let mut t = Table::new(mode, 2, lots, field);
        (t.0.gates, t.0.lit) = (vec![GATE], vec![false; 3]);
        t
    }

    #[test]
    fn a_charge_goes_off_when_its_fuse_is_out_or_at_a_knock() {
        let by_gate = Vec2::X * 7.5;
        let mut t = table(Job::Gates, &[What::Charge]);
        (0..FUSE * 2).for_each(|_| drop(t.tick(&[(AWAY, None)])));
        assert!(t.0.lots[0].hung, "nobody has lit it");
        // Held, a knock does nothing; away from the gate it only goes off.
        for i in 1..FUSE {
            let events = t.tick_all(&[AWAY * 2.0; 2], &[(AWAY, Some(1))], 9.0);
            assert!(events.is_empty(), "{i}: {events:?}");
        }
        let events = t.tick(&[(AWAY, Some(1))]);
        assert!(matches!(events[..], [Event::Blast { by: 1, .. }]));
        while !t.0.lots[0].hung {
            t.tick(&[(AWAY, None)]);
        }
        assert_eq!((t.0.lots[0].fuse, t.0.gates[0]), (0, GATE));
        t.tick(&[(AWAY, Some(0))]);
        let ships = [by_gate - Vec2::X, AWAY];
        let events = t.tick_all(&ships, &[(by_gate, None)], 5.0);
        assert!(
            matches!(
                events[..],
                [Event::Blast { .. }, Event::Burst(0), Event::Point { .. }]
            ),
            "{events:?}"
        );
        assert!(t.0.dead[0] > 0 && t.0.dead[1] == 0, "too near its own");
    }

    #[test]
    fn a_lamp_takes_one_cell() {
        let mut t = table(Job::Cells, &[What::Cell; 2]);
        t.tick(&[(AWAY, Some(0)), (AWAY, Some(1))]);
        t.tick(&[(Vec2::Y, Some(0)), (-Vec2::Y, Some(1))]);
        assert_eq!(
            (&t.0.lit[..], &t.0.scores[..]),
            (&[true, false, false][..], &[1][..])
        );
        assert!(t.0.lots[0].gone > 0 && t.0.lots[1].gone == 0);
        t.tick(&[(AWAY, None), (Vec2::X * 5.0, Some(1))]);
        assert_eq!(t.0.scores, [2]);
    }

    #[test]
    fn a_beacon_counts_once_whoever_flies_through() {
        let mut t = table(Job::Beacons, &[]);
        for _ in 0..3 {
            t.tick_all(&[AWAY, Vec2::Y * 20.6], &[], 0.0);
        }
        assert_eq!((t.0.scores[0], t.0.lit[2]), (1, true));
    }

    #[test]
    fn they_count_only_where_they_are_hunted() {
        for (job, down) in [(Job::Hunt, 1), (Job::Haul, 0)] {
            let mut t = table(job, &[What::Boctopus]);
            let mut events = Vec::new();
            t.0.hunted(0, BLOWS - 1, 0, &mut events);
            assert_eq!(t.0.scores, [0]);
            t.0.hunted(0, BLOWS, 0, &mut events);
            assert_eq!(t.0.scores, [down]);
        }
    }
}
