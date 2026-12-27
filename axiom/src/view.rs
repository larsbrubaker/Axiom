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
use gfg_toy::{paint_toys, ToyRenderer, View};
use glam::Vec2;

use crate::hands::Finger;
use crate::hud;
use crate::look;
use crate::parts::Parts;
use crate::run::{Action, Session};
use crate::sim;

/// The mouse's button, among the fingers.
const MOUSE: u64 = u64::MAX;

#[derive(Default)]
pub struct State {
    pub session: Session,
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

    /// Runs on by a frame of `dt` seconds, and says what happened.
    pub fn advance(&mut self, dt: f32) -> Vec<sim::Event> {
        let mut fingers: Vec<Finger> = agg_gui::touch_points::active()
            .iter()
            .map(|t| Finger {
                id: t.id,
                at: vec(t.pos),
            })
            .collect();
        // A touch screen's first finger also arrives as a mouse; count it once.
        if !touched() {
            fingers.extend(self.mouse.map(|at| Finger { id: MOUSE, at }));
        }
        self.spent.retain(|id| fingers.iter().any(|f| f.id == *id));
        fingers.retain(|f| !self.spent.contains(&f.id));
        self.session.advance(dt, &fingers, self.size)
    }

    /// A left press: the mouse's, or a touch agg-gui passes on as one.
    fn pressed(&mut self, at: Vec2) {
        self.mouse = Some(at);
        let all = hud::buttons(&self.session, self.size);
        let Some(button) = all.iter().find(|b| b.holds(at)) else {
            return;
        };
        self.spent.push(MOUSE);
        let near = |t: &&agg_gui::touch_points::TouchPoint| vec(t.pos).distance(at) < 2.0;
        self.spent.extend(
            agg_gui::touch_points::active()
                .iter()
                .filter(near)
                .map(|t| t.id),
        );
        self.session.act(button.action);
    }

    fn key(&mut self, key: &Key) {
        let offered = |s: &State, a: Action| {
            hud::buttons(&s.session, s.size)
                .iter()
                .any(|b| b.action == a)
        };
        match key {
            Key::Char('r' | 'R') => self.session.act(Action::Again),
            Key::Enter if offered(self, Action::Again) => self.session.act(Action::Again),
            Key::Char('b' | 'B') if offered(self, Action::Bots) => self.session.act(Action::Bots),
            Key::Char('p' | 'P') if offered(self, Action::People) => {
                self.session.act(Action::People)
            }
            _ => {}
        }
    }
}

fn touched() -> bool {
    agg_gui::touch_state::touch_seen_this_session()
}

fn vec(p: Point) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

/// Titan One: licence beside it.
const FONT: &[u8] = include_bytes!("../assets/TitanOne.ttf");

pub struct ArenaView {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    state: Shared,
    set: Parts,
    renderer: Rc<RefCell<ToyRenderer>>,
    font: Arc<Font>,
}

impl ArenaView {
    pub fn new(state: Shared) -> ArenaView {
        let mut renderer = ToyRenderer::new();
        let set = Parts::new(&state.borrow().session.arena, &mut renderer);
        let font = Font::from_slice(FONT).unwrap_or_else(|_| agg_gui::fonts::standard_ui_font());
        ArenaView {
            bounds: Rect::default(),
            children: Vec::new(),
            state,
            set,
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
        let toy = look::toy(&state.session, &self.set, aspect);
        let place = [0.0, 0.0, 1.0, 1.0];
        {
            let mut renderer = self.renderer.borrow_mut();
            renderer.set_views(vec![View { toy, place }]);
            renderer.set_lights(vec![look::lights(&state.session)]);
        }
        if !paint_toys(ctx, &self.renderer, w, h) {
            ctx.set_fill_color(Color::rgba(0.04, 0.06, 0.09, 1.0));
            ctx.begin_path();
            ctx.rect(0.0, 0.0, w, h);
            ctx.fill();
        }
        if state.session.eye.is_none() {
            ctx.set_font(Arc::clone(&self.font));
            hud::draw(ctx, &state.session, state.size, touched());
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
            Event::KeyDown { key, .. } => {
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
