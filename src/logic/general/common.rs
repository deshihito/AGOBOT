//! 汎用機能の共通基盤（定数・ジャンル定義）。
//! 元: core/general/common.py（元 cogs/general.py の冒頭部）
//!
//! ここでは Discord 配線・EXP 保存系に触れない、定数データとその
//! 解決ヘルパだけを移植する:
//! - EXP 設定値
//! - GENERAL_GENRES / GENERAL_GENRE_ALIASES（ジャンル定義と旧名移行）
//! - GENERAL_ACTIONS（ジャンル別アクションの正リスト）
//! - MONEY_PRISON_BLOCKED_VALUES（逮捕中に拒否するマネー系アクション）
//! - MONEY_PANEL_CATEGORY_VALUES（マネーパネルカテゴリへの入口対応）
//!
//! Python 版との差分:
//! - dict は順序を保つため `&[(&str, ...)]` のスライスで表す。

// ============================================================
// EXP 設定
// ============================================================
pub const CHAT_EXP_BASE: i64 = 50;
pub const CHAT_EXP_RATIO: f64 = 1.25;
pub const VC_EXP_BASE: i64 = 50;
pub const VC_EXP_RATIO: f64 = 1.25;

pub const CHAT_EXP_INTERVAL: i64 = 5 * 60;
pub const VC_EXP_INTERVAL: i64 = 5 * 60;
pub const CHAT_EXP_PER_GRANT: i64 = 5;
pub const VC_EXP_PER_GRANT: i64 = 5;
pub const VC_MAX_GAP_SECONDS: i64 = 3 * 60;
pub const HISTORY_FUTURE_TOLERANCE: i64 = 60;

pub const EXP_STORE_KEY: &str = "exp";

/// ジャンル定義: (ジャンル値, (表示ラベル, 説明))。
/// ジャンル説明は、ラベルや配下の機能名から読み取れない情報がある
/// 場合だけ書く（空文字 = 説明なし）。
pub const GENERAL_GENRES: &[(&str, (&str, &str))] = &[
    ("money", ("マネー", "")),
    ("trade_craft", ("取引・生産", "")),
    ("play", ("あそぶ", "")),
    ("rta", ("ランキング", "")),
    ("boardnotify_rta", ("boardNotify RTA", "")),
    ("exp", ("EXP・レベル", "チャット・VC・generalのEXPとレベル")),
    ("survival", ("fujo status", "メンバーの安否・不在の検知")),
    ("garden", ("栽培", "")),
    ("fortune", ("占い", "")),
    ("utility", ("ユーティリティ", "")),
    ("custom", ("設定・AI", "")),
    ("zeta", ("ZetaModoki", "ロールプレイ会話")),
    ("make_image", ("画像作成", "")),
];

/// 旧ジャンルで保存されたショートカットを新しいジャンルへ移行する
/// （導線最適化 S7）。miq / meme は「画像作成」(make_image) へ統合。
pub const GENERAL_GENRE_ALIASES: &[(&str, &str)] = &[
    ("translation", "custom"),
    ("miq", "make_image"),
    ("meme", "make_image"),
];

/// ジャンルの (ラベル, 説明) を引く。無ければ None（Python 版は KeyError）。
pub fn genre_label(genre: &str) -> Option<(&'static str, &'static str)> {
    GENERAL_GENRES
        .iter()
        .find(|(value, _)| *value == genre)
        .map(|(_, label)| *label)
}

/// 旧ジャンル名を現行ジャンル名へ解決する（エイリアスに無ければそのまま）。
pub fn resolve_genre_alias(genre: &str) -> &str {
    GENERAL_GENRE_ALIASES
        .iter()
        .find(|(old, _)| *old == genre)
        .map(|(_, new)| *new)
        .unwrap_or(genre)
}

/// 逮捕中（core/game/hub/prison.py）に実行を拒否するマネージャンルの
/// アクション値。表示系（money_panel / status / coin_leaderboard /
/// market / items / workshop / lottery のパネル表示）は含めない。
pub const MONEY_PRISON_BLOCKED_VALUES: &[&str] = &[
    "pay",
    "token_buy",
    "token_sell",
    "item_buy",
    "item_use",
    "item_sell",
    "box_open",
    "machine_buy",
    "workshop_claim",
    "craft",
    "craft_commission",
    "mining",
    "lottery_buy",
    "steal",
    "slot",
    "double",
    "blackjack",
    "dice",
    "bj_duel",
    "gacha",
    "starter_claim",
    "daily_bonus_claim",
];

/// 逮捕中に実行を拒否するアクションかどうか。
pub fn is_money_prison_blocked(value: &str) -> bool {
    MONEY_PRISON_BLOCKED_VALUES.contains(&value)
}

/// マネーパネルのカテゴリへ直接開く入口（導線最適化 U1）。
/// キーは dispatch_general が受ける値、値は money_panel.CATEGORIES の
/// カテゴリ。レジストリ (GENERAL_ACTIONS) には載せないパネル専用値。
pub const MONEY_PANEL_CATEGORY_VALUES: &[(&str, &str)] = &[
    ("money_panel", "home"),
    ("money_panel_market", "market"),
    ("money_panel_items", "items"),
    ("money_panel_craft", "craft"),
    ("money_panel_play", "play"),
    ("money_panel_more", "more"),
];

/// dispatch 値をマネーパネルのカテゴリへ解決する。対象外は None。
pub fn money_panel_category(value: &str) -> Option<&'static str> {
    MONEY_PANEL_CATEGORY_VALUES
        .iter()
        .find(|(key, _)| *key == value)
        .map(|(_, category)| *category)
}

/// ジャンル別アクションの正リスト: (ジャンル, [(ラベル, 値), ...])。
/// 経済系は旧 money 1ジャンル36件の平積みを、money パネルのカテゴリ
/// 分類に沿って3ジャンルへ分割した（アクションIDは不変）。
pub const GENERAL_ACTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "money",
        &[
            ("マネーパネル", "money_panel"),
            ("プレイヤー状況", "status"),
            ("コイン送金", "pay"),
            ("コイン保有ランキング", "coin_leaderboard"),
            ("日報DM", "daily_report"),
            ("スターター受取", "starter_claim"),
            ("デイリーボーナス受取", "daily_bonus_claim"),
            ("脱獄試行", "jailbreak"),
            ("クラン", "clan"),
            ("クラン管理", "clan_manage"),
        ],
    ),
    (
        "trade_craft",
        &[
            ("市場", "market"),
            ("アゴトークンを買う", "token_buy"),
            ("アゴトークンを売る", "token_sell"),
            ("アイテム", "items"),
            ("アイテムを買う", "item_buy"),
            ("アイテムを使う", "item_use"),
            ("アイテムを売る", "item_sell"),
            ("宝箱を開ける", "box_open"),
            ("ロールショップ", "role_shop"),
            ("ロールショップ商品管理", "role_shop_manage"),
            ("工房", "workshop"),
            ("加工機を買う", "machine_buy"),
            ("生産物を受け取る", "workshop_claim"),
            ("合成する", "craft"),
            ("委託加工", "craft_commission"),
        ],
    ),
    (
        "play",
        &[
            ("採掘する", "mining"),
            ("宝くじ", "lottery"),
            ("宝くじを買う", "lottery_buy"),
            ("盗む", "steal"),
            ("スロット", "slot"),
            ("ダブルアップ", "double"),
            ("ブラックジャック", "blackjack"),
            ("ブラックジャック対決", "bj_duel"),
            ("ダイスベット", "dice"),
            ("ガチャ", "gacha"),
            ("ガチャ編成", "gacha_party"),
        ],
    ),
    (
        "rta",
        &[
            ("ランキング一覧", "rankings"),
            ("総合資産ランキング", "asset_leaderboard"),
            ("即抜けRTAランキング", "sokunuke_board"),
        ],
    ),
    (
        "boardnotify_rta",
        &[
            ("RTAランキング", "rta_board"),
            ("ぬるぽRTA", "nurupo_board"),
        ],
    ),
    (
        "survival",
        &[
            ("追跡登録・解除", "fujo_register"),
            ("現在の高度", "fujo_hindo"),
            ("fujo分析", "fujo_analysis"),
            ("fujo statusランキング", "fujo_ranking"),
            ("フリーズ", "fujo_freeze"),
            ("失踪警報解除", "fujo_panic_disable"),
            ("生存ステータス", "fujo_status"),
        ],
    ),
    ("garden", &[("grass simulator", "garden")]),
    ("fortune", &[("おみくじ", "omikuji")]),
    ("utility", &[("天気", "weather")]),
    (
        "exp",
        &[
            ("自分のEXP状況", "exp_status"),
            ("EXPランキング", "exp_ranking"),
            ("サーバー対抗ランキング", "server_ranking"),
            ("サーバー活動ボード", "activity_board"),
        ],
    ),
    (
        "custom",
        &[
            ("ショートカットを管理", "shortcut_manage"),
            ("チャットAIモデルを設定", "ai_default"),
            ("AI思考強度を設定", "reasoning_default"),
            ("自動翻訳を設定", "translation_settings"),
            ("オプトアウト設定", "optout_settings"),
            ("AIチャット（!ai）", "ai_chat"),
        ],
    ),
    (
        "zeta",
        &[
            ("ZetaModokiと会話", "zetamodoki"),
            ("ZetaModoki会話をリセット", "zeta_reset"),
            ("シチュエーション・キャラクターを登録", "zeta_register"),
            ("登録を管理（編集・削除）", "zeta_manage"),
        ],
    ),
    (
        "make_image",
        &[
            ("54字の物語", "story54"),
            ("fastHTML", "fast_html"),
            ("背景透過・絵文字/スタンプ化", "bg_cutout"),
            ("memeを作成", "meme_create"),
            ("使い方", "meme_help"),
            ("MIQ設定（見た目・引用拒否）", "miq_settings"),
            ("MIQ引用拒否設定", "miq_refuse"),
            ("MIQ（メッセージ画像化）", "miq_create"),
        ],
    ),
];

/// ジャンルのアクション一覧を引く。無ければ None（Python 版は KeyError）。
pub fn genre_actions(genre: &str) -> Option<&'static [(&'static str, &'static str)]> {
    GENERAL_ACTIONS
        .iter()
        .find(|(value, _)| *value == genre)
        .map(|(_, items)| *items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genre_table_counts() {
        // Python 原本の実測: ジャンル13件・アクション総数73件。
        assert_eq!(GENERAL_GENRES.len(), 13);
        let total: usize = GENERAL_ACTIONS.iter().map(|(_, items)| items.len()).sum();
        assert_eq!(total, 73);
        assert_eq!(
            genre_label("exp"),
            Some(("EXP・レベル", "チャット・VC・generalのEXPとレベル"))
        );
        assert_eq!(genre_label("nope"), None);
    }

    #[test]
    fn genre_alias_resolution() {
        assert_eq!(resolve_genre_alias("translation"), "custom");
        assert_eq!(resolve_genre_alias("miq"), "make_image");
        assert_eq!(resolve_genre_alias("meme"), "make_image");
        assert_eq!(resolve_genre_alias("money"), "money");
    }

    #[test]
    fn prison_blocked_set() {
        // Python 原本の実測: 22件。
        assert_eq!(MONEY_PRISON_BLOCKED_VALUES.len(), 22);
        assert!(is_money_prison_blocked("pay"));
        assert!(is_money_prison_blocked("gacha"));
        // 表示系は含めない。
        assert!(!is_money_prison_blocked("money_panel"));
        assert!(!is_money_prison_blocked("status"));
        assert!(!is_money_prison_blocked("market"));
    }

    #[test]
    fn money_panel_categories() {
        assert_eq!(money_panel_category("money_panel"), Some("home"));
        assert_eq!(money_panel_category("money_panel_market"), Some("market"));
        assert_eq!(money_panel_category("money_panel_more"), Some("more"));
        assert_eq!(money_panel_category("pay"), None);
    }

    #[test]
    fn exp_constants() {
        assert_eq!(CHAT_EXP_BASE, 50);
        assert_eq!(CHAT_EXP_RATIO, 1.25);
        assert_eq!(CHAT_EXP_INTERVAL, 300);
        assert_eq!(VC_MAX_GAP_SECONDS, 180);
        assert_eq!(EXP_STORE_KEY, "exp");
    }
}
