//! ユーザーごとのメッセージショートカット設定。
//! 元: core/general/shortcut_settings.py
//!
//! guild_settings ストアへの読み書き（store.get / store.update）は
//! 配線側の責務とし、ここでは保存行（items）に対する純粋な操作を
//! 移植する:
//! - for_user / matching（抽出）
//! - effective_params（旧形式 options と v2 params のマージ）
//! - validate_trigger（トリガーの正規化と検証）
//! - add / update / remove（行列に対する検証付き更新）
//!
//! Python 版との差分:
//! - 保存行は dict ではなく ShortcutItem 型で表す。ストアからの
//!   dict 検証（isinstance で dict 以外を落とす _all の掃除）は
//!   ストア層の責務として、ここでは型付きの行列を受ける。
//! - vc アクションの params 検証に使うレジストリは、遅延 import の
//!   代わりに引数（registry）で受ける。
//! - add / update は非同期の store.update の代わりに、更新後の行列と
//!   対象 item を返す。

use super::quick::{validate_params, ActionSpec, ParamValue};

pub const SECTION: &str = "message_shortcuts";
pub const MAX_SHORTCUTS: usize = 10;

/// ショートカットの action（保存 dict の型付き表現）。
/// root / value / genre が欠けている壊れた行も表せるよう Option。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShortcutAction {
    pub root: Option<String>,
    pub genre: Option<String>,
    pub value: Option<String>,
    /// 旧形式のオプション（game / help の実行時引数）。
    pub options: Vec<(String, ParamValue)>,
}

impl ShortcutAction {
    pub fn new(root: &str, value: &str) -> Self {
        ShortcutAction {
            root: Some(root.to_string()),
            genre: None,
            value: Some(value.to_string()),
            options: Vec::new(),
        }
    }
}

/// ショートカット1件（保存行の型付き表現）。
#[derive(Debug, Clone, PartialEq)]
pub struct ShortcutItem {
    pub id: String,
    pub user_id: i64,
    pub trigger: String,
    pub action: ShortcutAction,
    /// v2 のプリセット値。None は「params キー自体が無い」状態。
    pub params: Option<Vec<(String, ParamValue)>>,
}

/// そのユーザーのショートカットだけを返す。
pub fn for_user(rows: &[ShortcutItem], user_id: i64) -> Vec<ShortcutItem> {
    rows.iter()
        .filter(|item| item.user_id == user_id)
        .cloned()
        .collect()
}

/// 保存済み item の実行時 params を正規化して返す。
/// 旧形式では game / help のオプションが action["options"] に保存
/// されている。v2 の item["params"] があればそちらを正とし、options を
/// その下にマージする（同じキーは params 側が優先。位置は options の
/// 出現順を保ち、params のみのキーは末尾に付く）。
pub fn effective_params(item: &ShortcutItem) -> Vec<(String, ParamValue)> {
    let mut merged: Vec<(String, ParamValue)> = item.action.options.clone();
    if let Some(own) = &item.params {
        for (key, value) in own {
            if let Some(slot) = merged.iter_mut().find(|(k, _)| k == key) {
                slot.1 = value.clone();
            } else {
                merged.push((key.clone(), value.clone()));
            }
        }
    }
    merged
}

/// vc アクションの params をレジストリの ParamSpec で検証する。
/// vc は dispatch_voice_action の署名が固定なので ParamSpec が契約に
/// なる。game は自由形式のため検証しない（従来動作の維持）。
fn validate_shortcut_params(
    action: &ShortcutAction,
    params: &[(String, ParamValue)],
    registry: &[ActionSpec],
) -> Result<Vec<(String, ParamValue)>, String> {
    if params.is_empty() || action.root.as_deref() != Some("vc") {
        return Ok(params.to_vec());
    }
    let Some(value) = &action.value else {
        return Ok(params.to_vec());
    };
    let Some(spec) = registry.iter().find(|s| s.id == format!("vc:{value}")) else {
        return Ok(params.to_vec());
    };
    validate_params(spec, params)
}

/// トリガーを正規化して検証する（空白を含まない1〜80文字）。
pub fn validate_trigger(trigger: &str) -> Result<String, String> {
    // Python: " ".join(str(trigger or "").strip().split())
    let normalized = trigger.split_whitespace().collect::<Vec<_>>().join(" ");
    let valid = !normalized.is_empty()
        && normalized.chars().count() <= 80
        && !normalized.chars().any(char::is_whitespace);
    if !valid {
        return Err("トリガーは空白を含まない1〜80文字で指定してください。".to_string());
    }
    Ok(normalized)
}

/// ショートカットを追加する。更新後の行列と追加された item を返す。
pub fn add(
    rows: &[ShortcutItem],
    user_id: i64,
    trigger: &str,
    action: ShortcutAction,
    params: Option<Vec<(String, ParamValue)>>,
    registry: &[ActionSpec],
) -> Result<(Vec<ShortcutItem>, ShortcutItem), String> {
    let trigger = validate_trigger(trigger)?;
    let mine = for_user(rows, user_id);
    if mine.len() >= MAX_SHORTCUTS {
        return Err(format!(
            "ショートカットは1ユーザーにつき{MAX_SHORTCUTS}個までです。"
        ));
    }
    if mine.iter().any(|item| item.trigger == trigger) {
        return Err("同じトリガー名は既に登録されています。".to_string());
    }
    // id の採番はギルド全体の行数 + 1（Python 版の len(rows) + 1）。
    let mut item = ShortcutItem {
        id: format!("{}:{}", user_id, rows.len() + 1),
        user_id,
        trigger,
        action: action.clone(),
        params: None,
    };
    if let Some(params) = params {
        if !params.is_empty() {
            // v2: プリセット値は item["params"] に保存する。
            item.params = Some(validate_shortcut_params(&action, &params, registry)?);
        }
    }
    let mut next = rows.to_vec();
    next.push(item.clone());
    Ok((next, item))
}

/// ショートカットを更新する。更新後の行列と対象 item を返す。
/// params は None=変更しない、Some(空)=プリセットを消す、
/// Some(非空)=検証して保存する。
#[allow(clippy::too_many_arguments)]
pub fn update(
    rows: &[ShortcutItem],
    user_id: i64,
    item_id: &str,
    trigger: Option<&str>,
    action: Option<ShortcutAction>,
    params: Option<Vec<(String, ParamValue)>>,
    registry: &[ActionSpec],
) -> Result<(Vec<ShortcutItem>, ShortcutItem), String> {
    let mut next = rows.to_vec();
    let Some(index) = next
        .iter()
        .position(|item| item.id == item_id && item.user_id == user_id)
    else {
        return Err("ショートカットが見つかりません。".to_string());
    };
    if let Some(trigger) = trigger {
        let trigger = validate_trigger(trigger)?;
        let duplicated = next.iter().any(|other| {
            other.user_id == user_id && other.id != item_id && other.trigger == trigger
        });
        if duplicated {
            return Err("同じトリガー名は既に登録されています。".to_string());
        }
        next[index].trigger = trigger;
    }
    if let Some(action) = &action {
        next[index].action = action.clone();
    }
    if let Some(params) = params {
        if !params.is_empty() {
            let base_action = action.unwrap_or_else(|| next[index].action.clone());
            next[index].params = Some(validate_shortcut_params(&base_action, &params, registry)?);
        } else {
            next[index].params = None;
        }
    }
    let item = next[index].clone();
    Ok((next, item))
}

/// ショートカットを削除する。更新後の行列と、削除できたかを返す。
pub fn remove(rows: &[ShortcutItem], user_id: i64, item_id: &str) -> (Vec<ShortcutItem>, bool) {
    let kept: Vec<ShortcutItem> = rows
        .iter()
        .filter(|item| !(item.id == item_id && item.user_id == user_id))
        .cloned()
        .collect();
    let removed = kept.len() != rows.len();
    (kept, removed)
}

/// トリガーに一致するショートカットを返す（任意で所有者で絞る）。
pub fn matching(rows: &[ShortcutItem], trigger: &str, user_id: Option<i64>) -> Vec<ShortcutItem> {
    rows.iter()
        .filter(|item| item.trigger == trigger)
        .filter(|item| user_id.is_none() || Some(item.user_id) == user_id)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, user_id: i64, trigger: &str) -> ShortcutItem {
        ShortcutItem {
            id: id.to_string(),
            user_id,
            trigger: trigger.to_string(),
            action: ShortcutAction::new("vc", "join"),
            params: None,
        }
    }

    #[test]
    fn trigger_validation() {
        // Python 原本の実測。
        assert_eq!(validate_trigger("  abc  ").unwrap(), "abc");
        assert_eq!(validate_trigger("x".repeat(80).as_str()).unwrap().len(), 80);
        for bad in ["", "   ", "a  b\tc"] {
            assert_eq!(
                validate_trigger(bad).unwrap_err(),
                "トリガーは空白を含まない1〜80文字で指定してください。"
            );
        }
        assert!(validate_trigger("x".repeat(81).as_str()).is_err());
    }

    #[test]
    fn add_flow_and_ids() {
        // Python 原本の実測: 先頭の空白は除かれ、id は "user:行数+1"。
        let (rows, added) = add(
            &[],
            42,
            "  VC参加 ",
            ShortcutAction::new("vc", "join"),
            None,
            &[],
        )
        .unwrap();
        assert_eq!(added.id, "42:1");
        assert_eq!(added.trigger, "VC参加");
        assert_eq!(rows.len(), 1);
        // 別ユーザーの2件目はギルド全体の行数で採番される（"2:2"）。
        let (_, second) = add(&rows, 2, "b", ShortcutAction::new("vc", "join"), None, &[]).unwrap();
        assert_eq!(second.id, "2:2");
        // 同じトリガーは同一ユーザー内で重複不可。
        let err = add(
            &rows,
            42,
            "VC参加",
            ShortcutAction::new("vc", "leave"),
            None,
            &[],
        )
        .unwrap_err();
        assert_eq!(err, "同じトリガー名は既に登録されています。");
        // 他ユーザーなら同じトリガーでもよい。
        assert!(add(
            &rows,
            7,
            "VC参加",
            ShortcutAction::new("vc", "join"),
            None,
            &[]
        )
        .is_ok());
    }

    #[test]
    fn add_max_limit() {
        let mut rows: Vec<ShortcutItem> = Vec::new();
        for i in 0..10 {
            let (next, _) = add(
                &rows,
                7,
                &format!("t{i}"),
                ShortcutAction::new("vc", "join"),
                None,
                &[],
            )
            .unwrap();
            rows = next;
        }
        let err = add(
            &rows,
            7,
            "t10",
            ShortcutAction::new("vc", "join"),
            None,
            &[],
        )
        .unwrap_err();
        assert_eq!(err, "ショートカットは1ユーザーにつき10個までです。");
    }

    #[test]
    fn effective_params_merge() {
        // Python 原本の実測: options の下に params が優先でマージされる。
        let mut it = item("42:1", 42, "t");
        it.action.options = vec![("a".to_string(), ParamValue::Int(1))];
        it.params = Some(vec![("b".to_string(), ParamValue::Int(2))]);
        assert_eq!(
            effective_params(&it),
            [
                ("a".to_string(), ParamValue::Int(1)),
                ("b".to_string(), ParamValue::Int(2)),
            ]
        );
        // 同じキーは params 側が優先し、位置は options の出現位置。
        it.params = Some(vec![("a".to_string(), ParamValue::Int(9))]);
        assert_eq!(
            effective_params(&it),
            [("a".to_string(), ParamValue::Int(9))]
        );
        // params が無ければ options のみ。
        it.params = None;
        assert_eq!(
            effective_params(&it),
            [("a".to_string(), ParamValue::Int(1))]
        );
    }

    #[test]
    fn update_and_remove() {
        let rows = vec![item("42:1", 42, "VC参加"), item("42:2", 42, "参加2")];
        // トリガー変更。
        let (rows, updated) = update(&rows, 42, "42:1", Some("VC参加改"), None, None, &[]).unwrap();
        assert_eq!(updated.trigger, "VC参加改");
        // 自分以外の同名は重複エラー、自分の既存名は可。
        assert!(update(&rows, 42, "42:1", Some("参加2"), None, None, &[]).is_err());
        assert!(update(&rows, 42, "42:1", Some("VC参加改"), None, None, &[]).is_ok());
        // params={} はプリセットを消す。
        let mut with_params = rows[0].clone();
        with_params.params = Some(vec![("x".to_string(), ParamValue::Int(1))]);
        let rows2 = vec![with_params];
        let (_, cleared) = update(&rows2, 42, "42:1", None, None, Some(vec![]), &[]).unwrap();
        assert_eq!(cleared.params, None);
        // 見つからない場合。
        assert_eq!(
            update(&rows, 42, "nope", None, None, None, &[]).unwrap_err(),
            "ショートカットが見つかりません。"
        );
        // 他人の item は更新・削除できない。
        assert!(update(&rows, 99, "42:1", Some("x"), None, None, &[]).is_err());
        // 削除。
        let (kept, removed) = remove(&rows, 42, "42:1");
        assert!(removed);
        assert_eq!(kept.len(), 1);
        let (_, removed) = remove(&rows, 42, "42:1");
        let (_, removed_again) = remove(&kept, 42, "42:1");
        assert!(removed);
        assert!(!removed_again);
    }

    #[test]
    fn matching_and_for_user() {
        let rows = vec![
            item("42:1", 42, "VC参加"),
            item("7:2", 7, "VC参加"),
            item("42:3", 42, "別"),
        ];
        assert_eq!(for_user(&rows, 42).len(), 2);
        assert_eq!(for_user(&rows, 99).len(), 0);
        assert_eq!(matching(&rows, "VC参加", None).len(), 2);
        assert_eq!(matching(&rows, "VC参加", Some(42)).len(), 1);
        assert_eq!(matching(&rows, "VC参加", Some(99)).len(), 0);
    }

    #[test]
    fn vc_params_validation_uses_registry() {
        use super::super::action_registry::build_vc_actions;
        let registry = build_vc_actions().unwrap();
        let action = ShortcutAction::new("vc", "echo_start");
        // 範囲外はエラー。
        let err = add(
            &[],
            1,
            "t",
            action.clone(),
            Some(vec![("delay".to_string(), ParamValue::Number(99.0))]),
            &registry,
        )
        .unwrap_err();
        assert!(err.contains("以下で指定してください"), "{err}");
        // 正常系は検証を通して保存される。
        let (_, added) = add(
            &[],
            1,
            "t",
            action,
            Some(vec![("delay".to_string(), ParamValue::Number(2.5))]),
            &registry,
        )
        .unwrap();
        assert_eq!(
            added.params,
            Some(vec![("delay".to_string(), ParamValue::Number(2.5))])
        );
        // vc 以外は検証しない（未知キーでも通す）。
        let (_, added) = add(
            &[],
            1,
            "t",
            ShortcutAction::new("game", "dice"),
            Some(vec![("bogus".to_string(), ParamValue::Int(1))]),
            &registry,
        )
        .unwrap();
        assert!(added.params.is_some());
        // params が空なら item に params キー自体を持たない。
        let (_, added) = add(
            &[],
            1,
            "t",
            ShortcutAction::new("vc", "join"),
            Some(vec![]),
            &registry,
        )
        .unwrap();
        assert_eq!(added.params, None);
    }
}
