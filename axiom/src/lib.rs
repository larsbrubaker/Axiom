//! Axiom: Hailey (Reflexive, 2006) again. Round ships in asteroid caverns, throwing things about
//! on grapple beams. This crate is the game and its picture; `axiom-native`, `axiom-web` and
//! `axiom-mcp` are its window, its page and its remote control.
//!
//! The game, the same on every machine:
//! - `arena`: a level, read from `levels/`.
//! - `flight`, `grapple`: what a ship and its beam do in a tick, with the original's numbers.
//! - `mode`: the games there are, `mission`: those down the mine; `rules`: how each is scored and won.
//! - `boctopus`: what lives in the mine, and `walls`: what can be seen from where.
//! - `sim`: all of that and the physics.
//! - `nav`, `bot`: ships nobody is flying.
//!
//! What is seen and touched:
//! - `hands`: keys, gamepad and thumbs, turned into commands.
//! - `run`: a sitting: the game and whose hands are on it; `shown`: its sparks and everything else only seen; `frame`: where the camera looks. `crew`: whose hands fly what.
//! - `heard`: what it sounds like.
//! - `cavern`, `parts` (`dock`, `base`, `hazards`, `works`, `den`), `look`: the rock, the machines, and a frame of them for gfg-toy.
//! - `hud`: the words, `board`: the first screen's, `brief`: a mission's. `view`: the widget with all of it.
//!
//! Friends on their own screens, over the internet: `net`, what gfg-net needs to know of this game.
//!
//! Phones as controllers:
//! - `party`: the big screen's end of the room. `wire`: what the two ends say.
//! - `controller`: a phone's end, and `console`: what it looks like.

pub mod arena;
mod base;
pub mod board;
pub mod boctopus;
pub mod bot;
mod brief;
pub mod cavern;
pub mod console;
pub mod controller;
pub mod crew;
mod den;
mod dock;
pub mod flight;
mod frame;
pub mod grapple;
pub mod hands;
mod hazards;
pub mod heard;
pub mod hud;
pub mod look;
pub mod mission;
pub mod mode;
pub mod nav;
pub mod net;
pub mod parts;
pub mod party;
pub mod rules;
pub mod run;
pub mod shown;
pub mod sim;
pub mod view;
pub mod walls;
pub mod wire;
mod works;
