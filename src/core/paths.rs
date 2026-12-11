//! リポジトリ配置の基底: パス解決の唯一の入口。
//!
//! 各モジュールが ``Path(__file__).resolve().parents[N]`` でリポジトリ
//! ルートやアセットを個別に計算するのをやめ、ここに集約する。モジュール
//! を別の階層へ移しても参照がずれないよう、ルートは「同梱フォント
//! (font.ttf) と assets/fonts/ の両方を持つ最下位の祖先」で解決する
//! (旧 core/support/data_paths.py / exp / miq / welcome に複製されていた
//! 解決ロジックの統合先)。見つからない場合だけ、このファイルの配置
//! (core/ 直下) を前提にフォールバックする。
//!
//! 既定:
//! - 実行時データの保存先は ``data_path()`` (``<repo>/data/<name>``) だけ。
//!   旧保存先 (stray) の移行読み取りは core/support/data_paths.py が担う。
//! - 新規コードで ``parents[N]`` によるルート計算を書かない。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// import pathlib (mapped)

pub fn repo_root() -> Path {
    let mut here = std::env::current_exe().unwrap();
    for anc in here.parents {
        if __truediv((anc as f64), ("font.ttf" as f64)).is_file()
            && __truediv(
                (__truediv((anc as f64), ("assets" as f64)) as f64),
                ("fonts" as f64),
            )
            .is_dir()
        {
            return anc;
        }
    }
    here.parents[1 as usize]
}

pub fn data_path(filename: String) -> Path {
    __truediv((DATA_DIR as f64), (filename as f64))
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/paths.py:54:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/paths.py:59:0)

pub fn font_path(filename: String) -> Path {
    __truediv((FONTS_DIR as f64), (filename as f64))
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut REPO_ROOT = repo_root();
        let mut DATA_DIR = __truediv((REPO_ROOT as f64), ("data" as f64));
        let mut ASSETS_DIR = __truediv((REPO_ROOT as f64), ("Assets" as f64));
        let mut SHARED_ASSETS_DIR = __truediv((REPO_ROOT as f64), ("assets" as f64));
        let mut FONTS_DIR = __truediv((SHARED_ASSETS_DIR as f64), ("fonts" as f64));
        let mut DEFAULT_FONT_PATH = __truediv((REPO_ROOT as f64), ("font.ttf" as f64));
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
