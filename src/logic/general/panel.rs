//! 汎用パネル本体のロジック（ジャンル/アクション選択まわり）。
//! 元: core/general/panel.py
//!
//! Discord の View / Select 本体は配線側の責務とし、ここでは次を移植する:
//! - 表示ジャンル順（通常モードは経済3ジャンルをマネーへ統合）
//! - ジャンルのアクション一覧と25件ページ分割
//! - パネルの初期状態（保存済みショートカットからのジャンル解決・
//!   アクションが含まれるページの初期表示）
//! - 送金確認ビュー（PayConfirmView）の文面
//!
//! Python 版との差分:
//! - general_panel_actions は未知のジャンルで KeyError の代わりに
//!   None を返す。general_action_pages はその場合も [[]] に倒す。

use super::common::{genre_actions, resolve_genre_alias, GENERAL_GENRES};
use super::wallet::fmt_thousands;

/// Discord のセレクト選択肢上限。
pub const ACTION_PAGE_SIZE: usize = 25;

/// /general パネル（通常モード）のマネージャンル入口。マネーパネルの
/// 6カテゴリと1対1で対応する。
pub const MONEY_PANEL_ENTRIES: &[(&str, &str)] = &[
    ("マネーパネル", "money_panel"),
    ("市場（交換）", "money_panel_market"),
    ("アイテム", "money_panel_items"),
    ("合成・工房（生産）", "money_panel_craft"),
    ("あそぶ", "money_panel_play"),
    ("その他", "money_panel_more"),
];

/// 通常モードで表示しない旧ジャンル（マネーへ統合）。
pub const MERGED_ECONOMY_GENRES: &[&str] = &["trade_craft", "play"];

/// パネルに表示するジャンル順。通常モードは経済3ジャンルをマネーへ
/// 統合する。ショートカット作成モードではカタログ全体（13ジャンル）を出す。
pub fn general_panel_genres(shortcut_mode: bool) -> Vec<&'static str> {
    GENERAL_GENRES
        .iter()
        .map(|(genre, _)| *genre)
        .filter(|genre| shortcut_mode || !MERGED_ECONOMY_GENRES.contains(genre))
        .collect()
}

/// パネルに表示するジャンルのアクション一覧（(ラベル, 値) の並び）。
/// 通常モードのマネージャンルはマネーパネルの6カテゴリ入口だけを出す。
/// 未知のジャンルは None（Python 版は KeyError）。
pub fn general_panel_actions(
    genre: &str,
    shortcut_mode: bool,
) -> Option<Vec<(&'static str, &'static str)>> {
    if genre == "money" && !shortcut_mode {
        return Some(MONEY_PANEL_ENTRIES.to_vec());
    }
    genre_actions(genre).map(|items| items.to_vec())
}

/// ジャンルのアクションをセレクト上限（25件）ごとのページに分ける。
/// 空（または未知のジャンル）なら [[]]。
pub fn general_action_pages(
    genre: &str,
    shortcut_mode: bool,
) -> Vec<Vec<(&'static str, &'static str)>> {
    let actions = general_panel_actions(genre, shortcut_mode).unwrap_or_default();
    if actions.is_empty() {
        return vec![Vec::new()];
    }
    actions
        .chunks(ACTION_PAGE_SIZE)
        .map(|chunk| chunk.to_vec())
        .collect()
}

/// ページ番号を範囲内へ丸める（GeneralActionSelect の clamp）。
pub fn clamp_page(page: i64, total_pages: usize) -> usize {
    let last = total_pages.saturating_sub(1);
    page.clamp(0, last as i64) as usize
}

/// ジャンルセレクトの説明文（"{件数}個の機能"）。
pub fn genre_option_description(genre: &str, shortcut_mode: bool) -> String {
    let count = general_panel_actions(genre, shortcut_mode)
        .map(|items| items.len())
        .unwrap_or(0);
    format!("{count}個の機能")
}

// ============================================================
// パネルの初期状態（GeneralPanel.__init__ の状態解決）
// ============================================================

/// GeneralPanel の初期状態（ジャンル・エイリアス解決済み）。
#[derive(Debug, Clone, PartialEq)]
pub struct GeneralPanelState {
    pub genre: Option<String>,
    pub action: Option<String>,
    pub action_page: usize,
    pub shortcut_mode: bool,
    /// パネルの所有者（状態駆動ハンドラの本人確認用、バッチ BT）。
    pub owner_id: u64,
}

impl GeneralPanelState {
    /// genre 引数と保存済みショートカット（saved_genre / saved_action）
    /// から初期状態を決める。通常モードでは旧 trade_craft / play は
    /// マネージャンルに統合し、エイリアスも解決する。保存済み
    /// アクションがある場合は、それが含まれるページを初期表示にする。
    pub fn new(
        genre: Option<&str>,
        saved_genre: Option<&str>,
        saved_action: Option<&str>,
        shortcut_mode: bool,
    ) -> Self {
        let mut resolved = genre.or(saved_genre).map(|g| g.to_string());
        if !shortcut_mode {
            if let Some(g) = &resolved {
                if MERGED_ECONOMY_GENRES.contains(&g.as_str()) {
                    resolved = Some("money".to_string());
                }
            }
        }
        let resolved = resolved.map(|g| resolve_genre_alias(&g).to_string());
        let mut action_page = 0;
        if let (Some(g), Some(action)) = (&resolved, saved_action) {
            if genre_actions(g).is_some() {
                for (index, chunk) in general_action_pages(g, shortcut_mode).iter().enumerate() {
                    if chunk.iter().any(|(_, value)| *value == action) {
                        action_page = index;
                        break;
                    }
                }
            }
        }
        GeneralPanelState {
            genre: resolved,
            action: saved_action.map(|a| a.to_string()),
            action_page,
            shortcut_mode,
            owner_id: 0,
        }
    }

    /// refresh 時のページ丸め（現在のジャンルのページ数に合わせる）。
    pub fn clamped_page(&self) -> usize {
        let Some(genre) = &self.genre else {
            return 0;
        };
        let pages = general_action_pages(genre, self.shortcut_mode);
        clamp_page(self.action_page as i64, pages.len())
    }

    /// 選択中アクションのショートカット表現（shortcut_action）。
    pub fn shortcut_action(&self) -> Option<(String, String)> {
        match (&self.genre, &self.action) {
            (Some(genre), Some(action)) => Some((genre.clone(), action.clone())),
            _ => None,
        }
    }
}

// ============================================================
// 送金確認ビュー（PayConfirmView）の文面
// ============================================================

/// 確認文面。mention が無ければ表示名で代用する（Python 版の
/// `getattr(receiver, "mention", None) or name`）。
pub fn pay_confirm_text(name: &str, mention: Option<&str>, amount: i64) -> String {
    let mention = mention.unwrap_or(name);
    format!(
        "{} さん（{}）へ **{} AGO** を送りますか？\n送金は取り消せません。宛先と金額を確認してください。",
        name,
        mention,
        fmt_thousands(amount)
    )
}

/// タイムアウト時の文面。
pub fn pay_timeout_text() -> &'static str {
    "時間切れのため送金しませんでした。"
}

/// PayModal の事前検証（送信直後の明らかに無効なものだけを弾く）。
/// 最終判定（残高・prison 再チェック含む）は確認後の pay 側で行う。
/// 戻り値はエラー文（あれば）。
pub fn pay_modal_precheck(amount: i64, is_self: bool, receiver_is_bot: bool) -> Option<String> {
    if amount <= 0 {
        return Some(super::wallet::PAY_MIN_AMOUNT.to_string());
    }
    if is_self {
        return Some(super::wallet::PAY_TO_SELF.to_string());
    }
    if receiver_is_bot {
        return Some(super::wallet::PAY_TO_BOT.to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_genres_modes() {
        // Python 原本の実測。
        assert_eq!(
            general_panel_genres(false),
            [
                "money",
                "rta",
                "boardnotify_rta",
                "exp",
                "survival",
                "garden",
                "fortune",
                "utility",
                "custom",
                "zeta",
                "make_image",
            ]
        );
        assert_eq!(general_panel_genres(true).len(), 13);
    }

    #[test]
    fn panel_actions_and_pages() {
        // 通常モードの money は6カテゴリ入口のみ。
        let money = general_panel_actions("money", false).unwrap();
        assert_eq!(money.len(), 6);
        assert_eq!(money[0], ("マネーパネル", "money_panel"));
        assert_eq!(money[3], ("合成・工房（生産）", "money_panel_craft"));
        // ショートカットモードではレジストリどおり10件。
        assert_eq!(general_panel_actions("money", true).unwrap().len(), 10);
        // ページ分割（Python 実測: money shortcut は [10]、play は [11]）。
        let pages = general_action_pages("money", true);
        assert_eq!(pages.iter().map(|p| p.len()).collect::<Vec<_>>(), [10]);
        let pages = general_action_pages("play", true);
        assert_eq!(pages.iter().map(|p| p.len()).collect::<Vec<_>>(), [11]);
        // 未知のジャンル。
        assert_eq!(general_panel_actions("nope", false), None);
        assert_eq!(
            general_action_pages("nope", false),
            vec![Vec::<(&str, &str)>::new()]
        );
        assert_eq!(genre_option_description("money", false), "6個の機能");
    }

    #[test]
    fn panel_state_resolution() {
        // 旧ジャンルは通常モードで money へ統合される。
        let state = GeneralPanelState::new(None, Some("play"), Some("slot"), false);
        assert_eq!(state.genre.as_deref(), Some("money"));
        assert_eq!(state.action.as_deref(), Some("slot"));
        // ショートカットモードでは統合しない。
        let state = GeneralPanelState::new(None, Some("play"), Some("slot"), true);
        assert_eq!(state.genre.as_deref(), Some("play"));
        // エイリアス解決。
        let state = GeneralPanelState::new(Some("miq"), None, None, false);
        assert_eq!(state.genre.as_deref(), Some("make_image"));
        // 未指定。
        let state = GeneralPanelState::new(None, None, None, false);
        assert_eq!(state.genre, None);
        assert_eq!(state.shortcut_action(), None);
        let state = GeneralPanelState::new(Some("fortune"), None, Some("omikuji"), false);
        assert_eq!(
            state.shortcut_action(),
            Some(("fortune".to_string(), "omikuji".to_string()))
        );
    }

    #[test]
    fn page_clamp() {
        assert_eq!(clamp_page(-1, 3), 0);
        assert_eq!(clamp_page(1, 3), 1);
        assert_eq!(clamp_page(9, 3), 2);
        assert_eq!(clamp_page(9, 1), 0);
    }

    #[test]
    fn pay_texts() {
        assert_eq!(
            pay_confirm_text("太郎", Some("<@42>"), 1500),
            "太郎 さん（<@42>）へ **1,500 AGO** を送りますか？\n送金は取り消せません。宛先と金額を確認してください。"
        );
        assert_eq!(
            pay_confirm_text("太郎", None, 100),
            "太郎 さん（太郎）へ **100 AGO** を送りますか？\n送金は取り消せません。宛先と金額を確認してください。"
        );
        assert_eq!(pay_timeout_text(), "時間切れのため送金しませんでした。");
        assert_eq!(
            pay_modal_precheck(0, false, false).as_deref(),
            Some(super::super::wallet::PAY_MIN_AMOUNT)
        );
        assert!(pay_modal_precheck(10, false, false).is_none());
    }
}
