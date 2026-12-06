//! 汎用機能の共通基盤（定数・ジャンル定義）。元 cogs/general.py の冒頭部。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:3:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:5:0)

// UNIMPLEMENTED: import hashlib (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:6:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:7:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:9:0)

// UNIMPLEMENTED: import math (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:10:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:12:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:14:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:15:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:18:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:19:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:20:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:21:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:22:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:23:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:24:0)

// UNIMPLEMENTED: import core.general.exp (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:25:0)

// UNIMPLEMENTED: import core.support.usage_stats (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:26:0)

// UNIMPLEMENTED: import core.general.ai (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:27:0)

// UNIMPLEMENTED: import core.game.hub.game_guides (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:28:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:29:0)

// UNIMPLEMENTED: import core.support.localization (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:30:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:31:0)

// UNIMPLEMENTED: import core.general.libretranslate (/home/hatch/workspace/BOT-xlate-src/core/general/common.py:32:0)

const CHAT_EXP_BASE: i64 = 50;

const CHAT_EXP_RATIO: f64 = 1.25;

const VC_EXP_BASE: i64 = 50;

const VC_EXP_RATIO: f64 = 1.25;

const CHAT_EXP_PER_GRANT: i64 = 5;

const VC_EXP_PER_GRANT: i64 = 5;

const HISTORY_FUTURE_TOLERANCE: i64 = 60;

const EXP_STORE_KEY: &str = "exp";

const GENERAL_GENRES: &[(&str, (&str, &str))] = &[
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

const GENERAL_GENRE_ALIASES: &[(&str, &str)] = &[
    ("translation", "custom"),
    ("miq", "make_image"),
    ("meme", "make_image"),
];

const MONEY_PANEL_CATEGORY_VALUES: &[(&str, &str)] = &[
    ("money_panel", "home"),
    ("money_panel_market", "market"),
    ("money_panel_items", "items"),
    ("money_panel_craft", "craft"),
    ("money_panel_play", "play"),
    ("money_panel_more", "more"),
];

const GENERAL_ACTIONS: &[(&str, &[(&str, &str)])] = &[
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

fn main() {
    let mut logger = logging::getLogger("cogs.general");
    let mut CHAT_EXP_INTERVAL = 5 * 60;
    let mut VC_EXP_INTERVAL = 5 * 60;
    let mut VC_MAX_GAP_SECONDS = 3 * 60;
    let mut MONEY_PRISON_BLOCKED_VALUES = frozenset(unimplemented!());
}
