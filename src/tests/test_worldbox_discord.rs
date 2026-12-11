//! WORLD BOX Discord 連携（ディレクトリ公開＋受信リレー）のテスト。

use std::collections::HashMap;

fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

// import asyncio (mapped)

// import json (mapped)

// import time (mapped)

// project import `core.general.circulation` resolved via crate::

pub const GID: &str = "111111111111111111";

pub const CID: &str = "222222222222222222";

pub const CID2: &str = "333333333333333333";

pub const GLOBAL_CID: &str = "444444444444444444";

// UNIMPLEMENTED: class FakeKV: field `records` has no usable type annotation (from the __init__ parameter) (tests/test_worldbox_discord.py:15:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_worldbox_discord.py:26:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_worldbox_discord.py:45:0)

pub fn test_build_directory_entry_caps_and_global() {
    let mut channels = vec![
        HashMap::from([("id".to_string(), CID), ("name".to_string(), "general")]),
        HashMap::from([
            ("id".to_string(), GLOBAL_CID),
            ("name".to_string(), "global-chat"),
        ]),
    ];
    channels += (0..150).collect::<Vec<i64>>().into_iter().map(|i| serde_json::json!({ "id": todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1"), "name": format!("ch{}", i) })).collect::<Vec<_>>();
    let mut entry = wd.build_directory_entry(
        channels,
        std::collections::HashSet::from([GLOBAL_CID.to_string()]),
        123,
    );
    if !(((entry["channels"]).len() as i64)
        == crate::core::general::circulation::worldbox_discord::MAX_CHANNELS)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(entry["globalChatChannelId"] == GLOBAL_CID) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(entry["updatedAt"] == 123) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entry2 = wd.build_directory_entry(
        channels,
        std::collections::HashSet::from(["999999999999999999".to_string()]),
        1,
    );
    if !(entry2["globalChatChannelId"].is_none()) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entry3 = wd.build_directory_entry(
        vec![
            HashMap::from([("id".to_string(), "abc"), ("name".to_string(), "x")]),
            HashMap::from([("id".to_string(), CID), ("name".to_string(), "ok")]),
        ],
        set(),
        1,
    );
    if !(entry3["channels"]
        .into_iter()
        .map(|c| c["id"])
        .collect::<Vec<_>>()
        == vec![CID.to_string()])
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_parse_nation_guild_ids() {
    let mut raw = serde_json::to_string(&serde_json::json!({ "v": 1, "nations": serde_json::json!({ GID: HashMap::from([("guildId".to_string(), GID)]), CID: HashMap::from([("guildId".to_string(), CID)]) }) })).unwrap();
    if !(wd.parse_nation_guild_ids(raw)
        == std::collections::HashSet::from([GID.to_string(), CID.to_string()]))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_nation_guild_ids(()) == set()) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_nation_guild_ids("not json") == set()) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_nation_guild_ids(serde_json::json!({ "nations": serde_json::json!({  }) }))
        == set())
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_publish_directory_only_for_nations() {
    let mut nations = HashMap::from([("nations".to_string(), serde_json::to_string(&serde_json::json!({ "v": 1, "nations": serde_json::json!({ GID: HashMap::from([("guildId".to_string(), GID)]) }) })).unwrap())]);
    let mut guild_channels = vec![
        (
            GID,
            vec![
                HashMap::from([("id".to_string(), CID), ("name".to_string(), "general")]),
                HashMap::from([
                    ("id".to_string(), GLOBAL_CID),
                    ("name".to_string(), "global-chat"),
                ]),
            ],
        ),
        (
            CID2,
            vec![HashMap::from([
                ("id".to_string(), CID),
                ("name".to_string(), "other"),
            ])],
        ),
    ];
    let (mut worker, mut kvs) = make_worker();
    let mut published = __xlate_block_on(worker.publish_directory_once());
    if !(published == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entry =
        serde_json::from_str::<serde_json::Value>(&kvs["directory"].records[GID]).unwrap();
    if !(entry
        .get("globalChatChannelId")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "globalChatChannelId")))
        .clone()
        .as_str()
        == Some(GLOBAL_CID))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(entry
        .get("channels")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "channels")))
        .clone()
        .as_array()
        .into_iter()
        .flat_map(|__a| __a.iter().cloned())
        .map(|c| {
            c.get("name")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                .clone()
        })
        .collect::<Vec<_>>()
        == vec!["general".to_string(), "global-chat".to_string()])
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(!kvs["directory"].records.contains(&CID2)) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_parse_union_link_modes_and_legacy() {
    if !(wd.parse_union_link(HashMap::from([("mode".to_string(), "global")])) == ("global", ())) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_union_link(HashMap::from([
        ("mode".to_string(), "channel"),
        ("channelId".to_string(), CID),
    ])) == ("channel", CID))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_union_link(HashMap::from([
        ("mode".to_string(), "channel"),
        ("channelId".to_string(), "x"),
    ])) == ("none", ()))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_union_link(HashMap::from([("mode".to_string(), "none")])) == ("none", ())) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_union_link(HashMap::from([("chatChannelId".to_string(), CID)]))
        == ("channel", CID))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_union_link(HashMap::from([("chatChannelId".to_string(), "")])) == ("none", ())) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_union_link(()) == ("none", ())) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_union_link(
        serde_json::to_string(&HashMap::from([
            ("mode".to_string(), "channel"),
            ("channelId".to_string(), CID),
        ]))
        .unwrap(),
    ) == ("channel", CID))
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_resolve_receive_channel() {
    let mut directory =
        serde_json::json!({ "channels": vec![], "globalChatChannelId": GLOBAL_CID });
    if !(wd.resolve_receive_channel_id(("channel", CID), ()) == CID) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.resolve_receive_channel_id(("global", ()), directory) == GLOBAL_CID) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.resolve_receive_channel_id(("global", ()), ()).is_none()) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd
        .resolve_receive_channel_id(("none", ()), directory)
        .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_sanitize_relay_text() {
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        "hi <@123456789012345678> !".to_string(),
    )
    .as_str()
        == "hi !")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        "<@&123456789012345678> <#222222222222222222>".to_string(),
    )
    .as_str()
        == "")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        "@everyone やあ".to_string(),
    )
    .as_str()
        == "everyone やあ")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        "a\n\nb\tc".to_string(),
    )
    .as_str()
        == "a b c")
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(((crate::core::general::circulation::worldbox_discord::sanitize_relay_text(
        "x" * 200.to_string(),
    ))
    .chars()
    .count() as i64)
        == 120)
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_is_relay_text() {
    if !(crate::core::general::circulation::worldbox_discord::is_relay_text(
        "**でし**（WORLD BOX ユニオン）: やあ".to_string(),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(!(crate::core::general::circulation::worldbox_discord::is_relay_text(
        "普通の投稿".to_string(),
    ))) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(!(crate::core::general::circulation::worldbox_discord::is_relay_text(
        "**でし**: やあ".to_string(),
    ))) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_append_board_entry_prunes_and_dedupes() {
    let mut now = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64);
    let mut old = serde_json::json!({ "id": "a", "channel": "union", "text": "old", "at": now - wd.BOARD_TTL_MS - 1 });
    let mut keep =
        serde_json::json!({ "id": "b", "channel": "union", "text": "keep", "at": now - 1000 });
    let mut entry = wd.build_board_entry();
    let mut board = wd.append_board_entry(vec![old, keep], entry, now);
    if !(board.into_iter().map(|e| e["id"]).collect::<Vec<_>>()
        == vec![entry["id"], "b".to_string()])
    {
        __xlate_raise("AssertionError", String::new());
    }
    let mut board2 = wd.append_board_entry(board, entry, now);
    if !(((board2).len() as i64) == 2) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(entry["source"] == "discord" && entry["channel"] == "union") {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_appends_to_board() {
    let mut settings = HashMap::from([(
        GID.to_string(),
        serde_json::to_string(&HashMap::from([
            ("mode".to_string(), "channel"),
            ("channelId".to_string(), CID),
        ]))
        .unwrap(),
    )]);
    let mut board = HashMap::from([(
        format!("union:{}", GID),
        serde_json::to_string(&vec![]).unwrap(),
    )]);
    let (mut worker, mut kvs) = make_worker();
    if !(__xlate_block_on(worker.handle_message(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"))) == true) { __xlate_raise("AssertionError", String::new()); }
    let mut entries =
        serde_json::from_str::<serde_json::Value>(&kvs["board"].records[format!("union:{}", GID)])
            .unwrap();
    if !(__len(&entries) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(entries
        .get(0 as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone()
        .get("source")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "source")))
        .clone()
        .as_str()
        == Some("discord"))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(entries
        .get(0 as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone()
        .get("text")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
        .clone()
        .as_str()
        == Some("やあ"))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(entries
        .get(0 as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone()
        .get("guildId")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guildId")))
        .clone()
        .as_str()
        == Some(GID))
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_filters() {
    let mut settings = HashMap::from([(
        GID.to_string(),
        serde_json::to_string(&HashMap::from([
            ("mode".to_string(), "channel"),
            ("channelId".to_string(), CID),
        ]))
        .unwrap(),
    )]);
    let mut board = HashMap::from([(
        format!("union:{}", GID),
        serde_json::to_string(&vec![]).unwrap(),
    )]);
    let (mut worker, mut kvs) = make_worker();
    if !(__xlate_block_on(worker.handle_message(snapshot())) == false) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot())) == false) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot())) == false) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot())) == false) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot())) == false) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(serde_json::from_str::<serde_json::Value>(&kvs["board"].records[format!("union:{}", GID)])
        .unwrap()
        == vec![])
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_global_mode_uses_directory() {
    let mut settings = HashMap::from([(
        GID.to_string(),
        serde_json::to_string(&HashMap::from([("mode".to_string(), "global")])).unwrap(),
    )]);
    let mut directory = HashMap::from([(GID.to_string(), serde_json::to_string(&serde_json::json!({ "channels": vec![HashMap::from([("id".to_string(), GLOBAL_CID), ("name".to_string(), "global-chat")])], "globalChatChannelId": GLOBAL_CID, "updatedAt": 1 })).unwrap())]);
    let mut board = HashMap::from([(
        format!("union:{}", GID),
        serde_json::to_string(&vec![]).unwrap(),
    )]);
    let (mut worker, mut kvs) = make_worker();
    if !(__xlate_block_on(worker.handle_message(snapshot())) == true) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot())) == false) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entries =
        serde_json::from_str::<serde_json::Value>(&kvs["board"].records[format!("union:{}", GID)])
            .unwrap();
    if !(__len(&entries) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_handle_message_no_link() {
    let mut board = HashMap::from([(
        format!("union:{}", GID),
        serde_json::to_string(&vec![]).unwrap(),
    )]);
    let (mut worker, mut kvs) = make_worker();
    if !(__xlate_block_on(worker.handle_message(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"))) == false) { __xlate_raise("AssertionError", String::new()); }
}

// UNIMPLEMENTED: class SlowBoardKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_discord.py:199:0)

pub fn test_handle_message_concurrent_posts_do_not_lose_entries() {
    let mut settings = HashMap::from([(
        GID.to_string(),
        serde_json::to_string(&HashMap::from([
            ("mode".to_string(), "channel"),
            ("channelId".to_string(), CID),
        ]))
        .unwrap(),
    )]);
    let mut board_kv = SlowBoardKV::new(HashMap::from([(
        format!("union:{}", GID),
        serde_json::to_string(&vec![]).unwrap(),
    )]));
    let mut worker = wd.WorldBoxDiscordWorker();
    // UNIMPLEMENTED: return type of `run` cannot be determined uniquely from its return statements (tests/test_worldbox_discord.py:225:4)
    if !(__xlate_block_on(run()) == vec![true, true, true]) {
        __xlate_raise("AssertionError", String::new());
    }
    let mut entries =
        serde_json::from_str::<serde_json::Value>(&board_kv.records[format!("union:{}", GID)])
            .unwrap();
    if !({
        let mut __v = entries
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .map(|e| {
                e.get("text")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
                    .clone()
            })
            .clone();
        __v.sort();
        __v
    } == vec![
        "1通目".to_string(),
        "2通目".to_string(),
        "3通目".to_string(),
    ]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_publish_directory_survives_provider_failure() {
    let mut nations = HashMap::from([("nations".to_string(), serde_json::to_string(&serde_json::json!({ "v": 1, "nations": serde_json::json!({ GID: HashMap::from([("guildId".to_string(), GID)]) }) })).unwrap())]);
    let mut kvs = HashMap::from([
        ("directory".to_string(), FakeKV::new(serde_json::json!({}))),
        ("nations".to_string(), FakeKV::new(nations)),
        ("settings".to_string(), FakeKV::new(serde_json::json!({}))),
        ("board".to_string(), FakeKV::new(serde_json::json!({}))),
    ]);
    fn boom() {
        __xlate_raise("RuntimeError", format!("{}", "discord down"));
    }
    let mut worker = wd.WorldBoxDiscordWorker();
    if !(__xlate_block_on(worker.publish_directory_once()) == 0) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_publish_directory_survives_write_failure() {
    let mut nations = HashMap::from([("nations".to_string(), serde_json::to_string(&serde_json::json!({ "v": 1, "nations": serde_json::json!({ GID: HashMap::from([("guildId".to_string(), GID)]), CID2: HashMap::from([("guildId".to_string(), CID2)]) }) })).unwrap())]);
    let mut guild_channels = vec![
        (
            GID,
            vec![HashMap::from([
                ("id".to_string(), CID),
                ("name".to_string(), "general"),
            ])],
        ),
        (
            CID2,
            vec![HashMap::from([
                ("id".to_string(), CID2),
                ("name".to_string(), "other"),
            ])],
        ),
    ];
    // UNIMPLEMENTED: class FlakyDirectoryKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_discord.py:271:4)
    let mut kvs = serde_json::json!({ "directory": FlakyDirectoryKV(serde_json::json!({  })), "nations": FakeKV::new(nations), "settings": FakeKV::new(serde_json::json!({  })), "board": FakeKV::new(serde_json::json!({  })) });
    let mut worker = wd.WorldBoxDiscordWorker();
    if !(__xlate_block_on(worker.publish_directory_once()) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kvs
        .get("directory")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "directory")))
        .clone()
        .records
        .contains(&CID2))
    {
        __xlate_raise("AssertionError", String::new());
    }
}

fn main() {}
