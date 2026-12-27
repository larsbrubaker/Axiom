//! `axiom-mcp [port]`: Axiom served to an AI client over MCP on 127.0.0.1 (47830 unless told
//! otherwise). It is the real game, the widget tree a window would hold, painted offscreen; only
//! the clock is the client's: nothing moves until `play` says how many ticks. `game` holds the
//! game and does the tools, `tools` describes them, and gfg-stage is the rest.

mod game;
mod tools;

use gfg_stage::{serve, Show};

const PORT: u16 = 47830;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::args().nth(1).map_or(Ok(PORT), |p| p.parse())?;
    let show = Show {
        name: "axiom".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        instructions: tools::HOW.into(),
        tools: tools::all(),
    };
    let mut game = game::Game::new();
    serve(show, port, |name, v| game.call(name, v))
}
