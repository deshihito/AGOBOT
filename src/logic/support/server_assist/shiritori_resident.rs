//! 常駐しりとりの純粋ロジック。
//! 元: core/support/server_assist/features/shiritori_resident.py
//!
//! チャンネルごとのチェーン状態の正規化と、1発言をチェーンへ適用する
//! 判定（`apply_word`）を移植する。判定ルール本体は game/shiritori の
//! 移植（is_kana_word / normalize / check_answer）をそのまま使う。
//! 設定の実保存とメッセージへの反応は対象外。

use super::starboard::parse_py_int;
use super::{setting_bool, Json};
use crate::logic::game::shiritori::{check_answer, is_kana_word, normalize, CheckResult};
use std::collections::HashSet;

pub const KEY: &str = "shiritori_resident";
pub const LABEL: &str = "常駐しりとり";
pub const DESCRIPTION: &str = "指定チャンネルの発言がそのまましりとりの手になる常駐モードです。";
pub const ORDER: u32 = 145;

pub const MAX_CHANNELS: usize = 5;

/// チャンネル1つ分のチェーン状態（`_empty_state` / `_normalize_state`）。
/// players は Python の dict と同じく挿入順を保つため Vec で持つ。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShiritoriState {
    pub last_word: Option<String>,
    pub used: Vec<String>,
    pub chain: i64,
    pub best: i64,
    pub breaks: i64,
    pub players: Vec<(String, i64)>,
}

/// `_normalize_state`: 保存済みの状態を正規化する。
/// 数値フィールドは bool を除く非負の整数だけを通し、players は
/// 正の整数カウントだけを残す。
pub fn normalize_state(raw: &Json) -> ShiritoriState {
    let mut state = ShiritoriState::default();
    if !matches!(raw, Json::Obj(_)) {
        return state;
    }
    if let Some(Json::Str(word)) = raw.get("last_word") {
        if !word.is_empty() {
            state.last_word = Some(word.clone());
        }
    }
    if let Some(Json::Arr(words)) = raw.get("used") {
        state.used = words
            .iter()
            .filter_map(|w| match w {
                Json::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect();
    }
    for (key, slot) in [
        ("chain", &mut state.chain),
        ("best", &mut state.best),
        ("breaks", &mut state.breaks),
    ] {
        if let Some(v) = raw.get(key).and_then(|v| v.as_int()) {
            if v >= 0 {
                *slot = v;
            }
        }
    }
    if let Some(Json::Obj(pairs)) = raw.get("players") {
        for (user_id, count) in pairs {
            if let Some(v) = count.as_int() {
                if v > 0 {
                    state.players.push((user_id.clone(), v));
                }
            }
        }
    }
    state
}

/// 常駐しりとりの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiritoriResidentSettings {
    pub enabled: bool,
    pub channels: Vec<(i64, ShiritoriState)>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// チャンネル ID を整数化できない項目は読み飛ばし、最大5件まで。
pub fn settings(raw: &Json) -> ShiritoriResidentSettings {
    let mut channels: Vec<(i64, ShiritoriState)> = Vec::new();
    if let Some(Json::Obj(pairs)) = raw.get("channels") {
        for (raw_id, state) in pairs {
            if let Some(channel_id) = parse_py_int(raw_id) {
                channels.push((channel_id, normalize_state(state)));
            }
        }
    }
    channels.truncate(MAX_CHANNELS);
    ShiritoriResidentSettings {
        enabled: setting_bool(raw, "enabled"),
        channels,
    }
}

/// `_serialize`: 保存形式（文字列キー）に戻す。
pub fn serialize_channels(channels: &[(i64, ShiritoriState)]) -> Vec<(String, ShiritoriState)> {
    channels
        .iter()
        .map(|(id, state)| (id.to_string(), state.clone()))
        .collect()
}

/// `apply_word` の結果種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyKind {
    /// かな言葉でない（通常の会話として無視）
    Ignore,
    /// チェーン開始
    Start,
    /// チェーン継続
    Accept,
    /// チェーン終了
    Break,
}

/// `apply_word`: 1発言をチェーンへ適用する。
/// 戻り値は (種別, 理由, 達成したチェーン長)。
/// `ignore` のときだけ状態は変わらない。
pub fn apply_word(
    state: &mut ShiritoriState,
    word: &str,
    user_id: i64,
) -> (ApplyKind, String, i64) {
    let text = word.trim();
    if !is_kana_word(text) {
        return (ApplyKind::Ignore, String::new(), 0);
    }
    let norm = normalize(text);
    if state.last_word.is_none() {
        if norm.ends_with('ん') {
            state.breaks += 1;
            return (
                ApplyKind::Break,
                "「ん」で終わる言葉では始められません".to_string(),
                0,
            );
        }
        state.last_word = Some(text.to_string());
        state.used = vec![norm];
        state.chain = 1;
        state.best = state.best.max(1);
        count_player(state, user_id);
        return (ApplyKind::Start, String::new(), 1);
    }
    let prev = state.last_word.clone().unwrap_or_default();
    let used: HashSet<String> = state.used.iter().cloned().collect();
    let (result, reason) = check_answer(Some(&prev), text, &used);
    if result == CheckResult::Ok {
        state.last_word = Some(text.to_string());
        state.used.push(norm);
        state.chain += 1;
        state.best = state.best.max(state.chain);
        count_player(state, user_id);
        return (ApplyKind::Accept, String::new(), state.chain);
    }
    let achieved = state.chain;
    state.best = state.best.max(achieved);
    state.last_word = None;
    state.used.clear();
    state.chain = 0;
    state.breaks += 1;
    (ApplyKind::Break, reason, achieved)
}

/// `_count_player`: 発言者の手数を数える。
fn count_player(state: &mut ShiritoriState, user_id: i64) {
    let key = user_id.to_string();
    if let Some(slot) = state.players.iter_mut().find(|(id, _)| *id == key) {
        slot.1 += 1;
    } else {
        state.players.push((key, 1));
    }
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn normalize_state_matches_oracle() {
        assert_eq!(normalize_state(&Json::Null), ShiritoriState::default());
        assert_eq!(normalize_state(&obj(vec![])), ShiritoriState::default());
        let raw = obj(vec![
            ("last_word", Json::Str("りんご".into())),
            (
                "used",
                Json::Arr(vec![
                    Json::Str("a".into()),
                    Json::Int(3),
                    Json::Str("b".into()),
                ]),
            ),
            ("chain", Json::Int(-2)),
            ("best", Json::Int(5)),
            ("breaks", Json::Bool(true)),
        ]);
        let s = normalize_state(&raw);
        assert_eq!(s.last_word.as_deref(), Some("りんご"));
        assert_eq!(s.used, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(s.chain, 0); // 負数は 0
        assert_eq!(s.best, 5);
        assert_eq!(s.breaks, 0); // bool は通らない
    }

    #[test]
    fn settings_matches_oracle() {
        let raw = obj(vec![
            ("enabled", Json::Bool(true)),
            (
                "channels",
                obj(vec![
                    (
                        "100",
                        obj(vec![
                            ("last_word", Json::Str("りんご".into())),
                            ("used", Json::Arr(vec![Json::Str("りんご".into())])),
                            ("chain", Json::Int(3)),
                            ("best", Json::Int(5)),
                            ("breaks", Json::Int(1)),
                            (
                                "players",
                                obj(vec![
                                    ("7", Json::Int(2)),
                                    ("8", Json::Int(0)),
                                    ("9", Json::Int(-1)),
                                    ("10", Json::Bool(true)),
                                ]),
                            ),
                        ]),
                    ),
                    ("bad", obj(vec![("chain", Json::Int(1))])),
                    ("200", Json::Str("junk".into())),
                ]),
            ),
        ]);
        let s = settings(&raw);
        assert!(s.enabled);
        assert_eq!(s.channels.len(), 2);
        assert_eq!(s.channels[0].0, 100);
        assert_eq!(s.channels[0].1.chain, 3);
        assert_eq!(s.channels[0].1.players, vec![("7".to_string(), 2)]);
        assert_eq!(s.channels[1].0, 200);
        assert_eq!(s.channels[1].1, ShiritoriState::default());
    }

    #[test]
    fn apply_word_flow_matches_oracle() {
        let mut state = ShiritoriState::default();
        // 開始
        let (kind, reason, achieved) = apply_word(&mut state, "りんご", 7);
        assert_eq!((kind, reason.as_str(), achieved), (ApplyKind::Start, "", 1));
        assert_eq!(state.last_word.as_deref(), Some("りんご"));
        assert_eq!(state.chain, 1);
        assert_eq!(state.players, vec![("7".to_string(), 1)]);
        // 継続
        let (kind, _, achieved) = apply_word(&mut state, "ごりら", 8);
        assert_eq!((kind, achieved), (ApplyKind::Accept, 2));
        assert_eq!(state.best, 2);
        // 頭文字が違うとチェーン終了（理由つき）
        let (kind, reason, achieved) = apply_word(&mut state, "すし", 8);
        assert_eq!(kind, ApplyKind::Break);
        assert_eq!(reason, "「ら」から始まる言葉で答えてください。");
        assert_eq!(achieved, 2);
        assert_eq!(state.last_word, None);
        assert_eq!(state.chain, 0);
        assert_eq!(state.breaks, 1);
        assert_eq!(state.best, 2);
    }

    #[test]
    fn apply_word_edge_cases_match_oracle() {
        // 「ん」で終わる言葉では始められない
        let mut state = ShiritoriState::default();
        let (kind, reason, achieved) = apply_word(&mut state, "ぱん", 7);
        assert_eq!(kind, ApplyKind::Break);
        assert_eq!(reason, "「ん」で終わる言葉では始められません");
        assert_eq!(achieved, 0);
        assert_eq!(state.breaks, 1);
        assert_eq!(state.last_word, None);

        // 「ん」で終わるとチェーン終了
        let mut state = ShiritoriState::default();
        apply_word(&mut state, "すし", 7);
        let (kind, reason, achieved) = apply_word(&mut state, "しんぶん", 7);
        assert_eq!(kind, ApplyKind::Break);
        assert_eq!(reason, "「ん」で終わりました");
        assert_eq!(achieved, 1);

        // かな言葉でないものは無視（状態不変）
        let mut state = ShiritoriState::default();
        assert_eq!(apply_word(&mut state, "abc123", 7).0, ApplyKind::Ignore);
        assert_eq!(apply_word(&mut state, "あ", 7).0, ApplyKind::Ignore);
        assert_eq!(state, ShiritoriState::default());

        // カタカナでも始められる
        let mut state = ShiritoriState::default();
        assert_eq!(apply_word(&mut state, "リンゴ", 7).0, ApplyKind::Start);
    }
}
