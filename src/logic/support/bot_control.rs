//! 他ボット発言制限（BOT fixer ②）の設定正規化と削除判定。
//! 元: core/support/bot_control.py
//!
//! 対象外: on_message からの執行（enforce_message のメッセージ削除・
//! Webhook 判定・設定読み込み）。ここでは normalize_settings と
//! plan（削除すべきかの純粋判定）を移植する。レートカウンタは
//! command_control のものを共用する。
//!
//! Python 版との差分:
//! - int() 変換は command_control::py_int の範囲（数値文字列・float
//!   切り捨て・bool=1 は通す）。

use super::command_control::{clean_rate, py_int, RateCounter, RateRule};
use super::common::Json;

pub const BOT_CONTROL_SECTION: &str = "bot_control";
/// レートカウンタで使う固定のアクション ID（原本どおり）。
pub const RATE_ACTION_ID: &str = "bot_control";

#[derive(Debug, Clone, PartialEq)]
pub struct BotControlEntry {
    pub allowed_channel_ids: Vec<i64>,
    pub rate: Option<RateRule>,
}

fn clean_channel_ids(values: Option<&Json>) -> Vec<i64> {
    let mut cleaned: Vec<i64> = Vec::new();
    if let Some(Json::Arr(items)) = values {
        for value in items {
            if let Some(channel_id) = py_int(Some(value)) {
                if channel_id > 0 && !cleaned.contains(&channel_id) {
                    cleaned.push(channel_id);
                }
            }
        }
    }
    cleaned
}

fn clean_rate_value(rule: Option<&Json>) -> Option<RateRule> {
    let rule = rule?;
    clean_rate(
        py_int(rule.get("count")),
        py_int(rule.get("window_seconds")),
    )
}

/// normalize_settings: 保存済みの生 dict を検証済み設定に整える。
/// 許可チャンネルが空のエントリは落とす（全チャンネルで発言が消える
/// 事故を防ぐため、そのようなエントリは存在できない）。
/// キーは int 化できたボット ID の文字列化。
pub fn normalize_settings(raw: &Json) -> Vec<(String, BotControlEntry)> {
    let mut cleaned: Vec<(String, BotControlEntry)> = Vec::new();
    if let Json::Obj(entries) = raw {
        for (bot_id, entry) in entries {
            let Some(bot_key) = bot_id.trim().parse::<i64>().ok() else {
                continue;
            };
            if !matches!(entry, Json::Obj(_)) {
                continue;
            }
            let channels = clean_channel_ids(entry.get("allowed_channel_ids"));
            if channels.is_empty() {
                continue;
            }
            cleaned.push((
                bot_key.to_string(),
                BotControlEntry {
                    allowed_channel_ids: channels,
                    rate: clean_rate_value(entry.get("rate")),
                },
            ));
        }
    }
    cleaned
}

/// plan: 削除すべきなら理由（"channel" / "rate"）、しなければ None。
pub fn plan(
    settings: &[(String, BotControlEntry)],
    guild_id: i64,
    bot_id: i64,
    channel_id: i64,
    counter: &mut RateCounter,
    now: f64,
) -> Option<&'static str> {
    let key = bot_id.to_string();
    let entry = settings.iter().find(|(id, _)| *id == key).map(|(_, e)| e)?;
    if !entry.allowed_channel_ids.contains(&channel_id) {
        return Some("channel");
    }
    if let Some(rule) = entry.rate {
        let retry = counter.check_and_record(
            guild_id,
            bot_id,
            RATE_ACTION_ID,
            rule.count,
            rule.window_seconds,
            now,
        );
        if retry.is_some() {
            return Some("rate");
        }
    }
    None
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
    fn normalize_drops_unusable_entries() {
        // オラクル bc_norm: ID 化できないキー・許可チャンネル空・非 dict は
        // 落ち、チャンネル ID は int 化＋重複除去＋正の値だけが残る
        // （True は int として 1 になる）
        let raw = obj(vec![
            (
                "111",
                obj(vec![
                    (
                        "allowed_channel_ids",
                        Json::Arr(vec![
                            s("222"),
                            Json::Int(333),
                            Json::Int(333),
                            Json::Int(-5),
                            s("x"),
                            Json::Bool(true),
                        ]),
                    ),
                    (
                        "rate",
                        obj(vec![
                            ("count", Json::Int(3)),
                            ("window_seconds", Json::Int(60)),
                        ]),
                    ),
                ]),
            ),
            (
                "abc",
                obj(vec![("allowed_channel_ids", Json::Arr(vec![Json::Int(1)]))]),
            ),
            ("222", obj(vec![("allowed_channel_ids", Json::Arr(vec![]))])),
            (
                "333",
                obj(vec![
                    ("allowed_channel_ids", Json::Arr(vec![Json::Int(10)])),
                    (
                        "rate",
                        obj(vec![
                            ("count", Json::Int(0)),
                            ("window_seconds", Json::Int(5)),
                        ]),
                    ),
                ]),
            ),
            ("444", s("notdict")),
            (
                "555",
                obj(vec![
                    ("allowed_channel_ids", Json::Arr(vec![Json::Int(10)])),
                    ("rate", Json::Null),
                ]),
            ),
        ]);
        let cleaned = normalize_settings(&raw);
        assert_eq!(cleaned.len(), 3);
        assert_eq!(cleaned[0].0, "111");
        assert_eq!(cleaned[0].1.allowed_channel_ids, vec![222, 333, 1]);
        assert_eq!(
            cleaned[0].1.rate,
            Some(RateRule {
                count: 3,
                window_seconds: 60
            })
        );
        assert_eq!(cleaned[1].0, "333");
        assert_eq!(cleaned[1].1.rate, None);
        assert_eq!(cleaned[2].0, "555");
        assert!(normalize_settings(&Json::Null).is_empty());
    }

    #[test]
    fn plan_reasons() {
        // オラクル bc_plan: ["channel", None, "rate", None]
        let settings = vec![(
            "999".to_string(),
            BotControlEntry {
                allowed_channel_ids: vec![10],
                rate: Some(RateRule {
                    count: 1,
                    window_seconds: 60,
                }),
            },
        )];
        let mut counter = RateCounter::new();
        assert_eq!(
            plan(&settings, 1, 999, 11, &mut counter, 0.0),
            Some("channel")
        );
        assert_eq!(plan(&settings, 1, 999, 10, &mut counter, 0.0), None);
        assert_eq!(plan(&settings, 1, 999, 10, &mut counter, 1.0), Some("rate"));
        assert_eq!(plan(&settings, 1, 888, 10, &mut counter, 2.0), None);
    }
}
