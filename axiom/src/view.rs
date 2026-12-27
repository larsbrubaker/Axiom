//! The one widget: the arena filling the window, the words on it, and every finger, mouse button
//! and key handed to the session. The window or page around it calls `State::advance` once a frame.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult, Key, MouseButton};
use agg_gui::geometry::{Point, Rect};
use agg_gui::text::Font;
use agg_gui::widget::Widget;
use agg_gui::{Color, Size};
use gfg_drive::Steer;
use gfg_toy::{paint_toys, Pace, Quality, ToyRenderer, View};
use glam::Vec2;

use crate::board::Room;
use crate::cavern::{COARSE, FINE};
use crate::console::Console;
use crate::controller::Controller;
use crate::hands::Finger;
use crate::heard::{Heard, Tone};
use crate::hud;
use crate::look;
use crate::parts::Parts;
use crate::party::Party;
use crate::run::{Action, Session};
use crate::wire::Stage;

/// The mouse's button, among the fingers.
const MOUSE: u64 = u64::MAX;

#[derive(Default)]
pub struct State {
    pub session: Session,
    /// The room phones join, on a screen worth sharing.
    party: Option<Party>,
    /// This is not the game but a phone steering one: `session` is idle.
    pub controller: Option<Controller>,
    /// A menu is open over it: the game waits, though phones may still come and go.
    pub held: bool,
    /// How well it is drawn, and what finds out how many pixels this device has time for.
    pub quality: Quality,
    pub pace: Option<Pace>,
    /// Seconds since the page or window opened.
    now: f64,
    size: Vec2,
    mouse: Option<Vec2>,
    /// Fingers that came down on a button: they fly nothing until they lift.
    spent: Vec<u64>,
}

pub type Shared = Rc<RefCell<State>>;

impl State {
    pub fn share() -> Shared {
        Rc::new(RefCell::new(State {
            size: Vec2::new(1280.0, 720.0),
            ..State::default()
        }))
    }

    /// Opens a room for phones on the site at `origin`, where this game's page is at `path`.
    pub fn invite(&mut self, origin: &str, path: &str) {
        self.party = Party::open(origin, path);
    }

    /// Whether whoever is here steers by leaning.
    pub fn wants_tilt(&self) -> bool {
        match &self.controller {
            Some(c) => c.wants_tilt(),
            None => self.session.hands.picked && self.session.hands.steer() == Steer::Tilt,
        }
    }

    /// Whether it is drawn the way a phone can keep up with.
    fn on_phone(&self) -> bool {
        !self.quality.clear
    }

    /// Whether fingers play it. A phone's do from the start; any other screen says so by being
    /// touched.
    fn touch(&self) -> bool {
        self.on_phone() || agg_gui::touch_state::touch_seen_this_session()
    }

    /// Runs on by a frame of `dt` seconds, and says what should be heard.
    pub fn advance(&mut self, dt: f32) -> Heard {
        self.now += f64::from(dt);
        if let Some(pace) = &mut self.pace {
            pace.frame(dt);
            self.quality.share = pace.share();
        }
        let mut fingers: Vec<Finger> = agg_gui::touch_points::active()
            .iter()
            .map(|t| Finger {
                id: t.id,
                at: vec(t.pos),
            })
            .collect();
        // A touch screen's first finger also arrives as a mouse; count it once.
        if !self.touch() {
            fingers.extend(self.mouse.map(|at| Finger { id: MOUSE, at }));
        }
        self.spent.retain(|id| fingers.iter().any(|f| f.id == *id));
        fingers.retain(|f| !self.spent.contains(&f.id));
        if let Some(controller) = &mut self.controller {
            let tilt = agg_gui::tilt::reading();
            return controller.advance(dt, self.now, &fingers, tilt, self.size);
        }
        if self.touch() && !self.session.hands.picked {
            // Nobody is made to steer in a way they did not pick.
            fingers.clear();
        }
        let round = self.session.round;
        if let Some(party) = &mut self.party {
            party.listen(&mut self.session, self.now);
        }
        let dt = if self.held { 0.0 } else { dt };
        let events = self.session.advance(dt, &fingers, self.size);
        if let Some(party) = &mut self.party {
            party.tell(&self.session, &events, self.now);
        }
        if self.held {
            return Heard::default();
        }
        let mut heard = Heard::of(&self.session, &events);
        if self.session.round != round {
            heard.tones.push(Tone::Go);
        }
        heard
    }

    /// A left press: the mouse's, or a touch agg-gui passes on as one.
    fn pressed(&mut self, at: Vec2) {
        self.mouse = Some(at);
        let taken = match &mut self.controller {
            Some(c) => {
                let all = c.buttons(self.size);
                let press = all.iter().find(|b| b.holds(at)).map(|b| b.action);
                press.map(|p| c.press(p)).is_some()
            }
            None => {
                let all = hud::buttons(&self.session, self.size, self.room());
                let action = all.iter().find(|b| b.holds(at)).map(|b| b.action);
                action.map(|a| self.session.act(a)).is_some()
            }
        };
        if !taken {
            return;
        }
        self.spent.push(MOUSE);
        let near = |t: &&agg_gui::touch_points::TouchPoint| vec(t.pos).distance(at) < 2.0;
        self.spent.extend(
            agg_gui::touch_points::active()
                .iter()
                .filter(near)
                .map(|t| t.id),
        );
    }

    fn room(&self) -> Room<'_> {
        Room {
            touch: self.touch(),
            party: self.party.as_ref(),
        }
    }

    fn key(&mut self, key: &Key) {
        let offered = |s: &State, a: Action| {
            hud::buttons(&s.session, s.size, s.room())
                .iter()
                .any(|b| b.action == a)
        };
        match key {
            Key::Char('r' | 'R') if self.session.stage() != Stage::Lobby => {
                self.session.act(Action::Again)
            }
            Key::Enter if self.session.stage() == Stage::Over || offered(self, Action::Again) => {
                let all = hud::buttons(&self.session, self.size, self.room());
                let lit = all.iter().rfind(|b| b.lit).map(|b| b.action);
                self.session.act(lit.unwrap_or(Action::Again))
            }
            Key::Char('g' | 'G') if self.session.stage() == Stage::Lobby => {
                let next = self.session.mode.next();
                self.session.act(Action::Play(next))
            }
            Key::Char('b' | 'B') if offered(self, Action::Bots) => self.session.act(Action::Bots),
            Key::Char('p' | 'P') if offered(self, Action::People) => {
                self.session.act(Action::People)
            }
            _ => {}
        }
    }
}

fn vec(p: Point) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

/// Titan One: licence beside it.
const FONT: &[u8] = include_bytes!("../assets/TitanOne.ttf");

/// What there is to draw: the game, or a phone's console.
enum Scene {
    Arena(Box<Parts>),
    Console(Console),
}

pub struct ArenaView {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    state: Shared,
    scene: Scene,
    renderer: Rc<RefCell<ToyRenderer>>,
    font: Arc<Font>,
}

impl ArenaView {
    pub fn new(state: Shared) -> ArenaView {
        let mut renderer = ToyRenderer::new();
        let scene = match state.borrow().controller {
            Some(_) => Scene::Console(Console::new(&mut renderer)),
            None => {
                let state = state.borrow();
                let cell = if state.on_phone() { COARSE } else { FINE };
                let parts = Parts::new(&state.session.arena, &mut renderer, cell);
                Scene::Arena(Box::new(parts))
            }
        };
        let font = Font::from_slice(FONT).unwrap_or_else(|_| agg_gui::fonts::standard_ui_font());
        ArenaView {
            bounds: Rect::default(),
            children: Vec::new(),
            state,
            scene,
            renderer: Rc::new(RefCell::new(renderer)),
            font: Arc::new(font),
        }
    }
}

impl Widget for ArenaView {
    fn type_name(&self) -> &'static str {
        "ArenaView"
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }
    fn layout(&mut self, available: Size) -> Size {
        available
    }
    fn needs_draw(&self) -> bool {
        true
    }
    fn is_focusable(&self) -> bool {
        true
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let (w, h) = (self.bounds.width, self.bounds.height);
        let mut state = self.state.borrow_mut();
        state.size = Vec2::new(w as f32, h as f32);
        let aspect = state.size.x / state.size.y.max(1.0);
        if let Scene::Arena(set) = &mut self.scene {
            set.stand_in(&state.session.arena, &mut self.renderer.borrow_mut());
        }
        // Coarser shadows, all of the arena's at once, for a phone.
        let ground = match &self.scene {
            Scene::Arena(_) if state.on_phone() => Some(state.session.arena.ground()),
            _ => None,
        };
        let (toy, lights) = match (&self.scene, &state.controller) {
            (Scene::Console(console), Some(c)) => console.toy(&c.shown(), aspect),
            (Scene::Arena(set), _) => (
                look::toy(&state.session, set, aspect),
                look::lights(&state.session),
            ),
            // A controller is there from the start or never.
            (Scene::Console(_), None) => return,
        };
        let place = [0.0, 0.0, 1.0, 1.0];
        {
            let mut renderer = self.renderer.borrow_mut();
            renderer.set_views(vec![View { toy, place }]);
            renderer.set_lights(vec![lights]);
            renderer.set_quality(Quality {
                ground,
                ..state.quality
            });
        }
        if !paint_toys(ctx, &self.renderer, w, h) {
            ctx.set_fill_color(Color::rgba(0.04, 0.06, 0.09, 1.0));
            ctx.begin_path();
            ctx.rect(0.0, 0.0, w, h);
            ctx.fill();
        }
        ctx.set_font(Arc::clone(&self.font));
        if let Some(c) = &state.controller {
            c.draw(ctx, state.size);
        } else if state.session.eye.is_none() {
            hud::draw(ctx, &state.session, state.size, state.room());
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        let mut s = self.state.borrow_mut();
        match event {
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => s.pressed(vec(*pos)),
            Event::MouseMove { pos } => {
                if s.mouse.is_some() {
                    s.mouse = Some(vec(*pos));
                }
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } => s.mouse = None,
            Event::KeyDown { key, .. } if s.controller.is_none() => {
                s.key(key);
                s.session.hands.key(key, true);
            }
            Event::KeyUp { key, .. } => s.session.hands.key(key, false),
            Event::FocusLost => {
                s.session.hands.drop_keys();
                return EventResult::Ignored;
            }
            _ => return EventResult::Ignored,
        }
        EventResult::ConsumedQuiet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_is_asked_how_it_steers_before_anyone_touches_it() {
        let state = State::share();
        let asked = |s: &State| {
            let all = hud::buttons(&s.session, s.size, s.room());
            all.iter().any(|b| matches!(b.action, Action::Steer(_)))
        };
        let mut state = state.borrow_mut();
        state.size = Vec2::new(844.0, 390.0);
        assert!(!asked(&state), "a computer has keys");
        state.quality = Quality::PHONE;
        assert!(asked(&state));
    }
}
