//! サーバー単位の言語設定と文言解決。
//! 元: core/support/localization/localization.py
//!
//! ここでは locale の正規化、組み込み文言（_TRANSLATIONS）の解決、
//! キーカタログ／日英カタログを差し込んだ場合の解決順序、静的文言の
//! 置換翻訳（translate_text）を移植する。カタログファイルの読み込み、
//! guild_settings ストアへのアクセス、Embed/View の書き換えは対象外
//! （配線側が読み込んだカタログを渡す）。
//!
//! Python 版との差分:
//! - `{name}` 形式の置換で、値が無いキーは Python 版は KeyError で
//!   落ちるが、Rust 版はプレースホルダをそのまま残す（防御的な差分）。
//! - locale_settings の panel_message_id は message_id の型として
//!   i64 / None のみを再現する（Python 版は生の値をそのまま返す）。

use std::collections::HashMap;

pub const LANGUAGE_SECTION: &str = "localization";
pub const DEFAULT_LOCALE: &str = "ja";
pub const SUPPORTED_LOCALES: [&str; 8] = ["en", "ja", "zh", "ko", "id", "th", "ar", "hi"];

/// locale の表示名（元の LOCALE_LABELS）。
pub fn locale_label(locale: &str) -> Option<&'static str> {
    match locale {
        "en" => Some("English"),
        "ja" => Some("日本語"),
        "zh" => Some("简体中文"),
        "ko" => Some("한국어"),
        "id" => Some("Bahasa Indonesia"),
        "th" => Some("ภาษาไทย"),
        "ar" => Some("العربية"),
        "hi" => Some("हिन्दी"),
        _ => None,
    }
}

/// locale の国旗絵文字（元の LOCALE_FLAGS）。
pub fn locale_flag(locale: &str) -> Option<&'static str> {
    match locale {
        "en" => Some("🇺🇸"),
        "ja" => Some("🇯🇵"),
        "zh" => Some("🇨🇳"),
        "ko" => Some("🇰🇷"),
        "id" => Some("🇮🇩"),
        "th" => Some("🇹🇭"),
        "ar" => Some("🇸🇦"),
        "hi" => Some("🇮🇳"),
        _ => None,
    }
}

/// 国旗絵文字から locale を逆引きする（元の FLAG_TO_LOCALE）。
pub fn locale_from_flag(flag: &str) -> Option<&'static str> {
    SUPPORTED_LOCALES
        .iter()
        .find(|&&locale| locale_flag(locale) == Some(flag))
        .copied()
}

/// locale 文字列を正規化する: 小文字化 → "-" を "_" に → 先頭要素。
/// 対応外は既定の "ja"。
pub fn normalize_locale(value: &str) -> &'static str {
    let head = value
        .to_lowercase()
        .replace('-', "_")
        .split('_')
        .next()
        .unwrap_or("")
        .to_string();
    SUPPORTED_LOCALES
        .iter()
        .find(|&&locale| locale == head)
        .copied()
        .unwrap_or(DEFAULT_LOCALE)
}

/// 組み込み文言（元の _TRANSLATIONS）。キー × locale → 文言。
pub fn builtin_translation(key: &str, locale: &str) -> Option<&'static str> {
    let row: &[(&str, &str)] = match key {
        "language_settings_title" => &[
            ("en", "Language settings"),
            ("ja", "言語設定"),
            ("zh", "语言设置"),
            ("ko", "언어 설정"),
            ("id", "Pengaturan bahasa"),
            ("th", "การตั้งค่าภาษา"),
            ("ar", "إعدادات اللغة"),
            ("hi", "भाषा सेटिंग्स"),
        ],
        "language_settings_description" => &[
            ("en", "Choose the language used by AGOBOT in this server. The setting is shared by all members."),
            ("ja", "このサーバーで AGOBOT が使用する言語を選択します。設定はサーバー全体で共有されます。"),
            ("zh", "选择 AGOBOT 在此服务器中使用的语言。设置对所有成员生效。"),
            ("ko", "이 서버에서 AGOBOT이 사용할 언어를 선택하세요. 모든 멤버에게 적용됩니다."),
            ("id", "Pilih bahasa yang digunakan AGOBOT di server ini. Pengaturan berlaku untuk semua anggota."),
            ("th", "เลือกภาษาที่ AGOBOT จะใช้ในเซิร์ฟเวอร์นี้ การตั้งค่านี้มีผลกับสมาชิกทุกคน"),
            ("ar", "اختر اللغة التي سيستخدمها AGOBOT في هذا الخادم. ينطبق الإعداد على جميع الأعضاء."),
            ("hi", "इस सर्वर में AGOBOT द्वारा उपयोग की जाने वाली भाषा चुनें। यह सेटिंग सभी सदस्यों पर लागू होगी।"),
        ],
        "language_saved" => &[
            ("en", "Language changed to {language}."),
            ("ja", "言語を {language} に変更しました。"),
            ("zh", "语言已更改为 {language}。"),
            ("ko", "언어를 {language}(으)로 변경했습니다."),
            ("id", "Bahasa diubah menjadi {language}."),
            ("th", "เปลี่ยนภาษาเป็น {language} แล้ว"),
            ("ar", "تم تغيير اللغة إلى {language}."),
            ("hi", "भाषा {language} में बदल दी गई है।"),
        ],
        "welcome_language" => &[
            ("en", "Select a language for this server by reacting below. You can change it later from `/support` → Language settings."),
            ("ja", "下の国旗にリアクションして、このサーバーの言語を選択してください。後から `/support` → 言語設定で変更できます。"),
            ("zh", "点击下方国旗为服务器选择语言。之后可以通过 `/support` → 语言设置进行更改。"),
            ("ko", "아래 국기 리액션으로 서버 언어를 선택하세요. 나중에 `/support` → 언어 설정에서 변경할 수 있습니다."),
            ("id", "Pilih bahasa server dengan memberikan reaksi bendera di bawah. Anda dapat mengubahnya nanti melalui `/support` → Pengaturan bahasa."),
            ("th", "เลือกภาษาของเซิร์ฟเวอร์ด้วยการกดรีแอคชันธงด้านล่าง เปลี่ยนภายหลังได้ที่ `/support` → การตั้งค่าภาษา"),
            ("ar", "اختر لغة الخادم بالتفاعل مع العلم أدناه. يمكنك تغييرها لاحقًا من `/support` ← إعدادات اللغة."),
            ("hi", "नीचे झंडे पर प्रतिक्रिया देकर सर्वर की भाषा चुनें। बाद में `/support` → भाषा सेटिंग्स से बदल सकते हैं।"),
        ],
        _ => return None,
    };
    row.iter()
        .find(|(l, _)| *l == locale)
        .map(|(_, text)| *text)
}

/// `{name}` プレースホルダを値で置換する（Python の str.format の部分再現）。
/// `{{` / `}}` はリテラルの `{` / `}`。値が無いキーはそのまま残す。
pub fn format_values(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '{' => {
                let mut name = String::new();
                let mut closed = false;
                for c in chars.by_ref() {
                    if c == '}' {
                        closed = true;
                        break;
                    }
                    name.push(c);
                }
                if !closed {
                    out.push('{');
                    out.push_str(&name);
                    break;
                }
                match values.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(&name);
                        out.push('}');
                    }
                }
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            _ => out.push(c),
        }
    }
    out
}

/// 言語設定（掃除済み）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleSettings {
    pub locale: &'static str,
    pub panel_message_id: Option<i64>,
}

/// 生の設定から言語設定を組み立てる（Python 版 locale_settings）。
/// セクションが無い／壊れている場合は既定値に倒れる。
pub fn locale_settings(raw_locale: Option<&str>, panel_message_id: Option<i64>) -> LocaleSettings {
    LocaleSettings {
        locale: normalize_locale(raw_locale.unwrap_or("")),
        panel_message_id,
    }
}

/// カタログ一式（配線側がファイルから読み込んで渡す）。
#[derive(Debug, Clone, Default)]
pub struct Catalogs {
    /// locale → (キー → 文言)。元の _KEY_CATALOGS（locales/{locale}.json）。
    pub key_catalogs: HashMap<String, HashMap<String, String>>,
    /// 日本語断片 → 英語。元の _ENGLISH_PAIRS
    /// （ja_to_en.json を原文の長さ降順に並べたもの）。
    pub english_pairs: Vec<(String, String)>,
}

impl Catalogs {
    /// 日英カタログを原文の長さ降順に並べて保持する（Python 版の読み込み処理）。
    /// 空の原文/訳文と原文==訳文の組は落ちる。並びは安定ソート。
    pub fn from_english_catalog(pairs: Vec<(String, String)>) -> Vec<(String, String)> {
        let mut filtered: Vec<(String, String)> = pairs
            .into_iter()
            .filter(|(s, t)| !s.is_empty() && !t.is_empty() && s != t)
            .collect();
        filtered.sort_by_key(|(s, _)| std::cmp::Reverse(s.chars().count()));
        filtered
    }

    fn catalog_get(&self, locale: &str, key: &str) -> Option<&str> {
        self.key_catalogs
            .get(locale)
            .and_then(|c| c.get(key))
            .map(|s| s.as_str())
    }

    /// Python 版 text(): キーカタログ優先、無ければ組み込み文言
    /// （locale → 既定 locale → キー自体）。
    pub fn text(&self, key: &str, locale: &str, values: &[(&str, &str)]) -> String {
        let locale = normalize_locale(locale);
        let result = self
            .catalog_get(locale, key)
            .map(|s| s.to_string())
            .or_else(|| {
                builtin_translation(key, locale)
                    .or_else(|| builtin_translation(key, DEFAULT_LOCALE))
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| key.to_string());
        format_values(&result, values)
    }

    /// Python 版 tr(): 指定 locale → en → 既定(ja) → ja のキーカタログ、
    /// 次に組み込み文言（locale → 既定）、最後にキー自体。
    pub fn tr(&self, key: &str, locale: &str, values: &[(&str, &str)]) -> String {
        let locale = normalize_locale(locale);
        let result = self
            .catalog_get(locale, key)
            .filter(|s| !s.is_empty())
            .or_else(|| self.catalog_get("en", key).filter(|s| !s.is_empty()))
            .or_else(|| {
                self.catalog_get(DEFAULT_LOCALE, key)
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| self.catalog_get("ja", key).filter(|s| !s.is_empty()))
            .map(|s| s.to_string())
            .or_else(|| {
                builtin_translation(key, locale)
                    .or_else(|| builtin_translation(key, DEFAULT_LOCALE))
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| key.to_string());
        format_values(&result, values)
    }

    /// 静的文言の置換翻訳（Python 版 translate_text）。
    /// locale が英語のときだけ、日英カタログの断片を長い順に置換する。
    pub fn translate_text(&self, value: &str, locale: &str) -> String {
        if normalize_locale(locale) != "en" || self.english_pairs.is_empty() {
            return value.to_string();
        }
        let mut result = value.to_string();
        for (source, target) in &self.english_pairs {
            if result.contains(source.as_str()) {
                result = result.replace(source.as_str(), target.as_str());
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_locale_cases() {
        assert_eq!(normalize_locale("en"), "en");
        assert_eq!(normalize_locale("EN"), "en");
        assert_eq!(normalize_locale("en-US"), "en");
        assert_eq!(normalize_locale("ja_JP"), "ja");
        assert_eq!(normalize_locale("zh-Hans"), "zh");
        assert_eq!(normalize_locale("fr"), "ja");
        assert_eq!(normalize_locale(""), "ja");
        assert_eq!(normalize_locale("ko"), "ko");
    }

    #[test]
    fn labels_flags_roundtrip() {
        assert_eq!(locale_label("ja"), Some("日本語"));
        assert_eq!(locale_label("hi"), Some("हिन्दी"));
        assert_eq!(locale_label("fr"), None);
        for locale in SUPPORTED_LOCALES {
            assert_eq!(locale_from_flag(locale_flag(locale).unwrap()), Some(locale));
        }
        assert_eq!(locale_from_flag("🇫🇷"), None);
    }

    #[test]
    fn settings_defaults() {
        assert_eq!(
            locale_settings(None, None),
            LocaleSettings {
                locale: "ja",
                panel_message_id: None
            }
        );
        assert_eq!(
            locale_settings(Some("EN-us"), Some(123)),
            LocaleSettings {
                locale: "en",
                panel_message_id: Some(123)
            }
        );
        assert_eq!(locale_settings(Some("xx"), None).locale, "ja");
    }

    #[test]
    fn text_builtin_and_format() {
        let catalogs = Catalogs::default();
        assert_eq!(
            catalogs.text("language_settings_title", "en", &[]),
            "Language settings"
        );
        assert_eq!(
            catalogs.text("language_settings_title", "ja", &[]),
            "言語設定"
        );
        assert_eq!(
            catalogs.text("language_settings_title", "fr", &[]),
            "言語設定"
        );
        assert_eq!(
            catalogs.text("language_saved", "ja", &[("language", "English")]),
            "言語を English に変更しました。"
        );
        assert_eq!(
            catalogs.text("language_saved", "ko", &[("language", "日本語")]),
            "언어를 日本語(으)로 변경했습니다."
        );
        // 未知キーはキー自体が返る
        assert_eq!(catalogs.text("no_such_key", "en", &[]), "no_such_key");
        // 値が無いプレースホルダは残る（Python 版は KeyError の防御的差分）
        assert_eq!(
            catalogs.text("language_saved", "en", &[]),
            "Language changed to {language}."
        );
    }

    #[test]
    fn tr_fallback_order() {
        let mut catalogs = Catalogs::default();
        let mut en = HashMap::new();
        en.insert("only_en".to_string(), "English text".to_string());
        en.insert("shared".to_string(), "EN shared".to_string());
        let mut ja = HashMap::new();
        ja.insert("shared".to_string(), "JA shared".to_string());
        catalogs.key_catalogs.insert("en".into(), en);
        catalogs.key_catalogs.insert("ja".into(), ja);
        // 指定 locale に無ければ en に落ちる
        assert_eq!(catalogs.tr("only_en", "ko", &[]), "English text");
        // 指定 locale 優先
        assert_eq!(catalogs.tr("shared", "ja", &[]), "JA shared");
        assert_eq!(catalogs.tr("shared", "ko", &[]), "EN shared");
        // カタログに無ければ組み込み → キー自体
        assert_eq!(
            catalogs.tr("language_settings_title", "zh", &[]),
            "语言设置"
        );
        assert_eq!(catalogs.tr("missing", "en", &[]), "missing");
        // text() はカタログ優先
        assert_eq!(catalogs.text("shared", "ja", &[]), "JA shared");
    }

    #[test]
    fn english_pairs_sorting_and_translate() {
        let pairs = Catalogs::from_english_catalog(vec![
            ("短い".into(), "short".into()),
            ("もっと長い文".into(), "longer".into()),
            ("".into(), "skip".into()),
            ("同じ".into(), "同じ".into()),
            ("中くらい".into(), "mid".into()),
        ]);
        assert_eq!(
            pairs,
            vec![
                ("もっと長い文".to_string(), "longer".to_string()),
                ("中くらい".to_string(), "mid".to_string()),
                ("短い".to_string(), "short".to_string()),
            ]
        );
        let catalogs = Catalogs {
            english_pairs: pairs,
            ..Default::default()
        };
        assert_eq!(
            catalogs.translate_text("もっと長い文と短い文", "en"),
            "longerとshort文"
        );
        // 英語以外では変換しない
        assert_eq!(
            catalogs.translate_text("もっと長い文", "ja"),
            "もっと長い文"
        );
        // カタログが空ならそのまま
        assert_eq!(Catalogs::default().translate_text("文", "en"), "文");
    }

    #[test]
    fn format_values_escapes() {
        assert_eq!(format_values("{{a}} {x}", &[("x", "1")]), "{a} 1");
        assert_eq!(format_values("末尾 {", &[]), "末尾 {");
        assert_eq!(format_values("a}}b", &[]), "a}b");
    }
}
