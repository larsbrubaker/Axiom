# Axiom

Round ships in asteroid caverns, stealing heavy things from each other on grapple beams. It is
Hailey (2006 to 2007) brought back on Great Friends Games' engine.

**Status: growing.** It is played at https://greatfriendsgames.com/axiom, by up to four: people at one
keyboard, up to four phones as controllers, or friends on their own screens; bots for the rest. Five games against each other, and the twelve
missions of a mine to be done alone or together, all on their own ground. The plan is `Docs/axiom` in the
GreatFriendsGames repo.

## Playing

| | Blue | Red |
|---|---|---|
| Fly | WASD, a gamepad or a touch screen | arrows |
| Beam | Space, the gamepad's button or the one on the screen | Enter |

**By phone:** scan the code on the big screen. Each phone picks how it steers (tilt, swipe or stick), gets
a ship, and any of them starts the game. A phone that joins late takes over a bot's ship; one that goes
quiet has a bot fly for it until it is back. Opened on a phone by itself, the game is played by touch.

**Friends online:** up to four, each on their own screen, a phone or a computer. **Friends online** opens a
room; send its link, or let them scan the code. Any of them picks the game, and starts it. Whoever comes in
the middle looks on and flies in the next one, and a bot flies for whoever's connection is gone. If the
one who opened the room leaves, somebody else's device goes on with the game after a count of three.

Press the beam near something to take hold, even when somebody else has it. Press again and hold to
wind it up; let go to throw, the way you are pushing. The clock waits until somebody moves. R starts
again, G changes the game, B the bots, P the people.

| Game | How it is won |
|---|---|
| **Keep Away** | Holding the ball scores 60 a second, and 660 while it is in the hoops. Ninety seconds |
| **Capture the Flag** | Two sides, a glowing core each. Haul theirs into your base while yours is at home. Your own comes home if you bring it, or if nobody touches it for ten seconds. First to three, or the most after three minutes |
| **Basketball** | One hoop for everybody. The ball is yours until it bounces or somebody takes it; down through the hoop it scores one from close by, two or three from further out. First to ten |
| **Sumo** | Touch the ring of light and you are out. Beams take hold of ships here: wind somebody up and throw them at it. The ring closes in. The last one in has the round; first to three |
| **Death Match** | Taking a bomb primes it. Thrown, it goes off on the first ship or hard knock, or in three seconds. A point for each ship it catches, one off for your own. The big one reaches much further, and the EMP stops everybody else's engine. First to ten |

**The Mine** is missions against the clock, for one, or for everybody on the same side. Each is one job, with
a bronze, silver or gold medal for how long it took. All are open from the start, and the browser keeps
your best times. `axiom/src/mission.rs` lists them.

| Mission | The job |
|---|---|
| **Glass Harvest** | Haul four crystals into the furnace. A hard knock breaks one, and it grows again where it was |
| **Knock Knock** | Wind up the ram and break four gates with it. Harder throws take fewer |
| **Hot Rain** | Catch eight embers as they fall from the roof and drop them in the cooler. Five on the ground and it is over |
| **Something Stirs** | Haul four crystals past a sleeping Boctopus |
| **Lights Out** | Bring four dead lamps a power cell each. The cavern is dark until you do |
| **Short Fuse** | Break three gates with charges. Taking one lights it: eight seconds |
| **Lamplighter** | Fly through ten beacons. Nothing to carry |
| **Night Shift** | Embers again, with the cooler high up and a Boctopus about |
| **Break In** | Ram two gates down, then haul home the three crystals behind them |
| **Pest Control** | Two Boctopi, three hits each: a ram thrown at them, or them thrown at a wall |
| **The Nest** | Five dead lamps, with two Boctopi living between them |
| **The Heart** | Haul the heart of the mine up its shaft. It is heavy |

A **Boctopus** sleeps until somebody comes close. Then it hunts, near its home. Its eye turns red before it
strikes: get out of the way, grapple it, or throw something at it. After a strike it leaves you alone a while.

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
Friends online meet there too.

## What is where

| Crate | |
|---|---|
| `axiom` | The game: flight, grapple, rules, bots, caverns, drawing. No window, no browser |
| `axiom-native` | A window; `--screenshot out.png [frames] [bots]` pictures a game instead |
| `axiom-web` | The browser's shell; `web/` is its page |
| `axiom-mcp` | The game with no window, played and pictured a tick at a time over MCP |

`axiom/levels` are the caverns, as text; `axiom/src/arena.rs` says how to read one.
`scripts/make_arenas.py` draws the ones that are ours; `scripts/import_level.py` makes one from an
original Hailey playfield.

MIT. The lettering is Titan One, under the SIL Open Font License (`axiom/assets`).
