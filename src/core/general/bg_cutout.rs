//! 背景透過・絵文字/スタンプ化（make_image ジャンルのアクション）。
//!
//! 処理はユーザーのブラウザ側で実行する（クライアントサイド処理）。
//! このモジュールが担うのは次の3つだけ:
//!
//! 1. 用途（絵文字用／スタンプ用）を選ぶ開始パネル（公開）。
//! 2. 署名付き一時リンクの発行。fastHTML と同じ方式で、BOT_API_KEY を
//!    HMAC 鍵にした署名付きトークン（TTL 60分）に、発行ユーザー・用途・
//!    発行元ギルド/チャンネル・ジョブID を包む。Web 側が同じ鍵で検証する。
//! 3. Web で処理された結果の受け取りと公開投稿。Web が bot_kv の
//!    ``bgcut_results`` 名前空間へ結果（base64＋メタ）を書き、Bot が
//!    30秒ポーリングで拾って発行元チャンネルへ投稿し、投稿後に消す。
//!
//! リンク自体は発行者本人だけに見せる（エフェメラル）。パネル側には
//! 「リンクを発行した」旨だけを公開表示し、存在感と秘匿を両立させる。

fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `base64` has no Rust mapping (core/general/bg_cutout.py:20:0)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/general/bg_cutout.py:21:0)

// UNIMPLEMENTED: import `hmac` has no Rust mapping (core/general/bg_cutout.py:22:0)

// UNIMPLEMENTED: import `secrets` has no Rust mapping (core/general/bg_cutout.py:23:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/bg_cutout.py:25:0)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/bg_cutout.py:27:0)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/general/bg_cutout.py:28:0)

pub const BG_CUTOUT_COOLDOWN_SECONDS: f64 = 10.0;

pub const BG_CUTOUT_POLL_SECONDS: f64 = 30.0;

pub const BG_CUTOUT_RESULTS_NAMESPACE: &str = "bgcut_results";

pub const BG_CUTOUT_TOKEN_VERSION: &str = "v1";

pub const BG_CUTOUT_PURPOSES: &[(&str, &str)] = &[
    ("emoji", "絵文字用（256KB以下・最大128×128）"),
    ("sticker", "スタンプ用（512KB以下・320×320）"),
];

// UNIMPLEMENTED: return type of `_get_results_kv` cannot be determined uniquely from its return statements (core/general/bg_cutout.py:49:0)

// UNIMPLEMENTED: function `set_kv_factory` has unannotated parameter(s): factory (core/general/bg_cutout.py:55:0)

pub fn _fmt_bytes(n: i64) -> String {
    if n >= 1024 * 1024 {
        return todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1");
    }
    if n >= 10 * 1024 {
        return todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1");
    }
    todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1")
}

// UNIMPLEMENTED: function `bgcut_result_text` has unannotated parameter(s): meta (core/general/bg_cutout.py:69:0)

pub fn _b64url_encode(raw: Vec<u8>) -> String {
    base64
        .urlsafe_b64encode(raw)
        .rstrip(vec![61u8])
        .decode("ascii")
}

pub fn _b64url_decode(text: String) -> Vec<u8> {
    base64.urlsafe_b64decode(format!(
        "{}{}",
        text,
        "=" * __pymod(-((text).chars().count() as i64), 4)
    ))
}

pub fn _bgcut_signing_key() -> Option<Vec<u8>> {
    let mut key = {
        let __v = (std::env::var(&"BOT_API_KEY").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    }
    .strip();
    Some(if key { key.encode("utf-8") } else { () })
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:102:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:134:0)

pub fn bgcut_public_url(token: String) -> String {
    format!("{}/bgcut/{}", BG_CUTOUT_PUBLIC_BASE, token)
}

pub const _RESULT_INT_FIELDS: (&str, &str, &str, &str, &str, &str, &str, &str) = (
    "user_id",
    "channel_id",
    "width",
    "height",
    "out_bytes",
    "in_bytes",
    "in_width",
    "in_height",
);

// UNIMPLEMENTED: function `_result_record_ok` has unannotated parameter(s): record (core/general/bg_cutout.py:180:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:203:0)

// UNIMPLEMENTED: class BgCutoutStartView: inheritance from discord.ui.View is not supported in v1 (core/general/bg_cutout.py:228:0)

// UNIMPLEMENTED: class BgCutoutLinkView: inheritance from discord.ui.View is not supported in v1 (core/general/bg_cutout.py:254:0)

pub struct BgCutoutMixin {}
impl BgCutoutMixin {
    // UNIMPLEMENTED: function `_bgcut_start` has unannotated parameter(s): interaction (core/general/bg_cutout.py:269:4)
    // UNIMPLEMENTED: function `_bgcut_choose` has unannotated parameter(s): interaction (core/general/bg_cutout.py:292:4)
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=BG_CUTOUT_POLL_SECONDS)` is unsupported by default (core/general/bg_cutout.py:337:4)
    pub async fn _bgcut_result_poll(&self) {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/general/bg_cutout.py:338:8)
    }
    // UNIMPLEMENTED: decorator `@_bgcut_result_poll.before_loop` is unsupported by default (core/general/bg_cutout.py:344:4)
    pub async fn _bgcut_result_poll_before(&self) {
        (self.bot.wait_until_ready()).await;
    }
    // UNIMPLEMENTED: return type of `_bgcut_result_channel` cannot be determined uniquely from its return statements (core/general/bg_cutout.py:347:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:359:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut BG_CUTOUT_TTL_SECONDS = 60 * 60;
        let mut BG_CUTOUT_RESULT_TTL_SECONDS = (BG_CUTOUT_TTL_SECONDS as f64) + 300.0;
        let mut BG_CUTOUT_PUBLIC_BASE = {
            let __v = (std::env::var(&"BGCUT_PUBLIC_BASE_URL").ok()).clone();
            if __v.is_some() {
                __v
            } else {
                "https://agobot.app"
            }
        }
        .rstrip("/");
        let mut _kv_factory = ();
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
