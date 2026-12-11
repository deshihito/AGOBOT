//! レベルアップカードの描画と通知。元 cogs/general.py から分割。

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
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/exp/levelup.py:5:0)

pub use crate::core::general::exp::exp::level_from_exp;
// UNIMPLEMENTED: project import `exp` has unresolved symbol(s): _REPO_ROOT (core/general/exp/levelup.py:6:0)

pub const LEVELUP_SECTION: &str = "levelup_notify";

// UNIMPLEMENTED: function `get_levelup_settings` has unannotated parameter(s): store (core/general/exp/levelup.py:11:0)

pub const _LEVELUP_SS: i64 = 2;

pub const _LEVELUP_LATIN_FONTS: (&str, &str, &str, &str) = (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "C:/Windows/Fonts/arialbd.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
);

pub fn _levelup_pick_font() -> (Option<String>, bool) {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/general/exp/levelup.py:100:4)
    if _LEVELUP_FONT_PICK.is_some() {
        return _LEVELUP_FONT_PICK;
    }
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/exp/levelup.py:103:4)
    let mut pick: (Option<String>, bool) = ((), false);
    for (cjk, paths) in ((true, _LEVELUP_CJK_FONTS), (false, _LEVELUP_LATIN_FONTS)) {
        for path in paths {
            if !(path) || !(std::path::Path::new(&path).exists()) {
                continue;
            }
            // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/general/exp/levelup.py:110:12)
            pick = (path, cjk);
            break;
        }
        if (pick).0 {
            break;
        }
    }
    let mut _LEVELUP_FONT_PICK = pick;
    pick
}

pub fn _levelup_pick_display_font() -> Option<String> {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/general/exp/levelup.py:129:4)
    if _LEVELUP_DISPLAY_PICK != false {
        return Some(_LEVELUP_DISPLAY_PICK);
    }
    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/exp/levelup.py:132:4)
    let mut chosen: Option<String> = ();
    for path in _LEVELUP_DISPLAY_FONTS {
        if !(path) || !(std::path::Path::new(&path).exists()) {
            continue;
        }
        // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/general/exp/levelup.py:138:8)
        chosen = path;
        break;
    }
    if chosen.is_none() {
        chosen = (_levelup_pick_font()).0;
    }
    let mut _LEVELUP_DISPLAY_PICK = chosen;
    chosen
}

// UNIMPLEMENTED: return type of `_levelup_font` cannot be determined uniquely from its return statements (core/general/exp/levelup.py:151:0)

// UNIMPLEMENTED: return type of `_levelup_display_font` cannot be determined uniquely from its return statements (core/general/exp/levelup.py:166:0)

// UNIMPLEMENTED: function `_levelup_draw_tracked` has unannotated parameter(s): d, xy, text, font, fill (core/general/exp/levelup.py:178:0)

pub fn _levelup_safe_name(name: String, can_cjk: bool) -> String {
    let mut out = vec![];
    for ch in format!("{}", {
        let __v = (name).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    })
    .chars()
    .map(|__c| __c.to_string())
    {
        let mut o = __xlate_ord(&ch);
        if o >= 126976
            || {
                let __cmp_0 = o;
                (8592 <= __cmp_0) && (__cmp_0 <= 11263)
            }
            || (8205, 65039, 65038).contains(&o)
            || o < 32
        {
            continue;
        }
        if !(can_cjk) && o > 126 {
            continue;
        }
        out.push(ch);
    }
    out.join("").trim().to_string()
}

pub fn levelup_xp_info(chat_exp: i64, vc_exp: i64) -> (f64, i64, i64) {
    let (_, mut ccur, mut cneed) = level_from_exp(
        ({
            let __v = (chat_exp).clone();
            if (__v != 0) {
                __v
            } else {
                0
            }
        } as i64),
        CHAT_EXP_BASE,
        CHAT_EXP_RATIO,
    );
    let (_, mut vcur, mut vneed) = level_from_exp(
        ({
            let __v = (vc_exp).clone();
            if (__v != 0) {
                __v
            } else {
                0
            }
        } as i64),
        VC_EXP_BASE,
        VC_EXP_RATIO,
    );
    let mut frac = 0.0;
    if cneed > 0 {
        frac += __truediv((ccur as f64), (cneed as f64));
    }
    if vneed > 0 {
        frac += __truediv((vcur as f64), (vneed as f64));
    }
    (
        (1.0).min(__truediv(frac, 2.0)),
        std::cmp::max(0, cneed - ccur),
        std::cmp::max(0, vneed - vcur),
    )
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/exp/levelup.py:229:0)

pub struct LevelUpMixin {}
impl LevelUpMixin {
    // UNIMPLEMENTED: function `_levelup_user` has unannotated parameter(s): guild (core/general/exp/levelup.py:496:4)
    // UNIMPLEMENTED: function `_levelup_can_post` has unannotated parameter(s): channel, me (core/general/exp/levelup.py:512:4)
    pub async fn _fetch_bot_avatar(&self) -> Option<Vec<u8>> {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/general/exp/levelup.py:523:8)
        unreachable!();
    }
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/exp/levelup.py:533:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/exp/levelup.py:573:4)
    // UNIMPLEMENTED: function `_notify_level_rewards` has unannotated parameter(s): guild, member (core/general/exp/levelup.py:631:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut LEVELUP_CARD_W, mut LEVELUP_CARD_H) = (1000, 360);
        let mut _LEVELUP_CJK_FONTS = (
            {
                let __v = (std::env::var(&"LEVELUP_FONT_PATH").ok()).clone();
                if __v.is_some() {
                    __v
                } else {
                    ""
                }
            },
            format!(
                "{}",
                __truediv(
                    (__truediv(
                        (__truediv((_REPO_ROOT as f64), ("assets" as f64)) as f64),
                        ("fonts" as f64)
                    ) as f64),
                    ("MPLUSRounded1c-Regular.ttf" as f64)
                )
            ),
            format!("{}", __truediv((_REPO_ROOT as f64), ("font.ttf" as f64))),
            "C:/Windows/Fonts/meiryob.ttc",
            "C:/Windows/Fonts/YuGothB.ttc",
            "C:/Windows/Fonts/msgothic.ttc",
            "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Bold.otf",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/ipaexfont-gothic/ipaexg.ttf",
            "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
            "/usr/share/fonts/truetype/takao-gothic/TakaoPGothic.ttf",
        );
        let mut _LEVELUP_DISPLAY_FONTS = (
            {
                let __v = (std::env::var(&"LEVELUP_DISPLAY_FONT_PATH").ok()).clone();
                if __v.is_some() {
                    __v
                } else {
                    ""
                }
            },
            format!(
                "{}",
                __truediv(
                    (__truediv(
                        (__truediv((_REPO_ROOT as f64), ("assets" as f64)) as f64),
                        ("fonts" as f64)
                    ) as f64),
                    ("DelaGothicOne-Regular.ttf" as f64)
                )
            ),
            "/usr/share/fonts/truetype/bahnschrift/bahnschrift.ttf",
            "/usr/share/fonts/truetype/oswald/Oswald-Medium.ttf",
            "/usr/share/fonts/truetype/oswald/Oswald-SemiBold.ttf",
            "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-SemiBold.ttf",
            "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-Bold.ttf",
            "C:/Windows/Fonts/bahnschrift.ttf",
            "C:/Windows/Fonts/BAHNSCHRIFT.TTF",
            "/usr/share/fonts/truetype/anton/Anton-Regular.ttf",
            "/usr/share/fonts/truetype/bebasneue/BebasNeue-Regular.ttf",
            "/usr/share/fonts/truetype/archivo-black/ArchivoBlack-Regular.ttf",
            "/usr/share/fonts/truetype/barlow-condensed/BarlowCondensed-Bold.ttf",
            "/usr/share/fonts/truetype/oswald/Oswald-Bold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansDisplay-Black.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansDisplay-CondensedBlack.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            "/System/Library/Fonts/Supplemental/Impact.ttf",
            "/System/Library/Fonts/Supplemental/Arial Black.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "C:/Windows/Fonts/impact.ttf",
            "C:/Windows/Fonts/ariblk.ttf",
            "C:/Windows/Fonts/arialbd.ttf",
        );
        let mut _LEVELUP_FONT_PICK: Option<(Option<String>, bool)> = ();
        // UNIMPLEMENTED: annotated assignment `_LEVELUP_DISPLAY_PICK` has an unsupported type annotation (core/general/exp/levelup.py:95:0)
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
