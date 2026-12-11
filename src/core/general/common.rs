//! 汎用機能の共通基盤（定数・ジャンル定義）。元 cogs/general.py の冒頭部。

use std::collections::HashSet;

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import hashlib (mapped)

// import io (mapped)

// import json (mapped)

// import logging (mapped)

// import math (mapped)

// import os (mapped)

// import random (mapped)

// import re (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/common.py:18:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/common.py:19:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/common.py:20:0)

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/general/common.py:21:0)

// project import `core.general` resolved via crate::

// project import `core.support` resolved via crate::

// project import `core.general` resolved via crate::

// project import `core.general.exp` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

// project import `core.general.ai` resolved via crate::

pub use crate::core::game::hub::game_guides::GAME_ORDER;
// UNIMPLEMENTED: project import `core.game.hub.game_guides` has unresolved symbol(s): GAME_GUIDES (core/general/common.py:28:0)

// project import `core.general` resolved via crate::

// project import `core.support.localization` resolved via crate::

pub use crate::core::support::messages::CIRCULATION_NOT_LOADED;
pub use crate::core::support::messages::GAMBLING_NOT_LOADED;
pub use crate::core::support::messages::ITEMS_NOT_LOADED;
pub use crate::core::support::messages::MARKET_NOT_LOADED;
pub use crate::core::support::messages::WORKSHOP_NOT_LOADED;

pub use crate::core::general::libretranslate::LibreTranslateClient;
pub use crate::core::general::libretranslate::LibreTranslateError;

pub const CHAT_EXP_BASE: i64 = 50;

pub const CHAT_EXP_RATIO: f64 = 1.25;

pub const VC_EXP_BASE: i64 = 50;

pub const VC_EXP_RATIO: f64 = 1.25;

pub const CHAT_EXP_PER_GRANT: i64 = 5;

pub const VC_EXP_PER_GRANT: i64 = 5;

pub const HISTORY_FUTURE_TOLERANCE: i64 = 60;

pub const EXP_STORE_KEY: &str = "exp";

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

pub const GENERAL_GENRE_ALIASES: &[(&str, &str)] = &[
    ("translation", "custom"),
    ("miq", "make_image"),
    ("meme", "make_image"),
];

pub const MONEY_PANEL_CATEGORY_VALUES: &[(&str, &str)] = &[
    ("money_panel", "home"),
    ("money_panel_market", "market"),
    ("money_panel_items", "items"),
    ("money_panel_craft", "craft"),
    ("money_panel_play", "play"),
    ("money_panel_more", "more"),
];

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

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.general"));
    let mut CHAT_EXP_INTERVAL = 5 * 60;
    let mut VC_EXP_INTERVAL = 5 * 60;
    let mut VC_MAX_GAP_SECONDS = 3 * 60;
    let mut MONEY_PRISON_BLOCKED_VALUES = std::collections::HashSet::from([
        "pay".to_string(),
        "token_buy".to_string(),
        "token_sell".to_string(),
        "item_buy".to_string(),
        "item_use".to_string(),
        "item_sell".to_string(),
        "box_open".to_string(),
        "machine_buy".to_string(),
        "workshop_claim".to_string(),
        "craft".to_string(),
        "craft_commission".to_string(),
        "mining".to_string(),
        "lottery_buy".to_string(),
        "steal".to_string(),
        "slot".to_string(),
        "double".to_string(),
        "blackjack".to_string(),
        "dice".to_string(),
        "bj_duel".to_string(),
        "gacha".to_string(),
        "starter_claim".to_string(),
        "daily_bonus_claim".to_string(),
    ])
    .iter()
    .cloned()
    .collect::<std::collections::HashSet<_>>();
}
