//! The game the tools play: the real widget tree with no window, and what each ship's hands were
//! last told to do.

use std::collections::HashMap;

use agg_gui::event::{Key, Modifiers, MouseButton};
use agg_gui::App;
use axiom::board::STEERS;
use axiom::controller::{Controller, Press};
use axiom::crew::SHIPS;
use axiom::flight::HZ;
use axiom::mode::Mode;
use axiom::run::{Session, Setup};
use axiom::sim::{Command, Event, Saved};
use axiom::view::{ArenaView, Shared, State};
use axiom::wire::{Face, Stage};
use gfg_mcp::ToolResult;
use gfg_scene::Camera;
use gfg_stage::args::{numbers, size, text, whole};
use gfg_stage::{sheet, Easel, Picture, Said};
use glam::{Vec2, Vec3};
use serde_json::{json, Value};

/// The most pictures one call answers with.
const MOST: usize = 240;

/// Where a stick is held.
#[derive(Clone, Copy, Debug)]
enum Stick {
    Push(Vec2),
    /// Toward a place.
    To(Vec2),
    /// Round, turns a second.
    Swirl(f32),
}

#[derive(Clone, Copy, Debug)]
struct Hand {
    stick: Stick,
    button: bool,
}

const IDLE: Hand = Hand {
    stick: Stick::Push(Vec2::ZERO),
    button: false,
};

pub struct Game {
    state: Shared,
    app: App,
    easel: Easel,
    /// One for each ship the client flies; none when the screen's own hands do.
    hands: Vec<Hand>,
    kept: HashMap<String, Saved>,
}

impl Game {
    pub fn new() -> Game {
        let state = State::share();
        let app = App::new(Box::new(ArenaView::new(state.clone())));
        let mut game = Game {
            state,
            app,
            easel: Easel::default(),
            hands: Vec::new(),
            kept: HashMap::new(),
        };
        game.app.focus_first();
        game.begin(Mode::default(), Setup { people: 1, bots: 0 }, false);
        game
    }

    fn begin(&mut self, mode: Mode, setup: Setup, menu: bool) {
        let mut session = Session::new(mode, setup);
        self.hands.clear();
        if !menu {
            self.hands.resize(setup.people, IDLE);
            session.given = Some(Vec::new());
        }
        self.state.borrow_mut().session = session;
        self.kept.clear();
    }

    pub fn call(&mut self, name: &str, v: &Value) -> Said<ToolResult> {
        match name {
            "new_game" => {
                let people = whole(v, "ships").unwrap_or(1);
                let bots = whole(v, "bots").unwrap_or(0);
                if !(1..=SHIPS).contains(&(people + bots)) {
                    return Err("there are one to four ships, yours and bots together".into());
                }
                let menu = v.get("menu").and_then(Value::as_bool) == Some(true);
                if menu && people == 0 {
                    return Err("the menu is for people: `ships` 1 or 2".into());
                }
                self.begin(mode(v)?, Setup { people, bots }, menu);
                Ok(ToolResult::json(self.report()))
            }
            "play" => self.play(v),
            "screen" => {
                let shot = self.easel.paint(&mut self.app, size(v)?)?;
                self.answer(self.report(), vec![shot], None)
            }
            "state" => Ok(ToolResult::json(self.report())),
            "place" => self.place(v),
            "eye" => self.eye(v),
            "keep" => {
                let saved = self.state.borrow().session.sim.save();
                self.kept.insert(text(v, "name"), saved);
                Ok(ToolResult::text("kept"))
            }
            "back" => {
                let name = text(v, "name");
                let saved = self.kept.get(&name);
                let saved = saved.ok_or_else(|| format!("nothing kept as {name:?}"))?;
                if !self.state.borrow_mut().session.restore(saved) {
                    return Err("that tick cannot be read back".into());
                }
                Ok(ToolResult::json(self.report()))
            }
            "press" => self.press(v),
            "phone" => self.phone(v),
            _ => Err(format!("no tool {name:?}")),
        }
    }

    fn take_hands(&mut self, v: &Value) -> Said<()> {
        let list = v.get("hands").and_then(Value::as_array);
        for h in list.into_iter().flatten() {
            let count = self.hands.len();
            let hand = whole(h, "ship").and_then(|i| self.hands.get_mut(i));
            let hand = hand.ok_or_else(|| format!("you fly {count} ships, numbered from 0"))?;
            if let Some(push) = numbers::<2>(h, "push")? {
                hand.stick = Stick::Push(push.into());
            }
            if let Some(to) = numbers::<2>(h, "to")? {
                hand.stick = Stick::To(to.into());
            }
            if let Some(turns) = h.get("swirl").and_then(Value::as_f64) {
                hand.stick = Stick::Swirl(turns as f32);
            }
            if let Some(button) = h.get("button").and_then(Value::as_bool) {
                hand.button = button;
            }
        }
        Ok(())
    }

    fn play(&mut self, v: &Value) -> Said<ToolResult> {
        let ticks = whole(v, "ticks").ok_or("`ticks` is needed")?.min(7200);
        let size = size(v)?;
        let every = whole(v, "every").filter(|n| *n > 0);
        if every.is_some_and(|n| ticks / n > MOST) {
            return Err("too many pictures: ask for fewer ticks or a bigger `every`".into());
        }
        self.take_hands(v)?;
        let mut shots = Vec::new();
        let mut happened = Vec::new();
        for i in 1..=ticks {
            let events = self.tick(size);
            let tick = self.state.borrow().session.sim.tick();
            let mode = self.state.borrow().session.mode;
            happened.extend(events.iter().filter_map(|e| told(mode, e, tick)));
            if every.is_some_and(|n| i % n == 0) {
                shots.push(self.easel.paint(&mut self.app, size)?);
            }
        }
        if every.is_none() && v.get("picture").and_then(Value::as_bool) == Some(true) {
            shots.push(self.easel.paint(&mut self.app, size)?);
        }
        let mut report = self.report();
        report["happened"] = happened.into();
        self.answer(report, shots, whole(v, "sheet"))
    }

    fn tick(&mut self, size: [u32; 2]) -> Vec<Event> {
        let session = &mut self.state.borrow_mut().session;
        if session.given.is_some() {
            let sim = &session.sim;
            let flown = self.hands.iter().enumerate().map(|(i, hand)| {
                let push = match hand.stick {
                    Stick::Push(push) => push,
                    Stick::To(to) => {
                        let me = sim.ship(i);
                        ((to - me.at) * 2.0).clamp_length_max(9.0) * 0.3 - me.v * 0.3
                    }
                    Stick::Swirl(turns) => {
                        let t = sim.tick() as f32 / HZ as f32;
                        Vec2::from_angle(t * turns * std::f32::consts::TAU)
                    }
                };
                Command::new(push, hand.button)
            });
            session.given = Some(flown.collect());
        }
        let events = session.step();
        session.look(1.0 / HZ as f32, size[0] as f32 / size[1] as f32);
        events
    }

    fn place(&mut self, v: &Value) -> Said<ToolResult> {
        let at = numbers::<2>(v, "at")?.ok_or("`at` is needed")?;
        let velocity = numbers::<2>(v, "velocity")?.unwrap_or_default();
        {
            let sim = &mut self.state.borrow_mut().session.sim;
            let ships = sim.ships().len();
            // The things' bodies come after the ships'.
            let (ship, thing) = (whole(v, "ship"), whole(v, "thing").unwrap_or(0));
            if ship.is_some_and(|s| s >= ships) || thing >= sim.things() {
                let things = sim.things();
                return Err(format!(
                    "there are {ships} ships and {things} things, from 0"
                ));
            }
            let body = ship.unwrap_or(ships + thing);
            sim.place(body, at.into(), velocity.into());
        }
        Ok(ToolResult::json(self.report()))
    }

    fn eye(&mut self, v: &Value) -> Said<ToolResult> {
        let eye = match (numbers::<3>(v, "from")?, numbers::<3>(v, "to")?) {
            (Some(from), Some(to)) => {
                let (eye, target) = (Vec3::from(from), Vec3::from(to));
                let fov = v.get("fov").and_then(Value::as_f64).unwrap_or(28.0) as f32;
                Some(Camera {
                    eye,
                    target,
                    fov_y: fov.to_radians(),
                    near: 0.1,
                    far: eye.distance(target) + 80.0,
                })
            }
            (None, None) => None,
            _ => return Err("`from` and `to` go together".into()),
        };
        self.state.borrow_mut().session.eye = eye;
        Ok(ToolResult::text("looking"))
    }

    /// A phone's console, told what the game would tell it.
    fn phone(&mut self, v: &Value) -> Said<ToolResult> {
        let is = |name: &str| v.get(name).and_then(Value::as_bool) == Some(true);
        let stage = match text(v, "stage").as_str() {
            "" | "play" => Stage::Play,
            "lobby" => Stage::Lobby,
            "over" => Stage::Over,
            other => return Err(format!("no stage {other:?}")),
        };
        let face = Face {
            mode: mode(v)?,
            best: whole(v, "best").unwrap_or(0) as u32,
            alarm: is("alarm"),
            out: is("out"),
            dead: is("dead"),
            stage,
            ship: whole(v, "ship").filter(|s| *s < SHIPS),
            holds: is("holds"),
            winds: is("winds"),
            bonus: is("bonus"),
            score: whole(v, "score").unwrap_or(0) as u32,
            bots: 3,
            left: 72,
            ..Face::default()
        };
        let named = text(v, "steer");
        let steer = STEERS.iter().find(|s| s.1.eq_ignore_ascii_case(&named));
        let mut phone = Controller::told(face, steer.map(|s| s.0));
        let push = numbers::<2>(v, "push")?.unwrap_or_default();
        phone.held = Some((push.into(), is("button")));
        if is("missions") {
            phone.press(Press::Missions);
        }
        let size = size(v)?;
        let view = Vec2::new(size[0] as f32, size[1] as f32);
        for i in 0..HZ {
            phone.advance(1.0 / HZ as f32, f64::from(i), &[], Some((0.0, 0.0)), view);
        }
        let state = State::share();
        state.borrow_mut().controller = Some(phone);
        let mut app = App::new(Box::new(ArenaView::new(state)));
        // Its own meshes and painter: a console is made once and shown once.
        let shot = Easel::default().paint(&mut app, size)?;
        Ok(ToolResult::text("a phone").with_image_png(shot.png()?))
    }

    fn press(&mut self, v: &Value) -> Said<ToolResult> {
        // The view learns its size as it paints.
        self.easel.paint(&mut self.app, size(v)?)?;
        if let Some([x, y]) = numbers::<2>(v, "at")? {
            let (x, y, none) = (f64::from(x), f64::from(y), Modifiers::default());
            self.app.on_mouse_move(x, y);
            self.app.on_mouse_down(x, y, MouseButton::Left, none);
            self.app.on_mouse_up(x, y, MouseButton::Left, none);
        }
        let name = text(v, "key");
        let key = match name.as_str() {
            "Enter" => Some(Key::Enter),
            one => one.chars().next().map(Key::Char),
        };
        if let Some(key) = key {
            self.app.on_key_down(key.clone(), Modifiers::default());
            self.app.on_key_up(key, Modifiers::default());
        }
        Ok(ToolResult::json(self.report()))
    }

    fn report(&self) -> Value {
        let state = self.state.borrow();
        let s = &state.session;
        let round = |v: Vec2| v.to_array().map(|n| (f64::from(n) * 100.0).round() / 100.0);
        let rules = s.sim.rules();
        let ships: Vec<Value> = (0..s.sim.ships().len())
            .map(|i| {
                let (m, hold) = (s.sim.ship(i), s.sim.ships()[i].hold);
                json!({
                    "ship": i, "name": s.mode.name(i), "bot": s.is_bot(i),
                    "at": round(m.at), "velocity": round(m.v),
                    "holds": hold.is_some(), "out": rules.out[i], "dead": rules.dead[i],
                    "winding": hold.map_or(0.0, |h| h.winding),
                })
            })
            .collect();
        let things: Vec<Value> = (0..s.sim.things())
            .map(|i| {
                let (m, lot) = (s.sim.thing(i), rules.lots[i]);
                json!({
                    "thing": i, "at": round(m.at), "velocity": round(m.v),
                    "what": format!("{:?}", lot.what), "side": lot.side(), "hung": lot.hung, "gone": lot.gone, "holder": s.sim.holder(i),
                })
            })
            .collect();
        json!({
            "game": s.mode.title(), "tick": s.sim.tick(),
            "seconds_left": f64::from(rules.left) / f64::from(HZ),
            "running": rules.running, "over": rules.is_over(),
            "scores": rules.scores, "gates": rules.gates, "lost": rules.lost, "won": rules.won, "owner": rules.owner, "bonus": rules.bonus,
            "things": things,
            "ships": ships,
            "hash": format!("{:016x}", s.sim.hash()),
        })
    }

    /// The report, and the pictures one by one or on a sheet.
    fn answer(
        &self,
        report: Value,
        shots: Vec<Picture>,
        across: Option<usize>,
    ) -> Said<ToolResult> {
        let shots = match across.filter(|n| *n > 0) {
            Some(across) if shots.len() > 1 => vec![sheet(&shots, across)?],
            _ => shots,
        };
        let mut out = ToolResult::json(report);
        for s in &shots {
            out = out.with_image_png(s.png()?);
        }
        Ok(out)
    }
}

/// The game asked for, by its short name.
fn mode(v: &Value) -> Said<Mode> {
    let named = text(v, "game");
    let mut all = Mode::all();
    match all.find(|m| {
        [m.short(), m.title()]
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&named))
    }) {
        Some(mode) => Ok(mode),
        None if named.is_empty() => Ok(Mode::default()),
        None => Err(format!("no game {named:?}")),
    }
}

/// An event in words, but for the small knocks.
fn told(mode: Mode, event: &Event, tick: u32) -> Option<String> {
    let what = match *event {
        Event::Grab { who, from: None } => format!("{} took hold", mode.name(who)),
        Event::Grab {
            who,
            from: Some(from),
        } => format!("{} took it off {}", mode.name(who), mode.name(from)),
        Event::Miss(who) => format!("{} reached for nothing", mode.name(who)),
        Event::Throw { who, speed } => format!("{} threw it at {speed:.1} m/s", mode.name(who)),
        Event::Knock { hard, .. } if hard < 3.0 => return None,
        Event::Knock { at, hard } => format!("a knock of {hard:.1} m/s at {at}"),
        Event::Taken(side) => format!("{}'s core was taken", mode.name(side)),
        Event::Home(side) => format!("{}'s core is home", mode.name(side)),
        Event::Point { side, by, points } => {
            format!("{points} to {}, by {}", mode.name(side), mode.name(by))
        }
        Event::Blast { at, what, by } => format!("{}'s {what:?} went off at {at}", mode.name(by)),
        Event::Out { who, by } => {
            let by = by.map_or(String::new(), |b| format!(", by {}", mode.name(b)));
            format!("{} is out{by}", mode.name(who))
        }
        Event::Broke { at, what } => format!("a {what:?} broke at {at}"),
        Event::Woke(at) => format!("a Boctopus woke at {at}"),
        Event::Lashed { who } => format!("a Boctopus hit {}", mode.name(who)),
        Event::Dazed(at) => format!("a Boctopus was hit at {at}"),
        Event::Burst(gate) => format!("gate {gate} burst"),
        Event::Call(call) => format!("{call:?}"),
    };
    Some(format!("{tick}: {what}"))
}
