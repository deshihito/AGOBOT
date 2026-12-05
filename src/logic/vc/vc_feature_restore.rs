//! VC 各機能の再開用スナップショットの共通形式（vc_feature_restore）。
//!
//! 元: `core/vc/vc_feature_restore.py`。
//!
//! エントリの形式（キー形式・組み立て・解釈）に加え、voice_restore
//! ストアへの実際の読み書きもここで行う。保存先は Python 版と同じ
//! `data/voice_restore.json`（環境変数 `VOICE_RESTORE_DATA_PATH` で
//! 変更可）で、セクションは `vc_features`。永続化の失敗で機能自体は
//! 止めない（Python 版と同じく握ってログだけ残す）。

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

/// エントリから ID 項目を取り出す（配線側の復旧処理用）。
pub fn entry_id(entry: &Json, key: &str) -> Option<u64> {
    match entry.get(key) {
        Some(Json::Int(n)) if *n > 0 => Some(*n as u64),
        _ => None,
    }
}

/// エントリから文字列項目を取り出す（配線側の復旧処理用）。
pub fn entry_str<'a>(entry: &'a Json, key: &str) -> Option<&'a str> {
    match entry.get(key) {
        Some(Json::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// エントリから数値項目を取り出す（配線側の復旧処理用）。
pub fn entry_num(entry: &Json, key: &str) -> Option<f64> {
    match entry.get(key) {
        Some(Json::Int(n)) => Some(*n as f64),
        Some(Json::Num(n)) => Some(*n),
        _ => None,
    }
}

// ---------------------------------------------------------------------
// voice_restore ストアへの永続化（save_feature / clear_feature /
// update_settings / feature_entries の実物。Python 版は voice_restore.py
// の VoiceRestoreStore 経由で data/voice_restore.json に書く）。

use super::voice_restore::{clean_sections, VoiceRestoreStore};
use std::path::PathBuf;
use std::sync::Mutex as StdMutex;

/// ストアファイルのパス（元: voice_restore.default_path）。
pub fn store_path() -> PathBuf {
    std::env::var("VOICE_RESTORE_DATA_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/voice_restore.json"))
}

/// 壁時計の現在時刻（saved_at 用。元: time.time()）。
fn wall_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// このモジュールの Json と voice_restore の Json は同形なので相互変換する。
fn to_store_json(value: &Json) -> super::voice_restore::Json {
    use super::voice_restore::Json as StoreJson;
    match value {
        Json::Null => StoreJson::Null,
        Json::Bool(b) => StoreJson::Bool(*b),
        Json::Int(n) => StoreJson::Int(*n),
        Json::Num(n) => StoreJson::Num(*n),
        Json::Str(s) => StoreJson::Str(s.clone()),
        Json::Arr(items) => StoreJson::Arr(items.iter().map(to_store_json).collect()),
        Json::Obj(pairs) => StoreJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_store_json(v)))
                .collect(),
        ),
    }
}

fn from_store_json(value: &super::voice_restore::Json) -> Json {
    use super::voice_restore::Json as StoreJson;
    match value {
        StoreJson::Null => Json::Null,
        StoreJson::Bool(b) => Json::Bool(*b),
        StoreJson::Int(n) => Json::Int(*n),
        StoreJson::Num(n) => Json::Num(*n),
        StoreJson::Str(s) => Json::Str(s.clone()),
        StoreJson::Arr(items) => Json::Arr(items.iter().map(from_store_json).collect()),
        StoreJson::Obj(pairs) => Json::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), from_store_json(v)))
                .collect(),
        ),
    }
}

fn to_serde_json(value: &Json) -> serde_json::Value {
    match value {
        Json::Null => serde_json::Value::Null,
        Json::Bool(b) => serde_json::Value::Bool(*b),
        Json::Int(n) => serde_json::json!(*n),
        Json::Num(n) => serde_json::json!(*n),
        Json::Str(s) => serde_json::Value::String(s.clone()),
        Json::Arr(items) => serde_json::Value::Array(items.iter().map(to_serde_json).collect()),
        Json::Obj(pairs) => serde_json::Value::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_serde_json(v)))
                .collect(),
        ),
    }
}

fn from_serde_json(value: &serde_json::Value) -> Json {
    match value {
        serde_json::Value::Null => Json::Null,
        serde_json::Value::Bool(b) => Json::Bool(*b),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => Json::Int(i),
            None => Json::Num(n.as_f64().unwrap_or(0.0)),
        },
        serde_json::Value::String(s) => Json::Str(s.clone()),
        serde_json::Value::Array(items) => Json::Arr(items.iter().map(from_serde_json).collect()),
        serde_json::Value::Object(map) => Json::Obj(
            map.iter()
                .map(|(k, v)| (k.clone(), from_serde_json(v)))
                .collect(),
        ),
    }
}

/// ストア全体を読み込む（ファイルが無い・壊れている場合は空）。
fn load_store() -> VoiceRestoreStore {
    let raw = std::fs::read_to_string(store_path())
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .map(|value| from_serde_json(&value))
        .unwrap_or(Json::Null);
    let store_raw = to_store_json(&raw);
    VoiceRestoreStore::from_cleaned(clean_sections(&store_raw), wall_now())
}

/// ストア全体を書き出す（一時ファイル経由の原子的書き換え）。
fn write_store(store: &VoiceRestoreStore) {
    let mut root = Vec::new();
    for name in super::voice_restore::SECTIONS {
        let entries: Vec<(String, Json)> = store
            .section(name)
            .into_iter()
            .map(|(k, v)| (k, from_store_json(&v)))
            .collect();
        root.push((name.to_string(), Json::Obj(entries)));
    }
    let value = to_serde_json(&Json::Obj(root));
    let path = store_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, value.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// プロセス内での読み書きを直列化する（複数機能が同じファイルを触るため）。
static STORE_LOCK: StdMutex<()> = StdMutex::new(());

/// 再開用エントリを保存する（save_feature）。失敗は握る。
pub fn save_feature(feature: &str, guild_id: i64, entry: &Json) {
    let _guard = STORE_LOCK.lock().unwrap();
    let mut store = load_store();
    let payload = with_save_meta(entry, feature, wall_now());
    let key = feature_key(guild_id, feature);
    if store
        .set_entry(SECTION, &key, Some(to_store_json(&payload)), wall_now())
        .is_ok()
    {
        write_store(&store);
    }
}

/// 既存エントリの settings だけを差し替える（update_settings）。
/// エントリが無ければ何もしない。失敗は握る。
pub fn update_settings(feature: &str, guild_id: i64, settings: Json) {
    let _guard = STORE_LOCK.lock().unwrap();
    let mut store = load_store();
    let key = feature_key(guild_id, feature);
    let Some(existing) = store.get_entry(SECTION, &key) else {
        return;
    };
    let mut entry = from_store_json(&existing);
    if let Json::Obj(pairs) = &mut entry {
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == "settings") {
            slot.1 = settings;
        } else {
            pairs.push(("settings".to_string(), settings));
        }
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == "saved_at") {
            slot.1 = Json::Num(wall_now());
        }
    }
    if store
        .set_entry(SECTION, &key, Some(to_store_json(&entry)), wall_now())
        .is_ok()
    {
        write_store(&store);
    }
}

/// 再開用エントリを消す（clear_feature）。失敗は握る。
pub fn clear_feature(feature: &str, guild_id: i64) {
    let _guard = STORE_LOCK.lock().unwrap();
    let mut store = load_store();
    let key = feature_key(guild_id, feature);
    if store.set_entry(SECTION, &key, None, wall_now()).is_ok() {
        write_store(&store);
    }
}

/// 指定機能の保存済みエントリを (guild_id, entry) で返す
/// （feature_entries の永続化版）。
pub fn load_feature_entries(feature: &str) -> Vec<(i64, Json)> {
    let _guard = STORE_LOCK.lock().unwrap();
    let store = load_store();
    let section: Vec<(String, Json)> = store
        .section(SECTION)
        .into_iter()
        .map(|(k, v)| (k, from_store_json(&v)))
        .collect();
    feature_entries(&section, feature)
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

    /// Obj のキー順を正規化する（ストア側 Json はキー順を保持しない
    /// ため、往復照合は順序不問で行う。JSON の意味は同一）。
    fn canonical(value: &Json) -> Json {
        match value {
            Json::Obj(pairs) => {
                let mut pairs: Vec<(String, Json)> = pairs
                    .iter()
                    .map(|(key, value)| (key.clone(), canonical(value)))
                    .collect();
                pairs.sort_by(|a, b| a.0.cmp(&b.0));
                Json::Obj(pairs)
            }
            Json::Arr(items) => Json::Arr(items.iter().map(canonical).collect()),
            other => other.clone(),
        }
    }

    #[test]
    fn json_conversions_roundtrip() {
        let value = obj(&[
            ("n", Json::Int(3)),
            ("f", Json::Num(1.5)),
            ("s", Json::Str("x".into())),
            ("a", Json::Arr(vec![Json::Bool(true), Json::Null])),
        ]);
        assert_eq!(
            canonical(&from_store_json(&to_store_json(&value))),
            canonical(&value)
        );
        assert_eq!(
            canonical(&from_serde_json(&to_serde_json(&value))),
            canonical(&value)
        );
    }
}
