// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:1:0)

// UNIMPLEMENTED: import array (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:3:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:4:0)

// UNIMPLEMENTED: import dataclasses (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:5:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:6:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:7:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:10:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:11:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:12:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:15:0)

// UNIMPLEMENTED: import discord.opus (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:16:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:17:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:18:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:20:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:21:0)

// UNIMPLEMENTED: import core.vc.voice_session (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:22:0)

// UNIMPLEMENTED: import core.vc.voice_recv_patch (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:23:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:24:0)

// UNIMPLEMENTED: import core.vc.voice_media (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:25:0)

const DISCORD_SAMPLE_RATE: i64 = 48000;

const CHANNELS: i64 = 2;

const SAMPLE_WIDTH: i64 = 2;

const FRAME_DURATION: f64 = 0.02;

const MAX_BUFFER_FRAMES: i64 = 50;

const JITTER_PREFILL_FRAMES: i64 = 3;

const TAIL_FLUSH_SECONDS: f64 = 0.08;

const TRACK_IDLE_SECONDS: f64 = 2.0;

const PLAYBACK_WATCHDOG_SECONDS: f64 = 2.0;

const PLAYBACK_WATCHDOG_IDLE_SECONDS: f64 = 30.0;

const STALE_VC_GRACE_SECONDS: f64 = 15.0;

fn main() {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:27:0)
    // UNIMPLEMENTED: import numpy (/home/hatch/workspace/BOT-xlate-src/core/vc/globalvc/common.py:28:4)
    let mut logger = logging::getLogger("cogs.sio_globalVC");
    let mut FRAME_SIZE = CHANNELS * SAMPLE_WIDTH;
    let mut FRAME_BYTE_SIZE = ((DISCORD_SAMPLE_RATE as f64) * FRAME_DURATION * FRAME_SIZE as i64);
    let mut GLOBAL_MUSIC_SOURCE_NAMES = frozenset(unimplemented!());
}
