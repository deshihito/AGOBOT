//! WORLD BOX Discord 連携（ディレクトリ公開＋受信リレー）のテスト。

use std::collections::HashMap;

use serde_json::Value;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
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
        std::panic::set_hook(std::boxed::Box::new(move |info| {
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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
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
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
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
fn __xlate_group_digits(__int_part: &str, __sep: char) -> String {
    let __neg = __int_part.starts_with('-');
    let __digits = if __neg { &__int_part[1..] } else { __int_part };
    let mut __out = String::new();
    if __neg {
        __out.push('-');
    }
    for (__i, __c) in __digits.chars().enumerate() {
        if __i > 0 && (__digits.len() - __i) % 3 == 0 {
            __out.push(__sep);
        }
        __out.push(__c);
    }
    __out
}
struct __XlateSpec {
    fill: char,
    align: Option<char>,
    sign: Option<char>,
    zero: bool,
    width: usize,
    grouping: Option<char>,
    precision: Option<usize>,
    ty: Option<char>,
}
fn __xlate_parse_spec(__spec: &str) -> __XlateSpec {
    let __chars: Vec<char> = __spec.chars().collect();
    let mut __i = 0usize;
    let mut __fill = ' ';
    let mut __align = None;
    if __chars.len() >= 2 && matches!(__chars[1], '<' | '>' | '=' | '^') {
        __fill = __chars[0];
        __align = Some(__chars[1]);
        __i = 2;
    } else if !__chars.is_empty() && matches!(__chars[0], '<' | '>' | '=' | '^') {
        __align = Some(__chars[0]);
        __i = 1;
    }
    let mut __sign = None;
    if __i < __chars.len() && matches!(__chars[__i], '+' | '-' | ' ') {
        __sign = Some(__chars[__i]);
        __i += 1;
    }
    if __i < __chars.len() && __chars[__i] == '#' {
        __i += 1;
    }
    let mut __zero = false;
    if __i < __chars.len() && __chars[__i] == '0' {
        __zero = true;
        __i += 1;
    }
    let mut __width = 0usize;
    while __i < __chars.len() && __chars[__i].is_ascii_digit() {
        __width = __width * 10 + (__chars[__i] as usize - '0' as usize);
        __i += 1;
    }
    let mut __grouping = None;
    if __i < __chars.len() && matches!(__chars[__i], ',' | '_') {
        __grouping = Some(__chars[__i]);
        __i += 1;
    }
    let mut __precision = None;
    if __i < __chars.len() && __chars[__i] == '.' {
        __i += 1;
        let mut __p = 0usize;
        while __i < __chars.len() && __chars[__i].is_ascii_digit() {
            __p = __p * 10 + (__chars[__i] as usize - '0' as usize);
            __i += 1;
        }
        __precision = Some(__p);
    }
    let __ty = if __i < __chars.len() {
        Some(__chars[__i])
    } else {
        None
    };
    __XlateSpec {
        fill: __fill,
        align: __align,
        sign: __sign,
        zero: __zero,
        width: __width,
        grouping: __grouping,
        precision: __precision,
        ty: __ty,
    }
}
fn __xlate_pad_spec(__body: String, __sp: &__XlateSpec, __numeric: bool) -> String {
    let __len = __body.chars().count();
    if __sp.width <= __len {
        return __body;
    }
    let __pad = __sp.width - __len;
    let __align = __sp.align.unwrap_or(if __numeric { '>' } else { '<' });
    if __sp.zero && __sp.align.is_none() && __numeric {
        let __sign_len =
            if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                1
            } else {
                0
            };
        return format!(
            "{}{}{}",
            &__body[..__sign_len],
            "0".repeat(__pad),
            &__body[__sign_len..]
        );
    }
    match __align {
        '<' => format!("{}{}", __body, __sp.fill.to_string().repeat(__pad)),
        '^' => {
            let __left = __pad / 2;
            format!(
                "{}{}{}",
                __sp.fill.to_string().repeat(__left),
                __body,
                __sp.fill.to_string().repeat(__pad - __left)
            )
        }
        '=' if __numeric => {
            let __sign_len =
                if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                    1
                } else {
                    0
                };
            format!(
                "{}{}{}",
                &__body[..__sign_len],
                __sp.fill.to_string().repeat(__pad),
                &__body[__sign_len..]
            )
        }
        _ => format!("{}{}", __sp.fill.to_string().repeat(__pad), __body),
    }
}
fn __xlate_apply_sign(__body: String, __neg: bool, __sp: &__XlateSpec) -> String {
    if __neg {
        format!("-{}", __body)
    } else {
        match __sp.sign {
            Some('+') => format!("+{}", __body),
            Some(' ') => format!(" {}", __body),
            _ => __body,
        }
    }
}
fn __xlate_group_body(__body: &str, __sp: &__XlateSpec) -> String {
    if let Some(__sep) = __sp.grouping {
        let (__int, __rest) = match __body.find('.') {
            Some(__p) => (&__body[..__p], &__body[__p..]),
            None => (__body, ""),
        };
        format!("{}{}", __xlate_group_digits(__int, __sep), __rest)
    } else {
        __body.to_string()
    }
}
fn __xlate_pyformat_f64(__v: f64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('g');
    if __v.is_nan() {
        let __body = if __ty.is_uppercase() { "NAN" } else { "nan" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    if __v.is_infinite() {
        let __body = if __ty.is_uppercase() { "INF" } else { "inf" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    let __neg = __v.is_sign_negative();
    let __a = __v.abs();
    let __body = match __ty {
        'f' | 'F' => {
            let __p = __sp.precision.unwrap_or(6);
            __xlate_group_body(&format!("{:.*}", __p, __a), &__sp)
        }
        '%' => {
            let __p = __sp.precision.unwrap_or(6);
            format!(
                "{}%",
                __xlate_group_body(&format!("{:.*}", __p, __a * 100.0), &__sp)
            )
        }
        'e' | 'E' => {
            let __p = __sp.precision.unwrap_or(6);
            let __raw = format!("{:.*e}", __p, __a);
            let (__mant, __exp) = __raw.split_once('e').unwrap();
            let __exp: i32 = __exp.parse().unwrap_or(0);
            format!(
                "{}{}{}{:02}",
                __mant,
                if __ty == 'E' { 'E' } else { 'e' },
                if __exp < 0 { '-' } else { '+' },
                __exp.abs()
            )
        }
        _ => {
            // 'g' / 'G' / default
            let __p = __sp.precision.unwrap_or(6).max(1);
            if __a == 0.0 {
                "0".to_string()
            } else {
                let __exp = __a.log10().floor() as i32;
                if __exp < -4 || __exp >= __p as i32 {
                    let __raw = format!("{:.*e}", __p - 1, __a);
                    let (__mant, __e) = __raw.split_once('e').unwrap();
                    let __mant = __mant.trim_end_matches('0').trim_end_matches('.');
                    let __e: i32 = __e.parse().unwrap_or(0);
                    format!(
                        "{}{}{}{:02}",
                        __mant,
                        if __ty == 'G' { 'E' } else { 'e' },
                        if __e < 0 { '-' } else { '+' },
                        __e.abs()
                    )
                } else {
                    let __dec = (__p as i32 - 1 - __exp).max(0) as usize;
                    let __raw = format!("{:.*}", __dec, __a);
                    let __trimmed = if __raw.contains('.') {
                        __raw
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                            .to_string()
                    } else {
                        __raw
                    };
                    __xlate_group_body(&__trimmed, &__sp)
                }
            }
        }
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_i64(__v: i64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('d');
    if matches!(__ty, 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%') {
        return __xlate_pyformat_f64(__v as f64, __spec);
    }
    let __neg = __v < 0;
    let __a = (__v as i128).unsigned_abs() as u64;
    let __body = match __ty {
        'x' => format!("{:x}", __a),
        'X' => format!("{:X}", __a),
        'o' => format!("{:o}", __a),
        'b' => format!("{:b}", __a),
        'c' => char::from_u32(__a as u32)
            .map(|__c| __c.to_string())
            .unwrap_or_default(),
        _ => __xlate_group_body(&__a.to_string(), &__sp),
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_str(__v: &str, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __body: String = match __sp.precision {
        Some(__p) => __v.chars().take(__p).collect(),
        None => __v.to_string(),
    };
    __xlate_pad_spec(__body, &__sp, false)
}

// import asyncio (mapped)

// import json (mapped)

// import time (mapped)

// project import `core.general.circulation` resolved via crate::

pub const GID: &str = "111111111111111111";

pub const CID: &str = "222222222222222222";

pub const CID2: &str = "333333333333333333";

pub const GLOBAL_CID: &str = "444444444444444444";

#[derive(Debug)]
pub struct FakeKV {
    pub records: Option<Value>,
}
impl FakeKV {
    pub fn new(records: Value) -> Self {
        let mut __this = Self { records: None };
        __this.records = Some(
            serde_json::to_value(
                &({
                    let __v = (records).clone();
                    if __truthy(&__v) {
                        __v
                    } else {
                        serde_json::json!({})
                    }
                }),
            )
            .unwrap_or(serde_json::Value::Null),
        );
        __this
    }
    pub async fn load_one<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `load_one` has unannotated parameter `key`")
    }
    pub async fn set<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `set` has unannotated parameter `key`")
    }
}

// UNIMPLEMENTED: function `make_worker` has unannotated parameter(s): nations, settings, directory, board, guild_channels, global_ids (tests/test_worldbox_discord.py:26:0)

// UNIMPLEMENTED: return type of `snapshot` cannot be determined uniquely from its return statements (tests/test_worldbox_discord.py:45:0)

pub fn test_build_directory_entry_caps_and_global() {
    let mut channels = vec![
        HashMap::from([("id".to_string(), CID), ("name".to_string(), "general")]),
        HashMap::from([
            ("id".to_string(), GLOBAL_CID),
            ("name".to_string(), "global-chat"),
        ]),
    ];
    channels += (0..150)
        .collect::<Vec<i64>>()
        .iter()
        .map(|i| {
            HashMap::from([
                (
                    "id".to_string(),
                    format!("9000000000000000{}", __xlate_pyformat_i64(*i, "02d")),
                ),
                ("name".to_string(), format!("ch{}", *i)),
            ])
        })
        .collect::<Vec<_>>();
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
        std::collections::HashSet::new(),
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
    if !(wd.parse_nation_guild_ids(()) == std::collections::HashSet::new()) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_nation_guild_ids("not json") == std::collections::HashSet::new()) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(wd.parse_nation_guild_ids(serde_json::json!({ "nations": serde_json::json!({  }) }))
        == std::collections::HashSet::new())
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
    let (mut worker, mut kvs) = make_worker(
        nations,
        (),
        (),
        (),
        guild_channels,
        std::collections::HashSet::from([GLOBAL_CID.to_string()]),
    );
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
    let (mut worker, mut kvs) = make_worker((), settings, (), board, (), ());
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::new()))) == true) {
        __xlate_raise("AssertionError", String::new());
    }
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
    let (mut worker, mut kvs) = make_worker((), settings, (), board, (), ());
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::from([(
        "author_is_bot".to_string(),
        serde_json::json!(true),
    )]))))
        == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::from([(
        "is_webhook".to_string(),
        serde_json::json!(true),
    )]))))
        == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::from([(
        "content".to_string(),
        serde_json::json!("**でし**（WORLD BOX ユニオン）: やあ"),
    )]))))
        == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::from([(
        "channel_id".to_string(),
        serde_json::json!(CID2),
    )]))))
        == false)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::from([(
        "content".to_string(),
        serde_json::json!("<@123456789012345678>"),
    )]))))
        == false)
    {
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
    let (mut worker, mut kvs) = make_worker((), settings, directory, board, (), ());
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::from([(
        "channel_id".to_string(),
        serde_json::json!(GLOBAL_CID),
    )]))))
        == true)
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::from([
        ("channel_id".to_string(), serde_json::json!(CID)),
        (
            "message_id".to_string(),
            serde_json::json!("666666666666666666"),
        ),
    ]))))
        == false)
    {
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
    let (mut worker, mut kvs) = make_worker((), (), (), board, (), ());
    if !(__xlate_block_on(worker.handle_message(snapshot(HashMap::new()))) == false) {
        __xlate_raise("AssertionError", String::new());
    }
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
        if false {
            __v.reverse();
        }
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
