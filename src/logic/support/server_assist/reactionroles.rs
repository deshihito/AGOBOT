//! リアクションロールの純粋ロジック。
//! 元: core/support/server_assist/features/reactionroles.py
//!
//! 設定の正規化、絵文字=ロールID 記法のパース、Bot が付け替えできる
//! ロールの判定を移植する。リアクションの実付与とロール付与は対象外。
//!
//! Python 版との差分:
//! - channel_id / message_id は `isinstance(v, int)` 判定（bool も通る）
//!   のため `as_int_loose` で再現する。
//! - mappings の値は Python の `int()` 変換（文字列・小数・bool も受ける）
//!   を starboard の `py_int` で再現する。

use super::starboard::py_int;
use super::{setting_bool, Json, RoleInfo};

pub const KEY: &str = "reactionroles";
pub const LABEL: &str = "リアクションロール";
pub const DESCRIPTION: &str = "対象メッセージの絵文字リアクションでロールを付与・解除します。";
pub const ORDER: u32 = 120;

pub const MAX_MAPPINGS: usize = 25;

/// リアクションロールの設定（`settings` の正規化結果）。
/// mappings は Python の dict と同じく挿入順を保つため Vec で持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReactionRolesSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub message_id: Option<i64>,
    pub mappings: Vec<(String, i64)>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// mappings は絵文字（前後空白を除く・空は不可）→ 正の整数ロール ID の
/// 対応だけを残し、最大25件まで。
pub fn settings(raw: &Json) -> ReactionRolesSettings {
    let mut mappings: Vec<(String, i64)> = Vec::new();
    if let Some(Json::Obj(pairs)) = raw.get("mappings") {
        for (emoji, role_id) in pairs {
            let role_int = match py_int(role_id) {
                Some(v) => v,
                None => continue,
            };
            let emoji_text = emoji.trim();
            if !emoji_text.is_empty() && role_int > 0 {
                // Python の dict 代入と同じく、同じ絵文字は後の値で上書き
                if let Some(slot) = mappings.iter_mut().find(|(e, _)| e == emoji_text) {
                    slot.1 = role_int;
                } else {
                    mappings.push((emoji_text.to_string(), role_int));
                }
            }
        }
    }
    mappings.truncate(MAX_MAPPINGS);
    ReactionRolesSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int_loose()),
        message_id: raw.get("message_id").and_then(|v| v.as_int_loose()),
        mappings,
    }
}

/// `parse_mappings`: 「絵文字=ロールID」を改行/カンマ区切りで読む。
/// 区切りは `=` があれば `=`、無ければ `:`。形式が違う場合は
/// Python 版と同じエラー文言を返す。
pub fn parse_mappings(value: &str) -> Result<Vec<(String, i64)>, String> {
    // Python の re.split(r"[\n,]+") と同じく、改行とカンマの連続で割る。
    // 戻り値は Python の dict と同じく挿入順を保つ Vec。
    let mut ordered: Vec<(String, i64)> = Vec::new();
    for token in split_tokens(value) {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let separator = if token.contains('=') {
            '='
        } else if token.contains(':') {
            ':'
        } else {
            return Err("絵文字=ロールID の形式で入力してください。".to_string());
        };
        let mut parts = token.splitn(2, separator);
        let emoji = parts.next().unwrap_or("").trim();
        let role_text = parts.next().unwrap_or("").trim();
        let role_id = match parse_role_id(role_text) {
            Some(v) => v,
            None => return Err("ロールIDは数値で入力してください。".to_string()),
        };
        if emoji.is_empty() || role_id <= 0 {
            return Err("絵文字とロールIDを確認してください。".to_string());
        }
        if let Some(slot) = ordered.iter_mut().find(|(e, _)| e == emoji) {
            slot.1 = role_id;
        } else {
            ordered.push((emoji.to_string(), role_id));
        }
    }
    if ordered.len() > MAX_MAPPINGS {
        return Err(format!("リアクションロールは最大{}件です。", MAX_MAPPINGS));
    }
    Ok(ordered)
}

fn split_tokens(value: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_separator = false;
    for ch in value.chars() {
        if ch == '\n' || ch == ',' {
            if !in_separator {
                tokens.push(std::mem::take(&mut current));
                in_separator = true;
            }
        } else {
            in_separator = false;
            current.push(ch);
        }
    }
    tokens.push(current);
    tokens
}

fn parse_role_id(text: &str) -> Option<i64> {
    // Python の int(str) と同じ規則（starboard の parse_py_int）
    super::starboard::parse_py_int(text)
}

/// `_role_allowed`: Bot が付け替えできるロールか。
/// managed ロールは不可、Bot の最上位ロール以上も不可。
pub fn role_allowed(role: &RoleInfo, bot_top_position: Option<i32>) -> bool {
    if role.managed {
        return false;
    }
    if let Some(top) = bot_top_position {
        if role.position >= top {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_matches_oracle() {
        let raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(5)),
            ("message_id", Json::Int(6)),
            (
                "mappings",
                obj(vec![
                    ("⭐", Json::Int(100)),
                    (" 🔥 ", Json::Str("200".into())),
                    ("bad", Json::Str("x".into())),
                    ("", Json::Int(5)),
                    ("zero", Json::Int(0)),
                    ("neg", Json::Int(-3)),
                    ("flt", Json::Num(3.9)),
                ]),
            ),
        ]);
        let s = settings(&raw);
        assert!(s.enabled);
        assert_eq!(s.channel_id, Some(5));
        assert_eq!(s.message_id, Some(6));
        assert_eq!(
            s.mappings,
            vec![
                ("⭐".to_string(), 100),
                ("🔥".to_string(), 200),
                ("flt".to_string(), 3),
            ]
        );
    }

    #[test]
    fn parse_mappings_matches_oracle() {
        let got = parse_mappings("⭐=100, 🔥:200\n👀=300").unwrap();
        assert_eq!(
            got,
            vec![
                ("⭐".to_string(), 100),
                ("🔥".to_string(), 200),
                ("👀".to_string(), 300),
            ]
        );
        assert_eq!(parse_mappings(""), Ok(Vec::new()));
        assert_eq!(
            parse_mappings("⭐100"),
            Err("絵文字=ロールID の形式で入力してください。".to_string())
        );
        assert_eq!(
            parse_mappings("⭐=abc"),
            Err("ロールIDは数値で入力してください。".to_string())
        );
        assert_eq!(
            parse_mappings("=100"),
            Err("絵文字とロールIDを確認してください。".to_string())
        );
        assert_eq!(
            parse_mappings("⭐=0"),
            Err("絵文字とロールIDを確認してください。".to_string())
        );
        assert_eq!(
            parse_mappings("⭐=-5"),
            Err("絵文字とロールIDを確認してください。".to_string())
        );
        let many = (0..26)
            .map(|i| format!("e{}={}", i, i + 1))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            parse_mappings(&many),
            Err("リアクションロールは最大25件です。".to_string())
        );
    }

    #[test]
    fn role_allowed_rules() {
        let normal = RoleInfo {
            id: 1,
            position: 3,
            is_default: false,
            managed: false,
        };
        let managed = RoleInfo {
            managed: true,
            ..normal
        };
        assert!(role_allowed(&normal, Some(10)));
        assert!(!role_allowed(&managed, Some(10)));
        assert!(!role_allowed(&normal, Some(3))); // 同位置は >= で不可
        assert!(role_allowed(&normal, None));
    }
}
