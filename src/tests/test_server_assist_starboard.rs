//! Tests for the Starboard server-assist feature.

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:4:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:7:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:8:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:9:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:10:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:11:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:17:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:19:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:20:0)

// UNIMPLEMENTED: import core.support.server_assist (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:21:0)

// UNIMPLEMENTED: import core.support.server_assist.features (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:22:0)

// UNIMPLEMENTED: import tests.fake_kv_supabase (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:23:0)

// UNIMPLEMENTED: class FakeUser: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:26:0)

// UNIMPLEMENTED: class FakeReaction: field `emoji` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:35:0)

// UNIMPLEMENTED: class FakeMessage: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:46:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:60:0)

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:73:0)

// UNIMPLEMENTED: class FakeBot: field `guild` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:86:0)

// UNIMPLEMENTED: class StarboardSettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_starboard.py:97:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
