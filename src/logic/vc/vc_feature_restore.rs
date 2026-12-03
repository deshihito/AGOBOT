//! VC 各機能の再開用スナップショットの共通形式（vc_feature_restore）。
//!
//! 元: `core/vc/vc_feature_restore.py`。
//!
//! 対象外: voice_restore ストアへの実際の読み書き（ここではキー形式・
//! エントリの組み立てと解釈だけを移植する）。

/// voice_restore のセクション名。
pub const SECTION: &str = "vc_features";

/// 最小限の JSON 値（エントリの値）。
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn is_obj(&self) -> bool {
        matches!(self, Json::Obj(_))
    }
}

/// 保存キー `"<guild_id>:<feature>"`（_key）。
pub fn feature_key(guild_id: i64, feature: &str) -> String {
    format!("{guild_id}:{feature}")
}

/// 指定機能の保存済みエントリを (guild_id, entry) で返す
/// （feature_entries）。接尾辞が一致し、guild_id が数値化できる
/// キーだけを対象にし、dict でない値は読み飛ばす。
pub fn feature_entries(section: &[(String, Json)], feature: &str) -> Vec<(i64, Json)> {
    let suffix = format!(":{feature}");
    let mut out = Vec::new();
    for (key, value) in section {
        if !value.is_obj() || !key.ends_with(&suffix) {
            continue;
        }
        let prefix = &key[..key.len() - suffix.len()];
        if let Ok(guild_id) = prefix.trim().parse::<i64>() {
            out.push((guild_id, value.clone()));
        }
    }
    out
}

/// エントリの利用者（id / 表示名 / 名前）。
#[derive(Debug, Clone, Copy)]
pub struct EntryUser<'a> {
    pub id: Option<u64>,
    pub display_name: Option<&'a str>,
    pub name: Option<&'a str>,
}

/// 各 cog が開始時に保存する共通形式のエントリを作る（build_entry）。
/// user_name は display_name 優先。
pub fn build_entry(
    voice_channel_id: Option<u64>,
    text_channel_id: Option<u64>,
    user: Option<EntryUser>,
    settings: Json,
) -> Json {
    let (user_id, user_name) = match user {
        Some(u) => (
            u.id.map(|id| Json::Int(id as i64)).unwrap_or(Json::Null),
            u.display_name
                .or(u.name)
                .map(|n| Json::Str(n.to_string()))
                .unwrap_or(Json::Null),
        ),
        None => (Json::Null, Json::Null),
    };
    Json::Obj(vec![
        (
            "voice_channel_id".into(),
            voice_channel_id
                .map(|id| Json::Int(id as i64))
                .unwrap_or(Json::Null),
        ),
        (
            "text_channel_id".into(),
            text_channel_id
                .map(|id| Json::Int(id as i64))
                .unwrap_or(Json::Null),
        ),
        ("user_id".into(), user_id),
        ("user_name".into(), user_name),
        ("settings".into(), settings),
    ])
}

/// 保存時に feature と saved_at を付けた形にする（save_feature の payload）。
pub fn with_save_meta(entry: &Json, feature: &str, saved_at: f64) -> Json {
    let mut pairs = match entry {
        Json::Obj(pairs) => pairs.clone(),
        _ => Vec::new(),
    };
    pairs.retain(|(k, _)| k != "feature" && k != "saved_at");
    pairs.push(("feature".into(), Json::Str(feature.to_string())));
    pairs.push(("saved_at".into(), Json::Num(saved_at)));
    Json::Obj(pairs)
}

/// VC に Bot 以外の人が 1 人でもいるか（has_humans）。
/// 引数はメンバーごとの「Bot かどうか」。
pub fn has_humans(member_is_bot: &[bool]) -> bool {
    member_is_bot.iter().any(|&is_bot| !is_bot)
}

/// 開始者が見つからない場合の代替名（resolve_user の fallback）。
pub fn fallback_user_name(user_name: Option<&str>) -> &str {
    user_name.unwrap_or("だれか")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: &[(&str, Json)]) -> Json {
        Json::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    }

    #[test]
    fn key_and_entries() {
        // Python 原本のオラクル
        assert_eq!(feature_key(123, "music"), "123:music");
        let section = vec![
            ("111:rec".to_string(), obj(&[("settings", obj(&[]))])),
            ("222:rec".to_string(), obj(&[("settings", obj(&[]))])),
            ("333:music".to_string(), obj(&[])),
            ("bad:rec".to_string(), obj(&[])),
            ("444:rec".to_string(), Json::Str("not-a-dict".into())),
        ];
        let entries = feature_entries(&section, "rec");
        let ids: Vec<i64> = entries.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [111, 222]);
        assert!(feature_entries(&section, "karaoke").is_empty());
    }

    #[test]
    fn build_and_meta() {
        // Python 原本のオラクル
        let entry = build_entry(
            Some(1),
            Some(2),
            Some(EntryUser {
                id: Some(42),
                display_name: Some("表示名"),
                name: Some("name"),
            }),
            obj(&[("a", Json::Int(1))]),
        );
        assert_eq!(entry.get("voice_channel_id"), Some(&Json::Int(1)));
        assert_eq!(entry.get("text_channel_id"), Some(&Json::Int(2)));
        assert_eq!(entry.get("user_id"), Some(&Json::Int(42)));
        assert_eq!(
            entry.get("user_name"),
            Some(&Json::Str("表示名".to_string()))
        );
        // display_name が無ければ name
        let entry2 = build_entry(
            None,
            None,
            Some(EntryUser {
                id: None,
                display_name: None,
                name: Some("name"),
            }),
            obj(&[]),
        );
        assert_eq!(
            entry2.get("user_name"),
            Some(&Json::Str("name".to_string()))
        );
        assert_eq!(entry2.get("user_id"), Some(&Json::Null));
        let saved = with_save_meta(&entry, "rec", 123.0);
        assert_eq!(saved.get("feature"), Some(&Json::Str("rec".to_string())));
        assert_eq!(saved.get("saved_at"), Some(&Json::Num(123.0)));
        // has_humans（オラクル: 人がいる→true、全 Bot→false）
        assert!(has_humans(&[true, false]));
        assert!(!has_humans(&[true, true]));
        assert!(!has_humans(&[]));
        assert_eq!(fallback_user_name(None), "だれか");
        assert_eq!(fallback_user_name(Some("誰々")), "誰々");
    }
}
