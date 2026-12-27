//! The tools as a client reads them: names, what each is for, and its arguments.

use axiom::mode::Mode;
use gfg_mcp::ToolDescriptor;
use serde_json::{json, Value};

pub const HOW: &str = "Plays Axiom. Time stands still between calls: `new_game` with \
some ships, then `play` ticks (60 a second) with each ship's hands, asking for pictures as you go. \
x is right, y up, in metres; a ship is 0.6 in radius. `eye` moves the camera to look at the art. \
`keep` and `back` wind the game back exactly.";

pub fn all() -> Vec<ToolDescriptor> {
    let size = json!({
        "type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2,
        "description": "Pixels wide and high. Default [1280, 720]; [390, 844] is a phone."
    });
    let pair = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2});
    let hands = json!({
        "type": "array",
        "description": "What ships' hands do from now until told otherwise.",
        "items": {
            "type": "object",
            "properties": {
                "ship": {"type": "integer"},
                "push": {"type": "array", "items": {"type": "number"}, "description": "x, y, no longer than 1."},
                "to": {"type": "array", "items": {"type": "number"}, "description": "Instead of push: fly straight for this place and stop there."},
                "swirl": {"type": "number", "description": "Instead of push: circle the stick this many times a second, anticlockwise if above 0."},
                "button": {"type": "boolean", "description": "Going down with nothing held, grabs. Down again and held, winds up; let go, throws."}
            },
            "required": ["ship"]
        }
    });
    let games: Vec<&str> = Mode::all()
        .map(|m| m.mission().map_or(m.short(), |_| m.title()))
        .collect();
    let game = json!({"type": "string", "enum": games, "description": "Default Keep Away. In a game of two sides bots fill both to four ships. The missions come last: no rivals, everyone on one side; with `ships` 0 a bot does them."});
    let picture = json!({"type": "boolean", "description": "Picture the screen at the end."});
    let tool = |name: &str, about: &str, properties: Value| {
        let schema = json!({"type": "object", "properties": properties});
        ToolDescriptor::new(name, about, schema)
    };
    vec![
        tool("new_game", "Starts a game over, every ship on its pad. Ships are numbered from 0, the bots after yours. With `ships` 0 the bots play by themselves.", json!({
            "game": game,
            "ships": {"type": "integer", "minimum": 0, "maximum": 4, "description": "How many you fly. Default 1."},
            "bots": {"type": "integer", "minimum": 0, "maximum": 4, "description": "Default 0. Four ships at most."},
            "menu": {"type": "boolean", "description": "The screen's own hands, words and buttons, as a person has them, instead of yours."}
        })),
        tool("play", "Runs the game this many ticks and says how everything is and what happened. With `every`, pictures the screen each time that many ticks pass (1 for frame by frame).", json!({
            "ticks": {"type": "integer", "minimum": 1, "maximum": 7200},
            "hands": hands,
            "every": {"type": "integer", "minimum": 1},
            "picture": picture, "size": size,
            "sheet": {"type": "integer", "description": "Lay the pictures out on one sheet, this many across."}
        })),
        tool("screen", "Pictures the screen as it is now.", json!({"size": size})),
        tool("state", "Where every ship and the ball are, how fast, who holds what, the scores and the clock.", json!({})),
        tool("place", "Puts a ship somewhere, or a loose thing if `ship` is left out.", json!({
            "ship": {"type": "integer"}, "thing": {"type": "integer"}, "at": pair, "velocity": pair
        })),
        tool("eye", "Looks from anywhere, without the words, until called with nothing.", json!({
            "from": {"type": "array", "items": {"type": "number"}, "description": "x, y, z; z is toward the camera."},
            "to": {"type": "array", "items": {"type": "number"}},
            "fov": {"type": "number", "description": "Degrees, vertical. Default 28."}
        })),
        tool("keep", "Remembers this tick under a name.", json!({"name": {"type": "string"}})),
        tool("back", "Goes back to a remembered tick, exactly.", json!({"name": {"type": "string"}})),
        tool("press", "Clicks a point on the screen (pixels from the top left of `size`), or presses a key.", json!({
            "at": pair, "size": size,
            "key": {"type": "string", "description": "One character, or Enter."}
        })),
        tool("phone", "Shows a phone as a controller, told this. Changes nothing in the game.", json!({
            "size": size, "push": pair, "button": {"type": "boolean"},
            "steer": {"type": "string", "description": "tilt, swipe or stick; left out, it is asking which."},
            "stage": {"type": "string", "description": "lobby, play (unless told) or over."},
            "ship": {"type": "integer", "description": "0 to 3; left out, it waits for one."},
            "game": game, "score": {"type": "integer"}, "best": {"type": "integer", "description": "The best of the others' scores."},
            "alarm": {"type": "boolean"}, "out": {"type": "boolean"}, "dead": {"type": "boolean"}, "holds": {"type": "boolean"}, "winds": {"type": "boolean"}, "bonus": {"type": "boolean"}, "missions": {"type": "boolean", "description": "Showing every mission to pick from; only in the lobby."}
        })),
    ]
}
