// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:1:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:2:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:3:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:4:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:6:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:7:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:8:0)

// UNIMPLEMENTED: import wave (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:9:0)

// UNIMPLEMENTED: import ctypes.util (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:10:0)

// UNIMPLEMENTED: import math (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:11:0)

// UNIMPLEMENTED: import numpy (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:12:0)

// UNIMPLEMENTED: import scipy.signal (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:15:0)

// UNIMPLEMENTED: import discord.opus (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:16:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:17:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:18:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:19:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:20:0)

// UNIMPLEMENTED: import core.vc.voice_session (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:21:0)

// UNIMPLEMENTED: import core.vc.voice_recv_patch (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:22:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:23:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:24:0)

// UNIMPLEMENTED: import core.vc.rec.common (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:25:0)

// UNIMPLEMENTED: import core.vc.rec.deliver (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:26:0)

// UNIMPLEMENTED: import core.vc.rec.echo (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:27:0)

// UNIMPLEMENTED: import core.vc.rec.pitch (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:28:0)

// UNIMPLEMENTED: import core.vc.rec.restore (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:29:0)

// UNIMPLEMENTED: import core.vc.rec.session (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:30:0)

// UNIMPLEMENTED: import core.vc.rec.sink (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:31:0)

fn ensure_opus() -> bool {
    if discord.opus.is_loaded() {
        return true;
    }
    let mut opus_path = ctypes.util.find_library("opus");
    if opus_path {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:43:8)
        discord.opus.load_opus(opus_path);
        return true;
    }
    let mut possible_paths = vec![
        "libopus.so.0",
        "libopus.so",
        "/usr/lib/aarch64-linux-gnu/libopus.so.0",
        "/usr/lib/arm-linux-gnueabihf/libopus.so.0",
        "/usr/lib/x86_64-linux-gnu/libopus.so.0",
    ];
    for path in possible_paths {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:59:8)
        discord.opus.load_opus(path);
        return true;
    }
    false
}

// UNIMPLEMENTED: class RecordingCog: inheritance from SessionMixin, PitchMixin, EchoMixin, RestoreMixin, DeliverMixin, commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:68:0)

fn main() {
    let mut logger = logging::getLogger("cogs.sio_rec");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/entry.py:104:0)
}
