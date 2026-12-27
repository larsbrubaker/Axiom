//! Where the camera looks: the docks before a game, and in it everybody who matters, what is loose,
//! and a little of where each is going, under the scores along the top.

use gfg_scene::Camera;
use glam::{Vec2, Vec3};

use crate::den;
use crate::grapple::Moving;
use crate::mode::Mode;
use crate::rules::{ring, What};
use crate::run::Session;
use crate::wire::Stage;

pub const FOV: f32 = 0.5;
/// The nearest the camera comes: half the picture's shorter side, metres.
const CLOSE: f32 = 5.6;
/// Room kept round everyone.
const MARGIN: f32 = 2.6;
/// Room beside the outermost docks' middles, and on a picture taller than wide, which has none
/// to spare: half a dock.
const DOCK: f32 = 4.7;
const NARROW: f32 = 2.0;
/// How much of the picture's half height the scores along its top cover.
const PLATES: f32 = 0.24;
/// The nearest the camera comes where things fly at you.
const WARY: f32 = 7.6;

impl Session {
    /// Before anyone flies: the docks, low in the picture, the game's name over them.
    fn docked(&self, aspect: f32) -> (Vec2, f32) {
        if let Some(middle) = self.arena.circle {
            // The whole ring, below the words.
            const SHARE: f32 = 0.54;
            let half = ring(0) / SHARE.min(aspect * 0.96);
            let up = (half - ring(0)).max(0.0) - half * 0.03;
            return (middle + Vec2::Y * up.min(half * (1.0 - SHARE)), half);
        }
        // An upright picture has no room for both sides of a wide arena: there it is the side of
        // whoever is here.
        let first = (0..self.sim.ships().len()).find(|i| !self.is_bot(*i));
        let mine = self.mine().or(first);
        let side = mine.filter(|_| self.mode.is_teams() && aspect < 1.0);
        let starts = (self.arena.starts.iter().enumerate())
            .filter(|(i, _)| side.is_none_or(|s| i % 2 == s % 2))
            .map(|(_, at)| at);
        let (low, high) = starts.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
            (l.min(*p), h.max(*p))
        });
        let half = ((high.x - low.x) / 2.0 + if aspect < 1.0 { NARROW } else { DOCK }) / aspect;
        let half = half.max(CLOSE * 0.95);
        ((low + high) / 2.0 + Vec2::Y * half * 0.37, half)
    }

    /// The middle and half height of the picture that has everyone in it: what is loose, and
    /// whoever a person flies, and a little of where each is going.
    pub(crate) fn frame(&self, aspect: f32) -> (Vec2, f32) {
        if let (Some(middle), true) = (self.arena.circle, self.stage() != Stage::Lobby) {
            // The whole ring, from first to last, under the scores.
            let half = (ring(0) + 0.7) / aspect.min(1.0 - PLATES / 2.0);
            let up = if aspect < 1.0 { 0.0 } else { PLATES / 2.0 };
            return (middle + Vec2::Y * half * up, half);
        }
        if self.stage() == Stage::Lobby {
            return self.docked(aspect);
        }
        let ships = self.sim.ships().len();
        // With friends, each has a screen of their own.
        let flown = |i: &usize| match self.mine() {
            Some(mine) => *i == mine,
            None => !self.is_bot(*i) || self.is_show(),
        };
        let there = |i: &usize| self.sim.rules().is_in(*i);
        let people = (0..ships).filter(|i| flown(i) && there(i));
        let lots = self.sim.rules().lots.iter().enumerate();
        let loose = lots
            // An ember is news before it falls.
            .filter(|(_, l)| l.is_loose() || (l.what == What::Ember && l.gone == 0))
            .filter(|(i, _)| den::is_news(self, *i))
            .map(|(i, _)| self.sim.thing(i));
        let fixed = self.arena.hoop.map(|at| Moving { at, v: Vec2::ZERO });
        let mut all = (people.map(|i| self.sim.ship(i)))
            .chain(loose)
            .chain(fixed)
            .peekable();
        if let (None, Some(view)) = (all.peek(), self.view) {
            // Whoever it follows is out for a moment.
            return view;
        }
        let (low, high) = all
            .flat_map(|m| [m.at, m.at + m.v * 0.3])
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(l, h), p| {
                (l.min(p), h.max(p))
            });
        let half = (high - low) / 2.0 + MARGIN;
        let close = match self.mode {
            Mode::Bombs | Mode::Mine(_) => WARY,
            _ => CLOSE,
        };
        let least = close / aspect.min(1.0);
        let half = (half.y * (1.0 + PLATES / 2.0))
            .max(half.x / aspect)
            .max(least);
        // Never further than the whole arena.
        let (floor, mut top) = self.arena.bounds();
        let whole = (top - floor) / 2.0 - 1.5;
        let half = half.min(whole.y.max(whole.x / aspect));
        // Nor past its edge, where there is nothing to see.
        let room = ((top - floor) / 2.0 - Vec2::new(half * aspect, half)).max(Vec2::ZERO);
        // The scores are along the top: what is up there is seen under them.
        top.y += half * PLATES;
        let middle = (top + floor) / 2.0;
        let room = room + Vec2::Y * half * PLATES / 2.0;
        let at = ((low + high) / 2.0 + Vec2::Y * half * PLATES / 2.0)
            .clamp(middle - room, middle + room);
        (at, half)
    }

    pub fn camera(&self) -> Camera {
        if let Some(eye) = self.eye {
            return eye;
        }
        let (at, half) = self.view.unwrap_or((Vec2::ZERO, 18.0));
        let far = half / (FOV / 2.0).tan();
        // A little from below, so that up the screen is up, and rock has a side to it.
        let away = Vec3::new(0.0, -0.09, 1.0).normalize() * far;
        Camera {
            eye: at.extend(0.0) + away,
            target: at.extend(0.0),
            fov_y: FOV,
            near: far * 0.3,
            far: far + 30.0,
        }
    }
}
