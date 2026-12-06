//!
//! Discord ボイスチャンネル録音 Cog
//!
//! 使用方法 (メインファイル側):
//!     await bot.load_extension("recording_cog")
//!     # または
//!     await bot.add_cog(RecordingCog(bot))
//!
//! 必要なライブラリ:
//!     pip install -U discord.py discord-ext-voice-recv davey

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:13:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:15:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:16:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:17:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:19:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:20:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:21:0)

// UNIMPLEMENTED: import wave (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:22:0)

// UNIMPLEMENTED: import ctypes.util (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:23:0)

// UNIMPLEMENTED: import math (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:24:0)

// UNIMPLEMENTED: import numpy (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:25:0)

// UNIMPLEMENTED: import scipy.signal (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:26:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:29:0)

// UNIMPLEMENTED: import discord.opus (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:30:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:31:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:32:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:34:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:35:0)

// UNIMPLEMENTED: import core.vc.voice_session (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:36:0)

// UNIMPLEMENTED: import core.vc.voice_recv_patch (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:37:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:38:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:39:0)

const SAMPLE_RATE: i64 = 48000;

const CHANNELS: i64 = 2;

const SAMPLE_WIDTH: i64 = 2;

const STATUS_UPDATE_INTERVAL: f64 = 5.0;

// UNIMPLEMENTED: import core.support.embeds (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/common.py:68:0)

const NOTE_NAMES_SHARP: &[&str] = &[
    "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
];

const NOTE_NAMES_FLAT: &[&str] = &[
    "C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B",
];

fn main() {
    let mut logger = logging::getLogger("cogs.sio_rec");
    let mut FRAME_SIZE = CHANNELS * SAMPLE_WIDTH;
    let mut BYTES_PER_SECOND = SAMPLE_RATE * FRAME_SIZE;
    let mut MIN_SAVE_BYTES = (0.2 * (BYTES_PER_SECOND as f64) as i64);
    let mut RECORD_LIMIT_SECONDS = 30 * 60;
    let mut RESYNC_THRESHOLD_BYTES = 5 * BYTES_PER_SECOND;
    let mut OPUS_SILENCE = unimplemented!();
    patch_voice_recv_client();
}
