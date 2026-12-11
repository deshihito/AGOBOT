//! 全コマンド（スラッシュ・プレフィックス）を実際に実行してみるテスト。Discord・外部には接続しない。
//!
//! - DB API は呼び出し形をまねたメモリ上の偽クライアントに差し替える
//!   （``config.db_api`` / ``bot.db_api`` の両方）。
//! - ソケット接続とサブプロセスの起動（``sudo systemctl`` やシェル）を禁止する。Gemini・Groq・
//!   YouTube・D1 などの外部サービスには届かないので、「つながらなくても落ちずに返信する」ことを確かめる。
//! - 偽の ``Interaction`` / ``Context`` で全コマンドを代表的な引数で呼び出し、
//!   (1) 例外が外に出ないこと、(2) 何か返信があること（埋め込み・本文の文字数上限も確認）を確かめる。
//! - ファイルの書き出しは一時フォルダに向け、リポジトリを書き換えない（Assets などは読み込み用にリンク）。
//!
//! cog の中身は変更しない。コマンドを足したら ``SLASH_ARGUMENTS`` / ``PREFIX_ARGUMENTS`` に代表的な
//! 引数を足すこと（足し忘れると ``test_every_command_has_arguments`` が知らせる）。

use std::collections::HashMap;

use std::path::PathBuf;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}

// import asyncio (mapped)

// UNIMPLEMENTED: import `contextlib` has no Rust mapping (tests/test_all_commands.py:16:0)

// import os (mapped)

// UNIMPLEMENTED: import `shutil` has no Rust mapping (tests/test_all_commands.py:18:0)

// UNIMPLEMENTED: import `socket` has no Rust mapping (tests/test_all_commands.py:19:0)

// import subprocess (mapped)

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_all_commands.py:23:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_all_commands.py:24:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_all_commands.py:27:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_all_commands.py:40:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_all_commands.py:41:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (tests/test_all_commands.py:42:0)

pub const COMMAND_TIMEOUT: i64 = 15;

pub const USER_ID: i64 = 4242;

pub const OPTIONAL_COGS: &[(&str, &str)] = &[("judgement", "needle")];

pub fn __data_KNOWN_ISSUES() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

pub const SILENT_BY_DESIGN: &[(&str, &str)] = &[
    (
        "!terminal",
        "許可されたユーザー以外には反応しない（存在を知らせないため）",
    ),
    (
        "!d1ping",
        "許可されたユーザー以外には反応しない（tests/test_admin_prefix.py）",
    ),
    (
        "!check_api",
        "許可されたユーザー以外には反応しない（tests/test_admin_prefix.py）",
    ),
    (
        "!usage_stats",
        "許可されたユーザー以外には反応しない（!check_api と同じ流儀）",
    ),
    (
        "!guild",
        "許可されたユーザー以外には反応しない（tests/test_guild_list.py で両方を確認）",
    ),
    (
        "!wbstate",
        "許可されたユーザー以外には反応しない（!all_stats と同じ流儀）",
    ),
];

pub struct FakeResponse {}
impl FakeResponse {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): data, count (tests/test_all_commands.py:91:4)
}

pub struct FakeQuery {}
impl FakeQuery {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): db, table (tests/test_all_commands.py:96:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:102:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:106:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:110:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:114:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:118:4)
    // UNIMPLEMENTED: function `_add` has unannotated parameter(s): column, test (tests/test_all_commands.py:123:4)
    // UNIMPLEMENTED: function `eq` has unannotated parameter(s): c, v (tests/test_all_commands.py:128:4)
    // UNIMPLEMENTED: function `neq` has unannotated parameter(s): c, v (tests/test_all_commands.py:129:4)
    // UNIMPLEMENTED: function `gt` has unannotated parameter(s): c, v (tests/test_all_commands.py:130:4)
    // UNIMPLEMENTED: function `gte` has unannotated parameter(s): c, v (tests/test_all_commands.py:131:4)
    // UNIMPLEMENTED: function `lt` has unannotated parameter(s): c, v (tests/test_all_commands.py:132:4)
    // UNIMPLEMENTED: function `lte` has unannotated parameter(s): c, v (tests/test_all_commands.py:133:4)
    // UNIMPLEMENTED: function `in_` has unannotated parameter(s): c, values (tests/test_all_commands.py:134:4)
    // UNIMPLEMENTED: function `is_` has unannotated parameter(s): c, v (tests/test_all_commands.py:135:4)
    // UNIMPLEMENTED: function `like` has unannotated parameter(s): c, v (tests/test_all_commands.py:136:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_all_commands.py:137:4)
    pub fn not_(&self) -> FakeQuery {
        self.negate = true;
        self
    }
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:144:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:148:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:152:4)
    pub fn single(&self) -> FakeQuery {
        self._single = true;
        self
    }
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_all_commands.py:159:4)
    // UNIMPLEMENTED: function `_match` has unannotated parameter(s): row (tests/test_all_commands.py:161:4)
    pub fn execute(&self) -> FakeResponse {
        let mut rows = self.db.tables.setdefault(self.table, vec![]);
        if ("insert", "upsert").contains(&self.action) {
            let mut payloads = if self.payload.is_array() {
                self.payload
            } else {
                vec![self.payload]
            };
            let mut out = vec![];
            let mut keys = if self.on_conflict {
                self.on_conflict || !("").is_empty().split(",")
            } else {
                ()
            };
            for payload in payloads {
                let mut existing = ();
                if self.action == "upsert" {
                    let mut match_keys = keys || todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
                    existing = rows
                        .into_iter()
                        .filter(|r| {
                            match_keys
                                && match_keys.into_iter().all(|k| r.get(*k) == payload.get(*k))
                        })
                        .map(|r| r)
                        .into_iter()
                        .next()
                        .unwrap_or(());
                }
                if existing.is_some() {
                    existing.update(payload);
                    out.push(dict(existing));
                } else {
                    let mut row =
                        todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
                    rows.push(row);
                    out.push(dict(row));
                }
            }
            return FakeResponse::new(out, ());
        }
        let mut matched = rows
            .into_iter()
            .filter(|r| self._match(r))
            .map(|r| r)
            .collect::<Vec<_>>();
        if self.action == "update" {
            for row in matched {
                row.update(self.payload);
            }
            return FakeResponse::new(matched.into_iter().map(|r| dict(r)).collect::<Vec<_>>(), ());
        }
        if self.action == "delete" {
            for row in matched {
                rows.remove(row);
            }
            return FakeResponse::new(matched.into_iter().map(|r| dict(r)).collect::<Vec<_>>(), ());
        }
        if self._order {
            let (mut column, mut desc) = self._order;
            matched = {
                let mut __v = matched.clone();
                __v.sort();
                __v
            };
        }
        if self._limit.is_some() {
            matched = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
        }
        let mut data = matched.into_iter().map(|r| dict(r)).collect::<Vec<_>>();
        if self._single {
            return FakeResponse::new(
                if data { data[0 as usize] } else { () },
                ((data).len() as i64),
            );
        }
        FakeResponse::new(data, ())
    }
}

pub struct FakeDBAPI {}
impl FakeDBAPI {
    pub fn new() -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (tests/test_all_commands.py:205:8)
        Self {}
    }
    // UNIMPLEMENTED: function `table` has unannotated parameter(s): name (tests/test_all_commands.py:207:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_all_commands.py:210:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:212:4)
}

// UNIMPLEMENTED: class Recorder: field `replies` has no usable type annotation (from the __init__ parameter) (tests/test_all_commands.py:217:0)

// UNIMPLEMENTED: function `fake_message` has unannotated parameter(s): recorder (tests/test_all_commands.py:236:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:248:0)

// UNIMPLEMENTED: function `fake_member` has unannotated parameter(s): user_id, guild, recorder, name (tests/test_all_commands.py:253:0)

// UNIMPLEMENTED: function `fake_env` has unannotated parameter(s): bot (tests/test_all_commands.py:275:0)

pub struct AsyncCM {}
impl AsyncCM {
    pub async fn __aenter__(&self) -> AsyncCM {
        self
    }
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:325:4)
}

// UNIMPLEMENTED: function `fake_interaction` has unannotated parameter(s): bot (tests/test_all_commands.py:329:0)

// UNIMPLEMENTED: function `fake_context` has unannotated parameter(s): bot, command (tests/test_all_commands.py:359:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:378:0)

pub struct _FailedProcess {}
impl _FailedProcess {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_all_commands.py:383:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_all_commands.py:384:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_all_commands.py:385:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:387:4)
    pub async fn wait(&self) -> i64 {
        1
    }
    pub fn kill(&self) {}
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (tests/test_all_commands.py:396:4)
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_all_commands.py:399:0)

// UNIMPLEMENTED: class AllCommandsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_all_commands.py:405:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        );
        if !sys.path.contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
            };
        }
        for (_name, _value) in serde_json::json!({ "BOT_API_BASE_URL": "http://127.0.0.1:8787", "BOT_API_KEY": "dummy-key", "GROQ_API_KEY": "dummy-key", "GEMINI_API_KEY": "dummy-key", "USAGE_STATS_PATH": std::path::PathBuf::from(&std::env::temp_dir().to_string_lossy().into_owned()).join(&"ago_test_usage_stats.json").to_string_lossy().into_owned(), "VOICE_RESTORE_DATA_PATH": std::path::PathBuf::from(&std::env::temp_dir().to_string_lossy().into_owned()).join(&"ago_test_voice_restore.json").to_string_lossy().into_owned() }).as_object().unwrap().iter() {
            { let __k = _name.to_string(); let __d = _value.to_string(); match std::env::var(&__k) { Ok(__v) => __v, Err(_) => { std::env::set_var(&__k, &__d); __d } } };
        }
        let mut SLASH_ARGUMENTS = serde_json::json!({ "general": serde_json::json!({  }), "vc": serde_json::json!({  }), "support": serde_json::json!({  }), "game": serde_json::json!({  }), "help": serde_json::json!({  }), "quick": HashMap::from([("action".to_string(), "存在しない機能")]) });
        let mut PREFIX_ARGUMENTS = serde_json::json!({ "all_stats": serde_json::json!({  }), "mood": serde_json::json!({  }), "doubt": serde_json::json!({  }), "terminal": serde_json::json!({  }), "guild": serde_json::json!({  }), "d1ping": serde_json::json!({  }), "check_api": serde_json::json!({  }), "ggrks": HashMap::from([("keyword".to_string(), "discord")]), "coin": HashMap::from([("amount".to_string(), 1)]), "ffversion": serde_json::json!({  }), "ai": serde_json::json!({  }), "gvcperm": HashMap::from([("room_name".to_string(), "room")]), "logs": serde_json::json!({  }), "usage_stats": serde_json::json!({  }), "wbstate": HashMap::from([("user_id".to_string(), "123456789012345678")]) });
        let mut BUILTIN_PREFIX = std::collections::HashSet::from(["help".to_string()]);
        unittest.main();
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
