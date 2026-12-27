# Axiom

Round ships in asteroid caverns, stealing one heavy ball from each other on grapple beams. It is
Hailey (2006 to 2007) brought back on Great Friends Games' engine, starting with the mode where you hold the
ball: Keep Away.

**Status: a first slice.** One cavern, one mode, up to four ships: people at one keyboard, up to four
phones as controllers, bots for the rest. No single player yet. The plan is `Docs/axiom` in the
GreatFriendsGames repo.

## Playing

| | Blue | Red |
|---|---|---|
| Fly | WASD, a gamepad or a touch screen | arrows |
| Beam | Space, the gamepad's button or the one on the screen | Enter |

**By phone:** scan the code on the big screen. Each phone picks how it steers (tilt, swipe or stick), gets
a ship, and any of them starts the game. A phone that joins late takes over a bot's ship; one that goes
quiet has a bot fly for it until it is back. Opened on a phone by itself, the game is played by touch.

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
AXIOM_SITE=https://greatfriendsgames.com cargo run    # a window that phones can join
cargo run -p axiom-mcp          # an AI client plays it, at http://127.0.0.1:47830/mcp
scripts/gates.sh                # every check
```

Phones meet the game in a room on the games' site. `web/serve.py` passes their messages on to it, so
to try phones open the address it prints for them on the big screen too: the code carries that address.
Until the game is on the site, the code a window shows leads nowhere; use the browser for phones.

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
