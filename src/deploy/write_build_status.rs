//! AGOBOT Web のビルド状態を JSON に書き出す（deploy-web.sh から呼ばれる）。
//!
//! 実行中の Web サーバー（旧リリース）がこのファイルを読み、ビルド中の PR 番号を
//! 全ページ共通バナーと /status に表示する。書き込みは一時ファイル + rename で
//! 原子的に行い、読み手が書きかけの JSON を掴まないようにする。
//!
//! 使い方:
//!   write_build_status.py --path /srv/supabase-data/agobot-web/build-status.json       --repo ~/BOT --state building [--head <sha>] [--base <sha>]
//!
//! --base..--head のコミット件名・本文から PR 番号を集める。GitHub のマージ
//! コミットは件名が "Merge pull request #123 from ..." で PR タイトルが本文に
//! 入るため、タイトルは本文の先頭行を優先する。スカッシュマージ "(#123)" 形式
//! では件名自体がタイトルになる。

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

// UNIMPLEMENTED: import `argparse` has no Rust mapping (deploy/write_build_status.py:19:0)

// import json (mapped)

// import os (mapped)

// import re (mapped)

// import subprocess (mapped)

// import sys (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (deploy/write_build_status.py:31:0)

// UNIMPLEMENTED: function collect_prs: return type annotation has no Rust equivalent in v1 (deploy/write_build_status.py:43:0)

pub fn __py_main() -> i64 {
    let mut parser = argparse.ArgumentParser();
    parser.add_argument("--path");
    parser.add_argument("--repo");
    parser.add_argument("--state");
    parser.add_argument("--head");
    parser.add_argument("--base");
    let mut args = parser.parse_args();
    let mut head = args.head;
    if !(head) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<i64> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                    head = _git(args.repo, "rev-parse", "HEAD").trim().to_string();
                    None
                }));
            match __try_res_0 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_1 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<i64> {
                                    head = "";
                                    None
                                },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_2 = Some(__payload);
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return __v;
            }
        }
    }
    let mut base = args.base;
    if base && base == head {
        base = "";
    }
    let mut now = datetime.now(timezone.utc).isoformat();
    let mut started_at = now;
    // UNIMPLEMENTED: annotated assignment `existing` has an unsupported type annotation (deploy/write_build_status.py:106:4)
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (existing, fh) escape into enclosing scope (deploy/write_build_status.py:107:4)
    let mut prs = if head {
        collect_prs(args.repo, head, base)
    } else {
        vec![]
    };
    if !(prs) && existing.get("prs").is_array() && existing.get("commit") == head {
        prs = existing["prs"];
    }
    let mut payload = serde_json::json!({ "state": args.state, "commit": head, "prs": prs, "started_at": started_at, "finished_at": if args.state == "building" { () } else { now }, "updated_at": now });
    std::fs::create_dir_all(
        &std::path::Path::new(&args.path)
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .unwrap();
    let mut tmp = format!("{}.tmp{}", args.path, os.getpid());
    let mut fh = std::fs::File::create(&tmp).unwrap();
    json.dump(payload, fh);
    {
        use std::io::Write;
        write!(fh, "{}", "\n").unwrap();
    };
    os.replace(tmp, args.path);
    0
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut PR_RE = re.compile("#(\\d+)");
        let mut MERGE_SUBJECT_RE = re.compile("^Merge pull request #\\d+ from \\S+\\s*$");
        std::process::exit(__py_main() as i32);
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
