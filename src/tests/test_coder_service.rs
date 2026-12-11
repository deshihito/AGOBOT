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

// import asyncio (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_coder_service.py:2:0)

// project import `core.general.ai` resolved via crate::

pub fn test_coder_runs_harness_in_plan_mode_and_returns_reply() {
    // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_coder_service.py:8:4)
    if !(result
        == crate::core::general::ai::coder_service::CoderReply::new(
            "調査結果の回答",
            "ago-code",
            "main",
        ))
    {
        __xlate_raise("AssertionError", String::new());
    }
    let mut task = run.await_args.args[0 as usize];
    if !(task.contains(&"コードを見て")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(task.contains(&"AGO Coder")) {
        __xlate_raise("AssertionError", String::new());
    }
    if !(run.await_args.args[1 as usize] == "main") {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_coder_profile_comes_from_env() {
    // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_coder_service.py:24:4)
    if !(result.model == "reviewer") {
        __xlate_raise("AssertionError", String::new());
    }
    if !(run.await_args.args[1 as usize] == "reviewer") {
        __xlate_raise("AssertionError", String::new());
    }
}

pub fn test_coder_propagates_harness_failure_as_runtime_error() {
    // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_coder_service.py:35:4)
}

pub fn test_coder_rejects_empty_prompt() {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                __xlate_block_on(crate::core::general::ai::coder_service::reply(
                    "  ".to_string(),
                    123,
                ));
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                    let __else_res_3 =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                            __xlate_raise(
                                "AssertionError",
                                format!("{}", "empty prompt was accepted"),
                            );
                            None
                        }));
                    match __else_res_3 {
                        Ok(__er) => {
                            __try_ret_1 = __er;
                        }
                        Err(__ep) => {
                            __try_pend_2 = Some(__ep);
                        }
                    }
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "ValueError") {
                        let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> { None },
                        ));
                        match __h_res_4 {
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
            return;
        }
    }
}

// UNIMPLEMENTED: function `test_extract_result_prefers_plan_artifact` has unannotated parameter(s): tmp_path (tests/test_coder_service.py:56:0)

pub fn test_extract_result_falls_back_to_stdout() {
    let mut stdout = "=== RESULT ===\nstatus: max_steps  steps: 40  seconds: 9.9\ntokens: {}\nartifacts: /nonexistent/run\n\n途中までのまとめ";
    let (mut status, mut text) =
        crate::core::general::ai::coder_service::_extract_result(stdout.to_string());
    if !(status.as_str() == "max_steps") {
        __xlate_raise("AssertionError", String::new());
    }
    if !(text.as_str() == "途中までのまとめ") {
        __xlate_raise("AssertionError", String::new());
    }
}

// UNIMPLEMENTED: function `test_extract_result_reads_walkthrough_result_section` has unannotated parameter(s): tmp_path (tests/test_coder_service.py:85:0)

fn main() {}
