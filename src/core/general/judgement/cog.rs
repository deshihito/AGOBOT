// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:1:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:2:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:3:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:4:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:6:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:7:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:8:0)

// UNIMPLEMENTED: import pydantic (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:9:0)

// UNIMPLEMENTED: import core.channel_safety (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:22:0)

const LEVELS: (&str, &str, &str, &str, &str) = ("very_low", "low", "medium", "high", "very_high");

const LEVEL_SCORES: &[(&str, f64)] = &[
    ("very_low", 0.0),
    ("low", 25.0),
    ("medium", 50.0),
    ("high", 75.0),
    ("very_high", 100.0),
];

const JUDGE_TYPES: &[(&str, &[(&str, &str)])] = &[
    (
        "safety",
        &[
            ("name", "安全度"),
            ("low", "dangerous, threatening or reckless"),
            ("high", "safe, harmless and friendly"),
        ],
    ),
    (
        "hentai",
        &[
            ("name", "変態度"),
            ("low", "normal, nothing sexual"),
            ("high", "highly perverted, sexual"),
        ],
    ),
    (
        "intelligent",
        &[
            ("name", "知性度"),
            ("low", "unintelligent, careless"),
            ("high", "highly intelligent, thoughtful"),
        ],
    ),
    (
        "kichigai",
        &[
            ("name", "キチガイ度"),
            ("low", "normal and sane"),
            ("high", "insane, bizarre, incoherent"),
        ],
    ),
    (
        "hage",
        &[
            ("name", "ハゲ度"),
            ("low", "no relation to hair loss or baldness"),
            ("high", "about baldness or hair loss"),
        ],
    ),
    (
        "bot",
        &[
            ("name", "ボット度"),
            ("low", "human-like, natural"),
            ("high", "bot-like, repetitive, templated"),
        ],
    ),
    (
        "kire",
        &[
            ("name", "キレ度"),
            ("low", "calm"),
            ("high", "extremely angry"),
        ],
    ),
];

// UNIMPLEMENTED: function _build_rating_model: parameter `info` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:81:0)

// UNIMPLEMENTED: class JudgeCog: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:98:0)

fn main() {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:11:0)
    // UNIMPLEMENTED: import needle (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:12:4)
    let mut NEEDLE_AVAILABLE = true;
    let mut log = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/judgement/cog.py:247:0)
}
