//! WORLD BOX ユニオンチャット → Discord 連携ワーカーのテスト。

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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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

// import asyncio (mapped)

// import time (mapped)

// project import `core.general.circulation` resolved via crate::

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeKV {
    pub records: Option<Value>,
    pub deleted: Vec<Value>,
    pub set_calls: Vec<Value>,
}
impl FakeKV {
    pub fn __xlate_placeholder() -> Self {
        Self {
            records: None,
            deleted: Vec::new(),
            set_calls: Vec::new(),
        }
    }
    pub fn new(records: Value) -> Self {
        let mut __this = Self {
            records: None,
            deleted: Vec::new(),
            set_calls: Vec::new(),
        };
        __this.records = Some(serde_json::to_value(&(records)).unwrap_or(serde_json::Value::Null));
        __this.deleted = Vec::<serde_json::Value>::new();
        __this.set_calls = Vec::<serde_json::Value>::new();
        __this
    }
    // UNIMPLEMENTED: return type of `load_all` cannot be determined uniquely from its return statements (tests/test_worldbox_chat.py:15:4)
    pub async fn load_one<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `load_one` has unannotated parameter `key`")
    }
    pub async fn set<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `set` has unannotated parameter `key`")
    }
    pub async fn delete<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `delete` has unannotated parameter `key`")
    }
}

pub fn entry(over: HashMap<String, Value>) -> Value {
    let mut now_ms = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64);
    let mut base = serde_json::Value::Object(
        vec![
            (("id").to_string(), serde_json::to_value(&("m1")).unwrap()),
            (
                ("channelId").to_string(),
                serde_json::to_value(&("123456789012345678")).unwrap(),
            ),
            (
                ("name").to_string(),
                serde_json::to_value(&("でし")).unwrap(),
            ),
            (
                ("text").to_string(),
                serde_json::to_value(&("こんにちは")).unwrap(),
            ),
            (("at").to_string(), serde_json::to_value(&(now_ms)).unwrap()),
            (
                ("status").to_string(),
                serde_json::to_value(&("pending")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    {
        let __src = serde_json::to_value(&(over)).unwrap();
        if let Some(__o) = __src.as_object() {
            for (__k, __v) in __o {
                (base)
                    .as_object_mut()
                    .unwrap()
                    .insert(__k.clone(), __v.clone());
            }
        }
    };
    base
}

pub fn test_parse_valid_and_invalid() {
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry(
        &(entry(HashMap::new())),
    )
    .is_some())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry(
        &(entry(HashMap::from([(
            "channelId".to_string(),
            serde_json::Value::String(("abc").to_string()),
        )]))),
    )
    .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry(
        &(entry(HashMap::from([(
            "text".to_string(),
            serde_json::Value::String(("").to_string()),
        )]))),
    )
    .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry(
        &(entry(HashMap::from([(
            "status".to_string(),
            serde_json::Value::String(("sent").to_string()),
        )]))),
    )
    .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry(
        &(serde_json::Value::String(("not json").to_string())),
    )
    .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry({
        let _ = (());
        &serde_json::Value::Null
    })
    .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_sends_and_deletes() {
    let mut sent = vec![];
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:56:4)
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![(("m1").to_string(), (entry(HashMap::new())).clone())]
            .into_iter()
            .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    let mut handled = __xlate_block_on(worker.poll_once());
    if !(handled == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(sent
        == vec![(
            "123456789012345678".to_string(),
            "でし".to_string(),
            "こんにちは".to_string(),
        )])
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.deleted == vec!["m1".to_string()]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_keeps_failed_for_retry() {
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:69:4)
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![(("m1").to_string(), (entry(HashMap::new())).clone())]
            .into_iter()
            .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    let mut handled = __xlate_block_on(worker.poll_once());
    if !(handled == 0) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.deleted == vec![]) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.records.contains(&"m1")) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_cleans_broken_and_expired() {
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:81:4)
    let mut old_ms = ((std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        - (crate::core::general::circulation::worldbox_chat::__data_ENTRY_MAX_AGE_SECONDS()
            as f64)
        - 60.0)
        * 1000.0 as i64);
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![
            (
                ("broken").to_string(),
                (serde_json::Value::Object(
                    vec![(("id").to_string(), serde_json::to_value(&(123)).unwrap())]
                        .into_iter()
                        .collect(),
                ))
                .clone(),
            ),
            (
                ("expired").to_string(),
                (entry(HashMap::from([
                    (
                        "id".to_string(),
                        serde_json::Value::String(("m2").to_string()),
                    ),
                    ("at".to_string(), serde_json::to_value(&(old_ms)).unwrap()),
                ])))
                .clone(),
            ),
        ]
        .into_iter()
        .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    let mut handled = __xlate_block_on(worker.poll_once());
    if !(handled == 2) {
        __xlate_raise("AssertionError", String::new());
    }
    if !({
        let mut __v = kv.deleted.clone();
        __v.sort();
        if false {
            __v.reverse();
        }
        __v
    } == vec!["broken".to_string(), "expired".to_string()])
    {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_kv_failure_returns_zero() {
    #[derive(Clone, Debug, serde::Serialize)]
    pub struct DownKV {}
    impl DownKV {
        pub fn __xlate_placeholder() -> Self {
            Self {}
        }
        pub async fn load_all(&self) {
            __xlate_raise("RuntimeError", format!("{}", "down"));
        }
    }
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:100:4)
    let mut worker = crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(
        DownKV(),
        sender,
        (),
    );
    if !(__xlate_block_on(worker.poll_once()) == 0) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_claims_before_send() {
    let mut seen = serde_json::Value::Object(vec![].into_iter().collect());
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:113:4)
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![(("m1").to_string(), (entry(HashMap::new())).clone())]
            .into_iter()
            .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    if !(__xlate_block_on(worker.poll_once()) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !((seen)
        .get("status")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "status")))
        .clone()
        .as_str()
        == Some("sending"))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__truthy(
        &({
            let __v = ({
                let __v = &((seen)
                    .get("claim")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "claim")))
                    .clone());
                (__v.is_object())
            })
            .clone();
            if __v {
                ((seen)
                    .get("claim")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "claim")))
                    .clone())
                .get("token")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "token")))
                .clone()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    )) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.deleted == vec!["m1".to_string()]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_no_resend_when_delete_fails() {
    // UNIMPLEMENTED: class DeleteFailsKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_chat.py:128:4)
    let mut sent = vec![];
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:134:4)
    let mut kv = DeleteFailsKV(serde_json::Value::Object(
        vec![(("m1").to_string(), (entry(HashMap::new())).clone())]
            .into_iter()
            .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    __xlate_block_on(worker.poll_once());
    if !(sent == vec!["こんにちは".to_string()]) {
        __xlate_raise("AssertionError", String::new());
    }
    __xlate_block_on(worker.poll_once());
    if !(sent == vec!["こんにちは".to_string()]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_drops_stale_claim_without_resend() {
    let mut sent = vec![];
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:151:4)
    let mut old_ms = ((std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        - crate::core::general::circulation::worldbox_chat::CLAIM_STALE_SECONDS
        - 10.0)
        * 1000.0 as i64);
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![(
            ("m1").to_string(),
            (entry(HashMap::from([
                (
                    "status".to_string(),
                    serde_json::Value::String(("sending").to_string()),
                ),
                (
                    "claim".to_string(),
                    serde_json::Value::Object(
                        vec![
                            (
                                ("token").to_string(),
                                serde_json::to_value(&("old")).unwrap(),
                            ),
                            (("at").to_string(), serde_json::to_value(&(old_ms)).unwrap()),
                        ]
                        .into_iter()
                        .collect(),
                    ),
                ),
            ])))
            .clone(),
        )]
        .into_iter()
        .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    if !(__xlate_block_on(worker.poll_once()) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(sent == vec![]) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.deleted == vec!["m1".to_string()]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_skips_fresh_claim_from_other_worker() {
    let mut sent = vec![];
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:167:4)
    let mut now_ms = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0 as i64);
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![(
            ("m1").to_string(),
            (entry(HashMap::from([
                (
                    "status".to_string(),
                    serde_json::Value::String(("sending").to_string()),
                ),
                (
                    "claim".to_string(),
                    serde_json::Value::Object(
                        vec![
                            (
                                ("token").to_string(),
                                serde_json::to_value(&("other")).unwrap(),
                            ),
                            (("at").to_string(), serde_json::to_value(&(now_ms)).unwrap()),
                        ]
                        .into_iter()
                        .collect(),
                    ),
                ),
            ])))
            .clone(),
        )]
        .into_iter()
        .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    if !(__xlate_block_on(worker.poll_once()) == 0) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(sent == vec![]) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.deleted == vec![]) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.records.contains(&"m1")) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_releases_claim_on_send_failure() {
    let mut calls = serde_json::Value::Object(
        vec![(("n").to_string(), serde_json::to_value(&(0)).unwrap())]
            .into_iter()
            .collect(),
    );
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:184:4)
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![(("m1").to_string(), (entry(HashMap::new())).clone())]
            .into_iter()
            .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    if !(__xlate_block_on(worker.poll_once()) == 0) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.records.contains(&"m1")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry(&(kv.records["m1"]))
        ["status"]
        .as_str()
        == Some("pending"))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(crate::core::general::circulation::worldbox_chat::parse_outbox_entry(&(kv.records["m1"]))
        ["claim"]
        .is_none())
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__xlate_block_on(worker.poll_once()) == 1) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(kv.deleted == vec!["m1".to_string()]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_poll_claim_lost_race_skips_send() {
    // UNIMPLEMENTED: class RaceLostKV: inheritance from FakeKV is not supported in v1 (tests/test_worldbox_chat.py:202:4)
    let mut sent = vec![];
    // UNIMPLEMENTED: function `sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:210:4)
    let mut kv = RaceLostKV(serde_json::Value::Object(
        vec![(("m1").to_string(), (entry(HashMap::new())).clone())]
            .into_iter()
            .collect(),
    ));
    let mut worker =
        crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(kv, sender, ());
    if !(__xlate_block_on(worker.poll_once()) == 0) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(sent == vec![]) {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_event_entry_length_and_event_sender_dispatch() {
    let mut long_text = ("x").repeat(
        (crate::core::general::circulation::worldbox_chat::TEXT_MAX_EVENT + 20).max(0) as usize,
    );
    let mut parsed_event = crate::core::general::circulation::worldbox_chat::parse_outbox_entry(
        &(entry(HashMap::from([
            (
                "kind".to_string(),
                serde_json::Value::String(("event").to_string()),
            ),
            (
                "text".to_string(),
                serde_json::to_value(&(long_text)).unwrap(),
            ),
        ]))),
    );
    if !(parsed_event.is_some()) {
        __xlate_raise("AssertionError", String::new());
    }
    if !((parsed_event.clone().unwrap())
        .get("kind")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kind")))
        .clone()
        .as_str()
        == Some("event"))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__len(
        &(parsed_event.clone().unwrap())
            .get("text")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
            .clone(),
    ) == crate::core::general::circulation::worldbox_chat::TEXT_MAX_EVENT)
    {
        __xlate_raise("AssertionError", String::new());
    }
    let mut parsed_chat = crate::core::general::circulation::worldbox_chat::parse_outbox_entry(
        &(entry(HashMap::from([(
            "text".to_string(),
            serde_json::to_value(&(long_text)).unwrap(),
        )]))),
    );
    if !(parsed_chat.is_some()) {
        __xlate_raise("AssertionError", String::new());
    }
    if !((parsed_chat.clone().unwrap())
        .get("kind")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kind")))
        .clone()
        .as_str()
        == Some("chat"))
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(__len(
        &(parsed_chat.clone().unwrap())
            .get("text")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
            .clone(),
    ) == crate::core::general::circulation::worldbox_chat::TEXT_MAX_CHAT)
    {
        __xlate_raise("AssertionError", String::new());
    }
    let mut chats = vec![];
    let mut events = vec![];
    // UNIMPLEMENTED: function `chat_sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:235:4)
    // UNIMPLEMENTED: function `event_sender` has unannotated parameter(s): channel_id, name, text (tests/test_worldbox_chat.py:239:4)
    let mut kv = FakeKV::new(serde_json::Value::Object(
        vec![
            (
                ("c1").to_string(),
                (entry(HashMap::from([
                    (
                        "id".to_string(),
                        serde_json::Value::String(("c1").to_string()),
                    ),
                    (
                        "text".to_string(),
                        serde_json::Value::String(("会話").to_string()),
                    ),
                ])))
                .clone(),
            ),
            (
                ("e1").to_string(),
                (entry(HashMap::from([
                    (
                        "id".to_string(),
                        serde_json::Value::String(("e1").to_string()),
                    ),
                    (
                        "kind".to_string(),
                        serde_json::Value::String(("event").to_string()),
                    ),
                    (
                        "name".to_string(),
                        serde_json::Value::String(("戦争").to_string()),
                    ),
                    (
                        "text".to_string(),
                        serde_json::Value::String(("宣戦布告").to_string()),
                    ),
                    (
                        "at".to_string(),
                        serde_json::to_value(
                            &((std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap()
                                .as_secs_f64()
                                * 1000.0 as i64)
                                + 1),
                        )
                        .unwrap(),
                    ),
                ])))
                .clone(),
            ),
        ]
        .into_iter()
        .collect(),
    ));
    let mut worker = crate::core::general::circulation::worldbox_chat::WorldBoxChatWorker::new(
        kv,
        chat_sender,
        event_sender,
    );
    if !(__xlate_block_on(worker.poll_once()) == 2) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(chats
        == vec![(
            "123456789012345678".to_string(),
            "でし".to_string(),
            "会話".to_string(),
        )])
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !(events
        == vec![(
            "123456789012345678".to_string(),
            "戦争".to_string(),
            "宣戦布告".to_string(),
        )])
    {
        __xlate_raise("AssertionError", String::new());
    }
    if !({
        let mut __v = kv.deleted.clone();
        __v.sort();
        if false {
            __v.reverse();
        }
        __v
    } == vec!["c1".to_string(), "e1".to_string()])
    {
        __xlate_raise("AssertionError", String::new());
    }
}

fn main() {}
