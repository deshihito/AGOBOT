// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:1:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:2:0)

// UNIMPLEMENTED: import socket (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:4:0)

// UNIMPLEMENTED: import struct (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:5:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:6:0)

// UNIMPLEMENTED: import concurrent.futures (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:8:0)

// UNIMPLEMENTED: import dataclasses (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:9:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:10:0)

// UNIMPLEMENTED: import statistics (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:11:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:13:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:14:0)

// UNIMPLEMENTED: import core.support.api_client (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:15:0)

// UNIMPLEMENTED: import core.support.api_retry (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:16:0)

// UNIMPLEMENTED: import core.game.rta.common (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:18:0)

// UNIMPLEMENTED: import core.game.rta.clock (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:19:0)

// UNIMPLEMENTED: import core.game.rta.common (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:20:0)

// UNIMPLEMENTED: import core.game.rta.helpers (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:21:0)

// UNIMPLEMENTED: import core.game.rta.types (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:22:0)

struct WorkerMixin {}

impl WorkerMixin {
    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:29:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:46:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:50:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:103:4)

    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:111:4)

    fn _log_clock_if_due(&mut self) -> String {
        let mut m = time::monotonic();
        if m < self._next_clock_log {
            return;
        }
        self._next_clock_log = m + 300;
        let mut snap = self.clock.snapshot();
        // UNIMPLEMENTED: function fmt: parameter `value` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/rta/worker.py:133:8)
        logger.info("Clock: source=%s local-minus-Discord=%s local-minus-NTP=%s gateway_samples=%s send_lead=%.3fs", snap["source"], fmt(snap["local_minus_discord"]), fmt(snap["ntp_local_minus_true"]), snap["samples"], self._send_lead());
        if snap["local_minus_discord"] != () && (snap["local_minus_discord"].abs()) > 1.0 {
            logger.warning("The host clock is off by %+.3fs relative to Discord. Reminders are unaffected (they use Discord's clock) but fix the host's time sync.", snap["local_minus_discord"]);
        }
    }
}

fn main() {
    let mut logger = logging::getLogger("cogs.disboard_rta");
}
