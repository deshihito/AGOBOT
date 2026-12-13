//! Guild-scoped localization settings and small translation helpers.

use std::collections::HashMap;

use std::collections::HashSet;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

pub fn __data__KEY_CATALOG_DIR() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| _REPO_ROOT.join("locales"))
}

pub fn __global__KEY_CATALOGS(
) -> &'static std::sync::Mutex<HashMap<String, HashMap<String, String>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, HashMap<String, String>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __data__CATALOG_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        _REPO_ROOT
            .join("core")
            .join("locales")
            .join("ja_to_en.json")
    })
}

pub fn normalize_locale(mut value: &Value) -> String {
    value = __xlate_index(
        &__str_of(&{
            let __v = (value).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("").to_string())
            }
        })
        .to_lowercase()
        .replace(&"-", &"_")
        .split(&"_")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>(),
        0 as i64,
    );
    __str_of(
        &(if SUPPORTED_LOCALES.contains(&value) {
            (value).clone()
        } else {
            serde_json::Value::String((DEFAULT_LOCALE).to_string())
        }),
    )
}

// UNIMPLEMENTED: function `locale_settings` has unannotated parameter(s): store (core/support/localization/localization.py:92:0)

// UNIMPLEMENTED: function `guild_locale` has unannotated parameter(s): store (core/support/localization/localization.py:101:0)

pub fn text(key: String, mut locale: String, values: HashMap<String, Value>) -> String {
    locale = normalize_locale(&(serde_json::to_value(&(locale)).unwrap()));
    let mut result = __get(
        &__global__KEY_CATALOGS()
            .lock()
            .unwrap()
            .clone()
            .get(&locale)
            .cloned()
            .map(|__v| serde_json::to_value(&(__v)).unwrap())
            .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
        &key,
    );
    if result.is_none() {
        let mut translations = _TRANSLATIONS
            .iter()
            .find(|(__k, _)| *__k == key.as_str())
            .map(|(_, __v)| *__v)
            .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()));
        result = translations.get(locale, translations.get(DEFAULT_LOCALE, key));
    }
    todo!("UNIMPLEMENTED: keyword arguments are not supported")
}

pub fn tr(
    key: String,
    guild_id: Option<i64>,
    mut locale: Option<String>,
    values: HashMap<String, Value>,
) -> String {
    if locale.is_none() {
        locale = Some(if guild_id.is_some() {
            guild_locale(guild_id.unwrap(), ())
        } else {
            DEFAULT_LOCALE.to_string()
        });
    }
    locale = Some(normalize_locale(
        &(serde_json::to_value(&(locale.clone().unwrap())).unwrap()),
    ));
    let mut result = __truthy(
        &(__get(
            &__global__KEY_CATALOGS()
                .lock()
                .unwrap()
                .clone()
                .get(&locale.clone().unwrap())
                .cloned()
                .map(|__v| serde_json::to_value(&(__v)).unwrap())
                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
            &key,
        )),
    ) || __truthy(
        &(__get(
            &__global__KEY_CATALOGS()
                .lock()
                .unwrap()
                .clone()
                .get("en")
                .cloned()
                .map(|__v| serde_json::to_value(&(__v)).unwrap())
                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
            &key,
        )),
    ) || __truthy(
        &(__get(
            &__global__KEY_CATALOGS()
                .lock()
                .unwrap()
                .clone()
                .get(DEFAULT_LOCALE)
                .cloned()
                .map(|__v| serde_json::to_value(&(__v)).unwrap())
                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
            &key,
        )),
    ) || __truthy(
        &(__get(
            &__global__KEY_CATALOGS()
                .lock()
                .unwrap()
                .clone()
                .get("ja")
                .cloned()
                .map(|__v| serde_json::to_value(&(__v)).unwrap())
                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
            &key,
        )),
    ) || _TRANSLATIONS
        .iter()
        .find(|(__k, _)| *__k == key.as_str())
        .map(|(_, __v)| *__v)
        .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
        .get(locale.clone().unwrap())
        || _TRANSLATIONS
            .iter()
            .find(|(__k, _)| *__k == key.as_str())
            .map(|(_, __v)| *__v)
            .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
            .get(DEFAULT_LOCALE)
        || !(key).is_empty();
    todo!("UNIMPLEMENTED: keyword arguments are not supported")
}

pub fn translate_text(value: String, locale: String) -> String {
    if !({
        let _ = &value;
        true
    }) || normalize_locale(&(serde_json::to_value(&(locale)).unwrap())).as_str() != "en"
        || !(_ENGLISH_PAIRS)
    {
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

pub fn guild_id_for_sender(sender: &Value) -> Option<i64> {
    let mut guild = sender
        .get("guild")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if guild.is_some()
        && ({
            let _ = &{
                let _ = &guild;
                ()
            };
            false
        })
    {
        return guild.id;
    }
    let mut parent = sender
        .get("_parent")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if parent.is_some() {
        let mut value = {
            let _ = &parent;
            ()
        };
        if ({
            let _ = &value;
            false
        }) {
            return {
                let _ = (value);
                None
            };
        }
    }
    let mut value = sender
        .get("guild_id")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    {
        let _ = (if ({
            let _ = &value;
            false
        }) {
            {
                let _ = (value);
                None
            }
        } else {
            {
                let _ = (());
                None
            }
        });
        None
    }
}

pub fn _translate_embed(embed: &Value, locale: String) {
    for attribute in {
        let __t = (("title".to_string(), "description".to_string()));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        let mut value = getattr(embed, attribute, ());
        if ({
            let _ = &value;
            false
        }) {
            setattr(embed, attribute, translate_text(value, locale));
        }
    }
    let mut footer = embed
        .get("footer")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if footer.is_some()
        && ({
            let _ = &{
                let _ = &footer;
                ()
            };
            false
        })
    {
        embed.set_footer();
    }
    let mut author = embed
        .get("author")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if author.is_some()
        && ({
            let _ = &{
                let _ = &author;
                ()
            };
            false
        })
    {
        embed.set_author();
    }
    for (index, field) in embed
        .get("fields")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap())
        .into_iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        embed.set_field_at(index);
    }
}

pub fn _translate_view(view: &Value, locale: String) {
    let mut visited: HashSet<i64> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<HashSet<i64>>()
    };
    fn visit(item: &Value) {
        if item.is_none()
            || (item.is_string()
                || false
                || (item.is_boolean() || item.is_i64() || item.is_u64())
                || item.is_f64()
                || item.is_boolean())
            || visited.contains(&id(item))
        {
            return;
        }
        {
            visited.insert(id(item));
        };
        for attribute in {
            let __t = ((
                "label".to_string(),
                "placeholder".to_string(),
                "title".to_string(),
                "description".to_string(),
                "content".to_string(),
            ));
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            let mut value = getattr(item, attribute, ());
            if ({
                let _ = &value;
                false
            }) {
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_1: Option<()> = None;
                    let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_0 =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                            setattr(item, attribute, translate_text(value, locale));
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
                                if __xlate_exc_matches(&__exc, "AttributeError|TypeError") {
                                    let __h_res_3 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<()> { None }),
                                    );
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
                        return;
                    }
                }
            }
        }
        for option in {
            let __v = (item
                .get("options")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap()))
            .clone();
            if {
                let _ = (__v);
                false
            } {
                __v
            } else {
                ()
            }
        }
        .into_iter()
        {
            visit(option);
        }
        let mut accessory = item
            .get("accessory")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        if accessory.is_some() {
            visit({
                let _ = (accessory);
                &serde_json::Value::Null
            });
        }
        for attribute in {
            let __t = ((
                "children".to_string(),
                "items".to_string(),
                "components".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            let mut children = getattr(item, attribute, ());
            if {
                let _ = (children);
                false
            } {
                for child in children.into_iter() {
                    visit(child);
                }
            }
        }
    }
    visit(view);
}

pub fn localize_kwargs(sender: &Value, kwargs: &Value) -> Value {
    if __truthy(&(__get(&kwargs, "_agobot_skip_localization"))) {
        return (kwargs).clone();
    }
    let mut guild_id = guild_id_for_sender(sender);
    if guild_id.is_none() {
        return (kwargs).clone();
    }
    let mut locale: String = String::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<Value> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                locale = guild_locale(guild_id.unwrap(), ());
                None
            }));
        match __try_res_4 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_5 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                return Some((kwargs).clone());
                                None
                            },
                        ));
                        match __h_res_7 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_6 = Some(__payload);
                    }
                } else {
                    __try_pend_6 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_6 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_5 {
            return __v;
        }
    }
    if normalize_locale(&(serde_json::to_value(&(locale)).unwrap())).as_str() != "en" {
        return (kwargs).clone();
    }
    let mut result = serde_json::to_value(&(kwargs)).unwrap_or(serde_json::Value::Null);
    if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        // UNIMPLEMENTED: assignment target is unsupported (core/support/localization/localization.py:207:8)
    }
    let mut embeds = result.get("embeds");
    if embeds {
        for embed in embeds {
            _translate_embed(embed, locale);
        }
    }
    let mut embed = result.get("embed");
    if embed.is_some() {
        _translate_embed(embed, locale);
    }
    let mut view = result.get("view");
    if view.is_some() {
        _translate_view(view, locale);
    }
    result
}

pub fn localize_object(value: &Value, locale: String) -> Value {
    if normalize_locale(&(serde_json::to_value(&(locale)).unwrap())).as_str() == "en"
        && value.get("children").is_some()
    {
        _translate_view(value, locale);
    }
    (value).clone()
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FLAG_TO_LOCALE = LOCALE_FLAGS
            .to_vec()
            .into_iter()
            .filter_map(|__comp_item| {
                let (locale, flag) = __comp_item.clone();
                Some((flag, locale))
            })
            .collect::<std::collections::HashMap<_, _>>();
        let mut _REPO_ROOT = crate::core::support::data_paths::repo_root();
        for _locale in {
            let __t = (SUPPORTED_LOCALES);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
                __t.5.clone(),
                __t.6.clone(),
                __t.7.clone(),
            ]
            .into_iter()
        } {
            let mut _data: Value = serde_json::Value::Null;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<()> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        _data = serde_json::from_str::<serde_json::Value>(
                            &std::fs::read_to_string(
                                &__data__KEY_CATALOG_DIR().join(&format!("{}.json", _locale)),
                            )
                            .unwrap(),
                        )
                        .unwrap();
                        None
                    }));
                match __try_res_8 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_9 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "FileNotFoundError|OSError|ValueError") {
                                let __h_res_11 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        _data =
                                            serde_json::Value::Object(vec![].into_iter().collect());
                                        None
                                    }),
                                );
                                match __h_res_11 {
                                    Ok(__hr) => {
                                        __try_ret_9 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_10 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_10 = Some(__payload);
                            }
                        } else {
                            __try_pend_10 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_10 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_9 {
                    return;
                }
            }
            if (_data.is_object()) {
                {
                    let __k = _locale.to_string();
                    let __v = _data
                        .as_object()
                        .unwrap()
                        .iter()
                        .map(|(__k, __v)| (__k.clone(), __v.clone()))
                        .collect::<Vec<(String, serde_json::Value)>>()
                        .iter()
                        .filter_map(|__comp_item| {
                            let (k, v) = __comp_item.clone();
                            Some((format!("{}", k), __str_of(&v)))
                        })
                        .collect::<std::collections::HashMap<_, _>>();
                    __global__KEY_CATALOGS().lock().unwrap().insert(__k, __v);
                }
            }
        }
        let mut _ENGLISH_CATALOG: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_13: Option<()> = None;
            let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_12 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut _ENGLISH_CATALOG: HashMap<String, String> =
                        serde_json::from_str::<serde_json::Value>(
                            &std::fs::read_to_string(&__data__CATALOG_PATH()).unwrap(),
                        )
                        .unwrap();
                    None
                }));
            match __try_res_12 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_13 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "FileNotFoundError|OSError|ValueError") {
                            let __h_res_15 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    _ENGLISH_CATALOG =
                                        serde_json::Value::Object(vec![].into_iter().collect());
                                    None
                                }),
                            );
                            match __h_res_15 {
                                Ok(__hr) => {
                                    __try_ret_13 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_14 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_14 = Some(__payload);
                        }
                    } else {
                        __try_pend_14 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_14 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_13 {
                return;
            }
        }
        let mut _ENGLISH_PAIRS = {
            let mut __v = _ENGLISH_CATALOG
                .as_object()
                .unwrap()
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<(String, serde_json::Value)>>()
                .iter()
                .cloned()
                .filter_map(|__comp_item| {
                    let (source, target) = __comp_item.clone();
                    if __truthy(
                        &({
                            let __v = (source).clone();
                            if !(__v).is_empty() {
                                {
                                    let __v = (target).clone();
                                    if __truthy(&(__v)) {
                                        serde_json::to_value(&(source != target)).unwrap()
                                    } else {
                                        __v
                                    }
                                }
                            } else {
                                serde_json::to_value(&(__v)).unwrap()
                            }
                        }),
                    ) {
                        Some((source, target))
                    } else {
                        None
                    }
                })
                .clone();
            let __kf = |pair| ((pair[0 as usize]).len() as i64);
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if true {
                __v.reverse();
            }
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
