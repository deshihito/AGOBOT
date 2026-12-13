//! 人狼ゲームの初心者ガイド（役職ごとの説明と、フェーズの「？」ボタンの説明）。
//!
//! 文章は cogs/jinrou.py の役職定義（HELP_ROLES）から組み立てる。HELP_ROLES に役職を足せば
//! ガイドも自動で出る。下の表に載っていない役職には、陣営から作った汎用の説明を使う。

use std::collections::HashMap;

use std::collections::HashSet;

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
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}

// from __future__ import annotations (compile-time only)

// typing import (Iterable, Optional) (erased)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (core/game/jinrou/jinrou_guide.py:9:0)

// import discord (subset mapped)

pub use crate::core::game::hub::game_v2::text_panel;

pub const ROLE_GUIDE_BASE_URL: &str = "https://agobot.app/jinrou/roles";

pub const ROLE_URL_USE_SLUG: bool = true;

pub fn __data_WOLF_SIDE() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "人狼".to_string(),
            "デカ狼".to_string(),
            "狂人".to_string(),
            "狂信者".to_string(),
            "ヤンデレ".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const WIN_OVERRIDES: &[(&str, &str)] = &[
    (
        "ハゲ",
        "投票で追放されたら、あなたの勝ち。陣営の勝敗には含まれません。",
    ),
    (
        "コウモリむに",
        "最後まで生き残れば、どちらの陣営が勝っても追加で勝ち。追放では勝てません。",
    ),
    (
        "ワンころ",
        "飼い主が生きていれば村人陣営と一緒に勝ちます。飼い主が死ぬかいないと人狼側になります。",
    ),
];

pub const NIGHT_TODO: &[(&str, &str)] = &[
    (
        "人狼",
        "「夜のアクション」から、襲う相手を 1 人選びます。仲間と相談しましょう。",
    ),
    (
        "デカ狼",
        "「夜のアクション」から、襲う相手を 1 人選びます。仲間と相談しましょう。",
    ),
    ("ヤンデレ", "「夜のアクション」から対象を 1 人選びます。"),
    (
        "占い師",
        "「夜のアクション」から占う相手を 1 人選びます。白か黒かが分かります。",
    ),
    (
        "大霊媒師",
        "「夜のアクション」から死者を 1 人選ぶと、役職まで分かります（死者がいなければ待機）。",
    ),
    (
        "騎士",
        "「夜のアクション」から守る相手を 1 人選びます（自分は守れません）。",
    ),
    (
        "罠師",
        "「夜のアクション」から守る相手を 1 人選びます。そこを襲った狼を返り討ちにします。",
    ),
    (
        "マサイ族",
        "「夜のアクション」から観察する相手を 1 人選びます。",
    ),
    (
        "陽キャ",
        "「夜のアクション」から連れ込む相手を 1 人選びます。",
    ),
    (
        "ミュージシャン",
        "「夜のアクション」を押すとパーティを開きます（ゲーム中 1 回だけ）。",
    ),
    (
        "ワンころ",
        "最初の夜に「夜のアクション」から飼い主を 1 人選びます。",
    ),
    (
        "あごむに破道砲",
        "第 3 夜から「夜のアクション」で道連れにする相手を選べます。それまでは待機です。",
    ),
    (
        "ネット民",
        "夜のあいだも発言できます。昼は発言できないので、夜に情報を出しましょう。",
    ),
];

pub const PASSIVE_TODO: &str =
    "夜にやることはありません。「夜のアクション」を押しても何も起きないので、朝まで待ちましょう。";

pub const PHASES: &[(&str, (&str, &str))] = &[("night", ("🌙 夜のフェーズ", "・時間は 1 分です。ネット民以外は発言できません。\n・能力がある人は「夜のアクション」ボタンから対象を選びます。結果はあなたにだけ届きます。\n・人狼は 1 人を襲います。朝になると、夜に起きたことが発表されます。")), ("day", ("☀️ 昼の議論", "・全員で話し合って、人狼だと思う人を探します（ネット民は発言できません）。\n・占い師などは、結果を言うかどうか作戦を考えましょう。\n・議長は「スキップ」で議論を終えたり、1 回だけ「強制投票」ができます。\n・時間が来ると投票に移ります。")), ("vote", ("🗳️ 投票フェーズ", "・生きている人は、追放したい人を 1 人選びます。時間は 40 秒です。\n・いちばん票が多かった人が追放されます。投票がなければ追放はありません。\n・ハゲは追放されると勝ち。よく考えて投票しましょう。"))];

pub fn __global__roles() -> &'static std::sync::Mutex<HashMap<String, (String, String)>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, (String, String)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __global_ROLE_IDS() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn register_roles(help_roles: Vec<Value>) {
    for row in help_roles {
        {
            let __k = __str_of(
                &((row)
                    .get((0) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone()),
            );
            let __v = {
                let __t = ((
                    (row)
                        .get((1) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                    (row)
                        .get((2) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                ));
                (__str_of(&(__t.0)), __str_of(&(__t.1)))
            };
            __global__roles().lock().unwrap().insert(__k, __v);
        }
        if __truthy(
            &({
                let __v = (__len(&row) > 4).clone();
                if __v {
                    (row)
                        .get((4) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            {
                let __k = __str_of(
                    &((row)
                        .get((0) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone()),
                );
                let __v = __str_of(
                    &((row)
                        .get((4) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone()),
                );
                __global_ROLE_IDS().lock().unwrap().insert(__k, __v);
            }
        }
    }
}

pub fn role_id(role: String, use_slug: Option<bool>) -> String {
    if (if use_slug.is_none() {
        ROLE_URL_USE_SLUG
    } else {
        use_slug.unwrap()
    })
    .as_ref()
    .is_some_and(|__x| *__x)
    {
        if (__global_ROLE_IDS()
            .lock()
            .unwrap()
            .clone()
            .get(&role)
            .cloned())
        .as_ref()
        .is_some_and(|__x| !__x.is_empty())
        {
            return __global_ROLE_IDS()
                .lock()
                .unwrap()
                .clone()
                .get(&role)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", role)))
                .clone();
        }
    }
    quote(role)
}

pub fn role_url(role: Option<String>) -> String {
    if (role).as_ref().is_some_and(|__x| !__x.is_empty()) {
        format!(
            "{}/{}",
            ROLE_GUIDE_BASE_URL,
            role_id(role.clone().unwrap(), { None })
        )
    } else {
        ROLE_GUIDE_BASE_URL.to_string()
    }
}

pub fn team_of(role: String) -> String {
    (__global__roles()
        .lock()
        .unwrap()
        .clone()
        .get(&role)
        .cloned()
        .unwrap_or(("不明".to_string(), "".to_string())))
    .0
}

pub fn win_condition(role: String) -> String {
    if WIN_OVERRIDES.iter().any(|(__k, _)| *__k == role.as_str()) {
        return WIN_OVERRIDES
            .iter()
            .find(|(__k, _)| *__k == role)
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", role)))
            .to_string();
    }
    if __data_WOLF_SIDE().contains(&role) {
        return "人狼の数が村人と同じ以上になれば、人狼陣営の勝ちです。".to_string();
    }
    if team_of(role).as_str() == "第三者陣営" {
        return "人狼が全滅すれば勝ち（勝敗の判定では村人側として数えられます）。".to_string();
    }
    "人狼を全員追放・退治すれば、村人陣営の勝ちです。".to_string()
}

pub fn night_todo(role: String) -> String {
    NIGHT_TODO
        .iter()
        .find(|(__k, _)| *__k == role.as_str())
        .map(|(_, __v)| *__v)
        .unwrap_or(PASSIVE_TODO)
        .to_string()
}

pub fn guide_fields(role: String) -> Vec<(String, String)> {
    let (mut team, mut desc) = __global__roles()
        .lock()
        .unwrap()
        .clone()
        .get(&role)
        .cloned()
        .unwrap_or((
            "不明".to_string(),
            "この役職の説明はまだありません。下のリンクを見てください。".to_string(),
        ));
    vec![
        ("陣営".to_string(), team),
        ("能力".to_string(), desc),
        ("勝利条件".to_string(), win_condition(role)),
        ("今夜やること".to_string(), night_todo(role)),
        ("くわしく".to_string(), role_url(Some(role))),
    ]
}

pub fn guide_text(role: String) -> String {
    (guide_fields(role)
        .iter()
        .cloned()
        .filter_map(|__comp_item| {
            let (name, value) = __comp_item.clone();
            Some(format!(
                "🔰 {}: {}",
                name,
                __xlate_slice_str(&value, None, Some(3900 as i64), None)
            ))
        }))
    .collect::<Vec<_>>()
    .join("\n")
}

pub fn phase_text(phase: String, role: Option<String>) -> (String, String) {
    let (mut title, mut body) = PHASES
        .iter()
        .find(|(__k, _)| *__k == phase.as_str())
        .map(|(_, __v)| *__v)
        .unwrap_or((
            ("❓ このフェーズ").to_string(),
            "画面の案内に従ってください。".to_string(),
        ));
    let mut lines = vec![body];
    if (role).as_ref().is_some_and(|__x| !__x.is_empty()) {
        let mut heading = if phase.as_str() == "night" {
            format!("あなた（{}）の今夜やること", role.clone().unwrap())
        } else {
            format!("あなたの役職: {}", role.clone().unwrap())
        };
        lines.push(format!("**{}**", heading));
        lines.push(if phase.as_str() == "night" {
            night_todo(role.clone().unwrap())
        } else {
            win_condition(role.clone().unwrap())
        });
    }
    lines.push(format!("役職ガイド: {}", role_url(role)));
    (title, lines.join("\n"))
}

// UNIMPLEMENTED: class PhaseHelpButton: inheritance from discord.ui.Button is not supported in v1 (core/game/jinrou/jinrou_guide.py:140:0)

fn main() {}
