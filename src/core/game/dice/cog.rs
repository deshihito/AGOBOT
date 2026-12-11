//! 通常メッセージで使えるダイス機能。

// from __future__ import annotations (compile-time only)

pub use crate::core::support::emojis::DICE;

// import random (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/dice/cog.py:8:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/dice/cog.py:9:0)

pub const MAX_SIDES_DIGITS: i64 = 1000;

pub const MAX_DICE_COUNT: i64 = 100;

pub fn parse_dice_message(content: String) -> Option<(i64, String, Option<i64>, bool)> {
    let mut r#match = _DICE_PATTERN.fullmatch(
        {
            let __v = (content).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }
        .strip(),
    );
    if !(r#match) {
        return None;
    }
    let (mut count_text, mut operator, mut sides_text, mut int8_text) = r#match.groups();
    let mut int8 = int8_text == "int8";
    let mut count = (count_text as i64);
    if count < 1 || count > MAX_DICE_COUNT {
        return Some((count, operator, -1, int8));
    }
    if sides_text == "any" {
        return Some((count, operator, (), int8));
    }
    let mut sides = (sides_text as i64);
    if sides < 1 || ((sides_text).len() as i64) > MAX_SIDES_DIGITS {
        return Some((count, operator, -1, int8));
    }
    Some((count, operator, sides, int8))
}

// UNIMPLEMENTED: function `roll_dice` has unannotated parameter(s): rng (core/game/dice/cog.py:43:0)

// UNIMPLEMENTED: class DiceCog: inheritance from commands.Cog is not supported in v1 (core/game/dice/cog.py:48:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/dice/cog.py:84:0)

pub fn main() {
    let mut MAX_SIDES = todo!("UNIMPLEMENTED: `**` with dynamic integer exponent is unsupported in Rust (sign determines i64 vs f64 return type in Python)");
    let mut _DICE_PATTERN = re.compile("^([0-9]+)(id|d)(any|[0-9]+)(?:\\s+(int8))?$");
}
