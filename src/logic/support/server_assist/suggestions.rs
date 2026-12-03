//! 提案箱の純粋ロジック。
//! 元: core/support/server_assist/features/suggestions.py
//!
//! 設定の正規化、投票の適用（賛成/反対の付け替えと上限）、Embed 用の
//! 表示データの組み立てを移植する。KVStore への実保存とパネル配線は対象外。
//!
//! Python 版との差分: channel_id は bool を除く `isinstance(int)` 判定
//! のため `as_int` で再現する。

use super::{py_str, setting_bool, truncate_chars, Json};

pub const KEY: &str = "suggestions";
pub const LABEL: &str = "提案箱";
pub const DESCRIPTION: &str = "サーバーへの提案を募集し、賛成・反対の票を集めます。";
pub const ORDER: u32 = 60;

/// 賛成・反対それぞれの上限。
pub const MAX_VOTES: usize = 500;

/// 提案箱の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestionsSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
pub fn settings(raw: &Json) -> SuggestionsSettings {
    SuggestionsSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int()),
    }
}

/// 投票の適用結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoteOutcome {
    /// 投票が適用された（新しい賛成・反対のユーザー ID 列）。
    Applied { up: Vec<i64>, down: Vec<i64> },
    /// 上限に達していて適用できなかった（エラー文言）。
    Rejected(&'static str),
}

/// `handle_vote` の投票適用: 自分の票を両方から外し、反対側にいた
/// 場合だけ選んだ側へ付け直す。既に同じ側に投票済みの場合は票が
/// 取り消される（トグル）。新規投票で上限（500件）に達している
/// 場合は Rejected。
pub fn apply_vote(up: &[i64], down: &[i64], user_id: i64, action: &str) -> VoteOutcome {
    let was_up = up.contains(&user_id);
    let was_down = down.contains(&user_id);
    let mut up: Vec<i64> = up.iter().copied().filter(|v| *v != user_id).collect();
    let mut down: Vec<i64> = down.iter().copied().filter(|v| *v != user_id).collect();
    if action == "up" && !was_up && up.len() >= MAX_VOTES {
        return VoteOutcome::Rejected("賛成票が上限（500件）に達しています。");
    }
    if action == "down" && !was_down && down.len() >= MAX_VOTES {
        return VoteOutcome::Rejected("反対票が上限（500件）に達しています。");
    }
    if action == "up" && !was_up {
        up.push(user_id);
    } else if action == "down" && !was_down {
        down.push(user_id);
    }
    up.truncate(MAX_VOTES);
    down.truncate(MAX_VOTES);
    VoteOutcome::Applied { up, down }
}

/// Embed の表示データ（title / description / fields / footer）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedData {
    pub title: String,
    pub description: String,
    pub fields: Vec<(String, String, bool)>,
    pub footer: String,
}

/// パネル Embed（`build_panel_embed`）の表示データ。
pub fn panel_embed() -> EmbedData {
    EmbedData {
        title: "提案箱".to_string(),
        description: "サーバーへの提案を募集しています。\n投稿された提案には、誰でも賛成・反対を投票できます。"
            .to_string(),
        fields: Vec::new(),
        footer: String::new(),
    }
}

fn entry_str(entry: &Json, key: &str) -> String {
    // Python の `str(entry.get(key) or "")`（falsy なら空文字）
    match entry.get(key) {
        Some(v) if v.truthy() => py_str(v),
        _ => String::new(),
    }
}

fn vote_count(entry: &Json, key: &str) -> usize {
    match entry.get(key) {
        Some(Json::Arr(items)) => items.len(),
        _ => 0,
    }
}

/// `build_embed`: 提案エントリから表示データを組み立てる。
pub fn entry_embed(entry: &Json) -> EmbedData {
    let title_raw = entry.get("title");
    let title = match title_raw {
        Some(v) if v.truthy() => py_str(v),
        _ => "提案".to_string(),
    };
    let status_raw = entry.get("status");
    let status = match status_raw {
        Some(v) if v.truthy() => py_str(v),
        _ => "受付中".to_string(),
    };
    let author_raw = entry.get("author_name");
    let author = match author_raw {
        Some(v) if v.truthy() => py_str(v),
        _ => "メンバー".to_string(),
    };
    EmbedData {
        title: truncate_chars(&title, 256),
        description: truncate_chars(&entry_str(entry, "body"), 4000),
        fields: vec![
            (
                "賛成".to_string(),
                vote_count(entry, "up").to_string(),
                true,
            ),
            (
                "反対".to_string(),
                vote_count(entry, "down").to_string(),
                true,
            ),
            ("状態".to_string(), status, true),
        ],
        footer: truncate_chars(&format!("提案者: {}", author), 2048),
    }
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(77)),
        ]));
        assert_eq!(
            s,
            SuggestionsSettings {
                enabled: true,
                channel_id: Some(77)
            }
        );
        // bool の channel_id は Python 版では None（isinstance から bool を除外）
        let s = settings(&obj(vec![("channel_id", Json::Bool(true))]));
        assert_eq!(s.channel_id, None);
        assert!(!s.enabled);
    }

    #[test]
    fn apply_vote_switches_and_removes() {
        // 新規の賛成
        assert_eq!(
            apply_vote(&[1, 2], &[3], 9, "up"),
            VoteOutcome::Applied {
                up: vec![1, 2, 9],
                down: vec![3]
            }
        );
        // 反対 → 賛成への付け替え
        assert_eq!(
            apply_vote(&[1], &[9], 9, "up"),
            VoteOutcome::Applied {
                up: vec![1, 9],
                down: vec![]
            }
        );
        // 同じ側への再投票は自分の票を取り消す（トグル）
        assert_eq!(
            apply_vote(&[1, 9], &[], 9, "up"),
            VoteOutcome::Applied {
                up: vec![1],
                down: vec![]
            }
        );
        // 上限到達時は Rejected（既存の自分の票がある場合は付け替えなので通る）
        let full: Vec<i64> = (0..500).collect();
        assert_eq!(
            apply_vote(&full, &[], 9999, "up"),
            VoteOutcome::Rejected("賛成票が上限（500件）に達しています。")
        );
        let mut mine = full.clone();
        mine[0] = 9999;
        match apply_vote(&mine, &[], 9999, "up") {
            VoteOutcome::Applied { up, .. } => assert_eq!(up.len(), 499),
            other => panic!("expected Applied, got {:?}", other),
        }
        assert_eq!(
            apply_vote(&[], &full, 9999, "down"),
            VoteOutcome::Rejected("反対票が上限（500件）に達しています。")
        );
    }

    #[test]
    fn entry_embed_matches_oracle() {
        let entry = obj(vec![
            ("title", Json::Str("提案タイトル".into())),
            ("body", Json::Str("本文".into())),
            ("up", Json::Arr(vec![Json::Int(1), Json::Int(2)])),
            ("down", Json::Arr(vec![Json::Int(3)])),
            ("status", Json::Str("受付中".into())),
            ("author_name", Json::Str("太郎".into())),
        ]);
        let e = entry_embed(&entry);
        assert_eq!(e.title, "提案タイトル");
        assert_eq!(e.description, "本文");
        assert_eq!(
            e.fields,
            vec![
                ("賛成".to_string(), "2".to_string(), true),
                ("反対".to_string(), "1".to_string(), true),
                ("状態".to_string(), "受付中".to_string(), true),
            ]
        );
        assert_eq!(e.footer, "提案者: 太郎");

        let e = entry_embed(&obj(vec![]));
        assert_eq!(e.title, "提案");
        assert_eq!(e.description, "");
        assert_eq!(e.fields[0].1, "0");
        assert_eq!(e.fields[2].1, "受付中");
        assert_eq!(e.footer, "提案者: メンバー");
    }

    #[test]
    fn panel_embed_matches_oracle() {
        let e = panel_embed();
        assert_eq!(e.title, "提案箱");
        assert_eq!(
            e.description,
            "サーバーへの提案を募集しています。\n投稿された提案には、誰でも賛成・反対を投票できます。"
        );
    }
}
