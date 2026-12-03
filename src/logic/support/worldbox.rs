//! WORLD BOX の状態パネル表示とチャンネル連携設定の純粋ロジック。
//! 元: core/support/worldbox/state.py / core/support/worldbox/link.py
//!
//! 対象外: bot_kv の実読み込み、パネルの送信・ボタン配線（Discord 配線）。
//! ここでは表示行の組み立て、連携レコードの解釈と保存形式の組み立て、
//! 国が存在するギルド ID の抽出、状態表示フィールドの組み立てを移植する。
//!
//! Python 版との差分:
//! - parse_nation_guild_ids は set の代わりにソート済み Vec を返す。
//! - isdigit 判定は Rust の Unicode 数値判定で近似する（Python の
//!   str.isdigit は Digit/Decimal 属性のみで、分数などは含まない）。

use super::common::{dump_json, parse_json, py_str, Json};

pub const PROFILES_NS: &str = "worldbox_profiles";
pub const PRESENCE_NS: &str = "worldbox_presence";
pub const SAVE_NS: &str = "worldbox_save";
pub const NATIONS_NS: &str = "worldbox_nations";
pub const UNION_SETTINGS_NS: &str = "worldbox_union_settings";

pub const LINK_MODES: &[&str] = &["global", "channel", "none"];

/// 役職キー → 表示名（原本 ROLE_NAMES）。
pub const ROLE_NAMES: &[(&str, &str)] = &[
    ("free", "自由人"),
    ("blade", "剣士"),
    ("guard", "守護"),
    ("scout", "斥候"),
    ("miner", "採掘者"),
    ("medic", "薬師"),
    ("teleporter", "テレポーター"),
];

/// 役職の表示名（未知のキーは「自由人」）。
pub fn role_name(role: &str) -> &'static str {
    ROLE_NAMES
        .iter()
        .find(|(key, _)| *key == role)
        .map(|(_, name)| *name)
        .unwrap_or("自由人")
}

/// 生値（dict か JSON 文字列）を dict として解釈する（原本 _as_dict）。
pub fn as_dict(raw: &Json) -> Option<Json> {
    match raw {
        Json::Obj(_) => Some(raw.clone()),
        Json::Str(text) => match parse_json(text) {
            Some(v @ Json::Obj(_)) => Some(v),
            _ => None,
        },
        _ => None,
    }
}

/// 数値として読める値（Python の isinstance(value, (int, float))。
/// bool は int のサブクラスなので 1.0 / 0.0 として扱う）。
fn py_number(value: &Json) -> Option<f64> {
    match value {
        Json::Int(n) => Some(*n as f64),
        Json::Num(n) => Some(*n),
        Json::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// Python の int() 変換（0 方向への切り捨て）。
fn py_int(value: f64) -> i64 {
    value.trunc() as i64
}

/// 3 桁区切り（Python の f"{value:,}"）。
fn comma_format(value: i64) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

/// dict のキーを取り、無ければ既定値（Python の dict.get(key, default) の
/// 表示用）。値の表示は f-string 相当（py_str）。
fn display_get(dict: Option<&Json>, key: &str, default: &str) -> String {
    match dict.and_then(|d| d.get(key)) {
        Some(v) => py_str(v),
        None => default.to_string(),
    }
}

/// パネルの表示行を作る（原本 build_state_lines）。データが無い項目は
/// 「なし」と出す。
pub fn build_state_lines(
    user_id: &str,
    balance: Option<i64>,
    profile: Option<&Json>,
    presence: Option<&Json>,
    save: Option<&Json>,
    nation_name: Option<&str>,
    nation_role: Option<&str>,
) -> Vec<String> {
    let mut lines = vec![format!("## WORLD BOX 状態: {user_id}")];
    lines.push(match balance {
        Some(b) => format!("残高: {} コイン", comma_format(b)),
        None => "残高: 取得できませんでした".to_string(),
    });
    let profile = match profile {
        None => {
            lines.push("プロフィール: なし（未プレイ）".to_string());
            return lines;
        }
        Some(p) => p,
    };
    // hp / hunger の既定値は Python では数値 100（キーが無いときだけ）。
    let hp = display_get(Some(profile), "hp", "100");
    let hunger = display_get(Some(profile), "hunger", "100");
    let role_key = match profile.get("role") {
        Some(v) => py_str(v),
        None => "free".to_string(),
    };
    let role = role_name(&role_key);
    let mut rank: i64 = 1;
    let mastery = profile.get("mastery").filter(|m| m.truthy());
    if let Some(mastery @ Json::Obj(_)) = mastery {
        if let Some(entry @ Json::Obj(_)) = mastery.get(&role_key) {
            let xp = entry.get("xp").cloned().unwrap_or(Json::Int(0));
            if let Some(xp) = py_number(&xp) {
                rank = 1 + [30.0, 80.0, 160.0, 300.0]
                    .iter()
                    .filter(|t| xp >= **t)
                    .count() as i64;
            }
        }
    }
    lines.push(format!(
        "HP {hp} / 空腹 {hunger} / 役職 {role}（熟練ランク {rank}）"
    ));
    let mut total: i64 = 0;
    let mut top: Vec<(String, i64)> = Vec::new();
    if let Some(Json::Obj(items)) = profile.get("items") {
        for (item_id, count) in items {
            if let Some(count) = py_number(count) {
                if count > 0.0 {
                    total += py_int(count);
                    top.push((item_id.clone(), py_int(count)));
                }
            }
        }
    }
    top.sort_by_key(|a| std::cmp::Reverse(a.1));
    let top_text = top
        .iter()
        .take(5)
        .map(|(item_id, count)| format!("{item_id}×{count}"))
        .collect::<Vec<_>>()
        .join("、");
    let mut items_line = format!("所持品: 計 {total} 個");
    if !top_text.is_empty() {
        items_line.push_str(&format!("（{top_text}）"));
    }
    lines.push(items_line);
    if presence.is_some() {
        lines.push(format!(
            "現在地: {} ({}, {})",
            display_get(presence, "space", "?"),
            display_get(presence, "x", "?"),
            display_get(presence, "y", "?")
        ));
    } else if save.is_some() {
        lines.push(format!(
            "最終位置: {} ({}, {})",
            display_get(save, "space", "?"),
            display_get(save, "x", "?"),
            display_get(save, "y", "?")
        ));
    } else {
        lines.push("現在地: 不明".to_string());
    }
    match nation_name {
        Some(name) if !name.is_empty() => {
            let role = match nation_role {
                Some(r) if !r.is_empty() => r,
                _ => "国民",
            };
            lines.push(format!("所属ユニオン: {name}（{role}）"));
        }
        _ => lines.push("所属ユニオン: なし".to_string()),
    }
    lines
}

// ---------------------------------------------------------------------
// チャンネル連携（link.py）
// ---------------------------------------------------------------------

/// チャンネル ID の形式（17〜20 桁の数字文字列）か。
pub fn is_channel_id(value: &Json) -> bool {
    match value {
        Json::Str(s) => (17..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

/// 連携設定を (mode, channelId) に解釈する。旧形式 chatChannelId も読む。
/// 不正・未保存は ("none", None)。
pub fn parse_union_link(raw: &Json) -> (String, Option<String>) {
    let none_result = ("none".to_string(), None);
    let data = match as_dict(raw) {
        Some(d) => d,
        None => return none_result,
    };
    let mode = data.get("mode");
    match mode {
        Some(Json::Str(s)) if s == "global" => return ("global".to_string(), None),
        Some(Json::Str(s)) if s == "channel" => {
            if let Some(channel_id) = data.get("channelId") {
                if is_channel_id(channel_id) {
                    if let Json::Str(id) = channel_id {
                        return ("channel".to_string(), Some(id.clone()));
                    }
                }
            }
            return none_result;
        }
        Some(Json::Str(s)) if s == "none" => return none_result,
        _ => {}
    }
    if let Some(legacy) = data.get("chatChannelId") {
        if is_channel_id(legacy) {
            if let Json::Str(id) = legacy {
                return ("channel".to_string(), Some(id.clone()));
            }
        }
    }
    none_result
}

/// イベント通知が有効か（明示的に false でない限り True）。
pub fn parse_union_events(raw: &Json) -> bool {
    let data = match as_dict(raw) {
        Some(d) => d,
        None => return true,
    };
    !matches!(data.get("events"), Some(Json::Bool(false)))
}

/// 保存用レコード（JSON 文字列）を Web 側と同じ形で組み立てる。
/// mode "channel" は正しい形式の channel_id が必須で、無ければ Err。
pub fn build_union_settings_record(
    mode: &str,
    channel_id: Option<&str>,
    now_ms: f64,
    events: Option<bool>,
) -> Result<String, String> {
    if !LINK_MODES.contains(&mode) {
        return Err(format!("未知の連携モードです: '{mode}'"));
    }
    let stored_id = if mode == "channel" {
        match channel_id {
            Some(id) if is_channel_id(&Json::Str(id.to_string())) => Some(id.to_string()),
            _ => return Err("mode 'channel' には正しい形式の channelId が必要です".to_string()),
        }
    } else {
        None
    };
    let mut payload = vec![
        ("mode".to_string(), Json::Str(mode.to_string())),
        (
            "channelId".to_string(),
            match &stored_id {
                Some(id) => Json::Str(id.clone()),
                None => Json::Null,
            },
        ),
        ("updatedAt".to_string(), Json::Int(now_ms.trunc() as i64)),
    ];
    if events == Some(false) {
        payload.push(("events".to_string(), Json::Bool(false)));
    }
    Ok(dump_json(&Json::Obj(payload)))
}

/// Python の str.isdigit の近似。
fn py_isdigit(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_numeric())
}

/// worldbox_nations の "nations" 値から国が存在するギルド ID 集合を取る
/// （ソート済みで返す）。
pub fn parse_nation_guild_ids(raw: &Json) -> Vec<String> {
    let data = match as_dict(raw) {
        Some(d) => d,
        None => return Vec::new(),
    };
    let inner = match data.get("nations") {
        Some(Json::Obj(inner)) => inner,
        _ => return Vec::new(),
    };
    let mut ids: Vec<String> = inner
        .iter()
        .map(|(key, _)| key.clone())
        .filter(|key| py_isdigit(key))
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// このサーバーのグローバルチャット連携チャンネル ID（無ければ None）。
/// global_channel_ids は int / str 混在を Json で受ける。
pub fn global_reuse_channel_id(
    guild_channel_ids: &[u64],
    global_channel_ids: &[Json],
) -> Option<u64> {
    let global_set: Vec<String> = global_channel_ids.iter().map(py_str).collect();
    for channel_id in guild_channel_ids {
        if global_set.contains(&channel_id.to_string()) {
            return Some(*channel_id);
        }
    }
    None
}

/// パネルの状態表示フィールドを組み立てる（原本 build_link_status_fields）。
pub fn build_link_status_fields(
    mode: &str,
    channel_name: Option<&str>,
    global_channel_name: Option<&str>,
    has_nation: bool,
    missing_bot_permissions: &[String],
) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    if mode == "channel" {
        match channel_name {
            Some(name) if !name.is_empty() => {
                fields.push(("状態".to_string(), format!("専用チャンネル連携中: #{name}")))
            }
            _ => fields.push((
                "状態".to_string(),
                "専用チャンネル連携中（連携先チャンネルが見つかりません。削除された可能性があります）".to_string(),
            )),
        }
    } else if mode == "global" {
        match global_channel_name {
            Some(name) if !name.is_empty() => {
                fields.push(("状態".to_string(), format!("グローバルチャット流用中: #{name}")))
            }
            _ => fields.push((
                "状態".to_string(),
                "グローバルチャット流用中（このサーバーのグローバルチャット連携チャンネルが見つかりません）".to_string(),
            )),
        }
    } else {
        fields.push(("状態".to_string(), "未連携".to_string()));
    }
    if !has_nation {
        fields.push((
            "WORLD BOX の国".to_string(),
            "まだ建国されていません（連携設定は保存され、建国後にそのまま有効になります）"
                .to_string(),
        ));
    }
    if !missing_bot_permissions.is_empty() {
        fields.push((
            "Bot の権限".to_string(),
            format!(
                "連携先チャンネルで足りない権限: {}",
                missing_bot_permissions.join("、")
            ),
        ));
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn as_dict_matches_python() {
        assert_eq!(
            as_dict(&obj(vec![("a", Json::Int(1))])),
            Some(obj(vec![("a", Json::Int(1))]))
        );
        assert_eq!(
            as_dict(&Json::Str("{\"a\": 1}".into())),
            Some(obj(vec![("a", Json::Int(1))]))
        );
        assert_eq!(as_dict(&Json::Str("[1]".into())), None);
        assert_eq!(as_dict(&Json::Str("{x".into())), None);
        assert_eq!(as_dict(&Json::Int(5)), None);
        assert_eq!(as_dict(&Json::Null), None);
    }

    #[test]
    fn build_state_lines_match_python() {
        let lines = build_state_lines("42", None, None, None, None, None, None);
        assert_eq!(
            lines,
            [
                "## WORLD BOX 状態: 42",
                "残高: 取得できませんでした",
                "プロフィール: なし（未プレイ）",
            ]
        );

        let profile = obj(vec![
            ("hp", Json::Int(80)),
            ("hunger", Json::Int(55)),
            ("role", Json::Str("miner".into())),
            (
                "mastery",
                obj(vec![("miner", obj(vec![("xp", Json::Int(170))]))]),
            ),
            (
                "items",
                obj(vec![
                    ("wood", Json::Int(3)),
                    ("stone", Json::Int(10)),
                    ("gem", Json::Int(10)),
                    ("food", Json::Int(1)),
                    ("ore", Json::Int(2)),
                    ("junk", Json::Int(0)),
                    ("x", Json::Int(5)),
                ]),
            ),
        ]);
        let presence = obj(vec![
            ("space", Json::Str("field".into())),
            ("x", Json::Int(3)),
            ("y", Json::Int(-2)),
        ]);
        let lines = build_state_lines(
            "42",
            Some(1234567),
            Some(&profile),
            Some(&presence),
            None,
            Some("テスト国"),
            Some("王"),
        );
        assert_eq!(
            lines,
            [
                "## WORLD BOX 状態: 42",
                "残高: 1,234,567 コイン",
                "HP 80 / 空腹 55 / 役職 採掘者（熟練ランク 4）",
                "所持品: 計 31 個（stone×10、gem×10、x×5、wood×3、ore×2）",
                "現在地: field (3, -2)",
                "所属ユニオン: テスト国（王）",
            ]
        );

        let profile2 = obj(vec![
            ("role", Json::Str("unknown_role".into())),
            ("mastery", Json::Str("junk".into())),
            ("items", Json::Str("junk".into())),
        ]);
        let save = obj(vec![("space", Json::Str("cave".into()))]);
        let lines = build_state_lines(
            "7",
            Some(0),
            Some(&profile2),
            None,
            Some(&save),
            Some(""),
            None,
        );
        assert_eq!(
            lines,
            [
                "## WORLD BOX 状態: 7",
                "残高: 0 コイン",
                "HP 100 / 空腹 100 / 役職 自由人（熟練ランク 1）",
                "所持品: 計 0 個",
                "最終位置: cave (?, ?)",
                "所属ユニオン: なし",
            ]
        );
    }

    #[test]
    fn mastery_rank_edges_match_python() {
        let line_for_xp = |xp: Json| {
            let profile = obj(vec![
                ("role", Json::Str("blade".into())),
                ("mastery", obj(vec![("blade", obj(vec![("xp", xp)]))])),
                ("items", obj(vec![])),
            ]);
            build_state_lines("u", Some(1), Some(&profile), None, None, None, None)[2].clone()
        };
        assert!(line_for_xp(Json::Int(0)).contains("熟練ランク 1"));
        assert!(line_for_xp(Json::Int(29)).contains("熟練ランク 1"));
        assert!(line_for_xp(Json::Int(30)).contains("熟練ランク 2"));
        assert!(line_for_xp(Json::Int(80)).contains("熟練ランク 3"));
        assert!(line_for_xp(Json::Int(160)).contains("熟練ランク 4"));
        assert!(line_for_xp(Json::Int(300)).contains("熟練ランク 5"));
        assert!(line_for_xp(Json::Int(1000)).contains("熟練ランク 5"));
        assert!(line_for_xp(Json::Str("abc".into())).contains("熟練ランク 1"));
    }

    #[test]
    fn is_channel_id_matches_python() {
        let check = |v: Json| is_channel_id(&v);
        assert!(check(Json::Str("12345678901234567".into())));
        assert!(check(Json::Str("12345678901234567890".into())));
        assert!(!check(Json::Str("1234567890123456".into())));
        assert!(!check(Json::Str("123456789012345678901".into())));
        assert!(!check(Json::Str("abc45678901234567".into())));
        assert!(!check(Json::Int(123456789012345678)));
        assert!(!check(Json::Str(String::new())));
        assert!(!check(Json::Null));
    }

    #[test]
    fn parse_union_link_matches_python() {
        let none_result = ("none".to_string(), None);
        assert_eq!(parse_union_link(&Json::Null), none_result);
        assert_eq!(parse_union_link(&Json::Str("{oops".into())), none_result);
        assert_eq!(
            parse_union_link(&obj(vec![
                ("mode", Json::Str("global".into())),
                ("channelId", Json::Str("12345678901234567".into())),
            ])),
            ("global".to_string(), None)
        );
        assert_eq!(
            parse_union_link(&obj(vec![
                ("mode", Json::Str("channel".into())),
                ("channelId", Json::Str("12345678901234567".into())),
            ])),
            ("channel".to_string(), Some("12345678901234567".to_string()))
        );
        assert_eq!(
            parse_union_link(&obj(vec![
                ("mode", Json::Str("channel".into())),
                ("channelId", Json::Str("123".into())),
            ])),
            none_result
        );
        assert_eq!(
            parse_union_link(&obj(vec![("mode", Json::Str("channel".into()))])),
            none_result
        );
        assert_eq!(
            parse_union_link(&obj(vec![
                ("mode", Json::Str("none".into())),
                ("channelId", Json::Str("12345678901234567".into())),
            ])),
            none_result
        );
        assert_eq!(
            parse_union_link(&obj(vec![(
                "chatChannelId",
                Json::Str("123456789012345678".into())
            ),])),
            (
                "channel".to_string(),
                Some("123456789012345678".to_string())
            )
        );
        assert_eq!(
            parse_union_link(&obj(vec![
                ("mode", Json::Str("weird".into())),
                ("chatChannelId", Json::Str("123456789012345678".into())),
            ])),
            (
                "channel".to_string(),
                Some("123456789012345678".to_string())
            )
        );
        assert_eq!(
            parse_union_link(&Json::Str("{\"mode\": \"global\"}".into())),
            ("global".to_string(), None)
        );
    }

    #[test]
    fn union_events_and_record_match_python() {
        assert!(parse_union_events(&Json::Null));
        assert!(parse_union_events(&obj(vec![])));
        assert!(!parse_union_events(&obj(vec![(
            "events",
            Json::Bool(false)
        )])));
        assert!(parse_union_events(&obj(vec![("events", Json::Int(0))])));
        assert!(parse_union_events(&obj(vec![("events", Json::Bool(true))])));

        assert_eq!(
            build_union_settings_record("global", Some("12345678901234567"), 1700000000000.0, None)
                .unwrap(),
            "{\"mode\": \"global\", \"channelId\": null, \"updatedAt\": 1700000000000}"
        );
        assert_eq!(
            build_union_settings_record("channel", Some("12345678901234567"), 5.0, None).unwrap(),
            "{\"mode\": \"channel\", \"channelId\": \"12345678901234567\", \"updatedAt\": 5}"
        );
        assert_eq!(
            build_union_settings_record("channel", Some("12345678901234567"), 5.0, Some(false)).unwrap(),
            "{\"mode\": \"channel\", \"channelId\": \"12345678901234567\", \"updatedAt\": 5, \"events\": false}"
        );
        // events=true は保存形式に含まれない
        assert_eq!(
            build_union_settings_record("channel", Some("12345678901234567"), 5.0, Some(true))
                .unwrap(),
            "{\"mode\": \"channel\", \"channelId\": \"12345678901234567\", \"updatedAt\": 5}"
        );
        assert_eq!(
            build_union_settings_record("none", None, 5.9, None).unwrap(),
            "{\"mode\": \"none\", \"channelId\": null, \"updatedAt\": 5}"
        );
        assert_eq!(
            build_union_settings_record("weird", None, 5.0, None).unwrap_err(),
            "未知の連携モードです: 'weird'"
        );
        assert_eq!(
            build_union_settings_record("channel", None, 5.0, None).unwrap_err(),
            "mode 'channel' には正しい形式の channelId が必要です"
        );
    }

    #[test]
    fn nation_guild_ids_and_reuse_match_python() {
        assert_eq!(parse_nation_guild_ids(&Json::Null), Vec::<String>::new());
        let raw = obj(vec![(
            "nations",
            obj(vec![
                ("123", obj(vec![])),
                ("abc", obj(vec![])),
                ("0045", obj(vec![])),
            ]),
        )]);
        assert_eq!(parse_nation_guild_ids(&raw), ["0045", "123"]);
        assert_eq!(
            parse_nation_guild_ids(&obj(vec![("nations", Json::Arr(vec![Json::Int(1)]))])),
            Vec::<String>::new()
        );
        assert_eq!(
            parse_nation_guild_ids(&Json::Str("{\"nations\": {\"77\": {}}}".into())),
            ["77"]
        );
        assert_eq!(
            global_reuse_channel_id(
                &[111, 222],
                &[Json::Str("222".into()), Json::Str("333".into())]
            ),
            Some(222)
        );
        assert_eq!(
            global_reuse_channel_id(&[111, 222], &[Json::Int(222)]),
            Some(222)
        );
        assert_eq!(
            global_reuse_channel_id(&[111], &[Json::Str("999".into())]),
            None
        );
        assert_eq!(global_reuse_channel_id(&[111], &[]), None);
    }

    #[test]
    fn link_status_fields_match_python() {
        assert_eq!(
            build_link_status_fields("channel", Some("雑談"), None, true, &[]),
            vec![(
                "状態".to_string(),
                "専用チャンネル連携中: #雑談".to_string()
            )]
        );
        assert_eq!(
            build_link_status_fields(
                "channel", None, None, false,
                &["発言".to_string(), "埋め込み".to_string()]),
            vec![
                ("状態".to_string(),
                 "専用チャンネル連携中（連携先チャンネルが見つかりません。削除された可能性があります）".to_string()),
                ("WORLD BOX の国".to_string(),
                 "まだ建国されていません（連携設定は保存され、建国後にそのまま有効になります）".to_string()),
                ("Bot の権限".to_string(), "連携先チャンネルで足りない権限: 発言、埋め込み".to_string()),
            ]
        );
        assert_eq!(
            build_link_status_fields("global", None, Some("全体"), true, &[]),
            vec![(
                "状態".to_string(),
                "グローバルチャット流用中: #全体".to_string()
            )]
        );
        assert_eq!(
            build_link_status_fields("global", None, None, true, &[]),
            vec![("状態".to_string(),
                  "グローバルチャット流用中（このサーバーのグローバルチャット連携チャンネルが見つかりません）".to_string())]
        );
        assert_eq!(
            build_link_status_fields("none", None, None, true, &[]),
            vec![("状態".to_string(), "未連携".to_string())]
        );
    }
}
