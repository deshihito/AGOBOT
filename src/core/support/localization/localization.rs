//! Guild-scoped localization settings and small translation helpers.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:2:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:4:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:5:0)

// UNIMPLEMENTED: import core.support.guild_settings (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:6:0)

const LANGUAGE_SECTION: &str = "localization";

const DEFAULT_LOCALE: &str = "ja";

const SUPPORTED_LOCALES: (&str, &str, &str, &str, &str, &str, &str, &str) =
    ("en", "ja", "zh", "ko", "id", "th", "ar", "hi");

const LOCALE_LABELS: &[(&str, &str)] = &[
    ("en", "English"),
    ("ja", "日本語"),
    ("zh", "简体中文"),
    ("ko", "한국어"),
    ("id", "Bahasa Indonesia"),
    ("th", "ภาษาไทย"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
];

const LOCALE_FLAGS: &[(&str, &str)] = &[
    ("en", "🇺🇸"),
    ("ja", "🇯🇵"),
    ("zh", "🇨🇳"),
    ("ko", "🇰🇷"),
    ("id", "🇮🇩"),
    ("th", "🇹🇭"),
    ("ar", "🇸🇦"),
    ("hi", "🇮🇳"),
];

const _TRANSLATIONS: &[(&str, &[(&str, &str)])] = &[("language_settings_title", &[("en", "Language settings"), ("ja", "言語設定"), ("zh", "语言设置"), ("ko", "언어 설정"), ("id", "Pengaturan bahasa"), ("th", "การตั้งค่าภาษา"), ("ar", "إعدادات اللغة"), ("hi", "भाषा सेटिंग्स")]), ("language_settings_description", &[("en", "Choose the language used by AGOBOT in this server. The setting is shared by all members."), ("ja", "このサーバーで AGOBOT が使用する言語を選択します。設定はサーバー全体で共有されます。"), ("zh", "选择 AGOBOT 在此服务器中使用的语言。设置对所有成员生效。"), ("ko", "이 서버에서 AGOBOT이 사용할 언어를 선택하세요. 모든 멤버에게 적용됩니다."), ("id", "Pilih bahasa yang digunakan AGOBOT di server ini. Pengaturan berlaku untuk semua anggota."), ("th", "เลือกภาษาที่ AGOBOT จะใช้ในเซิร์ฟเวอร์นี้ การตั้งค่านี้มีผลกับสมาชิกทุกคน"), ("ar", "اختر اللغة التي سيستخدمها AGOBOT في هذا الخادم. ينطبق الإعداد على جميع الأعضاء."), ("hi", "इस सर्वर में AGOBOT द्वारा उपयोग की जाने वाली भाषा चुनें। यह सेटिंग सभी सदस्यों पर लागू होगी।")]), ("language_saved", &[("en", "Language changed to {language}."), ("ja", "言語を {language} に変更しました。"), ("zh", "语言已更改为 {language}。"), ("ko", "언어를 {language}(으)로 변경했습니다."), ("id", "Bahasa diubah menjadi {language}."), ("th", "เปลี่ยนภาษาเป็น {language} แล้ว"), ("ar", "تم تغيير اللغة إلى {language}."), ("hi", "भाषा {language} में बदल दी गई है।")]), ("welcome_language", &[("en", "Select a language for this server by reacting below. You can change it later from `/support` → Language settings."), ("ja", "下の国旗にリアクションして、このサーバーの言語を選択してください。後から `/support` → 言語設定で変更できます。"), ("zh", "点击下方国旗为服务器选择语言。之后可以通过 `/support` → 语言设置进行更改。"), ("ko", "아래 국기 리액션으로 서버 언어를 선택하세요. 나중에 `/support` → 언어 설정에서 변경할 수 있습니다."), ("id", "Pilih bahasa server dengan memberikan reaksi bendera di bawah. Anda dapat mengubahnya nanti melalui `/support` → Pengaturan bahasa."), ("th", "เลือกภาษาของเซิร์ฟเวอร์ด้วยการกดรีแอคชันธงด้านล่าง เปลี่ยนภายหลังได้ที่ `/support` → การตั้งค่าภาษา"), ("ar", "اختر لغة الخادم بالتفاعل مع العلم أدناه. يمكنك تغييرها لاحقًا من `/support` ← إعدادات اللغة."), ("hi", "नीचे झंडे पर प्रतिक्रिया देकर सर्वर की भाषा चुनें। बाद में `/support` → भाषा सेटिंग्स से बदल सकते हैं।")])];

fn __data__KEY_CATALOGS() -> &'static HashMap<String, HashMap<String, String>> {
    static DATA: std::sync::OnceLock<HashMap<String, HashMap<String, String>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn normalize_locale(value: Any) -> String {
    value = (value || "".to_string())
        .to_lowercase()
        .replace("-", "_")
        .split("_")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()[0];
    if SUPPORTED_LOCALES.contains(&value) {
        value
    } else {
        DEFAULT_LOCALE.to_string()
    }
}

// UNIMPLEMENTED: function locale_settings: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:92:0)

// UNIMPLEMENTED: function guild_locale: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:101:0)

// UNIMPLEMENTED: function text: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:104:0)

// UNIMPLEMENTED: function tr: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:112:0)

fn translate_text(value: String, locale: String) -> String {
    "Translate a message and its static Japanese fragments for the selected locale.";
    if !isinstance(value, str) || normalize_locale(locale) != "en" || !_ENGLISH_PAIRS {
        return value;
    }
    let mut result = value;
    for (source, target) in _ENGLISH_PAIRS {
        if result.contains(source) {
            result = result.replace(source, target);
        }
    }
    result
}

fn guild_id_for_sender(sender: Any) -> Option<i64> {
    let mut guild = getattr(sender, "guild", ());
    if guild != () && isinstance(getattr(guild, "id", ()), int) {
        return Some(guild.id);
    }
    let mut parent = getattr(sender, "_parent", ());
    if parent != () {
        let mut value = getattr(parent, "guild_id", ());
        if isinstance(value, int) {
            return Some(value);
        }
    }
    value = getattr(sender, "guild_id", ());
    Some(if isinstance(value, int) { value } else { () })
}

fn _translate_embed(embed: Any, locale: String) {
    for attribute in ("title", "description") {
        let mut value = getattr(embed, attribute, ());
        if isinstance(value, str) {
            setattr(embed, attribute, translate_text(value, locale));
        }
    }
    let mut footer = getattr(embed, "footer", ());
    if footer != () && isinstance(getattr(footer, "text", ()), str) {
        embed.set_footer();
    }
    let mut author = getattr(embed, "author", ());
    if author != () && isinstance(getattr(author, "name", ()), str) {
        embed.set_author();
    }
    for (index, field) in enumerate(getattr(embed, "fields", ())) {
        embed.set_field_at(index);
    }
}

fn _translate_view(view: Any, locale: String) {
    "Translate V1 views and nested Components V2 containers/rows.";
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:165:4)
    fn visit(item: Any) {
        if item == ()
            || isinstance(item, (str, bytes, int, float, bool))
            || visited.contains(&id(item))
        {
            return;
        }
        visited.add(id(item));
        for attribute in ("label", "placeholder", "title", "description", "content") {
            let mut value = getattr(item, attribute, ());
            if isinstance(value, str) {
                // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:174:16)
                setattr(item, attribute, translate_text(value, locale));
            }
        }
        for option in getattr(item, "options", ()) || () {
            visit(option);
        }
        let mut accessory = getattr(item, "accessory", ());
        if accessory != () {
            visit(accessory);
        }
        for attribute in ("children", "items", "components") {
            let mut children = getattr(item, attribute, ());
            if children {
                for child in children {
                    visit(child);
                }
            }
        }
    }
    visit(view);
}

fn localize_kwargs(sender: Any, kwargs: HashMap<String, Any>) -> HashMap<String, Any> {
    "Translate Discord send/edit keyword payloads without changing business logic.";
    if kwargs.get(&"_agobot_skip_localization").cloned() {
        return kwargs;
    }
    let mut guild_id = guild_id_for_sender(sender);
    if guild_id == () {
        return kwargs;
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:198:4)
    let mut locale = guild_locale(guild_id);
    if normalize_locale(locale) != "en" {
        return kwargs;
    }
    let mut result = dict(kwargs);
    if isinstance(result.get("content"), str) {
        result["content"] = translate_text(result["content"], locale);
    }
    let mut embeds = result.get("embeds");
    if embeds {
        for embed in embeds {
            _translate_embed(embed, locale);
        }
    }
    embed = result.get("embed");
    if embed != () {
        _translate_embed(embed, locale);
    }
    let mut view = result.get("view");
    if view != () {
        _translate_view(view, locale);
    }
    result
}

fn localize_object(value: Any, locale: String) -> Any {
    "Translate a positional Discord UI object such as a Modal.";
    if normalize_locale(locale) == "en" && hasattr(value, "children") {
        _translate_view(value, locale);
    }
    value
}

fn main() {
    let mut FLAG_TO_LOCALE = unimplemented!();
    let mut _REPO_ROOT = data_paths.repo_root();
    let mut _KEY_CATALOG_DIR = _REPO_ROOT / "locales";
    for _locale in SUPPORTED_LOCALES {
        // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:71:4)
        let mut _data = serde_json::from_str::<serde_json::Value>(
            &_KEY_CATALOG_DIR / format!("{}.json", _locale).read_text(),
        )
        .unwrap();
        if _data.is_object() {
            __data__KEY_CATALOGS().insert(_locale, unimplemented!());
        }
    }
    let mut _CATALOG_PATH = _REPO_ROOT / "core" / "locales" / "ja_to_en.json";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/localization/localization.py:79:0)
    let mut _ENGLISH_CATALOG: HashMap<String, String> =
        serde_json::from_str::<serde_json::Value>(&_CATALOG_PATH.read_text()).unwrap();
    let mut _ENGLISH_PAIRS = sorted(
        _ENGLISH_CATALOG
            .iter()
            .iter()
            .filter(|(source, target)| source && target && source != target)
            .map(|(source, target)| (source, target))
            .collect(),
    );
}
