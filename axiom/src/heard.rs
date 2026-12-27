//! What a frame of the game sounds like, and feels like on a phone: how loud what goes on is, and
//! what just happened. A shell with a speaker plays it; `wire` carries what happened to a phone.

use crate::rules::{Call, What};
use crate::run::Session;
use crate::sim::Event;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    /// How hard, 0 to 1.
    Knock(f32),
    /// A beam took hold of a ball nobody had.
    Grab,
    /// A beam took it off somebody.
    Steal,
    /// How fast, 0 to 1.
    Throw(f32),
    /// A beam reached for nothing.
    Miss,
    /// The ball began to earn the bonus.
    Bonus,
    /// A core was taken from its base; one is back in it.
    Taken,
    Home,
    /// A point: ours, or anyone's to a screen they share; and one for the others.
    Point,
    Lost,
    /// Something went off, how big, 0 to 1; a ship is out.
    Blast(f32),
    Out,
    /// What lives in the mine wakes, hits a ship, is hit.
    Growl,
    Lash,
    Yelp,
    /// The game begins.
    Go,
    /// The last stretch; one of the last seconds; the end.
    Bell,
    Beep,
    Over,
}

/// Changes of speed, metres a second, that are as hard as a knock gets, and the least worth
/// hearing.
const HARD: f32 = 9.0;
const SOFT: f32 = 1.4;
/// As fast as a throw gets.
const FAST: f32 = 18.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// The engines, 0 to 1.
    pub engine: f32,
    /// Whether a beam has the ball, and how hard it is being wound, 0 to 1.
    pub beam: bool,
    pub winding: f32,
    /// Whether the ball is earning the bonus.
    pub bonus: bool,
    pub tones: Vec<Tone>,
}

/// What an event sounds like, if it does.
pub fn tone(event: &Event) -> Option<Tone> {
    Some(match *event {
        Event::Knock { hard, .. } if hard < SOFT => return None,
        Event::Knock { hard, .. } => Tone::Knock((hard / HARD).min(1.0)),
        Event::Grab { from: None, .. } => Tone::Grab,
        Event::Grab { from: Some(_), .. } => Tone::Steal,
        Event::Throw { speed, .. } => Tone::Throw((speed / FAST).min(1.0)),
        Event::Miss(_) => Tone::Miss,
        Event::Taken(_) => Tone::Taken,
        Event::Home(_) => Tone::Home,
        Event::Point { .. } => Tone::Point,
        Event::Blast { what, .. } => Tone::Blast(match what {
            What::BigBomb => 1.0,
            _ => 0.4,
        }),
        Event::Out { .. } => Tone::Out,
        Event::Broke { .. } => Tone::Lost,
        Event::Burst(_) => Tone::Blast(0.7),
        Event::Woke(_) => Tone::Growl,
        Event::Lashed { .. } => Tone::Lash,
        Event::Dazed(_) => Tone::Yelp,
        Event::Call(Call::Bell) => Tone::Bell,
        Event::Call(Call::Beep) => Tone::Beep,
        Event::Call(Call::Over) => Tone::Over,
    })
}

impl Heard {
    /// The whole game, after `events` in it.
    pub fn of(session: &Session, events: &[Event]) -> Heard {
        let rules = session.sim.rules();
        let mut engine = 0.0;
        for (i, looks) in session.looks.iter().enumerate() {
            // Bots are always at it: a person's own engine is the one to hear.
            engine += looks.burn * if session.is_bot(i) { 0.25 } else { 1.0 };
        }
        let hold = session.sim.ships().iter().find_map(|s| s.hold);
        let going = !rules.is_over();
        Heard {
            engine: if going { (engine / 2.0).min(1.0) } else { 0.0 },
            beam: going && hold.is_some(),
            winding: hold.map_or(0.0, |h| h.winding.abs().min(1.0)),
            bonus: going && rules.is_paying(),
            tones: events.iter().filter_map(tone).collect(),
        }
    }
}
