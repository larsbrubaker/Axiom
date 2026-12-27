//! What the players at this screen do, as `Command`s. Player one has WASD and space, or a thumb:
//! where it lands on the left a stick appears, and a touch on the right is the button. The second
//! has the arrows and Enter. A gamepad is player one's, or the second's when there are two. Alone,
//! every one of them is player one's.

use agg_gui::event::Key;
use agg_gui::gamepad::{self, buttons};
use gfg_drive::{Direction, FloatingStick, HeldDirections, MoveIntent, StickSettings, Zone};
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
    pub stick: FloatingStick,
    /// A finger on the right.
    pub thumb: bool,
}

impl Default for Hands {
    fn default() -> Hands {
        Hands {
            letters: HeldDirections::default(),
            arrows: HeldDirections::default(),
            held: Vec::new(),
            stick: FloatingStick::new(StickSettings {
                zone: Zone {
                    left: 0.0,
                    bottom: 0.0,
                    right: 0.5,
                    top: 0.85,
                },
                radius: 0.13,
                dead_zone: DEAD,
            }),
            thumb: false,
        }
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

fn push(i: MoveIntent) -> Vec2 {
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

    /// This frame's fingers, on a screen of `size`.
    pub fn touch(&mut self, fingers: &[Finger], size: Vec2) {
        let all: Vec<(u64, f64, f64)> = fingers
            .iter()
            .map(|f| (f.id, f.at.x.into(), f.at.y.into()))
            .collect();
        self.stick.update(&all, size.x.into(), size.y.into());
        self.thumb = fingers.iter().any(|f| f.at.x > size.x / 2.0);
    }

    /// What each of `players` here does.
    pub fn commands(&self, players: usize) -> Vec<Command> {
        let down = |k: Key| self.held.contains(&k);
        let (space, enter) = (down(Key::Char(' ')), down(Key::Enter));
        let (letters, arrows) = (push(self.letters.intent()), push(self.arrows.intent()));
        let touch = push(self.stick.intent());
        let (pad, pad_button) = gamepad::state().map_or((Vec2::ZERO, false), |g| {
            // The shell gives y down the screen.
            let stick = push(MoveIntent::from_axes(g.left_x, -g.left_y, DEAD));
            let press = buttons::SOUTH | buttons::EAST | buttons::L1 | buttons::R1;
            (stick, g.buttons & press != 0)
        });
        if players <= 1 {
            let button = space || enter || self.thumb || pad_button;
            let push = first(&[touch, pad, letters, arrows]);
            return vec![Command::new(push, button)];
        }
        vec![
            Command::new(first(&[touch, letters]), space || self.thumb),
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
        h.touch(&[finger(1, 100.0, 100.0)], size);
        h.touch(&[finger(1, 180.0, 100.0), finger(2, 700.0, 90.0)], size);
        let c = h.commands(1)[0];
        assert_eq!((c.push, c.button), ([127, 0], true));
    }
}
