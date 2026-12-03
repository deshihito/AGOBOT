//! ユーザー単位の自動翻訳設定の正規化と、翻訳対象の判定。
//! 元: core/general/translation_settings.py（normalize_source_locale /
//! translation_settings / update_translation_settings の合成規則 /
//! translate_message の前段判定）
//!
//! 対象外: KVStore の読み書きそのもの、LibreTranslate の実呼び出し。
//! ここでは保存値の解釈・更新の合成・「翻訳せず原文を返す」条件を
//! 移植する。target の既定はギルドの localization 言語（呼び出し側が
//! locale_settings で解決して渡す）。

use crate::logic::support::common::Json;
use crate::logic::support::localization::{
    locale_flag, locale_label, normalize_locale, SUPPORTED_LOCALES,
};

pub const TRANSLATION_NAMESPACE: &str = "translation_preferences";

/// SOURCE_LOCALES: "auto" + 対応ロケール。
pub fn source_locales() -> Vec<&'static str> {
    let mut locales = vec!["auto"];
    locales.extend(SUPPORTED_LOCALES.iter());
    locales
}

/// 翻訳前ロケールの表示名（"auto" は「自動検出」、他は LOCALE_LABELS）。
pub fn source_locale_label(locale: &str) -> Option<&'static str> {
    if locale == "auto" {
        return Some("自動検出");
    }
    locale_label(locale)
}

/// 翻訳前ロケールの国旗（"auto" は 🌐、他は LOCALE_FLAGS）。
pub fn source_locale_flag(locale: &str) -> Option<&'static str> {
    if locale == "auto" {
        return Some("🌐");
    }
    locale_flag(locale)
}

/// normalize_source_locale: 小文字化 → "-" を "_" に → 先頭要素。
/// SOURCE_LOCALES に無ければ "auto"。
pub fn normalize_source_locale(value: Option<&str>) -> &'static str {
    let value = value.unwrap_or("auto");
    let head = value
        .to_lowercase()
        .replace('-', "_")
        .split('_')
        .next()
        .unwrap_or("")
        .to_string();
    source_locales()
        .into_iter()
        .find(|locale| *locale == head)
        .unwrap_or("auto")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationSettings {
    pub enabled: bool,
    pub source_locale: &'static str,
    pub target_locale: &'static str,
}

/// translation_settings: 保存値を正規化した翻訳設定。
/// raw はユーザー1件分の保存 dict。guild_locale は、そのギルドの
/// localization 言語（target 未選択のときの既定）。
pub fn translation_settings(raw: &Json, guild_locale: Option<&str>) -> TranslationSettings {
    let enabled = matches!(raw.get("enabled"), Some(Json::Bool(true)));
    let source_locale = normalize_source_locale(match raw.get("source_locale") {
        Some(Json::Str(text)) => Some(text.as_str()),
        _ => None,
    });
    // 原本は raw.get("target_locale") or raw.get("locale") のため、
    // target_locale が falsy（未設定・空文字等）なら旧キーに落ちる
    let target_raw = match raw.get("target_locale") {
        Some(value) if value.truthy() => Some(value),
        _ => raw.get("locale"),
    };
    let target_locale = match target_raw {
        Some(Json::Str(text)) => normalize_locale(text),
        Some(_) => normalize_locale(""),
        None => match guild_locale {
            Some(locale) => normalize_locale(locale),
            None => normalize_locale(""),
        },
    };
    TranslationSettings {
        enabled,
        source_locale,
        target_locale,
    }
}

/// update_translation_settings の合成規則: 現在の保存値に、指定された
/// 項目だけを正規化して重ねた新しい保存 dict を返す。
pub fn apply_settings_update(
    current: &Json,
    enabled: Option<bool>,
    source_locale: Option<&str>,
    target_locale: Option<&str>,
) -> Json {
    let mut values: Vec<(String, Json)> = match current {
        Json::Obj(pairs) => pairs.clone(),
        _ => Vec::new(),
    };
    let mut set = |key: &str, value: Json| {
        if let Some(slot) = values.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
        } else {
            values.push((key.to_string(), value));
        }
    };
    if let Some(enabled) = enabled {
        set("enabled", Json::Bool(enabled));
    }
    if let Some(source_locale) = source_locale {
        set(
            "source_locale",
            Json::Str(normalize_source_locale(Some(source_locale)).to_string()),
        );
    }
    if let Some(target_locale) = target_locale {
        set(
            "target_locale",
            Json::Str(normalize_locale(target_locale).to_string()),
        );
    }
    Json::Obj(values)
}

/// translate_message の前段判定: 翻訳せず原文をそのまま返すべきなら
/// true（空・空白のみ、または auto でない翻訳前==翻訳後）。
/// (正規化済みの source, target) も返す。
pub fn should_return_original(
    text: &str,
    source_locale: &str,
    target_locale: &str,
) -> (bool, &'static str, &'static str) {
    let source = normalize_source_locale(Some(source_locale));
    let target = normalize_locale(target_locale);
    if text.trim().is_empty() {
        return (true, source, target);
    }
    if source != "auto" && source == target {
        return (true, source, target);
    }
    (false, source, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn s(v: &str) -> Json {
        Json::Str(v.to_string())
    }

    #[test]
    fn source_locale_normalization() {
        // オラクル norm_src / src_locales
        assert_eq!(
            source_locales(),
            vec!["auto", "en", "ja", "zh", "ko", "id", "th", "ar", "hi"]
        );
        let cases = [
            (Some("EN-US"), "en"),
            (Some("ja"), "ja"),
            (Some("auto"), "auto"),
            (Some("xx"), "auto"),
            (None, "auto"),
            (Some(""), "auto"),
            (Some("zh-Hans"), "zh"),
            (Some("KO_kr"), "ko"),
        ];
        for (input, expected) in cases {
            assert_eq!(normalize_source_locale(input), expected, "input={input:?}");
        }
        assert_eq!(source_locale_label("auto"), Some("自動検出"));
        assert_eq!(source_locale_flag("auto"), Some("🌐"));
        assert_eq!(source_locale_label("ja"), locale_label("ja"));
    }

    #[test]
    fn settings_resolution() {
        // オラクル tset1〜tset4
        let settings = translation_settings(
            &obj(vec![
                ("enabled", Json::Bool(true)),
                ("source_locale", s("EN")),
                ("target_locale", s("KO")),
            ]),
            None,
        );
        assert_eq!(
            settings,
            TranslationSettings {
                enabled: true,
                source_locale: "en",
                target_locale: "ko"
            }
        );
        // 未保存: 既定はオフ・auto・ja（guild_locale が無ければ ja）
        assert_eq!(
            translation_settings(&Json::Obj(vec![]), None),
            TranslationSettings {
                enabled: false,
                source_locale: "auto",
                target_locale: "ja"
            }
        );
        // 旧キー "locale" も target として読む。enabled の非 bool は False
        let settings =
            translation_settings(&obj(vec![("locale", s("th")), ("enabled", s("yes"))]), None);
        assert_eq!(settings.target_locale, "th");
        assert!(!settings.enabled);
        // target 未選択ならギルドの言語を使う
        let settings = translation_settings(&Json::Obj(vec![]), Some("en"));
        assert_eq!(settings.target_locale, "en");
    }

    #[test]
    fn update_merging() {
        let current = obj(vec![("enabled", Json::Bool(true)), ("note", s("keep"))]);
        let updated = apply_settings_update(&current, Some(false), Some("EN-US"), Some("KO"));
        assert_eq!(
            updated,
            obj(vec![
                ("enabled", Json::Bool(false)),
                ("note", s("keep")),
                ("source_locale", s("en")),
                ("target_locale", s("ko")),
            ])
        );
        // 指定しなかった項目はそのまま
        let updated = apply_settings_update(&current, None, None, None);
        assert_eq!(updated, current);
        // 壊れた現在値は空 dict から始める
        let updated = apply_settings_update(&Json::Null, Some(true), None, None);
        assert_eq!(updated, obj(vec![("enabled", Json::Bool(true))]));
    }

    #[test]
    fn original_shortcut() {
        assert!(should_return_original("   ", "auto", "en").0);
        assert!(should_return_original("", "ja", "en").0);
        let (skip, source, target) = should_return_original("hello", "EN", "en");
        assert!(skip && source == "en" && target == "en");
        let (skip, source, _) = should_return_original("hello", "auto", "en");
        assert!(!skip && source == "auto");
        assert!(!should_return_original("hello", "ja", "en").0);
    }
}
