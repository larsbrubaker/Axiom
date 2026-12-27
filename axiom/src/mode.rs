//! The games there are to play: what each is called, how it is told in a line, whether it is
//! played in teams, and how long it lasts. `rules` says how each is won.

use crate::flight::HZ;
use crate::mission::{Mission, MISSIONS};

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
    /// A mission down the mine, everybody together: which of `MISSIONS`.
    Mine(u8),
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
    /// The games against each other.
    pub const GAMES: [Mode; 5] = [
        Mode::KeepAway,
        Mode::Flag,
        Mode::Hoops,
        Mode::Sumo,
        Mode::Bombs,
    ];

    /// Those, and every mission.
    pub fn all() -> impl Iterator<Item = Mode> + Clone {
        let missions = (0..MISSIONS.len()).map(|i| Mode::Mine(i as u8));
        Mode::GAMES.into_iter().chain(missions)
    }

    pub fn mission(self) -> Option<&'static Mission> {
        match self {
            Mode::Mine(i) => MISSIONS.get(usize::from(i)),
            _ => None,
        }
    }

    pub fn next(self) -> Mode {
        let mut after = Mode::all().skip_while(|m| *m != self).skip(1);
        after.next().unwrap_or_default()
    }

    /// Its number in messages, and back.
    pub fn number(self) -> u8 {
        const FIRST: u8 = 16;
        match self {
            Mode::Mine(i) => FIRST + i,
            game => Mode::GAMES.iter().position(|m| *m == game).unwrap_or(0) as u8,
        }
    }

    pub fn of(number: u8) -> Option<Mode> {
        Mode::all().find(|m| m.number() == number)
    }

    pub fn title(self) -> &'static str {
        match self {
            Mode::KeepAway => "Keep Away",
            Mode::Flag => "Capture the Flag",
            Mode::Hoops => "Basketball",
            Mode::Sumo => "Sumo",
            Mode::Bombs => "Death Match",
            Mode::Mine(_) => self.mission().map_or("", |m| m.name),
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
            Mode::Mine(_) => "The Mine",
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
            Mode::Mine(_) => self.mission().map_or("", |m| m.how),
        }
    }

    pub fn is_teams(self) -> bool {
        self == Mode::Flag
    }

    /// Ticks a game lasts at the most.
    pub fn length(self) -> u32 {
        match self {
            Mode::KeepAway => 90 * HZ,
            Mode::Mine(_) => self.mission().map_or(180, |m| m.seconds) * HZ,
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
        match self {
            Mode::Flag => who % 2,
            Mode::Mine(_) => 0,
            _ => who,
        }
    }

    /// How many sides `ships` make.
    pub fn sides(self, ships: usize) -> usize {
        match self {
            Mode::Flag => 2,
            Mode::Mine(_) => 1,
            _ => ships,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_go_round_and_their_numbers_come_back() {
        let mut mode = Mode::default();
        for _ in Mode::all() {
            assert_eq!(Mode::of(mode.number()), Some(mode));
            mode = mode.next();
        }
        assert_eq!((mode, Mode::of(99)), (Mode::default(), None));
    }
}
