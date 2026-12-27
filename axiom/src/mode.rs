//! The games there are to play: what each is called, how it is told in a line, whether it is
//! played in teams, and how long it lasts. `rules` says how each is won.

use crate::flight::HZ;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Hold the ball.
    #[default]
    KeepAway,
    /// Two teams, a core each: bring theirs home.
    Flag,
    /// Basketball.
    Hoops,
    /// Out of the ring with everyone else.
    Sumo,
    /// Bombs.
    Bombs,
}

/// A ship's name and colour, sRGB.
type Seat = (&'static str, u32);

/// By seat: everyone for themselves, and in teams, where every other seat is on the same side.
const ALONE: [Seat; 4] = [
    ("Blue", 0x3F8CFF),
    ("Red", 0xFF3B26),
    ("Gold", 0xFFC81A),
    ("Violet", 0xC24BFF),
];
const TEAMS: [Seat; 4] = [
    ("Blue", 0x3F8CFF),
    ("Red", 0xFF3B26),
    ("Sky", 0x5CD6FF),
    ("Ember", 0xFF8B3A),
];

impl Mode {
    pub const ALL: [Mode; 5] = [
        Mode::KeepAway,
        Mode::Flag,
        Mode::Hoops,
        Mode::Sumo,
        Mode::Bombs,
    ];

    pub fn next(self) -> Mode {
        let at = Mode::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Mode::ALL[(at + 1) % Mode::ALL.len()]
    }

    /// Its number in messages, and back.
    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn of(number: u8) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.number() == number)
    }

    pub fn title(self) -> &'static str {
        match self {
            Mode::KeepAway => "Keep Away",
            Mode::Flag => "Capture the Flag",
            Mode::Hoops => "Basketball",
            Mode::Sumo => "Sumo",
            Mode::Bombs => "Death Match",
        }
    }

    /// The same for a small button.
    pub fn short(self) -> &'static str {
        match self {
            Mode::KeepAway => "Keep Away",
            Mode::Flag => "Flag",
            Mode::Hoops => "Hoops",
            Mode::Sumo => "Sumo",
            Mode::Bombs => "Bombs",
        }
    }

    /// How to win, in a line.
    pub fn how(self) -> &'static str {
        match self {
            Mode::KeepAway => "Hold the ball. In the hoops it pays ten times over.",
            Mode::Flag => "Haul their core home while yours is safe. First to three.",
            Mode::Hoops => "Down through the hoop. Throw from further for more. First to ten.",
            Mode::Sumo => "Do not touch the ring. Grab the others and throw them at it.",
            Mode::Bombs => "Grab a bomb, wind it up, throw it at somebody. First to ten.",
        }
    }

    pub fn is_teams(self) -> bool {
        self == Mode::Flag
    }

    /// Ticks a game lasts at the most.
    pub fn length(self) -> u32 {
        match self {
            Mode::KeepAway => 90 * HZ,
            _ => 180 * HZ,
        }
    }

    pub fn name(self, who: usize) -> &'static str {
        self.seat(who).0
    }

    /// A seat's colour, sRGB.
    pub fn rgb(self, who: usize) -> u32 {
        self.seat(who).1
    }

    fn seat(self, who: usize) -> Seat {
        let all = if self.is_teams() { TEAMS } else { ALONE };
        all[who % all.len()]
    }

    /// The side a seat is on. In teams the first seat of each side gives it its name and colour.
    pub fn side(self, who: usize) -> usize {
        if self.is_teams() {
            who % 2
        } else {
            who
        }
    }

    /// How many sides `ships` make.
    pub fn sides(self, ships: usize) -> usize {
        if self.is_teams() {
            2
        } else {
            ships
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_go_round_and_their_numbers_come_back() {
        let mut mode = Mode::default();
        for _ in Mode::ALL {
            assert_eq!(Mode::of(mode.number()), Some(mode));
            mode = mode.next();
        }
        assert_eq!((mode, Mode::of(99)), (Mode::default(), None));
    }
}
