//! Who flies each ship: someone at this screen, a phone, or a bot. Phones come and go: one that
//! comes in the middle of a game takes a bot's ship over, and a bot flies for one that has gone
//! quiet until it is back. Friends on their own screens are to it as phones are.

use gfg_pad::SEATS;

use crate::sim::Command;

/// The most ships there are.
pub const SHIPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pilot {
    /// One of the people at this screen, from 0.
    Here(usize),
    /// The phone in this seat of the room; or in a game with friends on their own screens, whoever
    /// has this colour, on this device or another.
    Phone(usize),
    Bot,
}

/// How a game is set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    /// People: one or two at this screen, or every phone there is a ship for.
    pub people: usize,
    pub bots: usize,
}

impl Setup {
    pub const ALONE: Setup = Setup { people: 1, bots: 1 };

    pub fn ships(self) -> usize {
        self.people + self.bots
    }

    /// The next number of rivals to offer.
    pub fn more_bots(self) -> Setup {
        let least = usize::from(self.people < 2);
        let most = SHIPS - self.people;
        let bots = if self.bots >= most {
            least
        } else {
            self.bots + 1
        };
        Setup { bots, ..self }
    }

    pub fn with_people(self, people: usize) -> Setup {
        let least = usize::from(people < 2);
        let bots = self.bots.clamp(least, SHIPS - people);
        Setup { people, bots }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Crew {
    /// By ship.
    pub pilots: Vec<Pilot>,
    /// The phones in the game, in the order they came. Those past the last ship wait for one.
    pub phones: Vec<usize>,
    /// What each phone's hands do, and whether it has gone quiet.
    pub hands: [Command; SEATS],
    pub away: [bool; SEATS],
}

impl Crew {
    /// Everyone to their ships for a new game: whoever has one keeps it if they can, and the rest
    /// take the first that are free.
    pub fn board(&mut self, setup: Setup) {
        let people: Vec<Pilot> = (0..setup.people)
            .map(|i| match self.phones.get(i) {
                Some(phone) => Pilot::Phone(*phone),
                None => Pilot::Here(i),
            })
            .collect();
        self.pilots.resize(setup.ships(), Pilot::Bot);
        for pilot in &mut self.pilots {
            if !people.contains(pilot) {
                *pilot = Pilot::Bot;
            }
        }
        for one in people {
            if !self.pilots.contains(&one) {
                if let Some(free) = self.pilots.iter_mut().find(|p| **p == Pilot::Bot) {
                    *free = one;
                }
            }
        }
    }

    /// Whoever flies `ship` goes over to the other side, in a game of two, every other ship being
    /// on the same: into a bot's ship, or changing places with a person.
    pub fn change_sides(&mut self, ship: usize) {
        let others = (0..self.pilots.len()).filter(|i| i % 2 != ship % 2);
        let bot = others.clone().find(|i| self.pilots[*i] == Pilot::Bot);
        if let Some(to) = bot.or(others.clone().next()) {
            self.pilots.swap(ship, to);
        }
    }

    /// The ship a phone flies.
    pub fn ship(&self, phone: usize) -> Option<usize> {
        self.pilots.iter().position(|p| *p == Pilot::Phone(phone))
    }

    /// Whether nobody's hands are on this ship now.
    pub fn is_unmanned(&self, ship: usize) -> bool {
        match self.pilots.get(ship) {
            Some(Pilot::Phone(phone)) => self.away[*phone],
            Some(Pilot::Here(_)) => false,
            Some(Pilot::Bot) | None => true,
        }
    }

    /// The phones that are here now: ones that left are kept only `while_flying`, for they may be
    /// back. Says whether that changed anything.
    pub fn gather(&mut self, here: &[usize], while_flying: bool) -> bool {
        let before = self.phones.clone();
        let pilots = std::mem::take(&mut self.pilots);
        self.phones
            .retain(|p| here.contains(p) || (while_flying && pilots.contains(&Pilot::Phone(*p))));
        self.pilots = pilots;
        for phone in here {
            if !self.phones.contains(phone) {
                self.phones.push(*phone);
            }
        }
        before != self.phones
    }

    /// In the middle of a game: every phone without a ship takes a bot's, or that of one who is
    /// away, while there are any.
    pub fn take_over(&mut self) {
        for phone in self.phones.clone() {
            if self.away[phone] || self.ship(phone).is_some() {
                continue;
            }
            let bot = self.pilots.iter().position(|p| *p == Pilot::Bot);
            let free = bot.or_else(|| (0..self.pilots.len()).find(|i| self.is_unmanned(*i)));
            if let Some(ship) = free {
                self.pilots[ship] = Pilot::Phone(phone);
            }
        }
    }

    /// Whether this phone may start the game over: it is between games, or nobody else is in it.
    pub fn is_alone(&self, phone: usize) -> bool {
        (0..self.pilots.len()).all(|i| self.pilots[i] == Pilot::Phone(phone) || self.is_unmanned(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rivals_go_round_and_nobody_plays_alone() {
        let mut s = Setup { people: 1, bots: 1 };
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(s.bots);
            s = s.more_bots();
        }
        assert_eq!(seen, [1, 2, 3, 1]);
        let two = Setup { people: 1, bots: 3 }.with_people(2);
        assert_eq!(two, Setup { people: 2, bots: 2 });
        assert_eq!(two.more_bots().bots, 0);
        assert_eq!(two.with_people(4), Setup { people: 4, bots: 0 });
        assert_eq!(two.with_people(4).more_bots().bots, 0);
    }

    #[test]
    fn a_phone_that_changed_sides_stays_there() {
        let mut crew = Crew::default();
        let setup = Setup { people: 2, bots: 2 };
        crew.gather(&[4, 6], false);
        crew.board(setup);
        assert_eq!((crew.ship(4), crew.ship(6)), (Some(0), Some(1)));
        crew.change_sides(1);
        crew.board(setup);
        assert_eq!((crew.ship(4), crew.ship(6)), (Some(0), Some(2)));
        // Fewer ships: it takes the first there is.
        crew.board(Setup { people: 2, bots: 0 });
        assert_eq!((crew.ship(4), crew.ship(6)), (Some(0), Some(1)));
        // With nobody but people, two change places.
        crew.change_sides(0);
        assert_eq!((crew.ship(4), crew.ship(6)), (Some(1), Some(0)));
    }

    #[test]
    fn a_late_phone_takes_a_bots_ship_and_then_that_of_one_who_left() {
        let mut crew = Crew::default();
        assert!(crew.gather(&[0], false));
        crew.board(Setup { people: 1, bots: 1 });
        assert_eq!(crew.pilots, [Pilot::Phone(0), Pilot::Bot]);
        crew.gather(&[0, 5], true);
        crew.take_over();
        assert_eq!(crew.ship(5), Some(1));
        // A third has nothing to fly, until one goes quiet.
        crew.gather(&[0, 5, 2], true);
        crew.take_over();
        assert_eq!(crew.ship(2), None);
        crew.away[0] = true;
        assert!(!crew.gather(&[5, 2], true), "it may be back");
        crew.take_over();
        assert_eq!((crew.ship(2), crew.ship(0)), (Some(0), None));
        // Once it has no ship to come back to it is forgotten.
        assert!(crew.gather(&[5, 2], true));
        assert_eq!(crew.phones, [5, 2]);
        assert!(!crew.is_alone(5));
        crew.away[2] = true;
        assert!(crew.is_alone(5));
    }
}
