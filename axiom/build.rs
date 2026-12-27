//! Gives the build a number made from the game's own source, `AXIOM_BUILD`: friends online must run
//! the very same game (`net`), or their ships drift apart.

fn main() {
    // The ships fly by the physics library's sums as much as by this crate's.
    gfg_stamp::give("AXIOM_BUILD", &["src", "levels", "../../box2d-rust/src"]);
}
