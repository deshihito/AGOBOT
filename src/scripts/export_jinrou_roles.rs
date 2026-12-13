//! core/game/jinrou/common.py の HELP_ROLES から、サイトの役職図鑑用データ web/lib/games/jinrou-roles.ts を作る。
//!
//! 使い方: python scripts/export_jinrou_roles.py        # 書き出す
//!         python scripts/export_jinrou_roles.py --check # 差分があれば終了コード 1
//!
//! 役職 ID は、core/game/jinrou/jinrou_guide.py の ROLE_URL_USE_SLUG が True で役職データに英語の `id` があればそれを、
//! それ以外は日本語の役職名を使う。
//! 役職一覧は ast で読み、勝ち方の文は core/game/jinrou/jinrou_guide.py の win_condition() を使う
//! （Bot の「？」ボタンと同じ文になる）。discord.py が要るので venv で実行する。

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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
fn __xlate_slice_value(
    __v: &serde_json::Value,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> serde_json::Value {
    match __v {
        serde_json::Value::Array(__a) => serde_json::Value::Array(
            __xlate_slice_indices(__a.len() as i64, __lo, __hi, __step)
                .into_iter()
                .map(|__i| __a[__i].clone())
                .collect(),
        ),
        serde_json::Value::String(__s) => {
            serde_json::Value::String(__xlate_slice_str(__s, __lo, __hi, __step))
        }
        _ => __xlate_raise(
            "TypeError",
            "value is not subscriptable with a slice".to_string(),
        ),
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `ast` has no Rust mapping (scripts/export_jinrou_roles.py:13:0)

// import json (mapped)

// import shutil (mapped)

// import sys (mapped)

// import pathlib (mapped)

// project import `core.game.jinrou` resolved via crate::

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
    })
}

pub fn __data_COG() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __data_ROOT()
            .join("core")
            .join("game")
            .join("jinrou")
            .join("common.py")
    })
}

pub fn __data_ASSETS() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __data_ROOT().join("Assets"))
}

pub fn __data_OUT_TS() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __data_ROOT()
            .join("web")
            .join("lib")
            .join("games")
            .join("jinrou-roles.ts")
    })
}

pub fn __data_IMG_DIR() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __data_ROOT()
            .join("web")
            .join("public")
            .join("img")
            .join("jinrou")
    })
}

pub const TEAMS: &[(&str, &str)] = &[
    ("村人陣営", "village"),
    ("人狼陣営", "wolf"),
    ("第三者陣営", "third"),
];

pub fn load_help_roles(path: &PathBuf) -> Vec<Value> {
    let mut tree = ast.parse(std::fs::read_to_string(path).unwrap());
    for node in tree.body {
        let mut target = ();
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
            && ((node.targets).len() as i64) == 1
        {
            target = node.targets[0 as usize];
        } else if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            target = node.target;
        }
        if ({
            let _ = &target;
            false
        }) && target.id == "HELP_ROLES"
        {
            return ast.literal_eval(node.value);
        }
    }
    __xlate_raise("RuntimeError", format!("{}", "HELP_ROLES が見つかりません"));
}

pub fn load_use_slug(path: &PathBuf) -> bool {
    for node in ast.parse(std::fs::read_to_string(path).unwrap()).body {
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
            && node.targets.into_iter().any(|t| {
                todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                    && (*t).id == "ROLE_URL_USE_SLUG"
            })
        {
            return ast.literal_eval(node.value);
        }
    }
    true
}

pub fn normalize(entry: &Value, use_slug: bool) -> Value {
    if (entry.is_object()) {
        let (mut name, mut faction) = (
            (entry)
                .get("name")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                .clone(),
            {
                let __v = (__get(&entry, "faction")).clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    __get(&entry, "team")
                }
            },
        );
        let mut desc = {
            let __v = (__get(&entry, "desc")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                {
                    let __v = (__get(&entry, "description")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("").to_string())
                    }
                }
            }
        };
        let (mut img, mut rid) = (
            {
                let __v = (__get(&entry, "image")).clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    __get(&entry, "img")
                }
            },
            __get(&entry, "id"),
        );
    } else {
        let (mut name, mut faction, mut desc, mut img) =
            __xlate_slice_value(&entry, None, Some(4 as i64), None);
        let mut rid = if __len(&entry) > 4 {
            Some(
                (entry)
                    .get((4) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone(),
            )
        } else {
            {
                let _ = (());
                None
            }
        };
    }
    let mut team = TEAMS
        .iter()
        .find(|(__k, _)| *__k == faction)
        .map(|(_, __v)| *__v)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", faction)));
    serde_json::Value::Object(
        vec![
            (
                ("id").to_string(),
                serde_json::to_value(&(if use_slug { rid } else { () } || name)).unwrap(),
            ),
            (("name").to_string(), serde_json::to_value(&(name)).unwrap()),
            (("team").to_string(), serde_json::to_value(&(team)).unwrap()),
            (
                ("teamLabel").to_string(),
                serde_json::to_value(&(faction)).unwrap(),
            ),
            (
                ("ability").to_string(),
                serde_json::to_value(&(desc)).unwrap(),
            ),
            (
                ("win").to_string(),
                serde_json::to_value(
                    &(crate::core::game::jinrou::jinrou_guide::win_condition(name)),
                )
                .unwrap(),
            ),
            (("asset").to_string(), serde_json::to_value(&(img)).unwrap()),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn build_roles(path: &PathBuf) -> Vec<Value> {
    let mut help_roles = load_help_roles(path);
    crate::core::game::jinrou::jinrou_guide::register_roles(help_roles);
    let mut roles = vec![];
    for e in help_roles {
        let mut r = normalize(&(e), USE_SLUG);
        let mut src = if __truthy(
            &((r)
                .get("asset")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "asset")))
                .clone()),
        ) {
            Some(__data_ASSETS().join({
                let __k = ("asset").to_string();
                (r).as_object_mut()
                    .unwrap()
                    .shift_remove(&__k)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", __k)))
            }))
        } else {
            {
                let _ = (());
                None
            }
        };
        r["image"] = serde_json::to_value(
            &(if (src).as_ref().is_some_and(|__x| true) && src.clone().unwrap().exists() {
                Some(format!(
                    "/img/jinrou/{}.png",
                    src.clone()
                        .unwrap()
                        .file_stem()
                        .map(|__s| __s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                        .to_lowercase()
                ))
            } else {
                {
                    let _ = (());
                    None
                }
            }),
        )
        .unwrap();
        r["_src"] = serde_json::to_value(&(src)).unwrap();
        roles.push(r.clone());
    }
    roles
}

pub fn render_ts(roles: Vec<Value>) -> String {
    let mut data = roles
        .iter()
        .map(|r| {
            serde_json::Value::Object(
                (*r).as_object()
                    .unwrap()
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<(String, serde_json::Value)>>()
                    .iter()
                    .filter_map(|__comp_item| {
                        let (k, v) = __comp_item.clone();
                        if !(k.starts_with(&"_")) {
                            Some((k, (v).clone()))
                        } else {
                            None
                        }
                    })
                    .collect::<serde_json::Map<_, _>>(),
            )
        })
        .collect::<Vec<_>>();
    let mut body = serde_json::to_string(&data).unwrap();
    format!("// このファイルは scripts/export_jinrou_roles.py が core/game/jinrou/common.py から自動生成しています。手で編集しないでください。\nexport type JinrouTeam = \"village\" | \"wolf\" | \"third\";\n\nexport type JinrouRole = {{\n  id: string;\n  name: string;\n  team: JinrouTeam;\n  teamLabel: string;\n  ability: string;\n  win: string;\n  image: string | null;\n}};\n\nexport const JINROU_ROLES: JinrouRole[] = {};\n", body)
}

pub fn __py_main(argv: Vec<String>) -> i64 {
    let mut roles = todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature");
    let mut ts = render_ts(roles);
    if argv.contains(&("--check".to_string())) {
        let mut current = if __data_OUT_TS().exists() {
            std::fs::read_to_string(&__data_OUT_TS()).unwrap()
        } else {
            "".to_string()
        };
        if current != ts {
            println!("{}", "web/lib/games/jinrou-roles.ts が古いです。scripts/export_jinrou_roles.py を実行してください。");
            return 1;
        }
        return 0;
    }
    {
        let __r = if true {
            std::fs::create_dir_all(&__data_IMG_DIR())
        } else {
            std::fs::create_dir(&__data_IMG_DIR())
        };
        match __r {
            Ok(()) => (),
            Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        }
    };
    for r in roles {
        if __truthy(
            &((r)
                .get("image")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "image")))
                .clone()),
        ) {
            {
                std::fs::copy(
                    &(r).get("_src")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "_src")))
                        .clone(),
                    &__data_IMG_DIR().join(
                        &std::path::PathBuf::from(
                            (r).get("image")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", "image"))
                                })
                                .clone(),
                        )
                        .file_name()
                        .map(|__s| __s.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    ),
                )
                .unwrap_or_else(|__e| __xlate_raise("OSError", __e.to_string()));
                (__data_IMG_DIR().join(
                    &std::path::PathBuf::from(
                        (r).get("image")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "image")))
                            .clone(),
                    )
                    .file_name()
                    .map(|__s| __s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                ))
                .to_string()
            };
        }
    }
    {
        let __s = &ts;
        std::fs::write(&__data_OUT_TS(), __s).unwrap();
        __s.chars().count() as i64
    };
    let mut missing = roles
        .iter()
        .filter(|r| {
            !(__truthy(
                &((**r)
                    .get("image")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "image")))
                    .clone()),
            ))
        })
        .map(|r| {
            (*r).get("name")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                .clone()
        })
        .collect::<Vec<_>>();
    println!(
        "{} 役職を書き出しました。絵がない役職: {}",
        ((roles).len() as i64),
        __str_of(&{
            let __v = (missing).clone();
            if !(__v).is_empty() {
                serde_json::to_value(&(__v)).unwrap()
            } else {
                serde_json::Value::String(("なし").to_string())
            }
        })
    );
    0
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let _ = 0;
            let _ = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .to_string_lossy()
                .into_owned();
        };
        let mut USE_SLUG = todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature");
        std::process::exit(__py_main(__xlate_slice_vec(
            &std::env::args().collect::<Vec<String>>(),
            Some(1 as i64),
            None,
            None,
        )) as i32);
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
