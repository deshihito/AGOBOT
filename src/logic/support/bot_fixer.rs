//! BOT fixer 設定パネルの純粋ロジック。
//! 元: core/support/bot_fixer.py（定数の一部は core/support/command_control.py）
//!
//! 対象外: パネル View の構築・保存（guild_settings の実更新）・他ボット
//! 制限の発言削除（bot_control.enforce_message）。ここではレート制限の
//! 入力検証、状態表示文の組み立て、ページ計算、preset の解釈、選択肢の
//! 説明文を移植する。

use super::common::{py_parse_int, Json};

/// 1 ページの機能数（Discord のセレクト上限）。
pub const PAGE_SIZE: usize = 25;

/// コマンド制限のセクション名（command_control.COMMAND_CONTROL_SECTION）。
pub const COMMAND_CONTROL_SECTION: &str = "command_control";

/// 他ボット制限のセクション名（bot_control.BOT_CONTROL_SECTION）。
pub const BOT_CONTROL_SECTION: &str = "bot_control";

pub const MODE_OFF: &str = "off";
pub const MODE_DENY: &str = "deny";
pub const MODE_ALLOW: &str = "allow";
pub const MODES: &[&str] = &[MODE_OFF, MODE_DENY, MODE_ALLOW];

/// モードの表示名。
pub fn mode_label(mode: &str) -> Option<&'static str> {
    match mode {
        MODE_OFF => Some("制限なし"),
        MODE_DENY => Some("禁止リスト"),
        MODE_ALLOW => Some("許可リストのみ"),
        _ => None,
    }
}

/// BOT fixer 自身の入口（常に対象外にするアクション ID）。
pub const SELF_ACTION_IDS: &[&str] = &[
    "support:bot_fixer",
    "support:bot_fixer_bots",
    "support:bot_fixer_rates",
];

/// レジストリに無いメッセージ発動機能のラベル。
pub const MESSAGE_ONLY_ACTION_LABELS: &[(&str, &str)] = &[
    ("general:imakita", "今北産業"),
    ("general:commentgacha", "コメントガチャ"),
];

/// レート制限の入力上限。
pub const RATE_MAX_COUNT: i64 = 1000;
pub const RATE_MAX_WINDOW_SECONDS: i64 = 7 * 24 * 60 * 60;

/// レート制限 1 件分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateRule {
    pub count: i64,
    pub window_seconds: i64,
}

/// コマンド制限設定（command_control.get_settings の掃除済み形）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandControlSettings {
    pub mode: String,
    pub actions: Vec<String>,
    pub rates: Vec<(String, RateRule)>,
}

impl CommandControlSettings {
    pub fn rate_of(&self, action_id: &str) -> Option<&RateRule> {
        self.rates
            .iter()
            .find(|(id, _)| id == action_id)
            .map(|(_, r)| r)
    }
}

/// レート制限の入力を検証する（Python 版 _parse_rate_values）。
/// Ok は (count, minutes, window_seconds)。
pub fn parse_rate_values(raw_count: &str, raw_minutes: &str) -> Result<(i64, i64, i64), String> {
    let parsed = (py_parse_int(raw_count), py_parse_int(raw_minutes));
    let (count, minutes) = match parsed {
        (Some(c), Some(m)) => (c, m),
        _ => {
            // 数字として読めるが i64 に収まらない場合は範囲エラー側に倒す
            // （Python は任意精度 int で範囲判定まで進む）。
            let numeric = |s: &str| {
                let t = s.trim();
                let t = t.strip_prefix(['-', '+']).unwrap_or(t);
                !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '_')
            };
            if numeric(raw_count) && numeric(raw_minutes) {
                return Err(rate_range_error());
            }
            return Err("回数と期間（分）は数字で入力してください。".to_string());
        }
    };
    let window = minutes.saturating_mul(60);
    if !(1..=RATE_MAX_COUNT).contains(&count) || !(60..=RATE_MAX_WINDOW_SECONDS).contains(&window) {
        return Err(rate_range_error());
    }
    Ok((count, minutes, window))
}

fn rate_range_error() -> String {
    format!(
        "回数は1〜{}、期間は1〜{}分で入力してください。",
        RATE_MAX_COUNT,
        RATE_MAX_WINDOW_SECONDS / 60
    )
}

/// モーダル入力の適用結果（空欄なら解除、それ以外は検証して設定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateInput {
    Remove,
    Set {
        count: i64,
        minutes: i64,
        window_seconds: i64,
    },
}

/// レート制限モーダルの入力解釈（_RateModal / _BotRateModal の on_submit）。
pub fn apply_rate_input(raw_count: &str, raw_minutes: &str) -> Result<RateInput, String> {
    let raw_count = raw_count.trim();
    let raw_minutes = raw_minutes.trim();
    if raw_count.is_empty() && raw_minutes.is_empty() {
        return Ok(RateInput::Remove);
    }
    let (count, minutes, window) = parse_rate_values(raw_count, raw_minutes)?;
    Ok(RateInput::Set {
        count,
        minutes,
        window_seconds: window,
    })
}

/// モーダルの既定表示（分）は max(1, window // 60)。
pub fn rate_minutes_default(rule: &RateRule) -> i64 {
    (rule.window_seconds / 60).max(1)
}

/// 状態表示文（BotFixerPanel._status_text）。labels はアクション ID から
/// 表示名を引く関数（引けなければ ID をそのまま使う）。
pub fn status_text(
    settings: &CommandControlSettings,
    labels: &dyn Fn(&str) -> Option<String>,
) -> String {
    let label_of = |id: &str| labels(id).unwrap_or_else(|| id.to_string());
    let mut lines = vec![format!(
        "モード: **{}**",
        mode_label(&settings.mode).unwrap_or(&settings.mode)
    )];
    if !settings.actions.is_empty() {
        let shown: Vec<String> = settings
            .actions
            .iter()
            .take(10)
            .map(|a| label_of(a))
            .collect();
        let suffix = if settings.actions.len() > 10 {
            format!(" 他{}件", settings.actions.len() - 10)
        } else {
            String::new()
        };
        lines.push(format!(
            "対象リスト（{}件）: {}{}",
            settings.actions.len(),
            shown.join("、"),
            suffix
        ));
    } else {
        lines.push("対象リスト: （空）".to_string());
    }
    if !settings.rates.is_empty() {
        let parts: Vec<String> = settings
            .rates
            .iter()
            .take(10)
            .map(|(id, rule)| {
                format!(
                    "{} {}回/{}分",
                    label_of(id),
                    rule.count,
                    rule.window_seconds / 60
                )
            })
            .collect();
        let suffix = if settings.rates.len() > 10 {
            format!(" 他{}件", settings.rates.len() - 10)
        } else {
            String::new()
        };
        lines.push(format!(
            "レート制限（{}件）: {}{}",
            settings.rates.len(),
            parts.join("、"),
            suffix
        ));
    } else {
        lines.push("レート制限: なし".to_string());
    }
    lines.push("サーバー管理者は制限の対象外です。".to_string());
    lines.join("\n")
}

/// 他ボット制限 1 件分。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotControlEntry {
    pub allowed_channel_ids: Vec<u64>,
    pub rate: Option<RateRule>,
}

/// 他ボット制限の状態表示文（BotFixerPanel._bot_status_text）。
/// user_names はボット ID（文字列）からユーザー名を引く関数。
pub fn bot_status_text(
    bot_settings: &[(String, BotControlEntry)],
    user_names: &dyn Fn(&str) -> Option<String>,
    bot_target: Option<u64>,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    if bot_settings.is_empty() {
        lines.push("対象のボットは登録されていません。".to_string());
    } else {
        for (bot_id, entry) in bot_settings {
            let name = user_names(bot_id).unwrap_or_else(|| format!("ID: {bot_id}"));
            let channels = entry
                .allowed_channel_ids
                .iter()
                .map(|cid| format!("<#{cid}>"))
                .collect::<Vec<_>>()
                .join("、");
            let rate_text = match &entry.rate {
                Some(rate) => format!("{}回/{}分", rate.count, rate.window_seconds / 60),
                None => "なし".to_string(),
            };
            lines.push(format!("**{name}** 許可: {channels}／レート: {rate_text}"));
        }
    }
    match bot_target {
        Some(target) => lines.push(format!("\n編集中: <@{target}>")),
        None => lines.push(
            "\nボットを選ぶと、そのボットの許可チャンネルとレート制限を編集できます。".to_string(),
        ),
    }
    lines.join("\n")
}

/// ページ計算（BotFixerPanel._page_specs）。page は上限だけ丸める。
/// 戻り値は (丸めた page, 総ページ数, 開始位置, 終了位置)。
pub fn page_window(total: usize, page: i64) -> (i64, i64, usize, usize) {
    let pages = total.div_ceil(PAGE_SIZE).max(1) as i64;
    let page = page.min(pages - 1);
    let start = (page.max(0) as usize) * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total);
    (page, pages, start, end.min(total.max(start)))
}

/// preset の解釈（BotFixerPanel.__init__）。戻り値は (area, purpose) で、
/// 既定は ("command", "list")、purpose の "rates" は内部表現 "rate" に寄せる。
pub fn resolve_preset(preset: Option<&Json>) -> (String, String) {
    let mut area = "command".to_string();
    let mut purpose = "list".to_string();
    if let Some(obj @ Json::Obj(_)) = preset {
        if let Some(Json::Str(a)) = obj.get("area") {
            if a == "command" || a == "bot" {
                area = a.clone();
            }
        }
        match obj.get("purpose") {
            Some(Json::Str(p)) if p == "rate" || p == "rates" => purpose = "rate".to_string(),
            Some(Json::Str(p)) if p == "list" => purpose = "list".to_string(),
            _ => {}
        }
    }
    (area, purpose)
}

/// モードボタンの表示（ラベル, 現在のモードか）。
pub fn mode_button_label(mode: &str, current_mode: &str) -> (String, bool) {
    let active = mode == current_mode;
    let label = mode_label(mode).unwrap_or(mode);
    (
        if active {
            format!("{label}（現在）")
        } else {
            label.to_string()
        },
        active,
    )
}

/// 用途切替ボタンのラベル。
pub fn purpose_button_label(purpose: &str) -> &'static str {
    if purpose == "rate" {
        "対象リストを編集"
    } else {
        "レート制限を設定"
    }
}

/// 用途の切替。
pub fn toggled_purpose(purpose: &str) -> &'static str {
    if purpose == "rate" {
        "list"
    } else {
        "rate"
    }
}

/// 機能セレクトの選択肢プレースホルダ。
pub fn action_select_placeholder(purpose: &str) -> &'static str {
    if purpose == "rate" {
        "レート制限を設定する機能"
    } else {
        "対象リストに追加／削除する機能"
    }
}

/// 機能セレクトの選択肢の説明文（_ActionSelect の desc）。
pub fn action_option_description(
    purpose: &str,
    settings: &CommandControlSettings,
    action_id: &str,
    genre_label: &str,
) -> String {
    if purpose == "rate" {
        match settings.rate_of(action_id) {
            Some(rule) => format!("{}回 / {}分", rule.count, rule.window_seconds / 60),
            None => "レート制限なし".to_string(),
        }
    } else if settings.actions.iter().any(|a| a == action_id) {
        "対象リストに登録済み".to_string()
    } else {
        genre_label.to_string()
    }
}

/// 対象リストへの追加/削除の切り替えと通知文（_ActionSelect の list 用途）。
/// 戻り値は (追加されたか, 通知文)。
pub fn toggle_action(
    settings: &mut CommandControlSettings,
    action_id: &str,
    labels: &dyn Fn(&str) -> Option<String>,
) -> (bool, String) {
    let label = labels(action_id).unwrap_or_else(|| action_id.to_string());
    if let Some(pos) = settings.actions.iter().position(|a| a == action_id) {
        settings.actions.remove(pos);
        (false, format!("{label} を対象リストから外しました。"))
    } else {
        settings.actions.push(action_id.to_string());
        (true, format!("{label} を対象リストに追加しました。"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(id: &str) -> Option<String> {
        match id {
            "general:a" => Some("機能A".to_string()),
            "general:b" => Some("機能B".to_string()),
            "vc:x" => Some("VC機能".to_string()),
            _ => None,
        }
    }

    #[test]
    fn parse_rate_values_matches_python() {
        assert_eq!(parse_rate_values("10", "5"), Ok((10, 5, 300)));
        assert_eq!(
            parse_rate_values("1000", "10080"),
            Ok((1000, 10080, 604800))
        );
        let range_err = "回数は1〜1000、期間は1〜10080分で入力してください。";
        assert_eq!(parse_rate_values("0", "5").unwrap_err(), range_err);
        assert_eq!(parse_rate_values("1001", "5").unwrap_err(), range_err);
        assert_eq!(parse_rate_values("10", "0").unwrap_err(), range_err);
        assert_eq!(parse_rate_values("10", "10081").unwrap_err(), range_err);
        assert_eq!(parse_rate_values("-3", "5").unwrap_err(), range_err);
        let num_err = "回数と期間（分）は数字で入力してください。";
        assert_eq!(parse_rate_values("abc", "5").unwrap_err(), num_err);
        assert_eq!(parse_rate_values("", "5").unwrap_err(), num_err);
        assert_eq!(parse_rate_values("1.5", "5").unwrap_err(), num_err);
        assert_eq!(parse_rate_values(" 10 ", " 5 "), Ok((10, 5, 300)));
    }

    #[test]
    fn apply_rate_input_matches_modal() {
        assert_eq!(apply_rate_input("", ""), Ok(RateInput::Remove));
        assert_eq!(apply_rate_input("  ", " "), Ok(RateInput::Remove));
        assert_eq!(
            apply_rate_input("3", "2"),
            Ok(RateInput::Set {
                count: 3,
                minutes: 2,
                window_seconds: 120
            })
        );
        assert!(apply_rate_input("3", "").is_err());
        assert_eq!(
            rate_minutes_default(&RateRule {
                count: 1,
                window_seconds: 30
            }),
            1
        );
        assert_eq!(
            rate_minutes_default(&RateRule {
                count: 1,
                window_seconds: 7200
            }),
            120
        );
    }

    #[test]
    fn status_text_matches_python() {
        let settings = CommandControlSettings {
            mode: "deny".to_string(),
            actions: vec!["general:a".to_string(), "unknown:z".to_string()],
            rates: vec![(
                "vc:x".to_string(),
                RateRule {
                    count: 3,
                    window_seconds: 3600,
                },
            )],
        };
        assert_eq!(
            status_text(&settings, &labels),
            "モード: **禁止リスト**\n対象リスト（2件）: 機能A、unknown:z\n\
             レート制限（1件）: VC機能 3回/60分\nサーバー管理者は制限の対象外です。"
        );
        let empty = CommandControlSettings {
            mode: "off".to_string(),
            actions: vec![],
            rates: vec![],
        };
        assert_eq!(
            status_text(&empty, &labels),
            "モード: **制限なし**\n対象リスト: （空）\nレート制限: なし\nサーバー管理者は制限の対象外です。"
        );
        let many = CommandControlSettings {
            mode: "allow".to_string(),
            actions: (0..12).map(|i| format!("a{i}")).collect(),
            rates: (0..11)
                .map(|i| {
                    (
                        format!("r{i}"),
                        RateRule {
                            count: 1,
                            window_seconds: 60,
                        },
                    )
                })
                .collect(),
        };
        let text = status_text(&many, &|_| None);
        assert!(text.contains("対象リスト（12件）: a0、a1、a2、a3、a4、a5、a6、a7、a8、a9 他2件"));
        assert!(text.contains("レート制限（11件）: r0 1回/1分、r1 1回/1分、r2 1回/1分、r3 1回/1分、r4 1回/1分、r5 1回/1分、r6 1回/1分、r7 1回/1分、r8 1回/1分、r9 1回/1分 他1件"));
    }

    #[test]
    fn bot_status_text_matches_python() {
        let no_names = |_: &str| None;
        let settings = vec![
            (
                "123".to_string(),
                BotControlEntry {
                    allowed_channel_ids: vec![10, 20],
                    rate: Some(RateRule {
                        count: 2,
                        window_seconds: 7200,
                    }),
                },
            ),
            (
                "456".to_string(),
                BotControlEntry {
                    allowed_channel_ids: vec![30],
                    rate: None,
                },
            ),
        ];
        assert_eq!(
            bot_status_text(&settings, &no_names, None),
            "**ID: 123** 許可: <#10>、<#20>／レート: 2回/120分\n\
             **ID: 456** 許可: <#30>／レート: なし\n\n\
             ボットを選ぶと、そのボットの許可チャンネルとレート制限を編集できます。"
        );
        assert_eq!(
            bot_status_text(&[], &no_names, Some(999)),
            "対象のボットは登録されていません。\n\n編集中: <@999>"
        );
        assert_eq!(
            bot_status_text(&[], &no_names, None),
            "対象のボットは登録されていません。\n\nボットを選ぶと、そのボットの許可チャンネルとレート制限を編集できます。"
        );
        // ユーザー名が引ける場合は名前を使う
        let named = bot_status_text(
            &settings,
            &|id| {
                if id == "123" {
                    Some("ボット君".to_string())
                } else {
                    None
                }
            },
            None,
        );
        assert!(named.starts_with("**ボット君** 許可:"));
    }

    #[test]
    fn page_window_and_preset_match_python() {
        assert_eq!(page_window(0, 0), (0, 1, 0, 0));
        assert_eq!(page_window(25, 0), (0, 1, 0, 25));
        assert_eq!(page_window(60, 1), (1, 3, 25, 50));
        assert_eq!(page_window(60, 99), (2, 3, 50, 60));

        let preset = |pairs: Vec<(&str, Json)>| {
            Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
        };
        assert_eq!(
            resolve_preset(None),
            ("command".to_string(), "list".to_string())
        );
        assert_eq!(
            resolve_preset(Some(&preset(vec![]))),
            ("command".to_string(), "list".to_string())
        );
        assert_eq!(
            resolve_preset(Some(&preset(vec![("area", Json::Str("bot".into()))]))),
            ("bot".to_string(), "list".to_string())
        );
        assert_eq!(
            resolve_preset(Some(&preset(vec![
                ("area", Json::Str("command".into())),
                ("purpose", Json::Str("rates".into())),
            ]))),
            ("command".to_string(), "rate".to_string())
        );
        assert_eq!(
            resolve_preset(Some(&preset(vec![
                ("area", Json::Str("weird".into())),
                ("purpose", Json::Str("weird".into())),
            ]))),
            ("command".to_string(), "list".to_string())
        );
        assert_eq!(
            mode_button_label("deny", "deny"),
            ("禁止リスト（現在）".to_string(), true)
        );
        assert_eq!(
            mode_button_label("off", "deny"),
            ("制限なし".to_string(), false)
        );
        assert_eq!(purpose_button_label("rate"), "対象リストを編集");
        assert_eq!(purpose_button_label("list"), "レート制限を設定");
        assert_eq!(toggled_purpose("rate"), "list");
        assert_eq!(toggled_purpose("list"), "rate");
    }

    #[test]
    fn action_option_description_matches_python() {
        let settings = CommandControlSettings {
            mode: "off".to_string(),
            actions: vec!["general:a".to_string()],
            rates: vec![(
                "vc:x".to_string(),
                RateRule {
                    count: 3,
                    window_seconds: 3600,
                },
            )],
        };
        assert_eq!(
            action_option_description("rate", &settings, "vc:x", "VC"),
            "3回 / 60分"
        );
        assert_eq!(
            action_option_description("rate", &settings, "general:a", "一般"),
            "レート制限なし"
        );
        assert_eq!(
            action_option_description("list", &settings, "general:a", "一般"),
            "対象リストに登録済み"
        );
        assert_eq!(
            action_option_description("list", &settings, "general:b", "一般"),
            "一般"
        );
        let mut settings = settings.clone();
        let (added, notice) = toggle_action(&mut settings, "general:b", &labels);
        assert!(added);
        assert_eq!(notice, "機能B を対象リストに追加しました。");
        let (added, notice) = toggle_action(&mut settings, "general:b", &labels);
        assert!(!added);
        assert_eq!(notice, "機能B を対象リストから外しました。");
    }
}
