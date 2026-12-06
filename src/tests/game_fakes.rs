//! ゲーム系 cog（ダウト・UNO・人狼）の流れをテストするための偽の Discord 部品。Discord には接続しない。
//!
//! - ``fast_time()``: ``asyncio.sleep`` を 1/1000 の速さにする（60 秒の募集待ちが 0.06 秒で終わる）。
//!   テスト側で実時間だけ待ちたいときは ``real_sleep`` を使う。
//! - ``FakeGuild`` / ``FakeMember`` / ``FakeChannel`` / ``FakeInteraction``: cog が使う属性だけを持つ軽い偽物。
//!   送ったメッセージは ``FakeChannel.sent`` に、インタラクションへの返信は ``FakeInteraction.response.sent`` に残る。
//! - ``press(view, name, interaction)``: View のボタン（デコレータで付けたメソッド名）を押す。
//! - ``choose(select, value, interaction)``: セレクトメニューで値を選ぶ。

use std::collections::HashMap;

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:11:0)

// UNIMPLEMENTED: import contextlib (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:12:0)

// UNIMPLEMENTED: import itertools (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:13:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:17:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:26:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:28:0)

// UNIMPLEMENTED: decorator @contextlib.contextmanager (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:38:0)
// UNIMPLEMENTED: function fast_time: parameter `scale` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:38:0)

// UNIMPLEMENTED: class FakeMessage: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:45:0)

// UNIMPLEMENTED: function _view_texts: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:80:0)

struct FakeRole {}

impl FakeRole {
    // UNIMPLEMENTED: __init__ parameter `role_id` has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:95:4)
}

// UNIMPLEMENTED: class FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:99:0)

// UNIMPLEMENTED: class FakeMember: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:123:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:153:0)

// UNIMPLEMENTED: class FakeResponse: field `interaction` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:174:0)

// UNIMPLEMENTED: class FakeFollowup: field `channel` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:207:0)

// UNIMPLEMENTED: class FakeInteraction: field `user` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:218:0)

// UNIMPLEMENTED: class FakeBot: field `channels` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:234:0)

// UNIMPLEMENTED: class FakeChatMessage: field `author` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:249:0)

// UNIMPLEMENTED: function find_item: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:263:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    for (_name, _value) in HashMap::from([
        ("BOT_API_BASE_URL", "http://127.0.0.1:8787"),
        ("BOT_API_KEY", "dummy-key"),
    ])
    .as_object()
    .unwrap()
    .iter()
    {
        os.environ.setdefault(_name, _value);
    }
    party_ranking._shared = party_ranking.PartyRanking();
    let mut real_sleep = asyncio.sleep;
    let mut _ids = itertools::count(10000);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:276:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/game_fakes.py:280:0)
}
