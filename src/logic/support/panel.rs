//! サポートパネル本体と汎用モーダルの検証・ページングの純粋ロジック。
//! 元: core/support/panel.py（MAX_CLEAR は core/support/clear/cog.py）
//!
//! 対象外: パネル View の構築・dispatch・送信（Discord 配線）。ここでは
//! アクションのページ分割、パネル初期状態の解決（ジャンルのエイリアス
//! 解決・アクションからの現行ジャンル再導出・初期ページ）、モーダル入力
//! の検証、ページめくりボタンの状態を移植する。

use super::common::{
    py_parse_int, resolve_support_genre, support_actions_by_genre, support_genre_for_action,
};

/// メッセージ削除の上限（MAX_CLEAR）。
pub const MAX_CLEAR: i64 = 100;

/// Discord のセレクト選択肢上限。
pub const ACTION_PAGE_SIZE: usize = 25;

/// ジャンルのアクションをセレクト上限（25件）ごとのページに分ける
/// （Python 版 support_action_pages）。空のジャンルは [[]] になる。
pub fn support_action_pages(genre: &str) -> Vec<Vec<(&'static str, &'static str)>> {
    let actions = support_actions_by_genre(genre).unwrap_or(&[]);
    action_pages(actions)
}

/// アクション列をページに分ける（support_action_pages の本体）。
pub fn action_pages<T: Clone>(actions: &[T]) -> Vec<Vec<T>> {
    if actions.is_empty() {
        return vec![Vec::new()];
    }
    actions
        .chunks(ACTION_PAGE_SIZE)
        .map(|c| c.to_vec())
        .collect()
}

/// ジャンルセレクトの選択肢の説明文（"{n}個の機能"）。
pub fn genre_option_description(genre: &str) -> String {
    let count = support_actions_by_genre(genre)
        .map(|a| a.len())
        .unwrap_or(0);
    format!("{count}個の機能")
}

/// 機能セレクトのプレースホルダ（複数ページのときだけ頁数を付ける）。
pub fn action_select_placeholder(page: usize, total_pages: usize) -> String {
    if total_pages > 1 {
        format!("機能を選択してください（{}/{}）", page + 1, total_pages)
    } else {
        "機能を選択してください".to_string()
    }
}

/// ページめくりボタンの状態（ラベル, custom_id, 無効か）。
pub fn action_page_button(delta: i64, page: usize, total_pages: usize) -> (String, String, bool) {
    if delta < 0 {
        (
            "◀ 前へ".to_string(),
            "panel:support:action_prev".to_string(),
            page == 0,
        )
    } else {
        (
            "次へ ▶".to_string(),
            "panel:support:action_next".to_string(),
            page + 1 >= total_pages,
        )
    }
}

/// ページ移動後のページ番号（0..=総ページ-1 に丸める）。
pub fn moved_page(current: i64, delta: i64, total_pages: usize) -> usize {
    let last = total_pages.saturating_sub(1) as i64;
    (current + delta).clamp(0, last.max(0)) as usize
}

/// パネルの初期状態（SupportPanelView.__init__ の状態解決）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelInitialState {
    pub genre: Option<String>,
    pub action: Option<String>,
    pub action_page: usize,
}

/// genre 引数と保存済みショートカットから初期状態を解決する。
/// requested_genre / saved_genre はどちらも空文字を未指定として扱う
/// （Python の `genre or saved_genre`）。
pub fn resolve_initial_state(
    requested_genre: Option<&str>,
    saved_genre: Option<&str>,
    saved_action: Option<&str>,
) -> PanelInitialState {
    fn non_empty(s: Option<&str>) -> Option<&str> {
        s.filter(|v| !v.is_empty())
    }
    let picked = non_empty(requested_genre).or_else(|| non_empty(saved_genre));
    let mut genre: Option<String> = picked.map(|g| resolve_support_genre(g).to_string());
    let action = non_empty(saved_action).map(str::to_string);
    if let Some(action_value) = &action {
        if let Some(current) = support_genre_for_action(action_value) {
            let in_current_genre = match &genre {
                Some(g) => match support_actions_by_genre(g) {
                    Some(items) => items.iter().any(|(_, v)| v == action_value),
                    None => false,
                },
                None => false,
            };
            if !in_current_genre {
                genre = Some(current.to_string());
            }
        }
    }
    let mut action_page = 0;
    if let (Some(g), Some(action_value)) = (&genre, &action) {
        for (index, chunk) in support_action_pages(g).iter().enumerate() {
            if chunk.iter().any(|(_, v)| v == action_value) {
                action_page = index;
                break;
            }
        }
    }
    PanelInitialState {
        genre,
        action,
        action_page,
    }
}

/// パネルを閉じたときに保存するショートカット内容（shortcut_action）。
pub fn shortcut_action(state: &PanelInitialState) -> Option<(String, String, String)> {
    match (&state.genre, &state.action) {
        (Some(genre), Some(action)) => Some(("support".to_string(), genre.clone(), action.clone())),
        _ => None,
    }
}

/// メッセージ削除モーダルの件数検証（SupportClearModal.on_submit）。
pub fn validate_clear_count(value: &str) -> Result<i64, String> {
    let count = match py_parse_int(value) {
        Some(n) => n,
        None => return Err("件数は整数で入力してください。".to_string()),
    };
    if !(1..=MAX_CLEAR).contains(&count) {
        return Err(format!("件数は1〜{MAX_CLEAR}で指定してください。"));
    }
    Ok(count)
}

/// 抽選モーダルの数値検証（GiveawayModal.on_submit）。
/// Ok は (当選人数, 締切までの分数)。
pub fn validate_giveaway_numbers(winners: &str, minutes: &str) -> Result<(i64, i64), String> {
    match (py_parse_int(winners), py_parse_int(minutes)) {
        (Some(w), Some(m)) => Ok((w, m)),
        _ => Err("当選人数と分数は整数で入力してください。".to_string()),
    }
}

/// 抽選作成の権限（サーバー管理 or 管理者）。
pub fn can_create_giveaway(perms: Option<&super::common::GuildPerms>) -> bool {
    super::common::can_manage_guild(perms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_action_pages_match_python() {
        // 現行ジャンルは全て 1 ページ（導線最適化 U2）
        for genre in [
            "moderation",
            "roles",
            "logs",
            "automation",
            "notices",
            "boardnotify",
            "sns",
            "analysis",
        ] {
            let pages = support_action_pages(genre);
            assert_eq!(pages.len(), 1, "{genre}");
            assert_eq!(
                pages[0].len(),
                support_actions_by_genre(genre).unwrap().len()
            );
        }
        assert_eq!(support_action_pages("moderation")[0][0], ("Muted", "muted"));
        assert_eq!(
            support_action_pages("analysis")[0][0],
            ("人物分析", "person_analysis")
        );
        // 合成ジャンル 60 件 → 25/25/10
        let big: Vec<(String, String)> = (0..60)
            .map(|i| (format!("機能{i}"), format!("v{i}")))
            .collect();
        let pages = action_pages(&big);
        assert_eq!(
            pages.iter().map(|p| p.len()).collect::<Vec<_>>(),
            [25, 25, 10]
        );
        // 空 → [[]]
        let empty: Vec<String> = vec![];
        assert_eq!(action_pages(&empty), vec![Vec::<String>::new()]);
        assert_eq!(genre_option_description("sns"), "5個の機能");
        assert_eq!(genre_option_description("automation"), "23個の機能");
    }

    #[test]
    fn page_buttons_match_python() {
        assert_eq!(action_select_placeholder(0, 1), "機能を選択してください");
        assert_eq!(
            action_select_placeholder(1, 3),
            "機能を選択してください（2/3）"
        );
        assert_eq!(
            action_page_button(-1, 0, 3),
            (
                "◀ 前へ".to_string(),
                "panel:support:action_prev".to_string(),
                true
            )
        );
        assert_eq!(
            action_page_button(1, 2, 3),
            (
                "次へ ▶".to_string(),
                "panel:support:action_next".to_string(),
                true
            )
        );
        assert!(!action_page_button(1, 0, 3).2);
        assert_eq!(moved_page(0, -1, 3), 0);
        assert_eq!(moved_page(1, 1, 3), 2);
        assert_eq!(moved_page(2, 1, 3), 2);
    }

    #[test]
    fn resolve_initial_state_matches_python() {
        // 指定なし
        let state = resolve_initial_state(None, None, None);
        assert_eq!(
            state,
            PanelInitialState {
                genre: None,
                action: None,
                action_page: 0
            }
        );
        // 旧ジャンルはエイリアス解決される
        let state = resolve_initial_state(Some("assist"), None, None);
        assert_eq!(state.genre.as_deref(), Some("automation"));
        let state = resolve_initial_state(Some("rta"), None, None);
        assert_eq!(state.genre.as_deref(), Some("boardnotify"));
        // 保存ジャンルより引数が優先
        let state = resolve_initial_state(Some("sns"), Some("roles"), None);
        assert_eq!(state.genre.as_deref(), Some("sns"));
        let state = resolve_initial_state(None, Some("roles"), None);
        assert_eq!(state.genre.as_deref(), Some("roles"));
        // アクションが別ジャンルへ移った旧ショートカットは現行ジャンルへ再導出
        let state = resolve_initial_state(None, Some("moderation"), Some("assist_welcome"));
        assert_eq!(state.genre.as_deref(), Some("automation"));
        assert_eq!(state.action.as_deref(), Some("assist_welcome"));
        // アクションが保存ジャンルに含まれていればそのまま
        let state = resolve_initial_state(None, Some("automation"), Some("assist_welcome"));
        assert_eq!(state.genre.as_deref(), Some("automation"));
        // 未知のアクションでは再導出しない
        let state = resolve_initial_state(None, Some("roles"), Some("unknown_action"));
        assert_eq!(state.genre.as_deref(), Some("roles"));
        assert_eq!(
            shortcut_action(&state),
            Some((
                "support".to_string(),
                "roles".to_string(),
                "unknown_action".to_string()
            ))
        );
        let state = resolve_initial_state(None, Some("roles"), None);
        assert_eq!(shortcut_action(&state), None);
    }

    #[test]
    fn modal_validation_matches_python() {
        assert_eq!(validate_clear_count("10"), Ok(10));
        assert_eq!(validate_clear_count("100"), Ok(100));
        assert_eq!(validate_clear_count(" 7 "), Ok(7));
        assert_eq!(validate_clear_count("+5"), Ok(5));
        assert_eq!(
            validate_clear_count("0").unwrap_err(),
            "件数は1〜100で指定してください。"
        );
        assert_eq!(
            validate_clear_count("101").unwrap_err(),
            "件数は1〜100で指定してください。"
        );
        assert_eq!(
            validate_clear_count("abc").unwrap_err(),
            "件数は整数で入力してください。"
        );
        assert_eq!(
            validate_clear_count("1.5").unwrap_err(),
            "件数は整数で入力してください。"
        );
        assert_eq!(validate_giveaway_numbers("2", "30"), Ok((2, 30)));
        assert_eq!(
            validate_giveaway_numbers("x", "30").unwrap_err(),
            "当選人数と分数は整数で入力してください。"
        );
        assert_eq!(
            validate_giveaway_numbers("2", "").unwrap_err(),
            "当選人数と分数は整数で入力してください。"
        );
    }
}
