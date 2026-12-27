//! Playing on a big screen by phone, each phone a controller: the game's end. It opens a room
//! through gfg-pad, fills in the hands of whoever is there, and tells each phone how its own ship
//! is doing. The phone's end is `controller`.

use gfg_pad::qr::QrCode;
use gfg_pad::{Heard, Host, State, SEATS};

use crate::flight::HZ;
use crate::heard::{tone, Tone};
use crate::mode::Mode;
use crate::run::{Action, Session};
use crate::sim::{Command, Event};
use crate::wire::{Face, Stage, ToGame, ToPad};

/// Seconds without a word from a phone before its hands count as open: phones say something five
/// times a second even when nothing moves.
const SILENT: f64 = 1.0;
/// Seconds without a word before a bot flies for it: a locked or flat phone, whose seat the relay
/// may hold for minutes yet.
const GONE: f64 = 6.0;
/// Seconds between faces when nothing has changed.
const STILL: f64 = 0.5;
/// Seconds between faces when only the score has: it goes up every tick.
const SCORING: f64 = 0.1;
/// A blast this near a ship is felt in its phone, metres.
const NEAR: f32 = 9.0;

pub struct Party {
    host: Host,
    phones: [Phone; SEATS],
    /// What a phone's camera reads to join, and the same address to read.
    pub code: QrCode,
    pub page: String,
}

#[derive(Clone, Default)]
struct Phone {
    hand: Command,
    /// Which game that hand is for.
    round: u8,
    heard: f64,
    /// What it was last told, and when.
    face: Option<Face>,
    told: f64,
}

impl Party {
    /// Opens a room on the site at `site`, where this game's page is at `path`.
    pub fn open(site: &str, path: &str) -> Option<Party> {
        let host = Host::open(site)?;
        let page = host.page(path);
        Some(Party {
            code: QrCode::encode(&page).ok()?,
            page,
            host,
            phones: Default::default(),
        })
    }

    /// Whether phones can join: the room is open.
    pub fn is_open(&self) -> bool {
        self.host.state() == State::Open
    }

    fn here(&self) -> Vec<usize> {
        (0..SEATS).filter(|i| self.host.is_here(*i)).collect()
    }

    /// Takes in what the phones said. `now` is any clock's seconds.
    pub fn listen(&mut self, session: &mut Session, now: f64) {
        let (mut go, mut set_up) = (false, None);
        for news in self.host.poll(now) {
            match news {
                Heard::Here(i) | Heard::Away(i) => {
                    self.phones[i] = Phone {
                        heard: now,
                        ..Phone::default()
                    }
                }
                Heard::Said(i, bytes) => {
                    self.phones[i].heard = now;
                    match ToGame::read(&bytes) {
                        Some(ToGame::Hand(hand, round)) => {
                            self.phones[i].hand = hand;
                            self.phones[i].round = round;
                        }
                        // A game under way is not for just anyone to start over.
                        Some(ToGame::Go) => {
                            go |= session.stage() != Stage::Play || session.crew.is_alone(i)
                        }
                        Some(ToGame::Bots) => set_up = Some(Action::Bots),
                        Some(ToGame::Play(mode)) => set_up = Some(Action::Play(mode)),
                        Some(ToGame::Side) => {
                            set_up = session.crew.ship(i).map(Action::Side).or(set_up)
                        }
                        None => {}
                    }
                }
            }
        }
        let here = self.here();
        for (i, phone) in self.phones.iter().enumerate() {
            let quiet = now - phone.heard;
            session.crew.away[i] = !here.contains(&i) || quiet > GONE;
            let fresh = quiet < SILENT && phone.round == session.round;
            session.crew.hands[i] = if fresh {
                phone.hand
            } else {
                Command::default()
            };
        }
        session.gather(&here);
        if let Some(action) = set_up.filter(|_| session.stage() != Stage::Play) {
            session.act(action);
        }
        if go && !session.crew.phones.is_empty() {
            session.act(Action::Again);
        }
    }

    /// Tells every phone what has changed for it, after `events`.
    pub fn tell(&mut self, session: &Session, events: &[Event], now: f64) {
        for i in self.here() {
            let phone = &mut self.phones[i];
            let ship = session.crew.ship(i);
            let face = face(session, i);
            let was = phone.face;
            let same = |f: &Face| {
                Face {
                    score: face.score,
                    ..*f
                } == face
            };
            let wait = match was {
                Some(f) if f == face => STILL,
                Some(f) if same(&f) => SCORING,
                _ => 0.0,
            };
            if now - phone.told >= wait {
                self.host.say(i, &ToPad::Face(face).bytes());
                phone.face = Some(face);
                phone.told = now;
            }
            // Ships settling into their docks are nothing to feel.
            let Some(ship) = ship.filter(|_| face.stage != Stage::Lobby) else {
                continue;
            };
            let mut felt: Vec<Tone> = Vec::new();
            felt.extend(was.filter(|f| f.round != face.round).map(|_| Tone::Go));
            felt.extend(events.iter().filter_map(|e| felt_by(session, ship, e)));
            if face.bonus && was.is_some_and(|f| !f.bonus) {
                felt.push(Tone::Bonus);
            }
            for tone in felt {
                self.host.say(i, &ToPad::Felt(tone).bytes());
            }
        }
    }
}

/// What something that happened is to this ship's player: it was theirs, their side's, or
/// everyone's.
fn felt_by(session: &Session, ship: usize, event: &Event) -> Option<Tone> {
    let ours = session.mode.side(ship);
    let theirs = match *event {
        Event::Grab { who, from } => who == ship || from == Some(ship),
        Event::Miss(who) | Event::Throw { who, .. } => who == ship,
        Event::Knock { at, .. } => at.distance(session.sim.ship(ship).at) < 0.05,
        Event::Taken(side) | Event::Home(side) => side == ours,
        Event::Out { who, .. } | Event::Lashed { who } => who == ship,
        Event::Broke { .. } | Event::Burst(_) | Event::Woke(_) | Event::Dazed(_) => true,
        Event::Blast { at, .. } => at.distance(session.sim.ship(ship).at) < NEAR,
        Event::Point { side, .. } if side != ours => {
            // Where others score off each other all the time, it is not news.
            let told = matches!(session.mode, Mode::Flag | Mode::Hoops);
            return told.then_some(Tone::Lost);
        }
        Event::Point { .. } | Event::Call(_) => true,
    };
    tone(event).filter(|_| theirs)
}

fn face(session: &Session, phone: usize) -> Face {
    let rules = session.sim.rules();
    let common = Face {
        stage: session.stage(),
        free: session.crew.is_alone(phone),
        round: session.round,
        bots: session.setup.bots as u8,
        mode: session.mode,
        left: rules.left.div_ceil(HZ) as u8,
        ..Face::default()
    };
    let Some(ship) = session.crew.ship(phone) else {
        return common;
    };
    let hold = session.sim.ships()[ship].hold;
    let side = session.mode.side(ship);
    let score = rules.scores[side];
    let others = (0..rules.scores.len()).filter(|i| *i != side);
    let best = others.map(|i| rules.scores[i]).max().unwrap_or(0);
    Face {
        ship: Some(ship),
        holds: hold.is_some(),
        winds: hold.is_some_and(|h| h.winding != 0.0),
        out: !rules.is_in(ship),
        dead: rules.dead[ship] > 0,
        bonus: rules.is_paying() && rules.owner == Some(ship),
        alarm: rules.lots.iter().any(|l| l.side() == Some(side) && !l.hung),
        best: session.mode.mission().map_or(best, |m| m.goal),
        ahead: rules.scores.iter().filter(|s| **s > score).count() as u8,
        score,
        ..common
    }
}
