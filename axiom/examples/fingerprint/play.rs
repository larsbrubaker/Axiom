//! Plays a while of every game and mission and writes down what `Sim::hash` came to. Every machine
//! must write the same. Each is played twice: by made-up hands, and by the bots. On the way it
//! goes back a few ticks and plays them again, as a friend's device does whenever it guessed
//! wrong; a game that then came out otherwise says so in its line.

use axiom::arena::Arena;
use axiom::bot::Bots;
use axiom::crew::SHIPS;
use axiom::mode::Mode;
use axiom::sim::{Command, Sim};
use glam::Vec2;

const TICKS: u32 = 1800;
/// How often it goes back, and how far.
const EVERY: u32 = 45;
const BACK: usize = 12;

/// Somebody who changes their mind more than twice a second.
fn wild(who: usize, tick: u32) -> Command {
    let n = (tick / 25 + who as u32 * 977).wrapping_mul(2_654_435_761);
    let axis = |shift: u32| ((n >> shift) & 0xFF) as f32 / 127.5 - 1.0;
    Command::new(Vec2::new(axis(24), axis(16) + 0.3), n >> 13 & 3 == 0)
}

fn play(mode: Mode, bots: bool) -> String {
    let arena = Arena::of(mode);
    let mut sim = Sim::new(&arena, mode, SHIPS);
    let mut pilots = Bots::new(&arena);
    let mut said: Vec<Vec<Command>> = Vec::new();
    let mut saved = sim.save();
    let mut line = format!("{} {}", mode.title(), if bots { "bots" } else { "wild" });
    for tick in 0..TICKS {
        if tick % EVERY == 0 {
            saved = sim.save();
            said.clear();
        }
        let hands: Vec<Command> = (0..SHIPS)
            .map(|who| match bots {
                true => pilots.fly(&sim, who),
                false => wild(who, tick),
            })
            .collect();
        sim.step(&hands);
        sim.events.clear();
        said.push(hands);
        if said.len() == BACK {
            let was = sim.hash();
            assert!(sim.restore(&saved));
            for hands in &said {
                sim.step(hands);
                sim.events.clear();
            }
            if sim.hash() != was {
                line += &format!(" WENT-ANOTHER-WAY-AT-{tick}");
            }
        }
        if tick % 300 == 299 {
            line += &format!(" {:016x}", sim.hash());
        }
    }
    line
}

pub fn all() -> String {
    let games = Mode::all().flat_map(|mode| [false, true].map(|bots| play(mode, bots) + "\n"));
    games.collect()
}
