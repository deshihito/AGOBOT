// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:1:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:2:0)

// UNIMPLEMENTED: import math (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:3:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:4:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:6:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:7:0)

// UNIMPLEMENTED: import config (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:9:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:10:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:11:0)

const WIN_MULTIPLIER: f64 = 2.8;

const LOSS_MULTIPLIER: f64 = 1.5;

const UPDATE_ATTEMPTS: i64 = 3;

fn resolve_guess(bet: i64, selected: i64, answer: i64) -> (bool, i64) {
    "勝敗と残高への増減を返す。勝ちは賭け額の2.8倍、負けは1.5倍。";
    if bet <= 0 {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:24:8)
        panic!("raise");
    }
    if !(1, 2, 3).contains(&selected) || !(1, 2, 3).contains(&answer) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:26:8)
        panic!("raise");
    }
    (
        selected == answer,
        ((bet as f64)
            * if selected == answer {
                WIN_MULTIPLIER
            } else {
                -LOSS_MULTIPLIER
            } as i64),
    )
}

fn max_loss(bet: i64) -> i64 {
    "負けたときに引かれる額（resolve_guess の負けと同じ計算）。";
    ((bet as f64) * LOSS_MULTIPLIER as i64)
}

fn max_bet(balance: i64) -> i64 {
    "負けても残高がマイナスにならない、最大の賭け額。";
    if balance <= 0 {
        return 0;
    }
    let mut bet = math::floor((balance as f64) / LOSS_MULTIPLIER);
    while max_loss(bet + 1) <= balance {
        bet += 1;
    }
    while bet > 0 && max_loss(bet) > balance {
        bet -= 1;
    }
    bet
}

// UNIMPLEMENTED: class GuessModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:47:0)

// UNIMPLEMENTED: class Guess: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:64:0)

fn main() {
    let mut logger = logging::getLogger("cogs.guess");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/guess/cog.py:187:0)
}
