//! AGO コマンド制限（BOT fixer ①）の判定とレート制限カウンタ。
//! 元: core/support/command_control.py
//!
//! 対象外: dispatch 入口のガード（guard / guard_message の Discord 配線、
//! 通知送信）。ここでは設定の正規化・モード判定・スライディング
//! ウィンドウのレートカウンタ・再試行文言を移植する。
//!
//! Python 版との差分:
//! - int() 変換は JSON 数値の範囲で再現する（数値文字列・float の切り捨て・
//!   bool=1 は原本どおり通す。任意精度の巨大な整数文字列は対象外）。
//! - カウンタの時刻は呼び出し側が渡す（原本の time.monotonic 相当）。

use super::common::Json;
use std::collections::{HashMap, VecDeque};

pub const COMMAND_CONTROL_SECTION: &str = "command_control";
pub const SELF_ACTION_ID: &str = "support:bot_fixer";
/// ロックアウト防止のため常に対象外にする BOT fixer 自身の入口。
pub const SELF_ACTION_IDS: [&str; 3] = [
    SELF_ACTION_ID,
    "support:bot_fixer_bots",
    "support:bot_fixer_rates",
];

pub const OMIKUJI_ACTION_ID: &str = "general:omikuji";
pub const IMAKITA_ACTION_ID: &str = "general:imakita";
pub const COMMENTGACHA_ACTION_ID: &str = "general:commentgacha";
/// レジストリに載せないメッセージ専用アクションの表示名。
pub const MESSAGE_ONLY_ACTION_LABELS: [(&str, &str); 2] = [
    (IMAKITA_ACTION_ID, "今北産業"),
    (COMMENTGACHA_ACTION_ID, "コメントガチャ"),
];

pub const MODE_OFF: &str = "off";
pub const MODE_DENY: &str = "deny";
pub const MODE_ALLOW: &str = "allow";
pub const MODES: [&str; 3] = [MODE_OFF, MODE_DENY, MODE_ALLOW];
pub const MODE_LABELS: [(&str, &str); 3] = [
    (MODE_OFF, "制限なし"),
    (MODE_DENY, "禁止リスト"),
    (MODE_ALLOW, "許可リストのみ"),
];

pub const RESTRICTED_MESSAGE: &str = "このサーバーでは管理者がこの機能の利用を制限しています。";

/// レート制限の入力上限（設定モーダル側の検証と共通）。
pub const RATE_MAX_COUNT: i64 = 1000;
pub const RATE_MAX_WINDOW_SECONDS: i64 = 7 * 24 * 60 * 60;

pub fn is_self_action(action_id: &str) -> bool {
    SELF_ACTION_IDS.contains(&action_id)
}

/// Python の int(value) に相当する変換（失敗は None）。
/// bool は 1/0、float は 0 方向切り捨て、文字列は整数表記のみ通す。
pub fn py_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Bool(b)) => Some(*b as i64),
        Some(Json::Num(f)) => Some(*f as i64),
        Some(Json::Str(text)) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// レート規則の検証（bot_control と共通の上限）。
pub fn clean_rate(count: Option<i64>, window_seconds: Option<i64>) -> Option<RateRule> {
    let count = count?;
    let window = window_seconds?;
    if (1..=RATE_MAX_COUNT).contains(&count) && (1..=RATE_MAX_WINDOW_SECONDS).contains(&window) {
        Some(RateRule {
            count,
            window_seconds: window,
        })
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateRule {
    pub count: i64,
    pub window_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CommandControlSettings {
    pub mode: String,
    pub actions: Vec<String>,
    pub rates: Vec<(String, RateRule)>,
}

impl CommandControlSettings {
    pub fn rate_of(&self, action_id: &str) -> Option<RateRule> {
        self.rates
            .iter()
            .find(|(id, _)| id == action_id)
            .map(|(_, rule)| *rule)
    }
}

/// normalize_settings: 保存済みの生 dict を検証済み設定に整える
/// （壊れた値は既定に倒す。自分自身のアクションは常に対象外）。
pub fn normalize_settings(raw: &Json) -> CommandControlSettings {
    let mode = match raw.get("mode") {
        Some(Json::Str(m)) if MODES.contains(&m.as_str()) => m.clone(),
        _ => MODE_OFF.to_string(),
    };
    let mut actions: Vec<String> = Vec::new();
    if let Some(Json::Arr(items)) = raw.get("actions") {
        for item in items {
            if let Json::Str(id) = item {
                if !id.is_empty() && !is_self_action(id) && !actions.contains(id) {
                    actions.push(id.clone());
                }
            }
        }
    }
    let mut rates: Vec<(String, RateRule)> = Vec::new();
    if let Some(Json::Obj(rules)) = raw.get("rates") {
        for (action_id, rule) in rules {
            if is_self_action(action_id) {
                continue;
            }
            if let Some(clean) = clean_rate(
                py_int(rule.get("count")),
                py_int(rule.get("window_seconds")),
            ) {
                rates.push((action_id.clone(), clean));
            }
        }
    }
    CommandControlSettings {
        mode,
        actions,
        rates,
    }
}

/// モード判定のみ（レートは見ない）。制限されるなら true。
/// 設定アクション自身は常に対象外。管理者判定は呼び出し側（check）で行う。
pub fn mode_blocks(settings: &CommandControlSettings, action_id: &str) -> bool {
    if is_self_action(action_id) {
        return false;
    }
    let listed = settings.actions.iter().any(|id| id == action_id);
    match settings.mode.as_str() {
        MODE_DENY => listed,
        MODE_ALLOW => !listed,
        _ => false,
    }
}

/// (guild, user, action) 単位のスライディングウィンドウカウンタ（メモリ内）。
#[derive(Debug, Default)]
pub struct RateCounter {
    hits: HashMap<(i64, i64, String), VecDeque<f64>>,
}

impl RateCounter {
    pub fn new() -> Self {
        Self::default()
    }

    fn prune(
        &mut self,
        key: &(i64, i64, String),
        window: f64,
        now: f64,
    ) -> Option<&mut VecDeque<f64>> {
        let hits = self.hits.entry(key.clone()).or_default();
        while let Some(front) = hits.front() {
            if now - front >= window {
                hits.pop_front();
            } else {
                break;
            }
        }
        if hits.is_empty() {
            self.hits.remove(key);
            None
        } else {
            self.hits.get_mut(key)
        }
    }

    /// 記録して上限内なら None、超過なら再試行までの秒数を返す。
    pub fn check_and_record(
        &mut self,
        guild_id: i64,
        user_id: i64,
        action_id: &str,
        count: i64,
        window_seconds: i64,
        now: f64,
    ) -> Option<f64> {
        let key = (guild_id, user_id, action_id.to_string());
        let window = window_seconds as f64;
        match self.prune(&key, window, now) {
            Some(hits) => {
                if (hits.len() as i64) >= count {
                    let oldest = *hits.front().unwrap_or(&now);
                    return Some((window_seconds as f64 - (now - oldest)).max(0.0));
                }
                hits.push_back(now);
                None
            }
            None => {
                self.hits.entry(key).or_default().push_back(now);
                None
            }
        }
    }

    pub fn reset(&mut self) {
        self.hits.clear();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub allowed: bool,
    /// "restricted" | "rate"
    pub reason: Option<&'static str>,
    pub retry_after: Option<f64>,
}

impl Verdict {
    fn allow() -> Self {
        Verdict {
            allowed: true,
            reason: None,
            retry_after: None,
        }
    }
}

/// check: 制限判定の本体（純粋判定＋レート消費）。管理者は常に対象外。
pub fn check(
    settings: &CommandControlSettings,
    action_id: &str,
    guild_id: i64,
    user_id: i64,
    manager: bool,
    counter: &mut RateCounter,
    now: f64,
) -> Verdict {
    if manager || is_self_action(action_id) {
        return Verdict::allow();
    }
    if mode_blocks(settings, action_id) {
        return Verdict {
            allowed: false,
            reason: Some("restricted"),
            retry_after: None,
        };
    }
    if let Some(rule) = settings.rate_of(action_id) {
        if let Some(retry) = counter.check_and_record(
            guild_id,
            user_id,
            action_id,
            rule.count,
            rule.window_seconds,
            now,
        ) {
            return Verdict {
                allowed: false,
                reason: Some("rate"),
                retry_after: Some(retry),
            };
        }
    }
    Verdict::allow()
}

/// format_retry_after: 再試行までの目安文（60秒以上は分に切り上げる）。
pub fn format_retry_after(seconds: f64) -> String {
    let total = (seconds.ceil() as i64).max(1);
    if total >= 60 {
        format!("約{}分", (total as f64 / 60.0).ceil() as i64)
    } else {
        format!("約{total}秒")
    }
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
    fn normalize_cleans_broken_values() {
        // オラクル cc_norm1 / cc_norm3
        let empty = CommandControlSettings {
            mode: MODE_OFF.to_string(),
            actions: vec![],
            rates: vec![],
        };
        assert_eq!(normalize_settings(&Json::Null), empty);
        assert_eq!(
            normalize_settings(&obj(vec![
                ("mode", s("bogus")),
                ("actions", Json::Null),
                ("rates", Json::Arr(vec![])),
            ])),
            empty
        );
        // オラクル cc_norm2: 自己アクションと重複は落ち、rates は
        // int() 変換（"5"・60.9→60・True→1）を通ったものだけ残る
        let raw = obj(vec![
            ("mode", s("deny")),
            (
                "actions",
                Json::Arr(vec![
                    s("general:a"),
                    s("support:bot_fixer"),
                    s("general:a"),
                    s(""),
                    Json::Int(5),
                    s("vc:b"),
                ]),
            ),
            (
                "rates",
                obj(vec![
                    (
                        "general:a",
                        obj(vec![("count", s("5")), ("window_seconds", Json::Num(60.9))]),
                    ),
                    (
                        "support:bot_fixer_rates",
                        obj(vec![
                            ("count", Json::Int(1)),
                            ("window_seconds", Json::Int(1)),
                        ]),
                    ),
                    (
                        "x",
                        obj(vec![
                            ("count", Json::Int(0)),
                            ("window_seconds", Json::Int(10)),
                        ]),
                    ),
                    (
                        "y",
                        obj(vec![
                            ("count", Json::Int(1001)),
                            ("window_seconds", Json::Int(10)),
                        ]),
                    ),
                    (
                        "z",
                        obj(vec![
                            ("count", Json::Int(10)),
                            ("window_seconds", Json::Int(604801)),
                        ]),
                    ),
                    (
                        "w",
                        obj(vec![("count", s("abc")), ("window_seconds", Json::Int(10))]),
                    ),
                    ("v", s("notdict")),
                    (
                        "u",
                        obj(vec![
                            ("count", Json::Bool(true)),
                            ("window_seconds", Json::Int(30)),
                        ]),
                    ),
                ]),
            ),
        ]);
        let cleaned = normalize_settings(&raw);
        assert_eq!(cleaned.mode, "deny");
        assert_eq!(
            cleaned.actions,
            vec!["general:a".to_string(), "vc:b".to_string()]
        );
        assert_eq!(
            cleaned.rates,
            vec![
                (
                    "general:a".to_string(),
                    RateRule {
                        count: 5,
                        window_seconds: 60
                    }
                ),
                (
                    "u".to_string(),
                    RateRule {
                        count: 1,
                        window_seconds: 30
                    }
                ),
            ]
        );
    }

    #[test]
    fn mode_blocks_matrix() {
        // オラクル blocks: (deny, allow, off) × (対象, 非対象, 自己)
        let mk = |mode: &str| CommandControlSettings {
            mode: mode.to_string(),
            actions: vec!["general:a".to_string()],
            rates: vec![],
        };
        let (deny, allow, off) = (mk("deny"), mk("allow"), mk("off"));
        assert!(mode_blocks(&deny, "general:a"));
        assert!(!mode_blocks(&deny, "general:b"));
        assert!(!mode_blocks(&deny, SELF_ACTION_ID));
        assert!(!mode_blocks(&allow, "general:a"));
        assert!(mode_blocks(&allow, "general:b"));
        assert!(!mode_blocks(&allow, SELF_ACTION_ID));
        assert!(!mode_blocks(&off, "general:a"));
        assert!(!mode_blocks(&off, "general:b"));
    }

    #[test]
    fn rate_counter_window() {
        // オラクル rate_seq: [None, None, 80.0, None, 9.5]
        let mut counter = RateCounter::new();
        assert_eq!(counter.check_and_record(1, 2, "a", 2, 100, 1000.0), None);
        assert_eq!(counter.check_and_record(1, 2, "a", 2, 100, 1010.0), None);
        assert_eq!(
            counter.check_and_record(1, 2, "a", 2, 100, 1020.0),
            Some(80.0)
        );
        // 最古の記録がちょうど窓の外（>= window）に出たら再度通る
        assert_eq!(counter.check_and_record(1, 2, "a", 2, 100, 1100.0), None);
        assert_eq!(
            counter.check_and_record(1, 2, "a", 2, 100, 1100.5),
            Some(9.5)
        );
        // キーが違えば独立
        assert_eq!(counter.check_and_record(1, 3, "a", 2, 100, 1100.5), None);
        counter.reset();
        assert_eq!(counter.check_and_record(1, 2, "a", 2, 100, 1100.5), None);
    }

    #[test]
    fn check_verdicts() {
        // オラクル check1/check2/check_mgr/check_deny
        let mut counter = RateCounter::new();
        let rated = CommandControlSettings {
            mode: MODE_OFF.to_string(),
            actions: vec![],
            rates: vec![(
                "general:a".to_string(),
                RateRule {
                    count: 1,
                    window_seconds: 60,
                },
            )],
        };
        let v = check(&rated, "general:a", 1, 2, false, &mut counter, 0.0);
        assert_eq!(v, Verdict::allow());
        let v = check(&rated, "general:a", 1, 2, false, &mut counter, 10.0);
        assert_eq!(
            v,
            Verdict {
                allowed: false,
                reason: Some("rate"),
                retry_after: Some(50.0),
            }
        );
        let deny = CommandControlSettings {
            mode: MODE_DENY.to_string(),
            actions: vec!["general:a".to_string()],
            rates: vec![],
        };
        // 管理者は制限対象でも常に対象外
        assert_eq!(
            check(&deny, "general:a", 1, 2, true, &mut counter, 0.0),
            Verdict::allow()
        );
        assert_eq!(
            check(&deny, "general:a", 1, 2, false, &mut counter, 0.0),
            Verdict {
                allowed: false,
                reason: Some("restricted"),
                retry_after: None,
            }
        );
        // 自己アクションはモード判定でも対象外
        assert_eq!(
            check(&deny, SELF_ACTION_ID, 1, 2, false, &mut counter, 0.0),
            Verdict::allow()
        );
    }

    #[test]
    fn retry_after_format() {
        // オラクル retry_fmt
        let cases = [
            (0.2, "約1秒"),
            (1.0, "約1秒"),
            (30.0, "約30秒"),
            (59.1, "約1分"),
            (60.0, "約1分"),
            (61.0, "約2分"),
            (119.0, "約2分"),
            (120.0, "約2分"),
            (3600.0, "約60分"),
        ];
        for (input, expected) in cases {
            assert_eq!(format_retry_after(input), expected, "input={input}");
        }
    }
}
