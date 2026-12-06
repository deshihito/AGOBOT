//! Tests for embed builder extensions: image/fields/templates (feature gap #7).

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:2:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:6:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:7:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:13:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:14:0)

// UNIMPLEMENTED: import core.support.server_assist.features (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:15:0)

// UNIMPLEMENTED: import tests.fake_kv_supabase (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:16:0)

// UNIMPLEMENTED: class ParseExtraTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:19:0)

// UNIMPLEMENTED: class BuildEmbedTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:39:0)

// UNIMPLEMENTED: class TemplateSettingsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_server_assist_embed_ext.py:64:0)

fn main() {
    let mut ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)));
    if !sys.path.contains(&ROOT) {
        sys.path.insert(0, ROOT);
    }
    unittest::main();
}
