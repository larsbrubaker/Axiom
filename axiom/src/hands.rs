//! What the players at this screen do, as `Command`s. Player one has WASD and space, or on a touch
//! screen whichever of the three ways to steer they picked (gfg-drive's `Steering`), with a round
//! button in the corner. The second has the arrows and Enter. A gamepad is player one's, or the
//! second's when there are two. Alone, every one of them is player one's.

use agg_gui::event::Key;
use agg_gui::gamepad::{self, buttons};
use gfg_drive::{Circle, Direction, HeldDirections, Lean, MoveIntent, Steer, Steering, StickPose};
use glam::Vec2;

use crate::sim::Command;

const DEAD: f64 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finger {
    pub id: u64,
    pub at: Vec2,
}

pub struct Hands {
    letters: HeldDirections,
    arrows: HeldDirections,
    held: Vec<Key>,
    steering: Steering,
    /// Whether they have said how they steer. A mouse is a stick until then; fingers wait.
    pub picked: bool,
    /// Whether the player, or a setting of theirs, refused this page the motion sensor.
    pub refused: bool,
    touch: (Vec2, bool),
}

impl Default for Hands {
    fn default() -> Hands {
        Hands {
            letters: HeldDirections::default(),
            arrows: HeldDirections::default(),
            held: Vec::new(),
            steering: Steering::new(Steer::Stick),
            picked: false,
            refused: false,
            touch: (Vec2::ZERO, false),
        }
    }
}

/// The corner button on a screen of `size`: its middle and radius.
pub fn corner(size: Vec2) -> (Vec2, f32) {
    let r = size.min_element() * 0.13;
    (Vec2::new(size.x - r * 1.5, r * 1.6), r)
}

/// The dial that shows how the phone leans, on a screen of `size`: its middle and radius, in the
/// corner a right thumb leaves clear.
pub fn dial(size: Vec2) -> (Vec2, f32) {
    let r = size.min_element() * 0.08;
    (Vec2::splat(r * 1.6), r)
}

/// Fingers, as gfg-drive wants them.
pub fn touches(fingers: &[Finger]) -> Vec<(u64, f64, f64)> {
    let one = |f: &Finger| (f.id, f.at.x.into(), f.at.y.into());
    fingers.iter().map(one).collect()
}

pub fn circle((at, r): (Vec2, f32)) -> Circle {
    Circle {
        x: at.x.into(),
        y: at.y.into(),
        r: r.into(),
    }
}

fn arrow(key: &Key) -> Option<Direction> {
    match key {
        Key::ArrowUp => Some(Direction::North),
        Key::ArrowDown => Some(Direction::South),
        Key::ArrowRight => Some(Direction::East),
        Key::ArrowLeft => Some(Direction::West),
        _ => None,
    }
}

pub fn push(i: MoveIntent) -> Vec2 {
    Vec2::new(i.x as f32, i.y as f32)
}

/// The first of `all` that is a push at all.
fn first(all: &[Vec2]) -> Vec2 {
    let mut pushed = all.iter().filter(|p| **p != Vec2::ZERO);
    pushed.next().copied().unwrap_or_default()
}

impl Hands {
    pub fn key(&mut self, key: &Key, down: bool) {
        let same = |k: &Key| match (k, key) {
            (Key::Char(a), Key::Char(b)) => a.eq_ignore_ascii_case(b),
            _ => k == key,
        };
        // A held key repeats.
        if self.held.iter().any(same) == down {
            return;
        }
        if down {
            self.held.push(key.clone());
        } else {
            self.held.retain(|k| !same(k));
        }
        let letter = match key {
            Key::Char(c) => Direction::of_wasd(*c),
            _ => None,
        };
        let sides = [(&mut self.letters, letter), (&mut self.arrows, arrow(key))];
        for (keys, direction) in sides {
            match direction {
                Some(d) if down => keys.press(d),
                Some(d) => keys.release(d),
                None => {}
            }
        }
    }

    /// The window lost the keyboard: nothing is held.
    pub fn drop_keys(&mut self) {
        self.letters.clear();
        self.arrows.clear();
        self.held.clear();
    }

    pub fn use_steer(&mut self, steer: Steer) {
        self.steering = Steering::new(steer);
        self.picked = true;
        // Asked anew, tilt has its answer still to come.
        self.refused = false;
        if steer == Steer::Tilt && !agg_gui::tilt::is_enabled() {
            agg_gui::tilt::request_enable();
        }
    }

    pub fn steer(&self) -> Steer {
        self.steering.steer()
    }

    /// Whether tilt was picked and the phone says nothing.
    pub fn tilt_silent(&self) -> bool {
        self.picked && self.steering.tilt_silent()
    }

    /// Whether tilt was picked and can't be had: no tap brings it.
    pub fn tilt_refused(&self) -> bool {
        self.picked && self.refused && self.steer() == Steer::Tilt
    }

    /// How the phone leans from what counts as level, while tilt steers.
    pub fn lean(&self) -> Option<Lean> {
        self.steering.lean().filter(|_| self.picked)
    }

    /// A new game: nothing is held, and a phone is level as it is held now.
    pub fn level(&mut self) {
        self.steering.let_go();
        self.touch = (Vec2::ZERO, false);
    }

    /// Where the stick is, while a thumb holds it.
    pub fn stick(&self) -> Option<StickPose> {
        self.steering.stick()
    }

    /// Whether the corner button is held.
    pub fn pressed(&self) -> bool {
        self.touch.1
    }

    /// A finger came down at `at`: true if it was on the dial, and the phone is level as it is now.
    pub fn tap(&mut self, at: Vec2) -> bool {
        self.steering.tap(at.x.into(), at.y.into())
    }

    /// This frame's fingers, on a screen of `size`, and the phone's lean.
    pub fn touch(&mut self, fingers: &[Finger], tilt: Option<(f64, f64)>, size: Vec2, dt: f32) {
        let button = self.picked.then(|| circle(corner(size)));
        self.steering.dial = Some(circle(dial(size)));
        let size = (size.x.into(), size.y.into());
        let all = touches(fingers);
        let (way, button) = self.steering.read(&all, tilt, size, button, dt.into());
        self.touch = (push(way), button);
    }

    /// What each of `players` here does.
    pub fn commands(&self, players: usize) -> Vec<Command> {
        let down = |k: Key| self.held.contains(&k);
        let (space, enter) = (down(Key::Char(' ')), down(Key::Enter));
        let (letters, arrows) = (push(self.letters.intent()), push(self.arrows.intent()));
        let (touch, thumb) = self.touch;
        let (pad, pad_button) = gamepad::state().map_or((Vec2::ZERO, false), |g| {
            // The shell gives y down the screen.
            let stick = push(MoveIntent::from_axes(g.left_x, -g.left_y, DEAD));
            let press = buttons::SOUTH | buttons::EAST | buttons::L1 | buttons::R1;
            (stick, g.buttons & press != 0)
        });
        if players <= 1 {
            let button = space || enter || thumb || pad_button;
            let push = first(&[touch, pad, letters, arrows]);
            return vec![Command::new(push, button)];
        }
        vec![
            Command::new(first(&[touch, letters]), space || thumb),
            Command::new(first(&[pad, arrows]), enter || pad_button),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_shared_out_between_two() {
        let mut h = Hands::default();
        h.key(&Key::Char('d'), true);
        h.key(&Key::Char('d'), true);
        h.key(&Key::ArrowUp, true);
        h.key(&Key::Enter, true);
        let two = h.commands(2);
        assert_eq!((two[0].push, two[0].button), ([127, 0], false));
        assert_eq!((two[1].push, two[1].button), ([0, 127], true));
        // Let go with shift down, it is still that key.
        h.key(&Key::Char('D'), false);
        assert_eq!(h.commands(2)[0].push, [0, 0]);
        assert!(h.commands(1)[0].button);
    }

    #[test]
    fn a_thumb_steers_and_the_other_presses() {
        let size = Vec2::new(800.0, 400.0);
        let mut h = Hands::default();
        let finger = |id, x, y| Finger {
            id,
            at: Vec2::new(x, y),
        };
        for picked in [false, true] {
            if picked {
                h.use_steer(Steer::Stick);
            }
            h.touch(&[finger(1, 100.0, 100.0)], None, size, 0.02);
            let both = [finger(1, 180.0, 100.0), finger(2, 730.0, 90.0)];
            h.touch(&both, None, size, 0.02);
            let c = h.commands(1)[0];
            assert_eq!((c.push, c.button), ([127, 0], true));
        }
    }
}
