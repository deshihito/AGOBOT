//! ショートカット管理のロジック部（UI と実行まわり）。
//! 元: core/general/shortcuts.py
//!
//! Discord の View / Modal / Message アダプタ本体は配線側の責務とし、
//! ここでは次を移植する:
//! - shortcut_vc_params（vc パラメータの実行時クリーニング）
//! - パラメータ設定ステップの初期値・振り分け・表示行
//! - 管理画面の一覧説明文
//! - メッセージ経由実行のガード判定（所有者・公開反転ブロック）
//!
//! Python 版との差分:
//! - レジストリは default_registry() の遅延構築ではなく引数で受ける。
//! - 不正パラメータを落とした際のログ出力は配線側の責務とし、
//!   ここでは落とした結果だけを返す。

use super::action_registry::MESSAGE_SHORTCUT_BLOCKED_IDS;
use super::quick::{validate_params, ActionSpec, ParamSpec, ParamValue};
use super::shortcut_settings::{effective_params, ShortcutItem, MAX_SHORTCUTS};

/// vc ショートカットの params を ParamSpec で検証し、定義済みキーだけを
/// 返す。保存データが古い・壊れている場合でも実行自体は止めず、不正な
/// キー・値はそのキーだけ落として実行する。
pub fn shortcut_vc_params(
    value: &str,
    params: &[(String, ParamValue)],
    registry: &[ActionSpec],
) -> Vec<(String, ParamValue)> {
    if params.is_empty() {
        return Vec::new();
    }
    let Some(spec) = registry.iter().find(|s| s.id == format!("vc:{value}")) else {
        return Vec::new();
    };
    if spec.params.is_empty() {
        return Vec::new();
    }
    let mut cleaned = Vec::new();
    for (name, raw) in params {
        if let Ok(mut valid) = validate_params(spec, &[(name.clone(), raw.clone())]) {
            cleaned.append(&mut valid);
        }
        // 落としたキーは配線側でログに残す（Python 版は logger.warning）。
    }
    cleaned
}

/// パラメータ設定ステップの初期プリセット（ShortcutParamsView.__init__）。
/// 編集時で、保存済み action の root/value が対象と一致する場合だけ、
/// 保存済みプリセットを ParamSpec にあるキーに絞って初期表示する。
pub fn initial_preset_params(
    item: Option<&ShortcutItem>,
    action_root: &str,
    action_value: &str,
    spec: &ActionSpec,
) -> Vec<(String, ParamValue)> {
    let Some(item) = item else {
        return Vec::new();
    };
    if item.action.root.as_deref() != Some(action_root)
        || item.action.value.as_deref() != Some(action_value)
    {
        return Vec::new();
    }
    effective_params(item)
        .into_iter()
        .filter(|(key, _)| spec.params.iter().any(|p| &p.name == key))
        .collect()
}

/// パラメータの振り分け: (セレクト用 choice/bool, モーダル用
/// text/int/number/duration)。
pub fn partition_params(spec: &ActionSpec) -> (Vec<&ParamSpec>, Vec<&ParamSpec>) {
    let select = spec
        .params
        .iter()
        .filter(|p| matches!(p.param_type.as_str(), "choice" | "bool"))
        .collect();
    let modal = spec
        .params
        .iter()
        .filter(|p| {
            matches!(
                p.param_type.as_str(),
                "text" | "int" | "number" | "duration"
            )
        })
        .collect();
    (select, modal)
}

/// Python の str(value) 相当の表示（bool は True/False、float は
/// 整数値なら "x.0" 形式）。
fn py_str_value(value: &ParamValue) -> String {
    match value {
        ParamValue::Bool(b) => {
            if *b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        ParamValue::Int(v) => v.to_string(),
        ParamValue::Number(v) => {
            if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e16 {
                format!("{v:.1}")
            } else {
                format!("{v}")
            }
        }
        ParamValue::Text(s) => s.clone(),
    }
}

/// パラメータ設定画面の表示行（ShortcutParamsView.embed の行組み立て）。
pub fn param_lines(spec: &ActionSpec, params: &[(String, ParamValue)]) -> Vec<String> {
    spec.params
        .iter()
        .map(|param| {
            let value = params
                .iter()
                .find(|(key, _)| key == &param.name)
                .map(|(_, value)| value);
            let shown = match value {
                None => "（未設定：既定値）".to_string(),
                Some(value) => format!("`{}`", py_str_value(value)),
            };
            let suffix = if param.required {
                " ※実行に必要"
            } else {
                ""
            };
            format!("**{}**: {}{}", param.label, shown, suffix)
        })
        .collect()
}

/// 管理画面の一覧説明文（ShortcutManagerView.embed）。
/// items は表示対象ユーザー分（for_user 済み）を渡す。
pub fn manager_description(items: &[ShortcutItem], notice: Option<&str>) -> String {
    let lines: Vec<String> = items
        .iter()
        .map(|item| {
            let root = item.action.root.as_deref().unwrap_or("None");
            let value = item.action.value.as_deref().unwrap_or("None");
            format!("`{}` → {}/{}", item.trigger, root, value)
        })
        .collect();
    let mut description = String::new();
    if let Some(notice) = notice {
        description.push_str(notice);
        description.push_str("\n\n");
    }
    if lines.is_empty() {
        description.push_str("登録はありません。");
    } else {
        description.push_str(&lines.join("\n"));
    }
    description.push_str(&format!("\n\n登録数: {}/{}", items.len(), MAX_SHORTCUTS));
    description
}

/// メッセージ経由ショートカットの実行ガード（execute_shortcut の判定部）。
/// 所有者本人でなければ実行しない。ephemeral 前提の個人向け応答
/// （MESSAGE_SHORTCUT_BLOCKED_IDS）はこの経路で実行しない。
/// MIQ トリガーの除外は miq 側（is_miq_trigger）の責務。
pub fn can_execute_via_message(item: &ShortcutItem, author_id: i64) -> bool {
    if item.user_id != author_id {
        return false;
    }
    if item.action.root.as_deref() == Some("general") {
        let value = item.action.value.as_deref().unwrap_or("None");
        if MESSAGE_SHORTCUT_BLOCKED_IDS.contains(&format!("general:{value}").as_str()) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::action_registry::build_vc_actions;
    use super::super::shortcut_settings::ShortcutAction;
    use super::*;

    fn item(user_id: i64, trigger: &str, root: &str, value: &str) -> ShortcutItem {
        ShortcutItem {
            id: format!("{user_id}:1"),
            user_id,
            trigger: trigger.to_string(),
            action: ShortcutAction::new(root, value),
            params: None,
        }
    }

    #[test]
    fn vc_params_cleaning() {
        // Python 原本の実測: 定義済みで妥当なキーだけが残る。
        let registry = build_vc_actions().unwrap();
        let cleaned = shortcut_vc_params(
            "echo_start",
            &[
                ("delay".to_string(), ParamValue::Number(5.0)),
                ("bogus".to_string(), ParamValue::Int(1)),
            ],
            &registry,
        );
        assert_eq!(cleaned, [("delay".to_string(), ParamValue::Number(5.0))]);
        // 範囲外の値も落とす。
        let cleaned = shortcut_vc_params(
            "echo_start",
            &[("delay".to_string(), ParamValue::Number(99.0))],
            &registry,
        );
        assert!(cleaned.is_empty());
        // 未知のアクション / ParamSpec の無いアクション / 空 params。
        assert!(
            shortcut_vc_params("nope", &[("a".to_string(), ParamValue::Int(1))], &registry)
                .is_empty()
        );
        assert!(
            shortcut_vc_params("join", &[("a".to_string(), ParamValue::Int(1))], &registry)
                .is_empty()
        );
        assert!(shortcut_vc_params("echo_start", &[], &registry).is_empty());
    }

    #[test]
    fn preset_initial_params() {
        let registry = build_vc_actions().unwrap();
        let spec = registry.iter().find(|s| s.id == "vc:echo_start").unwrap();
        let mut saved = item(1, "t", "vc", "echo_start");
        saved.params = Some(vec![
            ("delay".to_string(), ParamValue::Number(3.0)),
            ("unknown".to_string(), ParamValue::Int(1)),
        ]);
        // 一致する編集時は ParamSpec にあるキーだけ初期表示する。
        assert_eq!(
            initial_preset_params(Some(&saved), "vc", "echo_start", spec),
            [("delay".to_string(), ParamValue::Number(3.0))]
        );
        // 対象が違えば初期値は空。
        assert!(initial_preset_params(Some(&saved), "vc", "karaoke_start", spec).is_empty());
        assert!(initial_preset_params(None, "vc", "echo_start", spec).is_empty());
    }

    #[test]
    fn partition_and_lines() {
        let registry = build_vc_actions().unwrap();
        let spec = registry
            .iter()
            .find(|s| s.id == "vc:gvc_room_create")
            .unwrap();
        let (select, modal) = partition_params(spec);
        assert!(select.is_empty());
        assert_eq!(modal.len(), 5);
        let lines = param_lines(
            spec,
            &[("name".to_string(), ParamValue::Text("部屋".to_string()))],
        );
        assert_eq!(lines[0], "**ルーム名**: `部屋` ※実行に必要");
        assert_eq!(
            lines[1],
            "**最大参加サーバー数（0=無制限）**: （未設定：既定値）"
        );
        let echo = registry.iter().find(|s| s.id == "vc:echo_start").unwrap();
        let (select, modal) = partition_params(echo);
        assert!(select.is_empty());
        assert_eq!(modal.len(), 1);
    }

    #[test]
    fn manager_description_text() {
        let items = vec![
            item(42, "VC参加", "vc", "join"),
            item(42, "状況", "general", "status"),
        ];
        assert_eq!(
            manager_description(&items, None),
            "`VC参加` → vc/join\n`状況` → general/status\n\n登録数: 2/10"
        );
        assert_eq!(
            manager_description(&[], Some("削除しました。")),
            "削除しました。\n\n登録はありません。\n\n登録数: 0/10"
        );
    }

    #[test]
    fn message_execution_guard() {
        // 所有者以外は実行不可。
        assert!(!can_execute_via_message(&item(42, "t", "vc", "join"), 99));
        assert!(can_execute_via_message(&item(42, "t", "vc", "join"), 42));
        // general の個人向け応答はメッセージ経由で実行しない。
        assert!(!can_execute_via_message(
            &item(42, "t", "general", "status"),
            42
        ));
        assert!(!can_execute_via_message(
            &item(42, "t", "general", "miq_settings"),
            42
        ));
        assert!(can_execute_via_message(
            &item(42, "t", "general", "omikuji"),
            42
        ));
    }
}
