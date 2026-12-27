//! What the big screen and a phone tell each other, in a few bytes each: the hands one way, how
//! that player is doing the other. gfg-pad carries them. A desktop game and the site's page can be
//! of different days, so the game says which `VERSION` of this it speaks.

use glam::Vec2;

use crate::heard::Tone;
use crate::mode::Mode;
use crate::sim::Command;

/// Goes up whenever a message changes its meaning.
pub const VERSION: u8 = 5;

/// A phone to the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToGame {
    /// The hands, and which game (`Face::round`) they are for: ones still on their way when the
    /// next begins are not for that.
    Hand(Command, u8),
    /// Start the game, or the next one.
    Go,
    /// Another number of rivals.
    Bots,
    /// Another game.
    Play(Mode),
    /// Over to the other side.
    Side,
}

/// The game to one phone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToPad {
    Face(Face),
    /// Something happened to its own ship.
    Felt(Tone),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Everyone is in the docks, until somebody starts it.
    #[default]
    Lobby,
    Play,
    Over,
}

/// How a phone's player is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    pub mode: Mode,
    pub stage: Stage,
    /// The ship it flies; one that came when all were taken waits.
    pub ship: Option<usize>,
    /// Whether this phone may start a game though one is on.
    pub free: bool,
    /// Whether its beam has the ball, is winding it, and whether the ball is its own and earning
    /// the bonus.
    pub holds: bool,
    pub winds: bool,
    pub bonus: bool,
    /// Its side's core is not at home.
    pub alarm: bool,
    /// Its ship is out, or its engine is dead.
    pub out: bool,
    pub dead: bool,
    /// Counts the games begun, so a phone levels its tilt for each.
    pub round: u8,
    pub bots: u8,
    /// How many are ahead of it, its side's score, and the best of the others',
    /// or on a mission how much is enough.
    pub ahead: u8,
    pub score: u32,
    pub best: u32,
    /// Seconds to go.
    pub left: u8,
}

impl ToGame {
    pub fn bytes(self) -> Vec<u8> {
        match self {
            ToGame::Hand(c, round) => {
                let [x, y] = c.push.map(|v| v as u8);
                vec![0, x, y, u8::from(c.button), round]
            }
            ToGame::Go => vec![1],
            ToGame::Bots => vec![2],
            ToGame::Play(mode) => vec![3, mode.number()],
            ToGame::Side => vec![4],
        }
    }

    pub fn read(bytes: &[u8]) -> Option<ToGame> {
        match *bytes {
            [0, x, y, button @ (0 | 1), round] => {
                let push = Vec2::new(f32::from(x as i8), f32::from(y as i8)) / 127.0;
                // Made again here, so that no phone pushes harder than anyone else.
                Some(ToGame::Hand(Command::new(push, button == 1), round))
            }
            [1] => Some(ToGame::Go),
            [2] => Some(ToGame::Bots),
            [3, mode] => Mode::of(mode).map(ToGame::Play),
            [4] => Some(ToGame::Side),
            _ => None,
        }
    }
}

impl ToPad {
    pub fn bytes(self) -> Vec<u8> {
        match self {
            ToPad::Face(f) => {
                let flags = [f.free, f.holds, f.winds, f.bonus, f.alarm, f.out, f.dead];
                let flags = (0..).zip(flags).map(|(i, on)| u8::from(on) << i).sum();
                let ship = f.ship.map_or(255, |s| s as u8);
                let mut out = vec![0, VERSION, f.mode.number(), f.stage as u8, ship, flags];
                out.extend([f.round, f.bots, f.ahead, f.left]);
                out.extend(f.score.to_le_bytes());
                out.extend(f.best.to_le_bytes());
                out
            }
            ToPad::Felt(tone) => {
                let (kind, how) = match tone {
                    Tone::Knock(hard) => (0, hard),
                    Tone::Throw(fast) => (1, fast),
                    Tone::Grab => (2, 0.0),
                    Tone::Steal => (3, 0.0),
                    Tone::Miss => (4, 0.0),
                    Tone::Bonus => (5, 0.0),
                    Tone::Go => (6, 0.0),
                    Tone::Bell => (7, 0.0),
                    Tone::Beep => (8, 0.0),
                    Tone::Over => (9, 0.0),
                    Tone::Taken => (10, 0.0),
                    Tone::Home => (11, 0.0),
                    Tone::Point => (12, 0.0),
                    Tone::Lost => (13, 0.0),
                    Tone::Blast(big) => (14, big),
                    Tone::Out => (15, 0.0),
                    Tone::Growl => (16, 0.0),
                    Tone::Lash => (17, 0.0),
                    Tone::Yelp => (18, 0.0),
                };
                vec![1, kind, (how.clamp(0.0, 1.0) * 255.0) as u8]
            }
        }
    }

    /// None for what this build does not know: another version's.
    pub fn read(bytes: &[u8]) -> Option<ToPad> {
        match *bytes {
            [0, VERSION, mode, stage, ship, flags, round, bots, ahead, left, a, b, c, d, e, f, g, h] => {
                Some(ToPad::Face(Face {
                    mode: Mode::of(mode)?,
                    stage: match stage {
                        0 => Stage::Lobby,
                        1 => Stage::Play,
                        2 => Stage::Over,
                        _ => return None,
                    },
                    ship: (ship != 255).then_some(ship.into()),
                    free: flags & 1 != 0,
                    holds: flags & 2 != 0,
                    winds: flags & 4 != 0,
                    bonus: flags & 8 != 0,
                    alarm: flags & 16 != 0,
                    out: flags & 32 != 0,
                    dead: flags & 64 != 0,
                    round,
                    bots,
                    ahead,
                    left,
                    score: u32::from_le_bytes([a, b, c, d]),
                    best: u32::from_le_bytes([e, f, g, h]),
                }))
            }
            [1, kind, how] => {
                let how = f32::from(how) / 255.0;
                Some(ToPad::Felt(match kind {
                    0 => Tone::Knock(how),
                    1 => Tone::Throw(how),
                    2 => Tone::Grab,
                    3 => Tone::Steal,
                    4 => Tone::Miss,
                    5 => Tone::Bonus,
                    6 => Tone::Go,
                    7 => Tone::Bell,
                    8 => Tone::Beep,
                    9 => Tone::Over,
                    10 => Tone::Taken,
                    11 => Tone::Home,
                    12 => Tone::Point,
                    13 => Tone::Lost,
                    14 => Tone::Blast(how),
                    15 => Tone::Out,
                    16 => Tone::Growl,
                    17 => Tone::Lash,
                    18 => Tone::Yelp,
                    _ => return None,
                }))
            }
            _ => None,
        }
    }

    /// Whether this is a game of another version: its phones must load another page.
    pub fn is_foreign(bytes: &[u8]) -> bool {
        matches!(*bytes, [0, version, ..] if version != VERSION)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_arrive_as_they_were() {
        for push in [Vec2::ZERO, Vec2::X, -Vec2::Y, Vec2::new(0.6, -0.8)] {
            let hand = ToGame::Hand(Command::new(push, true), 7);
            assert_eq!(ToGame::read(&hand.bytes()), Some(hand), "{push}");
            assert!(hand.bytes().len() <= gfg_pad::frame::MOST_TO_HOST);
        }
        for word in [
            ToGame::Go,
            ToGame::Bots,
            ToGame::Play(Mode::Flag),
            ToGame::Side,
        ] {
            assert_eq!(ToGame::read(&word.bytes()), Some(word));
        }
        let Some(ToGame::Hand(got, _)) = ToGame::read(&[0, 127, 127, 0, 0]) else {
            panic!("not a hand")
        };
        assert_eq!(
            got.push,
            [90, 90],
            "a phone cannot push harder than anyone else"
        );
        for bad in [&[][..], &[0], &[0, 1, 2, 9, 0], &[7], &[1, 1], &[3, 99]] {
            assert_eq!(ToGame::read(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_face_arrives_as_it_was_and_another_versions_does_not() {
        let face = Face {
            mode: Mode::Flag,
            stage: Stage::Play,
            ship: Some(3),
            free: true,
            holds: true,
            winds: false,
            bonus: true,
            alarm: true,
            out: true,
            dead: true,
            round: 9,
            bots: 2,
            ahead: 1,
            score: 59_400,
            best: 70_000,
            left: 90,
        };
        for f in [face, Face::default()] {
            assert_eq!(ToPad::read(&ToPad::Face(f).bytes()), Some(ToPad::Face(f)));
        }
        let mut bytes = ToPad::Face(face).bytes();
        assert!(!ToPad::is_foreign(&bytes) && bytes.len() <= gfg_pad::frame::MOST_TO_PAD);
        bytes[1] = VERSION + 1;
        assert!(ToPad::read(&bytes).is_none() && ToPad::is_foreign(&bytes));
        for tone in [Tone::Knock(1.0), Tone::Throw(0.0), Tone::Steal, Tone::Yelp] {
            let felt = ToPad::Felt(tone);
            assert_eq!(ToPad::read(&felt.bytes()), Some(felt));
        }
    }
}
