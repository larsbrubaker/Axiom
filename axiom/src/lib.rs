//! Axiom: Hailey (Reflexive, 2006) again. Round ships in asteroid caverns, throwing things about
//! on grapple beams. This crate is the game and its picture; `axiom-native`, `axiom-web` and
//! `axiom-mcp` are its window, its page and its remote control.
//!
//! The game, the same on every machine:
//! - `arena`: a level, read from `levels/`.
//! - `flight`, `grapple`: what a ship and its beam do in a tick, with the original's numbers.
//! - `keepaway`: the rules of holding the ball.
//! - `sim`: all of that and the physics.
//! - `nav`, `bot`: ships nobody is flying.
//!
//! What is seen and touched:
//! - `hands`: keys, gamepad and thumbs, turned into commands.
//! - `run`: a sitting: whose hands fly what, the camera, sparks.
//! - `cavern`, `parts`, `look`: the rock, the machines, and a frame of them for gfg-toy.
//! - `hud`: the words. `view`: the widget with all of it.

pub mod arena;
pub mod bot;
pub mod cavern;
mod dock;
pub mod flight;
pub mod grapple;
pub mod hands;
pub mod hud;
pub mod keepaway;
pub mod look;
pub mod nav;
pub mod parts;
pub mod run;
pub mod sim;
pub mod view;
