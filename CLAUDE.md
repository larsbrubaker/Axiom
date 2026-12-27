# Claude guidance for Axiom

README.md says how to run it and what each crate is. The design and its open questions are
`Docs/axiom` in the GreatFriendsGames repo.

- **`axiom` is the game; the other crates are shells.** They open a window or a page, pass on
  input and time, and decide nothing. The game crate knows no window, no browser and no thread.
- **The simulation is deterministic.** `sim` and all it uses run at 60 ticks a second on
  whole-number commands: no wall clock, no `std` trigonometry, nothing random. The same commands give
  the same game natively and in a browser, and it can be saved, restored and replayed. What is
  only seen or heard (`shown`, `frame`, `look`, `cavern`, `hud`, `heard`) stays out of it.
- **Phones send whole-number commands; the big screen decides.** `wire` is what is said, `party` the
  game's end, `controller` the phone's, `crew` who flies which ship. A phone draws only what it is told,
  so `axiom-mcp`'s `phone` can picture its console with no room. Change `wire`, and raise its `VERSION`.
- **Friends online run the whole game on every device**, on nothing but everyone's commands: that is
  `gfg-net`, in the engine, for every game, and `net` is this game's part of it. Fix what is wrong with
  playing online there, not here. It rests on the simulation being the same to the last bit
  everywhere: `scripts/same.mjs` checks that, and `tests/friends.rs` plays it over a bad connection.
- **Never pick a steering for anyone.** Tilt, swipe and stick are each somebody's favourite.
- **The feel is the original's.** `flight` and `grapple` carry Hailey's own constants (100 of its units
  are a metre). Change one only on purpose, and say so where it is.
- **The original is reference only.** It is an archive on Lars's external drive: never write, build or
  run anything there. Its libraries, SDKs and binaries never come here. **This repo is public**: ask
  Lars before any more of the original (art, sound, story) goes in. What is here of it is one
  cavern's layout and the numbers that make it fly as it did.
- **Look at it by playing it.** `axiom-mcp` flies every ship and pictures any tick. Check a change
  to the look or the feel there, not by reading code.
- **Everything must run on a phone's WebGL2** (`?webgl`). The look is `gfg-toy`'s: improve it
  there, for every game, and never name this game in the engine.
- **Fix a gap in our libraries in the library**, not round it here.
- `tests/file_line_count.rs` stops a file at 800 lines: that means split it along its parts, never
  squeeze it.
- **Done** is `scripts/gates.sh` green.
