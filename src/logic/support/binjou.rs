//! 絵文字便乗（binjou）の設定取得と絵文字の解釈。
//! 元: core/support/binjou.py（get_binjou_settings /
//! normalize_binjou_emoji / binjou_emoji_key と、
//! on_raw_reaction_add の振り分け判定）
//!
//! 定数の置き場は core/support/common.py（BINJOU_SECTION 等）。
//! 対象外: パネル View、リアクションの実付加。
//!
//! Python 版との差分:
//! - カスタム絵文字の解釈は discord.py の PartialEmoji.from_str の正規表現
//!   （名前 2〜32 文字・ID 18〜19 桁）を手続き的に再現した。
//! - isdecimal は ASCII + 全角等の Unicode 10 進数字ではなく ASCII のみ
//!   で判定する（通常の入力は ASCII 前提）。

use super::common::Json;

pub const BINJOU_SECTION: &str = "binjou";
pub const THINKING_SECTION: &str = "thinking_reaction";
pub const THINKING_EMOJI: &str = "🤔";
pub const THUMBSUP_EMOJI: &str = "👍";
pub const DEFAULT_THINKING: bool = true;
pub const DEFAULT_THUMBSUP: bool = true;
/// カスタム便乗の登録上限（manage_custom の検証）。
pub const MAX_CUSTOM_RULES: usize = 20;
pub const EMOJI_INPUT_ERROR: &str = "絵文字またはカスタム絵文字IDを入力してください。";

#[derive(Debug, Clone, PartialEq)]
pub struct BinjouSettings {
    pub thinking: bool,
    pub thumbsup: bool,
    /// dict の要素だけを通したカスタム規則（{"source","target"}）。
    pub custom: Vec<Json>,
}

fn as_bool(value: Option<&Json>) -> Option<bool> {
    match value {
        Some(Json::Bool(b)) => Some(*b),
        _ => None,
    }
}

/// get_binjou_settings: binjou 設定を既定値と旧 thinking 設定で補完する。
/// raw は binjou セクション、old_thinking_raw は thinking_reaction セクション。
pub fn get_binjou_settings(raw: &Json, old_thinking_raw: &Json) -> BinjouSettings {
    let old_enabled = as_bool(old_thinking_raw.get("enabled"));
    let thinking = as_bool(raw.get("thinking"))
        .or(old_enabled)
        .unwrap_or(DEFAULT_THINKING);
    let thumbsup = as_bool(raw.get("thumbsup")).unwrap_or(DEFAULT_THUMBSUP);
    let custom = match raw.get("custom") {
        Some(Json::Arr(items)) => items
            .iter()
            .filter(|item| matches!(item, Json::Obj(_)))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    BinjouSettings {
        thinking,
        thumbsup,
        custom,
    }
}

/// discord.py PartialEmoji.from_str の解釈結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialEmoji {
    pub name: String,
    pub id: Option<i64>,
    pub animated: bool,
}

impl PartialEmoji {
    /// str(PartialEmoji): ID があれば "<a:name:id>" / "<:name:id>"、
    /// 無ければ名前そのもの。
    pub fn as_str(&self) -> String {
        match self.id {
            Some(id) if self.animated => format!("<a:{}:{}>", self.name, id),
            Some(id) => format!("<:{}:{}>", self.name, id),
            None => self.name.clone(),
        }
    }
}

/// PartialEmoji.from_str の再現: "<a?:名前:ID>"（名前は \w 2〜32 文字、
/// ID は 18〜19 桁）に一致すれば解釈し、外れれば入力全体を名前として
/// ID なしを返す（discord.py の挙動）。
pub fn partial_emoji_from_str(value: &str) -> PartialEmoji {
    let inner = value
        .strip_prefix('<')
        .and_then(|v| v.strip_suffix('>'))
        .unwrap_or(value);
    let parsed = (|| {
        // 正規表現 `<?(a)?:名前:ID>?`: '<' の後ろは "a:" か ":" で始まる
        let (animated, rest) = match inner.strip_prefix("a:") {
            Some(rest) => (true, rest),
            None => (false, inner.strip_prefix(':')?),
        };
        let (name, id_text) = rest.rsplit_once(':')?;
        if !(2..=32).contains(&name.chars().count())
            || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
        {
            return None;
        }
        if !(18..=19).contains(&id_text.len()) || !id_text.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let id: i64 = id_text.parse().ok()?;
        Some(PartialEmoji {
            name: name.to_string(),
            id: Some(id),
            animated,
        })
    })();
    parsed.unwrap_or(PartialEmoji {
        name: value.to_string(),
        id: None,
        animated: false,
    })
}

fn is_decimal(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// 便乗で使う絵文字の表現（Unicode 絵文字そのものか、カスタム絵文字）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinjouEmoji {
    Unicode(String),
    Custom(PartialEmoji),
}

impl BinjouEmoji {
    /// str(emoji) 相当（カスタムは "<:name:id>" 形式、ID のみの入力は
    /// 名前 "emoji" で組み立てる）。
    pub fn as_str(&self) -> String {
        match self {
            BinjouEmoji::Unicode(text) => text.clone(),
            BinjouEmoji::Custom(emoji) => emoji.as_str(),
        }
    }
}

/// normalize_binjou_emoji: Unicode 絵文字、カスタム絵文字表記または ID を
/// リアクションに使える形に変換する。解釈できなければエラーメッセージ。
pub fn normalize_binjou_emoji(value: &str) -> Result<BinjouEmoji, &'static str> {
    let value = value.trim();
    if is_decimal(value) {
        return Ok(BinjouEmoji::Custom(PartialEmoji {
            name: "emoji".to_string(),
            id: value.parse().ok(),
            animated: false,
        }));
    }
    if value.starts_with('<') && value.ends_with('>') {
        let parsed = partial_emoji_from_str(value);
        if parsed.id.is_some() {
            return Ok(BinjouEmoji::Custom(parsed));
        }
    }
    if value.is_empty() || value.chars().count() > 32 {
        return Err(EMOJI_INPUT_ERROR);
    }
    Ok(BinjouEmoji::Unicode(value.to_string()))
}

/// binjou_emoji_key: 便乗規則の同一視キー。ID で表せる絵文字は "id:<ID>"、
/// それ以外は（trim 済みの）文字列そのもの。
pub fn binjou_emoji_key(value: &str) -> String {
    let value = value.trim();
    if is_decimal(value) {
        return format!("id:{value}");
    }
    if value.starts_with('<') {
        let parsed = partial_emoji_from_str(value);
        if let Some(id) = parsed.id {
            return format!("id:{id}");
        }
    }
    value.to_string()
}

/// on_raw_reaction_add の振り分け: 絵文字から (設定キー, 付ける絵文字) を
/// 決める。組み込み対象は "thinking" / "thumbsup"、それ以外は None
/// （カスタム規則の照合に進む）。
pub fn builtin_rule(source_emoji: &str) -> Option<(&'static str, &'static str)> {
    match source_emoji {
        "🤔" | "🤔\u{FE0F}" => Some(("thinking", THINKING_EMOJI)),
        "👍" | "👍\u{FE0F}" => Some(("thumbsup", THUMBSUP_EMOJI)),
        _ => None,
    }
}

/// カスタム規則から source に対応する target を探す（キーの同一視で照合）。
pub fn custom_target<'a>(settings: &'a BinjouSettings, source_emoji: &str) -> Option<&'a Json> {
    let wanted = binjou_emoji_key(source_emoji);
    settings.custom.iter().find_map(|rule| {
        let source = match rule.get("source") {
            Some(Json::Str(text)) => text.as_str(),
            _ => "",
        };
        if binjou_emoji_key(source) == wanted {
            rule.get("target")
        } else {
            None
        }
    })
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
    fn settings_fallbacks() {
        // オラクル binjou1: binjou 側の bool が優先され、custom は dict のみ
        let settings = get_binjou_settings(
            &obj(vec![
                ("thinking", Json::Bool(false)),
                (
                    "custom",
                    Json::Arr(vec![
                        obj(vec![("a", Json::Int(1))]),
                        s("x"),
                        obj(vec![("b", Json::Int(2))]),
                    ]),
                ),
            ]),
            &obj(vec![("enabled", Json::Bool(true))]),
        );
        assert!(!settings.thinking);
        assert!(settings.thumbsup);
        assert_eq!(settings.custom.len(), 2);
        // オラクル binjou2: binjou 側が無ければ旧 thinking 設定を使う
        let settings =
            get_binjou_settings(&obj(vec![]), &obj(vec![("enabled", Json::Bool(false))]));
        assert!(!settings.thinking);
        // オラクル binjou3: どちらも bool でなければ既定（オン）
        let settings = get_binjou_settings(&obj(vec![("thinking", s("x"))]), &obj(vec![]));
        assert!(settings.thinking && settings.thumbsup);
        assert!(settings.custom.is_empty());
    }

    #[test]
    fn normalize_cases() {
        // オラクル emoji_norm（discord.py 2.7.1 の from_str は ID 18〜19 桁
        // のときだけ解釈するため、短い ID の表記は文字列のまま返る）
        assert_eq!(
            normalize_binjou_emoji("123456"),
            Ok(BinjouEmoji::Custom(PartialEmoji {
                name: "emoji".into(),
                id: Some(123456),
                animated: false
            }))
        );
        assert_eq!(
            normalize_binjou_emoji("<:pepe:123456>"),
            Ok(BinjouEmoji::Unicode("<:pepe:123456>".into()))
        );
        assert_eq!(
            normalize_binjou_emoji("<a:wave:789>"),
            Ok(BinjouEmoji::Unicode("<a:wave:789>".into()))
        );
        assert_eq!(
            normalize_binjou_emoji("👍"),
            Ok(BinjouEmoji::Unicode("👍".into()))
        );
        assert_eq!(normalize_binjou_emoji(""), Err(EMOJI_INPUT_ERROR));
        assert_eq!(
            normalize_binjou_emoji(&"x".repeat(33)),
            Err(EMOJI_INPUT_ERROR)
        );
        assert_eq!(
            normalize_binjou_emoji("  👍  "),
            Ok(BinjouEmoji::Unicode("👍".into()))
        );
        // 18 桁 ID はカスタム絵文字として解釈される
        let custom = normalize_binjou_emoji("<:pepe:123456789012345678>").unwrap();
        assert_eq!(custom.as_str(), "<:pepe:123456789012345678>");
        let animated = normalize_binjou_emoji("<a:wave:123456789012345678>").unwrap();
        assert_eq!(animated.as_str(), "<a:wave:123456789012345678>");
        assert_eq!(
            normalize_binjou_emoji("123456789012345678")
                .unwrap()
                .as_str(),
            "<:emoji:123456789012345678>"
        );
    }

    #[test]
    fn emoji_key_cases() {
        // オラクル emoji_key
        assert_eq!(binjou_emoji_key("123456"), "id:123456");
        assert_eq!(binjou_emoji_key("<:pepe:123456>"), "<:pepe:123456>");
        assert_eq!(binjou_emoji_key("<a:wave:789>"), "<a:wave:789>");
        assert_eq!(binjou_emoji_key("👍"), "👍");
        assert_eq!(binjou_emoji_key("abc"), "abc");
        assert_eq!(
            binjou_emoji_key("<:pepe:123456789012345678>"),
            "id:123456789012345678"
        );
    }

    #[test]
    fn rule_lookup() {
        assert_eq!(builtin_rule("🤔"), Some(("thinking", "🤔")));
        assert_eq!(builtin_rule("🤔\u{FE0F}"), Some(("thinking", "🤔")));
        assert_eq!(builtin_rule("👍"), Some(("thumbsup", "👍")));
        assert_eq!(builtin_rule("👍\u{FE0F}"), Some(("thumbsup", "👍")));
        assert_eq!(builtin_rule("🎉"), None);
        let settings = BinjouSettings {
            thinking: true,
            thumbsup: true,
            custom: vec![obj(vec![
                ("source", s("<:pepe:123456789012345678>")),
                ("target", s("🔥")),
            ])],
        };
        // ID 表記が違ってもキーで一致する
        assert_eq!(
            custom_target(&settings, "123456789012345678"),
            Some(&s("🔥"))
        );
        assert_eq!(custom_target(&settings, "🎉"), None);
    }
}
