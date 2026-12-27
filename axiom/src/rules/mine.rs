//! The missions' jobs, everybody on one side against the clock. Hauling, a crystal in the furnace
//! counts, and one that is knocked too hard breaks and grows again where it was. At the gates each
//! hard knock from the ram wears one down until it bursts. Catching embers, each hangs from a vent
//! for a moment and then falls: in the cooler it counts, and one that lands is lost. Enough of
//! them and the job is done; too many lost, or no time left, and it is not.

use super::{Field, Rules, Seen, What};
use crate::arena::depth;
use crate::flight::HZ;
use crate::grapple::RAM;
use crate::mission::{Job, Mission, LANDED};
use crate::sim::Event;

/// Something this near the middle of the furnace or the cooler is in it.
pub const DROP: f32 = 1.7;
/// A knock harder than this breaks a crystal, metres a second.
const BRITTLE: f32 = 6.5;
/// How long until there is another where one broke; and what is used up never comes back.
const AGAIN: u32 = HZ * 3 / 2;
pub(super) const NEVER: u32 = u32::MAX;
/// Ticks something lies where it was left.
const FORGOTTEN: u32 = 15 * HZ;
/// What a gate stands: each knock harder than `SOFT` takes off how hard it was, in tenths.
pub const GATE: u32 = 300;
const SOFT: f32 = 2.5;
/// How long an ember hangs before it falls, the first of them by number, and how hard it lands.
const GLOWS: u32 = HZ * 5 / 2;
const APART: u32 = HZ * 3;
const LANDS: f32 = 1.2;

impl Rules {
    pub(super) fn mine(
        &mut self,
        mission: &Mission,
        seen: &Seen,
        field: &Field,
        events: &mut Vec<Event>,
    ) {
        if !self.running {
            // Embers wait for somebody to be there.
            self.lots.iter_mut().for_each(|l| l.idle = 0);
            return;
        }
        self.took += 1;
        self.tidy();
        // Whatever there is of each: what is counted is up to the mission.
        let counts = mission.job == Job::Gates;
        self.haul(seen, field, events);
        self.gates(seen, field, counts, events);
        self.embers(seen, field, events);
        self.charges(seen, field, counts, events);
        self.cells(seen, field, events);
        self.beacons(seen, field, events);
        self.won = self.scores[0] >= mission.goal;
        if self.won || (mission.job == Job::Embers && self.lost >= LANDED) {
            self.left = 0;
        }
    }

    /// What has lain about for long goes back to where it hung: it may be where nobody can get it.
    fn tidy(&mut self) {
        for i in 0..self.lots.len() {
            let lot = self.lots[i];
            let lives = matches!(lot.what, What::Ember | What::Boctopus);
            if !lives && lot.is_loose() && lot.idle > FORGOTTEN {
                self.hang(i);
            }
        }
    }

    fn haul(&mut self, seen: &Seen, field: &Field, events: &mut Vec<Event>) {
        for i in 0..self.lots.len() {
            let (at, lot) = (seen.things[i].at, self.lots[i]);
            let brittle = lot.what == What::Crystal;
            if lot.hung || lot.gone > 0 || !(brittle || lot.what == What::Heart) {
                continue;
            }
            if self.delivers(i, seen, field, events) {
                self.lots[i].gone = NEVER;
            } else if brittle && seen.knocks[i] > BRITTLE {
                self.lots[i].gone = AGAIN;
                self.lost += 1;
                let what = lot.what;
                events.push(Event::Broke { at, what });
            }
        }
    }

    fn gates(&mut self, seen: &Seen, field: &Field, counts: bool, events: &mut Vec<Event>) {
        for ram in 0..self.lots.len() {
            let (at, knock) = (seen.things[ram].at, seen.knocks[ram]);
            if self.lots[ram].what != What::Ram || knock < SOFT {
                continue;
            }
            let by = self.lots[ram].last.unwrap_or(0);
            for (i, gate) in field.gates.iter().enumerate() {
                if -depth(gate, at) < RAM.radius + 0.2 {
                    self.batter(i, (knock * 10.0) as u32, by, counts, events);
                }
            }
        }
    }

    /// Wears a gate down, and when it bursts counts it if that is the job.
    pub(super) fn batter(
        &mut self,
        gate: usize,
        by_much: u32,
        by: usize,
        counts: bool,
        events: &mut Vec<Event>,
    ) {
        let left = self.gates[gate];
        self.gates[gate] = left.saturating_sub(by_much);
        if left > 0 && self.gates[gate] == 0 {
            events.push(Event::Burst(gate));
            if counts {
                self.point(0, by, 1, events);
            }
        }
    }

    fn embers(&mut self, seen: &Seen, field: &Field, events: &mut Vec<Event>) {
        for i in 0..self.lots.len() {
            let (at, lot) = (seen.things[i].at, self.lots[i]);
            if lot.what != What::Ember || lot.gone > 0 {
                continue;
            }
            if lot.hung {
                // Before the first has fallen they come one after another.
                let first = lot.turn == 0;
                let wait = GLOWS + if first { i as u32 * APART } else { 0 };
                if lot.idle > wait {
                    (self.lots[i].hung, self.lots[i].idle) = (false, 0);
                }
                continue;
            }
            let landed = seen.holders[i].is_none() && seen.knocks[i] > LANDS;
            if !self.delivers(i, seen, field, events) {
                if !landed {
                    continue;
                }
                self.lost += 1;
                let what = lot.what;
                events.push(Event::Broke { at, what });
            }
            // The next one comes from another vent that none is at.
            let taken: Vec<_> = self.lots.iter().map(|l| l.home).collect();
            let vents = field.vents.iter().cycle();
            let from = (self.scores[0] + self.lost) as usize * 2;
            let next = vents.skip(from).find(|v| !taken.contains(v));
            let lot = &mut self.lots[i];
            lot.home = next.copied().unwrap_or(lot.home);
            (lot.gone, lot.turn) = (AGAIN, lot.turn + 1);
        }
    }

    /// Whether a thing is where it was to be brought. If so it is counted.
    fn delivers(&mut self, i: usize, seen: &Seen, field: &Field, events: &mut Vec<Event>) -> bool {
        let there = field
            .drop
            .is_some_and(|d| d.distance(seen.things[i].at) < DROP);
        // One nobody has touched is not anybody's doing.
        let by = self.lots[i].last.filter(|_| there);
        if let Some(by) = by {
            self.point(0, by, 1, events);
        }
        by.is_some()
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::super::tests::{Table, AWAY};
    use super::super::Lot;
    use super::*;
    use crate::mode::Mode;

    const DOWN: Vec2 = Vec2::new(-9.0, 0.0);

    fn table(mission: u8, lots: &[What]) -> Table {
        let square = [(9.0, -2.0), (10.0, -2.0), (10.0, 2.0), (9.0, 2.0)].map(Vec2::from);
        let field = Field {
            drop: Some(DOWN),
            gates: vec![square.to_vec()],
            vents: (0..5).map(|i| Vec2::new(i as f32, 9.0)).collect(),
            ..Field::default()
        };
        let lots = lots.iter().enumerate();
        let lots = lots.map(|(i, w)| Lot::new(*w, Vec2::new(i as f32, 9.0)));
        let mut t = Table::new(Mode::Mine(mission), 2, lots.collect(), field);
        t.0.gates = vec![GATE];
        t
    }

    #[test]
    fn a_crystal_counts_in_the_furnace_and_breaks_on_the_way() {
        let mut t = table(0, &[What::Crystal, What::Crystal]);
        t.tick(&[(AWAY, Some(1)), (AWAY, None)]);
        let broke = t.tick_all(&[AWAY; 2], &[(AWAY, Some(1)), (AWAY, None)], 7.0);
        assert!(
            matches!(broke[..], [Event::Broke { .. }]),
            "the hung one is safe"
        );
        for _ in 0..AGAIN {
            t.tick(&[(AWAY, None); 2]);
        }
        assert!(t.0.lots[0].hung, "it has grown again");
        t.tick(&[(AWAY, Some(1)), (AWAY, None)]);
        let events = t.tick(&[(DOWN + Vec2::Y, Some(1)), (AWAY, None)]);
        assert!(
            matches!(events[..], [Event::Point { by: 1, .. }]),
            "{events:?}"
        );
        assert!(t.0.scores == [1] && t.0.lost == 1 && !t.0.is_over());
        for _ in 0..500 {
            t.tick(&[(AWAY, None); 2]);
        }
        assert!(t.0.lots[0].gone > 0 && t.0.scores == [1], "used up");
    }

    #[test]
    fn what_is_left_lying_goes_back() {
        let mut t = table(1, &[What::Ram]);
        t.tick(&[(AWAY, Some(0))]);
        (0..FORGOTTEN).for_each(|_| drop(t.tick(&[(AWAY, None)])));
        assert!(!t.0.lots[0].hung);
        t.tick(&[(AWAY, None)]);
        assert!(t.0.lots[0].hung);
    }

    #[test]
    fn a_gate_wears_down_and_bursts() {
        let mut t = table(1, &[What::Ram]);
        let by_gate = [(Vec2::new(8.4, 0.0), None)];
        let hit = |t: &mut Table, hard| t.tick_all(&[AWAY; 2], &by_gate, hard);
        assert!(
            hit(&mut t, 2.0).is_empty() && t.0.gates == [GATE],
            "too soft"
        );
        t.tick_all(&[AWAY; 2], &[(AWAY, None)], 9.0);
        assert_eq!(t.0.gates, [GATE], "nowhere near it");
        assert!(hit(&mut t, 16.0).is_empty());
        let events = hit(&mut t, 16.0);
        assert!(matches!(events[..], [Event::Burst(0), Event::Point { .. }]));
        assert!(hit(&mut t, 9.0).is_empty(), "it is gone");
    }

    #[test]
    fn embers_fall_and_five_that_land_lose_it() {
        let mut t = table(2, &[What::Ember]);
        for _ in 0..=GLOWS {
            assert!(t.0.lots[0].hung);
            t.tick(&[(AWAY, None)]);
        }
        assert!(!t.0.lots[0].hung, "it falls");
        // Caught, a knock does it no harm.
        t.tick_all(&[AWAY; 2], &[(AWAY, Some(0))], 5.0);
        let home = t.0.lots[0].home;
        let events = t.tick(&[(DOWN, None)]);
        assert!(
            matches!(events[..], [Event::Point { by: 0, .. }]),
            "{events:?}"
        );
        assert!(
            t.0.lots[0].gone > 0 && t.0.lots[0].home != home,
            "another vent"
        );
        for i in 1..=LANDED {
            t.0.lots[0].gone = 0;
            t.0.lots[0].hung = false;
            t.tick_all(&[AWAY; 2], &[(AWAY, None)], 5.0);
            assert_eq!(t.0.lost, i);
        }
        assert!(t.0.is_over() && !t.0.won);
    }

    #[test]
    fn it_is_done_when_all_are_in() {
        let mut t = table(0, &[What::Crystal; 4]);
        t.tick(&[(AWAY, Some(0)); 4]);
        t.tick(&[(DOWN, Some(0)); 4]);
        assert!(t.0.is_over() && t.0.won && t.0.took == 2);
    }
}
