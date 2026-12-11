//! Guild-scoped localization settings and small translation helpers.

use std::collections::HashMap;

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

// import json (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Mapping) and is not erased (core/support/localization/localization.py:4:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::guild_settings::get_store;

pub const LANGUAGE_SECTION: &str = "localization";

pub const DEFAULT_LOCALE: &str = "ja";

pub const SUPPORTED_LOCALES: (&str, &str, &str, &str, &str, &str, &str, &str) =
    ("en", "ja", "zh", "ko", "id", "th", "ar", "hi");

pub const LOCALE_LABELS: &[(&str, &str)] = &[
    ("en", "English"),
    ("ja", "日本語"),
    ("zh", "简体中文"),
    ("ko", "한국어"),
    ("id", "Bahasa Indonesia"),
    ("th", "ภาษาไทย"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
];

pub const LOCALE_FLAGS: &[(&str, &str)] = &[
    ("en", "🇺🇸"),
    ("ja", "🇯🇵"),
    ("zh", "🇨🇳"),
    ("ko", "🇰🇷"),
    ("id", "🇮🇩"),
    ("th", "🇹🇭"),
    ("ar", "🇸🇦"),
    ("hi", "🇮🇳"),
];

pub const _TRANSLATIONS: &[(&str, &[(&str, &str)])] = &[("language_settings_title", &[("en", "Language settings"), ("ja", "言語設定"), ("zh", "语言设置"), ("ko", "언어 설정"), ("id", "Pengaturan bahasa"), ("th", "การตั้งค่าภาษา"), ("ar", "إعدادات اللغة"), ("hi", "भाषा सेटिंग्स")]), ("language_settings_description", &[("en", "Choose the language used by AGOBOT in this server. The setting is shared by all members."), ("ja", "このサーバーで AGOBOT が使用する言語を選択します。設定はサーバー全体で共有されます。"), ("zh", "选择 AGOBOT 在此服务器中使用的语言。设置对所有成员生效。"), ("ko", "이 서버에서 AGOBOT이 사용할 언어를 선택하세요. 모든 멤버에게 적용됩니다."), ("id", "Pilih bahasa yang digunakan AGOBOT di server ini. Pengaturan berlaku untuk semua anggota."), ("th", "เลือกภาษาที่ AGOBOT จะใช้ในเซิร์ฟเวอร์นี้ การตั้งค่านี้มีผลกับสมาชิกทุกคน"), ("ar", "اختر اللغة التي سيستخدمها AGOBOT في هذا الخادم. ينطبق الإعداد على جميع الأعضاء."), ("hi", "इस सर्वर में AGOBOT द्वारा उपयोग की जाने वाली भाषा चुनें। यह सेटिंग सभी सदस्यों पर लागू होगी।")]), ("language_saved", &[("en", "Language changed to {language}."), ("ja", "言語を {language} に変更しました。"), ("zh", "语言已更改为 {language}。"), ("ko", "언어를 {language}(으)로 변경했습니다."), ("id", "Bahasa diubah menjadi {language}."), ("th", "เปลี่ยนภาษาเป็น {language} แล้ว"), ("ar", "تم تغيير اللغة إلى {language}."), ("hi", "भाषा {language} में बदल दी गई है।")]), ("welcome_language", &[("en", "Select a language for this server by reacting below. You can change it later from `/support` → Language settings."), ("ja", "下の国旗にリアクションして、このサーバーの言語を選択してください。後から `/support` → 言語設定で変更できます。"), ("zh", "点击下方国旗为服务器选择语言。之后可以通过 `/support` → 语言设置进行更改。"), ("ko", "아래 국기 리액션으로 서버 언어를 선택하세요. 나중에 `/support` → 언어 설정에서 변경할 수 있습니다."), ("id", "Pilih bahasa server dengan memberikan reaksi bendera di bawah. Anda dapat mengubahnya nanti melalui `/support` → Pengaturan bahasa."), ("th", "เลือกภาษาของเซิร์ฟเวอร์ด้วยการกดรีแอคชันธงด้านล่าง เปลี่ยนภายหลังได้ที่ `/support` → การตั้งค่าภาษา"), ("ar", "اختر لغة الخادم بالتفاعل مع العلم أدناه. يمكنك تغييرها لاحقًا من `/support` ← إعدادات اللغة."), ("hi", "नीचे झंडे पर प्रतिक्रिया देकर सर्वर की भाषा चुनें। बाद में `/support` → भाषा सेटिंग्स से बदल सकते हैं।")])];

pub fn __data__KEY_CATALOGS() -> &'static HashMap<String, HashMap<String, String>> {
    static DATA: std::sync::OnceLock<HashMap<String, HashMap<String, String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

// UNIMPLEMENTED: function `normalize_locale` has unannotated parameter(s): value (core/support/localization/localization.py:88:0)

// UNIMPLEMENTED: function `locale_settings` has unannotated parameter(s): store (core/support/localization/localization.py:92:0)

// UNIMPLEMENTED: function `guild_locale` has unannotated parameter(s): store (core/support/localization/localization.py:101:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/localization/localization.py:104:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/localization/localization.py:112:0)

pub fn translate_text(value: String, locale: String) -> String {
    if !(isinstance(value, str)) || normalize_locale(locale).as_str() != "en" || !(_ENGLISH_PAIRS) {
        return value;
    }
    let mut result = value;
    for (source, target) in _ENGLISH_PAIRS {
        if result.contains(&source) {
            result = result.replace(&source, &target);
        }
    }
    result
}

// UNIMPLEMENTED: function `guild_id_for_sender` has unannotated parameter(s): sender (core/support/localization/localization.py:136:0)

// UNIMPLEMENTED: function `_translate_embed` has unannotated parameter(s): embed (core/support/localization/localization.py:148:0)

// UNIMPLEMENTED: function `_translate_view` has unannotated parameter(s): view (core/support/localization/localization.py:163:0)

// UNIMPLEMENTED: function `localize_kwargs` has unannotated parameter(s): sender, kwargs (core/support/localization/localization.py:191:0)

// UNIMPLEMENTED: function `localize_object` has unannotated parameter(s): value (core/support/localization/localization.py:220:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FLAG_TO_LOCALE = LOCALE_FLAGS
            .items()
            .into_iter()
            .filter_map(|__comp_item| {
                let (locale, flag) = __comp_item.clone();
                Some((flag, locale))
            })
            .collect::<std::collections::HashMap<_, _>>();
        let mut _REPO_ROOT = crate::core::support::data_paths::repo_root();
        let mut _KEY_CATALOG_DIR = __truediv((_REPO_ROOT as f64), ("locales" as f64));
        for _locale in SUPPORTED_LOCALES.into_iter() {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_data) escape into enclosing scope (core/support/localization/localization.py:71:4)
            if _data.is_object() {
                __data__KEY_CATALOGS().insert(
                    _locale,
                    _data
                        .items()
                        .into_iter()
                        .filter_map(|__comp_item| {
                            let (k, v) = __comp_item.clone();
                            Some((format!("{}", k), format!("{}", v)))
                        })
                        .collect::<std::collections::HashMap<_, _>>(),
                );
            }
        }
        let mut _CATALOG_PATH = __truediv(
            (__truediv(
                (__truediv((_REPO_ROOT as f64), ("core" as f64)) as f64),
                ("locales" as f64),
            ) as f64),
            ("ja_to_en.json" as f64),
        );
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_ENGLISH_CATALOG) escape into enclosing scope (core/support/localization/localization.py:79:0)
        let mut _ENGLISH_PAIRS = {
            let mut __v = _ENGLISH_CATALOG
                .items()
                .into_iter()
                .filter_map(|__comp_item| {
                    let (source, target) = __comp_item.clone();
                    if source && target && source != target {
                        Some((source, target))
                    } else {
                        None
                    }
                })
                .clone();
            __v.sort();
            __v
        };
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
