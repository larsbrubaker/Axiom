//! This phone as the controller for a game on a big screen: the phone's end. It asks how the
//! player likes to steer, sends their hands, and shows and sounds how their own ship is doing. The
//! game's end is `party`; what it looks like is `console`, and the words on that are here.

use agg_gui::draw_ctx::DrawCtx;
use gfg_drive::{Steer, Steering};
use gfg_pad::{Pad, State};
use glam::Vec2;

use crate::board::STEERS;
use crate::console::{places, Shown};
use crate::hands::{circle, push, touches, Finger};
use crate::heard::{Heard, Tone};
use crate::hud::{text, unit, Button, CYAN, HOT, PAPER};
use crate::mission::MISSIONS;
use crate::mode::Mode;
use crate::shown::{ink, Looks};
use crate::sim::Command;
use crate::wire::{Face, Stage, ToGame, ToPad};

/// Seconds between hands when nothing moves; the game counts one silent for five of these as open.
const STILL: f64 = 0.2;
/// The least between two hands, so a phone that draws 120 times a second says 60: the relay drops
/// what comes faster than 90. A little under a frame at 60, whose frames are never quite even.
const SOONEST: f64 = 1.0 / 75.0;
/// Seconds a word stays up.
const WORD: f32 = 1.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Steer(Steer),
    /// Ask again how to steer.
    Change,
    Go,
    Bots,
    /// Another game.
    Play(Mode),
    /// Every mission to pick from, or away with them.
    Missions,
    /// Over to the other side.
    Side,
}

pub struct Controller {
    /// None for one a tool shows, with no room to be in.
    pad: Option<Pad>,
    steering: Steering,
    picked: bool,
    /// Whether the player, or a setting of theirs, refused this page the motion sensor.
    pub refused: bool,
    /// Whether it is showing every mission to pick from.
    missions: bool,
    face: Face,
    hand: (Vec2, bool),
    /// What a tool holds this phone's hand to, in place of its fingers.
    pub held: Option<(Vec2, bool)>,
    looks: Looks,
    word: Option<(&'static str, f32)>,
    sent: Vec<u8>,
    sent_at: f64,
    /// Seconds since the page opened.
    seconds: f32,
    foreign: bool,
}

impl Controller {
    /// Joins `room` on the site at `site`; None if that is not a room.
    pub fn join(site: &str, room: &str) -> Option<Controller> {
        Some(Controller::with(Some(Pad::join(site, room)?)))
    }

    /// One in no room, as it looks told `face`, for a tool to see.
    pub fn told(face: Face, steer: Option<Steer>) -> Controller {
        let mut c = Controller::with(None);
        if let Some(steer) = steer {
            c.press(Press::Steer(steer));
        }
        c.face = face;
        c
    }

    fn with(pad: Option<Pad>) -> Controller {
        Controller {
            pad,
            steering: Steering::new(Steer::Tilt),
            picked: false,
            refused: false,
            missions: false,
            face: Face::default(),
            hand: (Vec2::ZERO, false),
            held: None,
            looks: Looks::STILL,
            word: None,
            sent: Vec::new(),
            sent_at: 0.0,
            seconds: 0.0,
            foreign: false,
        }
    }

    pub fn wants_tilt(&self) -> bool {
        self.picked && self.steering.steer() == Steer::Tilt
    }

    /// Whether tilt was picked and can't be had: no tap brings it.
    fn is_refused(&self) -> bool {
        self.refused && self.steering.steer() == Steer::Tilt
    }

    /// A finger came down at `at`: true if it was on the ship, and the phone is level as it is now.
    pub fn tap(&mut self, at: Vec2) -> bool {
        self.picked && self.steering.tap(at.x.into(), at.y.into())
    }

    fn is_heard(&self) -> bool {
        self.pad.as_ref().is_none_or(Pad::is_heard)
    }

    /// Runs on by a frame; `now` is any clock's seconds. Says what should be heard and felt.
    pub fn advance(
        &mut self,
        dt: f32,
        now: f64,
        fingers: &[Finger],
        tilt: Option<(f64, f64)>,
        size: Vec2,
    ) -> Heard {
        self.seconds += dt;
        let mut heard = Heard::default();
        self.word = (self.word.map(|(w, age)| (w, age + dt))).filter(|w| w.1 < WORD);
        for bytes in self.pad.as_mut().map_or(Vec::new(), |p| p.poll(now)) {
            self.foreign |= ToPad::is_foreign(&bytes);
            match ToPad::read(&bytes) {
                Some(ToPad::Face(f)) => self.hear(f),
                Some(ToPad::Felt(tone)) => {
                    if let Some(word) = self.says(tone) {
                        self.word = Some((word, 0.0));
                    }
                    heard.tones.push(tone);
                }
                None => {}
            }
        }
        if self.is_refused() {
            // Waiting for it would wait for ever: they pick again.
            self.picked = false;
        }
        let places = places(size.x / size.y.max(1.0), false);
        let button = places.button(size);
        self.steering.dial = Some(circle(places.porthole(size)));
        self.hand = match (self.picked, self.held) {
            (false, _) => (Vec2::ZERO, false),
            (true, Some(held)) => held,
            (true, None) => {
                let whole = (size.x.into(), size.y.into());
                let (all, button) = (touches(fingers), Some(circle(button)));
                let read = self
                    .steering
                    .read(&all, tilt, whole, button, dt.min(0.1).into());
                (push(read.0), read.1)
            }
        };
        // Winding, a ship only holds on: its engine is off.
        let burn = if self.face.winds {
            Vec2::ZERO
        } else {
            self.hand.0
        };
        self.looks.follow(burn, -self.hand.0.x * 0.3, dt);
        heard.engine = self.looks.burn * 0.5;

        let hand = ToGame::Hand(Command::new(self.hand.0, self.hand.1), self.face.round).bytes();
        let since = now - self.sent_at;
        if since > STILL || (hand != self.sent && since > SOONEST) {
            if let Some(pad) = &mut self.pad {
                if pad.say(&hand) {
                    self.sent = hand;
                    self.sent_at = now;
                }
            }
        }
        heard
    }

    /// Takes in how the game says it is going.
    fn hear(&mut self, face: Face) {
        let begins = face.round != self.face.round;
        if begins {
            // Level is however the phone is held as each game begins.
            self.steering.let_go();
        }
        if begins || face.stage == Stage::Play {
            // Left open, the missions would be back under the thumbs as the game ends.
            self.missions = false;
        }
        self.face = face;
    }

    /// The word for something that happened, if it is worth one.
    fn says(&self, tone: Tone) -> Option<&'static str> {
        match tone {
            Tone::Go => Some("Go!"),
            Tone::Grab => Some("Got it!"),
            Tone::Steal if self.face.holds => Some("Stole it!"),
            Tone::Steal => Some("Stolen!"),
            Tone::Bonus => Some("Bonus!"),
            Tone::Bell => Some("30 seconds"),
            Tone::Taken => Some("Core taken!"),
            Tone::Home => Some("Core's home"),
            Tone::Point => Some("Point!"),
            Tone::Lost if self.face.mode.mission().is_some() => Some("Lost one"),
            Tone::Lost => Some("They score"),
            Tone::Out => Some("You're out!"),
            Tone::Growl => Some("It is awake"),
            Tone::Lash => Some("It got you!"),
            Tone::Yelp => Some("Good hit!"),
            _ => None,
        }
    }

    pub fn press(&mut self, press: Press) {
        let say = match press {
            Press::Steer(steer) => {
                self.steering = Steering::new(steer);
                self.picked = true;
                // Asked anew, tilt has its answer still to come.
                self.refused = false;
                if steer == Steer::Tilt && !agg_gui::tilt::is_enabled() {
                    agg_gui::tilt::request_enable();
                }
                return;
            }
            Press::Change => {
                self.picked = false;
                return;
            }
            Press::Go => ToGame::Go,
            Press::Bots => ToGame::Bots,
            Press::Missions => {
                self.missions = !self.missions;
                return;
            }
            Press::Play(mode) => {
                self.missions = false;
                ToGame::Play(mode)
            }
            Press::Side => ToGame::Side,
        };
        if let Some(pad) = &mut self.pad {
            pad.say(&say.bytes());
        }
    }

    pub fn buttons(&self, size: Vec2) -> Vec<Button<Press>> {
        let u = unit(size);
        if !self.picked {
            let upright = size.y > size.x;
            let gap = 12.0 * u;
            // Sideways, the ship has the left.
            let from = if upright { 0.0 } else { size.x * 0.38 };
            let room = size.x - from;
            let wide = ((room - 4.0 * gap) / 3.0).min(190.0 * u);
            let one = Vec2::new(wide, 74.0 * u);
            let left = from + (room - 3.0 * wide - 2.0 * gap) / 2.0;
            let y = size.y * if upright { 0.30 } else { 0.36 };
            let steers = STEERS.iter().enumerate();
            return steers
                .map(|(i, (steer, name, _))| Button {
                    at: Vec2::new(left + i as f32 * (wide + gap), y),
                    size: one,
                    action: Press::Steer(*steer),
                    words: name.to_string(),
                    lit: false,
                    edge: None,
                })
                .collect();
        }
        if self.is_choosing() {
            return self.missions(size);
        }
        let edge = 12.0 * u;
        // Upright, four fit in a row.
        let fit = (size.x - 5.0 * edge) / 4.0;
        let one = Vec2::new(fit.min(92.0 * u), 38.0 * u);
        // Below the rail along the top.
        let y = size.y - one.y - edge - size.y * if size.x > size.y { 0.08 } else { 0.05 };
        let right = size.x - edge - one.x;
        let mut out = Vec::new();
        let mut put = |x: f32, down: f32, action, words: String, lit| {
            out.push(Button {
                at: Vec2::new(x, y - down),
                size: one,
                action,
                words,
                lit,
                edge: None,
            })
        };
        let steer = STEERS.iter().find(|s| s.0 == self.steering.steer());
        put(
            edge,
            0.0,
            Press::Change,
            steer.map_or("", |s| s.1).into(),
            false,
        );
        let between = self.face.stage != Stage::Play;
        if self.is_heard() && (between || self.face.free) {
            let words = match self.face.stage {
                Stage::Lobby => "Start",
                Stage::Play | Stage::Over => "Again",
            };
            put(right, 0.0, Press::Go, words.into(), between);
        }
        if self.is_heard() && between && self.face.ship.is_some() {
            let several = if self.face.bots == 1 { "" } else { "s" };
            let next = self.face.mode.next();
            let (press, words) = match self.face.mode {
                Mode::Flag => (Press::Side, "Swap side".to_string()),
                // No rivals there: the way back to the games instead, which after one is with
                // the missions.
                Mode::Mine(_) if self.face.stage == Stage::Over => {
                    (Press::Missions, "Missions".into())
                }
                Mode::Mine(_) => (Press::Play(Mode::default()), "Games".into()),
                _ => (Press::Bots, format!("{} rival{several}", self.face.bots)),
            };
            let onward = match next.mission() {
                Some(_) => "Next mission",
                None => "Next game",
            };
            let (game, onward) = match (self.face.stage, self.face.mode) {
                (Stage::Lobby, Mode::Mine(_)) => (Press::Missions, "Missions"),
                _ => (Press::Play(next), onward),
            };
            // Sideways, the plaque has the middle.
            if size.x > size.y {
                let (x, y) = ((size.x - one.x) / 2.0, size.y * 0.42);
                put(x, y, press, words, false);
                put(x, y + one.y + edge, game, onward.into(), false);
            } else {
                let x = |i: f32| edge + i * (one.x + (right - edge - 3.0 * one.x) / 3.0);
                put(x(1.0), 0.0, press, words, false);
                put(x(2.0), 0.0, game, onward.into(), false);
            }
        }
        out
    }

    /// Whether it steers by tilt and has none yet: a tap brings it.
    fn is_untilted(&self) -> bool {
        self.wants_tilt() && self.steering.tilt_silent()
    }

    /// Whether every mission is there to pick from: only between games down the mine.
    fn is_choosing(&self) -> bool {
        let mine = self.face.mode.mission().is_some() && self.face.ship.is_some();
        self.missions && mine && self.face.stage != Stage::Play && self.cut_off().is_none()
    }

    /// Every mission by its number, and the way back.
    fn missions(&self, size: Vec2) -> Vec<Button<Press>> {
        let u = unit(size);
        let gap = 10.0 * u;
        // Sideways, the ship has the left.
        let (from, across) = match size.y > size.x {
            true => (0.0, 4),
            false => (size.x * 0.38, 6),
        };
        let rows = MISSIONS.len().div_ceil(across);
        let room = size.x - from - 2.0 * gap;
        let wide = ((room + gap) / across as f32 - gap).min(84.0 * u);
        let one = Vec2::new(wide, 48.0 * u);
        let left = from + gap + (room - across as f32 * (wide + gap) + gap) / 2.0;
        let foot = size.y * 0.24;
        let button = |i: usize| {
            let mode = Mode::Mine(i as u8);
            let (row, column) = (rows - 1 - i / across, i % across);
            Button {
                at: Vec2::new(
                    left + column as f32 * (wide + gap),
                    foot + row as f32 * (one.y + gap),
                ),
                size: one,
                action: Press::Play(mode),
                words: (i + 1).to_string(),
                lit: mode == self.face.mode,
                edge: None,
            }
        };
        let mut all: Vec<_> = (0..MISSIONS.len()).map(button).collect();
        let below = [
            (Press::Missions, "Back"),
            (Press::Play(Mode::default()), "Games"),
        ];
        let half = Vec2::new(2.0 * wide + gap, one.y);
        all.extend(
            below
                .into_iter()
                .enumerate()
                .map(|(i, (action, words))| Button {
                    at: Vec2::new(left + i as f32 * (half.x + gap), foot - one.y - gap),
                    size: half,
                    action,
                    words: words.into(),
                    lit: false,
                    edge: None,
                }),
        );
        all
    }

    fn state(&self) -> State {
        self.pad.as_ref().map_or(State::Open, Pad::state)
    }

    /// Why this phone and the game can't hear each other, and what to do about it.
    fn cut_off(&self) -> Option<(&'static str, &'static str)> {
        Some(match self.state() {
            State::Elsewhere => ("This player moved", "The game is open in another tab"),
            State::Full => ("Every seat is taken", "Load the page again to retry"),
            State::Taken => ("That game has gone", "Scan the code on the big screen"),
            State::LetGo => ("You left the game", "Scan the code to come back"),
            State::Opening if self.seconds < 1.0 => return None,
            State::Opening => ("Finding the game...", "Check that you are online"),
            State::Open if self.foreign => ("Another version", "Load the page again on both"),
            State::Open if !self.is_heard() => ("Waiting for the big screen", "Is it still open?"),
            State::Open => return None,
        })
    }

    /// Why this phone is not flying a ship, and what to do about it.
    fn trouble(&self) -> Option<(&'static str, &'static str)> {
        let waits = self.face.stage != Stage::Lobby && self.face.ship.is_none();
        match self.cut_off() {
            Some(why) => Some(why),
            None if self.state() != State::Open => None,
            None if self.is_untilted() => {
                Some(("Tap once for tilt", "Allow motion if the phone asks"))
            }
            None => waits.then_some(("You fly next", "Watch this one")),
        }
    }

    /// What `console` draws.
    pub fn shown(&self) -> Shown {
        Shown {
            mode: self.face.mode,
            ship: self.face.ship,
            push: self.hand.0,
            level: self.steering.lean().map(|l| l.level as f32),
            looks: self.looks,
            pressed: self.hand.1,
            holds: self.face.holds,
            bonus: self.face.bonus,
            seconds: self.seconds,
            asking: !self.picked || self.is_choosing(),
        }
    }

    /// The words and the small buttons.
    pub fn draw(&self, ctx: &mut dyn DrawCtx, size: Vec2) {
        let u = unit(size);
        for b in self.buttons(size) {
            b.draw(ctx, u);
        }
        if self.picked && self.is_choosing() {
            let all = self.buttons(size);
            let (first, last) = (&all[0], &all[MISSIONS.len() - 1]);
            let wide = last.at.x + last.size.x - first.at.x;
            let at = (
                first.at.x + wide / 2.0,
                first.at.y + first.size.y + 18.0 * u,
            );
            text(ctx, "Pick a mission", at, 24.0 * u, wide, PAPER);
            return;
        }
        let trouble = self.trouble();
        if !self.picked {
            let all = self.buttons(size);
            let y = all[0].at.y;
            let cx = all[1].at.x + all[1].size.x / 2.0;
            let wide = all[2].at.x + all[2].size.x - all[0].at.x;
            let refused = self.is_refused();
            let (what, color) = match trouble {
                Some((what, _)) => (what, HOT),
                None if refused => ("Motion is turned off", HOT),
                None => ("How do you steer?", PAPER),
            };
            text(ctx, what, (cx, y + 90.0 * u), 24.0 * u, wide, color);
            text(
                ctx,
                match refused {
                    true => "Pick Swipe or Stick instead.",
                    false => "Change it whenever you like.",
                },
                (cx, y - 24.0 * u),
                13.0 * u,
                wide,
                PAPER,
            );
            if !refused {
                let how = "With tilt, tap your ship to recenter.";
                text(ctx, how, (cx, y - 42.0 * u), 13.0 * u, wide, PAPER);
            }
            return;
        }
        let p = places(size.x / size.y.max(1.0), false);
        let one = size.y / p.high;
        // The plaque: a word, or how it is going.
        let plaque = p.on_screen(p.plaque, size);
        let mode = self.face.mode;
        let tint = self.face.ship.map_or(CYAN, |s| ink(mode, s));
        let most = 5.0 * one;
        let score = match mode {
            Mode::Flag => format!("{} - {}", self.face.score, self.face.best),
            Mode::Mine(_) => format!("{} / {}", self.face.score, self.face.best),
            _ => self.face.score.to_string(),
        };
        let (big, small) = match (trouble, self.word, self.face.stage, self.face.ship) {
            (Some((what, why)), ..) => (what, why.to_string()),
            (_, Some((word, _)), ..) => (word, String::new()),
            (.., Stage::Lobby, Some(ship)) => (mode.name(ship), mode.title().into()),
            (.., Stage::Lobby, None) => ("Hello!", "Four fly at a time".into()),
            (.., Stage::Play, _) => {
                let left = u32::from(self.face.left);
                let clock = format!("{}:{:02}", left / 60, left % 60);
                let how = match self.face {
                    f if f.alarm => "Core taken",
                    f if f.out => "Out",
                    f if f.dead => "Stopped",
                    _ if mode.is_teams() || mode.mission().is_some() => "",
                    _ => self.place(),
                };
                (score.as_str(), format!("{how}   {clock}"))
            }
            (.., Stage::Over, _) if mode.is_teams() => (self.ended(), score.clone()),
            (.., Stage::Over, _) if mode.mission().is_some() => {
                let done = self.face.score >= self.face.best;
                (if done { "Done!" } else { "Not yet" }, score.clone())
            }
            (.., Stage::Over, _) => (self.place(), format!("{score} points")),
        };
        let high = if small.is_empty() { -0.32 } else { -0.08 };
        let at = plaque + Vec2::Y * high * one;
        text(ctx, big, at.into(), 0.95 * one, most, tint);
        let at = plaque - Vec2::Y * 0.62 * one;
        text(ctx, &small, at.into(), 0.42 * one, most, PAPER);
        // What the lens would do now.
        let (lens, r) = p.button(size);
        let does = match (self.face.holds, self.hand.1) {
            _ if self.face.winds => "Let go!",
            (true, _) => "Throw",
            (false, _) => "Grab",
        };
        let at = (lens.x, lens.y - r * 0.12);
        text(ctx, does, at, r * 0.36, r * 1.3, PAPER);
    }

    fn ended(&self) -> &'static str {
        match self.face.score.cmp(&self.face.best) {
            std::cmp::Ordering::Greater => "You win!",
            std::cmp::Ordering::Equal => "A draw",
            std::cmp::Ordering::Less => "You lose",
        }
    }

    fn place(&self) -> &'static str {
        ["1st", "2nd", "3rd", "4th"][usize::from(self.face.ahead).min(3)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_can_pick_any_mission() {
        for stage in [Stage::Lobby, Stage::Over] {
            for steer in [Steer::Swipe, Steer::Tilt] {
                pick(stage, steer);
            }
        }
    }

    #[test]
    fn missions_left_open_are_gone_when_the_game_ends() {
        let at = |stage, round| Face {
            mode: Mode::Mine(0),
            stage,
            round,
            ship: Some(0),
            ..Face::default()
        };
        // Somebody else starts one; the second time this phone hears only that it is over.
        for heard in [&[Stage::Play, Stage::Over][..], &[Stage::Over][..]] {
            let mut phone = Controller::told(at(Stage::Lobby, 1), Some(Steer::Swipe));
            phone.press(Press::Missions);
            phone.hear(at(Stage::Lobby, 1));
            assert!(phone.is_choosing(), "hearing nothing new closes nothing");
            for stage in heard {
                phone.hear(at(*stage, 2));
                assert!(!phone.is_choosing(), "{stage:?}");
            }
        }
    }

    #[test]
    fn missions_never_hide_that_the_game_is_out_of_reach() {
        let face = Face {
            mode: Mode::Mine(0),
            ship: Some(0),
            ..Face::default()
        };
        for steer in [Steer::Swipe, Steer::Tilt] {
            let mut phone = Controller::told(face, Some(steer));
            phone.press(Press::Missions);
            assert!(phone.is_choosing());
            phone.foreign = true;
            assert!(!phone.is_choosing() && phone.trouble().is_some());
        }
    }

    #[test]
    fn a_tap_on_the_ship_makes_level_what_it_is_now_and_never_grabs() {
        let size = Vec2::new(844.0, 390.0);
        let mut phone = Controller::told(Face::default(), Some(Steer::Tilt));
        let lean = |phone: &mut Controller, fingers: &[Finger], x: f64| {
            phone.advance(0.02, 0.0, fingers, Some((x, 40.0)), size);
            phone.hand
        };
        lean(&mut phone, &[], 0.0);
        let (at, _) = places(size.x / size.y, false).porthole(size);
        assert!(lean(&mut phone, &[], 12.0).0.x > 0.5);
        // Held for some frames, and one too quick for a frame to see.
        assert_eq!(
            lean(&mut phone, &[Finger { id: 1, at }], 12.0),
            (Vec2::ZERO, false)
        );
        assert!(lean(&mut phone, &[], 0.0).0.x < -0.5);
        assert!(phone.tap(at));
        assert_eq!(lean(&mut phone, &[], 0.0).0, Vec2::ZERO);
        // The lens still grabs, on a screen of any shape.
        for (x, y) in [
            (844.0, 390.0),
            (390.0, 844.0),
            (1024.0, 768.0),
            (800.0, 790.0),
        ] {
            let size = Vec2::new(x, y);
            let p = places(size.x / size.y, false);
            let ((lens, r), (hole, reach)) = (p.button(size), p.porthole(size));
            assert!(
                reach == 0.0 || lens.distance(hole) + 0.01 >= r + reach * 1.35,
                "{size}: the ship takes the lens's fingers"
            );
        }
    }

    #[test]
    fn a_phone_refused_the_sensor_is_asked_again_how_it_steers() {
        let size = Vec2::new(844.0, 390.0);
        let mut phone = Controller::told(Face::default(), Some(Steer::Tilt));
        phone.advance(0.02, 0.0, &[], None, size);
        assert!(phone.picked, "it may still come");
        phone.refused = true;
        phone.advance(0.02, 0.0, &[], None, size);
        assert!(!phone.picked);
        phone.press(Press::Steer(Steer::Swipe));
        phone.refused = true;
        phone.advance(0.02, 0.0, &[], None, size);
        assert!(phone.picked, "a swipe needs no sensor");
    }

    fn pick(stage: Stage, steer: Steer) {
        let face = Face {
            mode: Mode::Mine(0),
            stage,
            ship: Some(0),
            ..Face::default()
        };
        for size in [
            (390.0, 664.0),
            (320.0, 568.0),
            (667.0, 320.0),
            (844.0, 390.0),
        ] {
            let size = Vec2::from(size);
            let mut phone = Controller::told(face, Some(steer));
            let opens = phone.buttons(size);
            assert!(opens.iter().any(|b| b.action == Press::Missions));
            phone.press(Press::Missions);
            let all = phone.buttons(size);
            for (i, b) in all.iter().enumerate() {
                let end = b.at + b.size;
                assert!(
                    b.at.cmpge(Vec2::ZERO).all() && end.cmple(size).all(),
                    "{size}"
                );
                assert!(b.size.min_element() >= 34.0, "{size}: {}", b.size);
                let over =
                    |o: &Button<Press>| b.at.cmplt(o.at + o.size).all() && o.at.cmplt(end).all();
                assert!(!all[i + 1..].iter().any(over), "{size}: two overlap");
            }
            for i in 0..MISSIONS.len() {
                let play = Press::Play(Mode::Mine(i as u8));
                assert!(all.iter().any(|b| b.action == play), "mission {i}");
            }
            phone.press(Press::Play(Mode::Mine(11)));
            assert!(phone.buttons(size).iter().any(|b| b.action == Press::Go));
        }
    }
}
