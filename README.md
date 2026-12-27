# Axiom

Round ships in asteroid caverns, stealing one heavy ball from each other on grapple beams. It is
Hailey (2006 to 2007) brought back on Great Friends Games' engine, starting with the mode where you hold the
ball: Keep Away.

**Status: a first slice.** One cavern, one mode, up to four ships (two people at one keyboard, the rest
bots). No sound, no phones as controllers and no single player yet. The plan is `Docs/axiom` in the
GreatFriendsGames repo.

## Playing

| | Blue | Red |
|---|---|---|
| Fly | WASD, a touch stick or a gamepad | arrows |
| Beam | Space or the gamepad's button | Enter |

Press the beam near the ball to take hold, even when somebody else has it. Press again and hold to
wind it up; let go to throw, the way you are pushing. Holding the ball scores 60 a second, and 660
while the ball is in the hoops. Ninety seconds; the clock waits until somebody moves. R starts
again, B changes the bots, P the people.

## Running it

It builds beside its sibling checkouts in one folder: `GFG-Engine`, `box2d-rust`, `agg-gui`, `agg-rust`
and `tess2-rust`.

```bash
cargo run                       # a window
web/build.sh && web/serve.py    # a browser, at https://localhost:8543 (?webgl for a phone's renderer)
cargo run -p axiom-mcp          # an AI client plays it, at http://127.0.0.1:47830/mcp
scripts/gates.sh                # every check
```

## What is where

| Crate | |
|---|---|
| `axiom` | The game: flight, grapple, rules, bots, caverns, drawing. No window, no browser |
| `axiom-native` | A window; `--screenshot out.png [frames] [bots]` pictures a game instead |
| `axiom-web` | The browser's shell; `web/` is its page |
| `axiom-mcp` | The game with no window, played and pictured a tick at a time over MCP |

`axiom/levels` are the caverns, as text; `axiom/src/arena.rs` says how to read one.
`scripts/import_level.py` makes one from an original Hailey playfield.

MIT. The lettering is Titan One, under the SIL Open Font License (`axiom/assets`).
