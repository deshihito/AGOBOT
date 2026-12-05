//! LLL クライアント（原本: web/app/games/lll/LllClient.tsx ほか一式の移植）。
//!
//! サーバー駆動型（/api/lll/* の10本）。セッショントークンは localStorage の
//! "lll-player-token"。タブは ハブ / 出撃 / 編成・遺物 / スカウト / 図鑑・規則。
//!
//! 移植範囲: セッション確立・ログインボーナスモーダル・ハブ（主力ショーケース、
//! 出撃パーティ、KPI、モードランチャー、連続ログイン＆報酬ボード）・スカウト
//! （画像鑑定＝processImage の特徴量抽出を含む、チケット召喚、結果表示、
//! 提供割合モーダル）・編成（チーム3枠の割当/除外、属性共鳴、遺物工房、
//! 絞り込み/並び替え、一括分解、ルーメン両替、カード詳細オーバーレイの
//! 成長・管理と特性/技2調律）・出撃（ラダー/深淵/模擬PvP、戦術デッキ選択、
//! カスタムデッキ編成モーダル）・バトル（2D盤面、行動順、ログ、戦術カード、
//! 通常攻撃/技/防御/共鳴バースト、AUTO、結果と報酬差分）・図鑑（相性サイクル、
//! 属性反応表、共鳴/地脈/バースト/遺物カタログ、ミッション＆実績）。
//!
//! 残件（原本との差分）:
//! - 3D 表示（LllBattleScene3D / LllCard3DViewer、three.js）は未移植。表示は
//!   常に 2D で、3D トグルは原本どおり UI に残るが切替先が無い。
//! - バトルの逐次再生（1イベント=1拍の playback、カットイン、VFX、浮動数字、
//!   ランジ/シェイク）は未移植。行動結果は最終状態を即時表示する。
//! - バトルのドラッグ操作（通常攻撃ドラッグ＆ドロップ）とダメージ予測/
//!   属性反応の対象プレビュー表示は未移植（タップ選択が正）。
//! - 編成のドラッグ＆ドロップ割当は未移植（タップ→スロットタップが正）。
//! - 初回ガイド戦の推奨ハイライト/ガイド表示は未移植（対戦自体は可能）。
//! - アイコンは原本のインライン SVG（LllIcons）ではなく文字・記号で代替した
//!   箇所がある（レイアウトと文言は原本どおり）。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, HtmlInputElement};

use crate::dom::{btn, clear, el, elc, elt, on_click, push, set_style, text_input};
use crate::lll_sound as snd;
use crate::net::{error_text, post_json};
use crate::util::{document, window};

/* ================= 定数・データ表（原本 lll-game.ts / lll-tactics.ts） ================= */

const TOKEN_KEY: &str = "lll-player-token";
const SPEED_KEY: &str = "lll-battle-speed";
const VIEW3D_KEY: &str = "lll-view-3d";
const TUTORIAL_KEY: &str = "lll-tutorial-battle";

const MAX_LEVEL: i64 = 10;
const MAX_LIMIT_BREAK: i64 = 5;
const MAX_EQUIPPED_RELICS: usize = 2;

pub fn element_label(el: &str) -> &'static str {
    match el {
        "fire" => "火",
        "water" => "水",
        "wind" => "風",
        "earth" => "土",
        "light" => "光",
        "dark" => "闇",
        _ => "",
    }
}

pub fn tier_label(tier: &str) -> &'static str {
    match tier {
        "normal" => "ノーマル",
        "elite" => "エリート",
        "legend" => "レジェンド",
        _ => "",
    }
}

fn status_label(kind: &str) -> &'static str {
    match kind {
        "burn" => "やけど",
        "stun" => "スタン",
        "guard_break" => "盾崩し",
        "overdrive" => "加速",
        _ => "",
    }
}

struct Tier {
    name: &'static str,
    enemy_lv: i64,
    win_shards: i64,
    win_lumen: i64,
    lose_shards: i64,
}

const TIERS: &[Tier] = &[
    Tier {
        name: "試し切り",
        enemy_lv: 1,
        win_shards: 10,
        win_lumen: 30,
        lose_shards: 2,
    },
    Tier {
        name: "ブロンズ",
        enemy_lv: 2,
        win_shards: 14,
        win_lumen: 45,
        lose_shards: 3,
    },
    Tier {
        name: "シルバー",
        enemy_lv: 4,
        win_shards: 20,
        win_lumen: 65,
        lose_shards: 4,
    },
    Tier {
        name: "ゴールド",
        enemy_lv: 6,
        win_shards: 28,
        win_lumen: 90,
        lose_shards: 5,
    },
    Tier {
        name: "プラチナ",
        enemy_lv: 8,
        win_shards: 38,
        win_lumen: 120,
        lose_shards: 6,
    },
    Tier {
        name: "ダイヤ",
        enemy_lv: 10,
        win_shards: 50,
        win_lumen: 160,
        lose_shards: 8,
    },
    Tier {
        name: "マスター",
        enemy_lv: 10,
        win_shards: 65,
        win_lumen: 210,
        lose_shards: 10,
    },
    Tier {
        name: "レジェンド",
        enemy_lv: 10,
        win_shards: 85,
        win_lumen: 280,
        lose_shards: 12,
    },
];

struct Field {
    #[allow(dead_code)] // 原本 BATTLE_FIELDS の id（照合用に保持）
    id: &'static str,
    name: &'static str,
    short_tag: &'static str,
    description: &'static str,
    accent: &'static str,
}

fn field_by_id(id: &str) -> Field {
    match id {
        "inferno" => Field {
            id: "inferno",
            name: "紅蓮の炉心",
            short_tag: "火強化・灼熱",
            description: "火属性の与ダメージ +15% / やけどダメージが 1.5倍。",
            accent: "#e06d53",
        },
        "mirror_lake" => Field {
            id: "mirror_lake",
            name: "鏡面の蒼湖",
            short_tag: "水強化・癒し",
            description: "水属性の与ダメージ +15% / すべての回復・シールド効果 +20%。",
            accent: "#4e98c8",
        },
        "gale_corridor" => Field {
            id: "gale_corridor",
            name: "蒼穹の風廊",
            short_tag: "風強化・疾走",
            description: "風属性の与ダメージ +15% / 共鳴バーストの蓄積速度 +25%。",
            accent: "#55b084",
        },
        "monolith" => Field {
            id: "monolith",
            name: "玄武の岩窟",
            short_tag: "土強化・堅牢",
            description: "土属性の与ダメージ +15% / 防御時の軽減がさらに強化（被ダメ 0.4倍）。",
            accent: "#c99a49",
        },
        "eclipse_sanctum" => Field {
            id: "eclipse_sanctum",
            name: "黄昏の聖域",
            short_tag: "光闇強化・鋭利",
            description: "光・闇属性の与ダメージ +15% / 属性弱点ダメージさらに +12%。",
            accent: "#d7b46a",
        },
        "abyss_miasma" => Field {
            id: "abyss_miasma",
            name: "深淵の瘴気",
            short_tag: "毎R侵蝕・高揚",
            description:
                "毎ラウンド開始時に全員へ最大HPの3%侵蝕（最低HP1残る） / 反応ダメージ +20%。",
            accent: "#c46373",
        },
        _ => Field {
            id: "neutral",
            name: "調律の石盤",
            short_tag: "標準地脈",
            description: "属性補正のない均整の取れた戦場。基本の相性と戦術が勝敗を分ける。",
            accent: "#d4a24c",
        },
    }
}

const LADDER_FIELD_SEQUENCE: [&str; 8] = [
    "neutral",
    "monolith",
    "mirror_lake",
    "eclipse_sanctum",
    "gale_corridor",
    "inferno",
    "eclipse_sanctum",
    "abyss_miasma",
];

fn field_for_ladder_tier(tier: i64) -> Field {
    let idx = tier.clamp(0, 7) as usize;
    field_by_id(LADDER_FIELD_SEQUENCE[idx])
}

const ABYSS_FIELD_CYCLE: [&str; 5] = [
    "inferno",
    "mirror_lake",
    "gale_corridor",
    "monolith",
    "abyss_miasma",
];

fn field_for_abyss_floor(floor: i64) -> Field {
    let f = floor.max(1);
    if f % 5 == 0 {
        return field_by_id("abyss_miasma");
    }
    field_by_id(ABYSS_FIELD_CYCLE[((f - 1) % 5) as usize])
}

fn field_for_pvp_rival(rival_id: &str) -> Field {
    match rival_id {
        "ghost_iris" => field_by_id("mirror_lake"),
        "ghost_ren" => field_by_id("gale_corridor"),
        "ghost_kuro" => field_by_id("eclipse_sanctum"),
        _ => field_by_id("neutral"),
    }
}

/* --- ミッション / 実績 / ログインボーナス --- */

struct Reward {
    shards: i64,
    lumen: i64,
    tickets: i64,
}

struct DailyMission {
    id: &'static str,
    title: &'static str,
    metric: &'static str,
    target: i64,
    reward: Reward,
}

const DAILY_MISSIONS: &[DailyMission] = &[
    DailyMission {
        id: "daily_scout_1",
        title: "画像を1回スカウトする",
        metric: "scout",
        target: 1,
        reward: Reward {
            shards: 12,
            lumen: 40,
            tickets: 0,
        },
    },
    DailyMission {
        id: "daily_win_2",
        title: "バトルで2回勝利する",
        metric: "wins",
        target: 2,
        reward: Reward {
            shards: 20,
            lumen: 70,
            tickets: 1,
        },
    },
    DailyMission {
        id: "daily_tactic_5",
        title: "戦術カードを累計5枚使う",
        metric: "tactics",
        target: 5,
        reward: Reward {
            shards: 15,
            lumen: 50,
            tickets: 0,
        },
    },
    DailyMission {
        id: "daily_weak_3",
        title: "属性弱点を3回突く",
        metric: "weakHits",
        target: 3,
        reward: Reward {
            shards: 18,
            lumen: 60,
            tickets: 0,
        },
    },
];

struct Achievement {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    reward: Reward,
}

const ACHIEVEMENTS: &[Achievement] = &[
    Achievement {
        id: "ach_cards_5",
        title: "鑑定の見習い",
        description: "カードを5枚以上所持する",
        reward: Reward {
            shards: 20,
            lumen: 60,
            tickets: 1,
        },
    },
    Achievement {
        id: "ach_cards_12",
        title: "記憶の収集家",
        description: "カードを12枚以上所持する",
        reward: Reward {
            shards: 45,
            lumen: 140,
            tickets: 2,
        },
    },
    Achievement {
        id: "ach_wins_5",
        title: "アリーナの挑戦者",
        description: "通算5勝を達成する",
        reward: Reward {
            shards: 30,
            lumen: 90,
            tickets: 1,
        },
    },
    Achievement {
        id: "ach_legend_1",
        title: "黄金の切り札",
        description: "レジェンドカードを所持または覚醒させる",
        reward: Reward {
            shards: 50,
            lumen: 160,
            tickets: 2,
        },
    },
    Achievement {
        id: "ach_lv10_1",
        title: "極致の一枚",
        description: "カードをLv10まで強化する",
        reward: Reward {
            shards: 60,
            lumen: 180,
            tickets: 1,
        },
    },
    Achievement {
        id: "ach_abyss_5",
        title: "深淵踏破者",
        description: "深淵の試練 第5階層をクリアする",
        reward: Reward {
            shards: 75,
            lumen: 240,
            tickets: 2,
        },
    },
    Achievement {
        id: "ach_relic_1",
        title: "遺物の鍛冶師",
        description: "遺物を1つ鍛造する",
        reward: Reward {
            shards: 25,
            lumen: 80,
            tickets: 1,
        },
    },
    Achievement {
        id: "ach_wins_10",
        title: "歴戦の調律者",
        description: "通算10勝を達成する",
        reward: Reward {
            shards: 55,
            lumen: 180,
            tickets: 2,
        },
    },
];

const LOGIN_BONUS_REWARDS: &[Reward] = &[
    Reward {
        shards: 15,
        lumen: 50,
        tickets: 1,
    },
    Reward {
        shards: 20,
        lumen: 60,
        tickets: 0,
    },
    Reward {
        shards: 25,
        lumen: 80,
        tickets: 1,
    },
    Reward {
        shards: 30,
        lumen: 100,
        tickets: 0,
    },
    Reward {
        shards: 40,
        lumen: 120,
        tickets: 1,
    },
    Reward {
        shards: 50,
        lumen: 150,
        tickets: 0,
    },
    Reward {
        shards: 80,
        lumen: 250,
        tickets: 2,
    },
];

/// 実績の達成判定（原本 checkAchievementDone）。
pub fn achievement_done(profile: &Value, id: &str) -> bool {
    let cards = profile.get("cards").and_then(|v| v.as_array());
    match id {
        "ach_cards_5" => cards.map(|c| c.len() >= 5).unwrap_or(false),
        "ach_cards_12" => cards.map(|c| c.len() >= 12).unwrap_or(false),
        "ach_wins_5" => gi(profile, "wins") >= 5,
        "ach_wins_10" => gi(profile, "wins") >= 10,
        "ach_legend_1" => cards
            .map(|cs| cs.iter().any(|c| gs(c, "tier") == "legend"))
            .unwrap_or(false),
        "ach_lv10_1" => cards
            .map(|cs| cs.iter().any(|c| gi(c, "level") >= 10))
            .unwrap_or(false),
        "ach_abyss_5" => gi(profile, "abyssBestFloor") >= 5,
        "ach_relic_1" => profile
            .get("unlockedRelics")
            .and_then(|v| v.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        _ => false,
    }
}

/* --- 遺物 --- */

struct Relic {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    summary: &'static str,
    craft_shards: i64,
    craft_lumen: i64,
}

const RELICS: &[Relic] = &[
    Relic {
        id: "relic_aegis",
        name: "真鍮の防壁章",
        category: "defense",
        summary: "開幕時、味方全員にシールド +28 を付与。",
        craft_shards: 18,
        craft_lumen: 90,
    },
    Relic {
        id: "relic_chronometer",
        name: "星刻の懐中時計",
        category: "tactics",
        summary: "開幕の戦術TP +1・初期手札 +1枚。",
        craft_shards: 22,
        craft_lumen: 110,
    },
    Relic {
        id: "relic_ember_core",
        name: "炉心の熾火玉",
        category: "offense",
        summary: "与ダメージ +8%、敵へのやけどダメージ +35%。",
        craft_shards: 24,
        craft_lumen: 120,
    },
    Relic {
        id: "relic_prism_lens",
        name: "分光プリズム",
        category: "offense",
        summary: "弱点ダメージさらに +15%、属性反応ダメージ +25%。",
        craft_shards: 28,
        craft_lumen: 140,
    },
    Relic {
        id: "relic_resonance_bell",
        name: "共鳴の調律鈴",
        category: "resonance",
        summary: "共鳴バースト初期値 +35%、蓄積速度 +20%。",
        craft_shards: 26,
        craft_lumen: 130,
    },
    Relic {
        id: "relic_vampire_fang",
        name: "紅玉の吸血牙",
        category: "defense",
        summary: "直接攻撃の与ダメージの 12% を自身のHPとして吸収。",
        craft_shards: 30,
        craft_lumen: 150,
    },
    Relic {
        id: "relic_iron_vow",
        name: "黒鉄の誓約印",
        category: "defense",
        summary: "防御コマンド選択時、自身にシールド +24 とバースト +10%。",
        craft_shards: 20,
        craft_lumen: 100,
    },
    Relic {
        id: "relic_gale_feather",
        name: "白銀の疾風羽",
        category: "tactics",
        summary: "味方全員の行動順 SPD +12%。先手を取りやすい。",
        craft_shards: 22,
        craft_lumen: 110,
    },
];

fn relic_by_id(id: &str) -> Option<&'static Relic> {
    RELICS.iter().find(|r| r.id == id)
}

fn relic_cat_label(cat: &str) -> &'static str {
    match cat {
        "offense" => "攻撃",
        "defense" => "防御",
        "tactics" => "戦術",
        "resonance" => "共鳴",
        _ => "",
    }
}

/* --- 共鳴バースト / 調律 --- */

fn burst_info(element: &str) -> (&'static str, &'static str) {
    match element {
        "fire" => ("紅蓮覇壊", "敵全体へ威力68ダメージ＋全員にやけど(2T)"),
        "water" => (
            "蒼穹星癒",
            "敵全体へ威力52ダメージ＋味方全員を回復＆シールド20",
        ),
        "wind" => ("烈風連刃", "敵全体へ威力58ダメージ＋戦術カードを2枚ドロー"),
        "earth" => ("玄武要塞", "味方全員にシールド45＋敵全体へ威力42ダメージ"),
        "light" => (
            "暁光裁定",
            "敵単体へ威力115の極大ダメージ＋味方全員にシールド20",
        ),
        "dark" => (
            "深淵蝕滅",
            "敵全体へ威力64ダメージ＋敵全員に防御崩し(2T)＋HP吸収",
        ),
        _ => ("", ""),
    }
}

const TUNE_TRAIT_COST: (i64, i64) = (5, 25);
const TUNE_SKILL2_COST: (i64, i64) = (10, 40);
const ALL_TRAIT_KINDS: [&str; 5] = ["regen", "thorns", "haste", "guard", "focus"];
const TUNABLE_SKILL2_KINDS: [&str; 7] = [
    "burn",
    "stun",
    "guard_break",
    "overdrive",
    "heal",
    "shield",
    "drain",
];

fn trait_default_name(kind: &str) -> &'static str {
    match kind {
        "regen" => "再生の脈動",
        "thorns" => "茨の反撃",
        "haste" => "疾風の心得",
        "guard" => "鉄壁の構え",
        "focus" => "集中の極意",
        _ => "",
    }
}

fn trait_description(kind: &str) -> &'static str {
    match kind {
        "regen" => "自分のターン開始時にHPが少し回復する",
        "thorns" => "受けたダメージの一部を相手に返す",
        "haste" => "行動順が速くなる",
        "guard" => "受けるダメージが軽減される",
        "focus" => "与えるダメージが増える",
        _ => "",
    }
}

fn skill_description(kind: &str) -> &'static str {
    match kind {
        "damage" => "敵1体にダメージを与える",
        "heal" => "味方1体のHPを回復する",
        "shield" => "味方1体にシールドを付与する",
        "burn" => "敵1体にダメージを与え、やけどを付与する",
        "stun" => "敵1体にダメージを与え、スタンを付与する",
        "guard_break" => "敵1体にダメージを与え、防御崩しを付与する",
        "overdrive" => "自分の攻撃力を上げる",
        "drain" => "敵1体にダメージを与え、与えたダメージの半分を回復する",
        _ => "",
    }
}

fn skill2_kind_label(kind: &str) -> &'static str {
    match kind {
        "damage" => "強打",
        "heal" => "回復",
        "shield" => "防護シールド",
        "burn" => "やけど付与",
        "stun" => "スタン付与",
        "guard_break" => "防御崩し",
        "overdrive" => "攻撃上昇",
        "drain" => "HP吸収",
        _ => "",
    }
}

/* --- 属性反応（図鑑用） --- */

struct Reaction {
    name: &'static str,
    status: &'static str,
    trigger: &'static str, // element id or "light_or_dark"
    extra: &'static str,
    bonus_pct: i64,
}

const REACTIONS: &[Reaction] = &[
    Reaction {
        name: "蒸発",
        status: "burn",
        trigger: "water",
        extra: "やけどを消費して大ダメージ",
        bonus_pct: 45,
    },
    Reaction {
        name: "熱風拡散",
        status: "burn",
        trigger: "wind",
        extra: "他の生存敵にもやけど(2T)を拡散",
        bonus_pct: 22,
    },
    Reaction {
        name: "岩盤粉砕",
        status: "guard_break",
        trigger: "earth",
        extra: "防御崩しを消費し、攻撃者にシールド+24",
        bonus_pct: 35,
    },
    Reaction {
        name: "断罪閃光",
        status: "stun",
        trigger: "light_or_dark",
        extra: "スタン中の敵へ追撃＋防御崩し(2T)",
        bonus_pct: 40,
    },
    Reaction {
        name: "過負荷",
        status: "guard_break",
        trigger: "fire",
        extra: "防御崩しを消費し、共鳴バースト +18%",
        bonus_pct: 35,
    },
];

/// 属性相性（BEATS: 勝ち先）。
fn beats(element: &str) -> &'static str {
    match element {
        "fire" => "wind",
        "wind" => "earth",
        "earth" => "light",
        "light" => "dark",
        "dark" => "water",
        "water" => "fire",
        _ => "",
    }
}

/* --- 戦術カード（原本 TACTIC_CARDS / TACTIC_DECKS） --- */

struct TacticCard {
    id: &'static str,
    name: &'static str,
    cost: i64,
    tags: &'static [&'static str],
    reserve: bool,
    text: &'static str,
}

const TACTIC_CARDS: &[TacticCard] = &[
    TacticCard { id: "A1", name: "追い風の小太刀", cost: 0, tags: &["連鎖", "攻撃"], reserve: false, text: "このターンにダメージを与えている場合のみ使用可。威力25。連鎖：このターン2枚目以降なら1枚引く。" },
    TacticCard { id: "A2", name: "連鎖の火種", cost: 1, tags: &["連鎖", "状態"], reserve: false, text: "敵1体にやけどを付与。連鎖：このターン2枚目以降なら威力20。" },
    TacticCard { id: "A3", name: "歯車の回転", cost: 0, tags: &["連鎖", "ドロー"], reserve: false, text: "このターンに1枚以上プレイしている場合のみ使用可。1枚引く。" },
    TacticCard { id: "A4", name: "二度打ち", cost: 2, tags: &["連鎖", "攻撃"], reserve: false, text: "威力30のダメージを2回。" },
    TacticCard { id: "A5", name: "勢いの継承", cost: 1, tags: &["連鎖", "TP"], reserve: false, text: "TP+1（同名は1ターン1回まで）。連鎖：このターン3枚目以降ならさらにTP+1。" },
    TacticCard { id: "A6", name: "連鎖防御網", cost: 1, tags: &["連鎖", "防御"], reserve: false, text: "行動中の味方にシールド40。連鎖：このターンにダメージを与えていれば追加でシールド20。" },
    TacticCard { id: "A7", name: "火花の連弾", cost: 2, tags: &["連鎖", "攻撃"], reserve: false, text: "このターンにダメージを与えている場合のみ使用可。威力35。連鎖：このターン3枚目以降ならもう一度威力35。" },
    TacticCard { id: "A8", name: "小さな歯車", cost: 0, tags: &["連鎖", "攻撃"], reserve: false, text: "威力15。連鎖：このターン1枚以上プレイしていれば1枚引く。" },
    TacticCard { id: "A9", name: "増幅歯車", cost: 1, tags: &["連鎖", "強化"], reserve: false, text: "行動中の味方のATK×1.2（2ターン）。連鎖：このターン「連鎖」タグを使っていれば1枚引く。" },
    TacticCard { id: "A10", name: "連鎖の楔", cost: 1, tags: &["連鎖", "状態"], reserve: false, text: "敵1体に防御崩しを付与。連鎖：このターン防御崩しを付与していれば威力25。" },
    TacticCard { id: "A11", name: "回転加速", cost: 2, tags: &["連鎖", "ドロー"], reserve: false, text: "2枚引く。連鎖：このターン2枚目以降ならTP+1。" },
    TacticCard { id: "A12", name: "大歯車の噛み合い", cost: 2, tags: &["連鎖", "攻撃"], reserve: false, text: "このターン2枚以上プレイしている場合のみ使用可。敵全体に威力20。連鎖：4枚目以降ならもう一度全体に威力20。" },
    TacticCard { id: "B1", name: "残響の一撃", cost: 1, tags: &["残響", "攻撃"], reserve: false, text: "威力 = 15＋自分の捨札1枚につき5（上限40）。" },
    TacticCard { id: "B2", name: "墓標の参照", cost: 1, tags: &["残響", "ドロー"], reserve: false, text: "1枚引く。自分の捨札が5枚以上なら追加で1枚引く。" },
    TacticCard { id: "B3", name: "残響回復", cost: 2, tags: &["残響", "回復"], reserve: false, text: "最も傷ついた味方を回復45。連鎖：自分の捨札8枚以上なら追加で回復30。" },
    TacticCard { id: "B4", name: "過去の炎", cost: 1, tags: &["残響", "状態"], reserve: false, text: "対象がやけど状態なら威力40。そうでなければやけどを付与。" },
    TacticCard { id: "B5", name: "静かな観測", cost: 1, tags: &["残響", "ドロー"], reserve: false, text: "1枚引く。" },
    TacticCard { id: "B6", name: "手札の残響", cost: 0, tags: &["残響", "TP"], reserve: false, text: "手札5枚以上の場合のみ使用可。2枚引いて1枚捨て、TP+1（同名は1ターン1回まで）。" },
    TacticCard { id: "B7", name: "残響の盾", cost: 1, tags: &["残響", "防御"], reserve: false, text: "最も傷ついた味方にシールド = 20＋自分の捨札1枚につき5（上限60）。" },
    TacticCard { id: "B8", name: "血の残響", cost: 1, tags: &["残響", "攻撃"], reserve: false, text: "味方のいずれかがHP50%未満なら威力45、そうでなければ威力20。" },
    TacticCard { id: "B9", name: "呼び戻し", cost: 2, tags: &["残響", "回収"], reserve: false, text: "自分の捨札から戦術カード1枚（このカード以外）を手札に戻す。連鎖：捨札6枚以上ならTP+1。" },
    TacticCard { id: "B10", name: "残響連鎖", cost: 1, tags: &["残響", "複写"], reserve: false, text: "このターン最後に使った自分の戦術カードの攻撃・状態効果を、威力半分で再実行する。前例がなければ1枚引く。" },
    TacticCard { id: "B11", name: "深い残響", cost: 2, tags: &["残響", "攻撃"], reserve: false, text: "自分の捨札4枚以上の場合のみ使用可。敵全体に威力25。" },
    TacticCard { id: "B12", name: "終末の残響", cost: 2, tags: &["残響", "攻撃"], reserve: false, text: "威力30。連鎖：自分の捨札10枚以上ならもう一度威力30。" },
    TacticCard { id: "C1", name: "追撃の矢", cost: 0, tags: &["追撃", "攻撃"], reserve: false, text: "状態異常の敵がいる場合のみ使用可。状態異常の敵のうち最もHPが低い相手に威力30。" },
    TacticCard { id: "C2", name: "痛手への追撃", cost: 1, tags: &["追撃", "攻撃"], reserve: false, text: "威力25。対象のHPが50%未満なら威力が+25。" },
    TacticCard { id: "C3", name: "反撃の構え", cost: 1, tags: &["設置"], reserve: true, text: "設置：味方がダメージを受けたら、攻撃者に威力30で反撃する。" },
    TacticCard { id: "C4", name: "庇う盾", cost: 1, tags: &["設置"], reserve: true, text: "設置：味方が受ける次のダメージを30軽減する。" },
    TacticCard { id: "C5", name: "追撃命令", cost: 1, tags: &["追撃", "攻撃"], reserve: false, text: "行動中の味方が即座に威力40で追加攻撃する。これで敵を倒したら2枚引く。" },
    TacticCard { id: "C6", name: "状態追撃", cost: 1, tags: &["追撃", "攻撃"], reserve: false, text: "威力 = 20＋対象の状態異常1種につき15（上限65）。" },
    TacticCard { id: "C7", name: "逆襲の牙", cost: 2, tags: &["設置"], reserve: true, text: "設置：味方が威力55以上の技でダメージを受けたら、攻撃者に威力50で反撃する。" },
    TacticCard { id: "C8", name: "追撃の連鎖", cost: 0, tags: &["追撃", "連鎖", "攻撃"], reserve: false, text: "このターンに2回以上ダメージを与えている場合のみ使用可。威力25。" },
    TacticCard { id: "C9", name: "止めの宣告", cost: 2, tags: &["追撃", "攻撃"], reserve: false, text: "威力35。これで敵を倒したらTP+2、1枚引く。" },
    TacticCard { id: "C10", name: "反撃準備", cost: 1, tags: &["追撃", "防御"], reserve: false, text: "1枚引く。行動中の味方は、次の被弾1回につき威力20を反射する構えを得る（被弾で消費）。" },
    TacticCard { id: "C11", name: "追い討ちの雨", cost: 2, tags: &["追撃", "攻撃"], reserve: false, text: "敵全体に威力15、その後で敵1体に威力25。" },
    TacticCard { id: "C12", name: "最後の反撃", cost: 2, tags: &["設置"], reserve: true, text: "設置：味方が倒れたら、敵全体に威力30、自分は2枚引く。" },
];

fn tactic_card(id: &str) -> Option<&'static TacticCard> {
    TACTIC_CARDS.iter().find(|c| c.id == id)
}

struct TacticDeck {
    id: &'static str,
    name: &'static str,
    description: &'static str,
}

const TACTIC_DECKS: &[TacticDeck] = &[
    TacticDeck {
        id: "chain",
        name: "連鎖の歯車",
        description: "切った枚数がそのまま火力に返る連鎖型。まず触るならこれ。",
    },
    TacticDeck {
        id: "echo",
        name: "残響",
        description: "捨札が貯まるほど伸びる蓄積型。後半の伸びで押し返す。",
    },
    TacticDeck {
        id: "pursuit",
        name: "追撃と反撃",
        description: "状態異常への追撃と設置の自動反撃で相手の行動に食らいつく。",
    },
];

/* ================= 純粋ロジック（原本 lll-game.ts の写し） ================= */

/// JS の Math.round（0.5 は切り上げ）。
pub fn js_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

fn evolution_stage(level: i64) -> usize {
    if level >= 10 {
        2
    } else if level >= 5 {
        1
    } else {
        0
    }
}

const EVOLUTION_MULTIPLIER: [f64; 3] = [1.0, 1.1, 1.21];

/// 実効ステータス（原本 effectiveStats）。
pub fn effective_stats(card: &Value) -> (i64, i64, i64, i64) {
    let stats = card.get("stats").cloned().unwrap_or(Value::Null);
    let level = gi(card, "level").clamp(1, MAX_LEVEL);
    let level_scale = 1.0 + 0.08 * (level - 1) as f64;
    let evolution = EVOLUTION_MULTIPLIER[evolution_stage(gi(card, "level"))];
    let lb = gi(card, "limitBreak").clamp(0, MAX_LIMIT_BREAK);
    let lb_scale = 1.0 + 0.05 * lb as f64;
    let apply = |value: i64| -> i64 {
        let base = js_round(js_round(value as f64 * level_scale) as f64 * evolution);
        if lb > 0 {
            js_round(base as f64 * lb_scale)
        } else {
            base
        }
    };
    (
        apply(gi(&stats, "hp")),
        apply(gi(&stats, "atk")),
        apply(gi(&stats, "def")),
        apply(gi(&stats, "spd")),
    )
}

/// カードの総合戦闘力（原本 cardPowerScore）。
pub fn card_power_score(card: &Value) -> i64 {
    let (hp, atk, def, spd) = effective_stats(card);
    let tier_bonus = match gs(card, "tier") {
        "legend" => 1.15,
        "elite" => 1.07,
        _ => 1.0,
    };
    js_round(
        (hp as f64 * 0.8 + atk as f64 * 1.4 + def as f64 * 1.1 + spd as f64 * 1.1) * tier_bonus,
    )
}

pub fn level_up_cost(level: i64) -> i64 {
    8 * level
}

pub fn limit_break_cost(limit_break: i64) -> i64 {
    12 * (limit_break.clamp(0, MAX_LIMIT_BREAK) + 1)
}

pub fn next_tier(tier: &str) -> Option<&'static str> {
    match tier {
        "normal" => Some("elite"),
        "elite" => Some("legend"),
        _ => None,
    }
}

/// 覚醒コスト (shards, lumen)。原本 awaken_cost_table。
pub fn awaken_cost(tier: &str) -> Option<(i64, i64)> {
    // サーバー実装（weblib/lll_game.rs の awaken_cost_table）が正。
    match tier {
        "normal" => Some((40, 120)),
        "elite" => Some((100, 320)),
        _ => None,
    }
}

pub fn dismantle_shards(card: &Value) -> i64 {
    let base = match gs(card, "tier") {
        "legend" => 35,
        "elite" => 12,
        _ => 4,
    };
    base + (gi(card, "level") - 1).max(0) * 3 + gi(card, "limitBreak").max(0) * 6
}

/// 属性共鳴の判定（原本 evaluatePartyResonance）。(名前, 短ラベル, 説明)
pub fn evaluate_resonance(elements: &[&str]) -> (String, &'static str, &'static str) {
    let mut counts: Vec<(&str, i64)> = Vec::new();
    for el in elements {
        if let Some(entry) = counts.iter_mut().find(|(e, _)| e == el) {
            entry.1 += 1;
        } else {
            counts.push((el, 1));
        }
    }
    let count_of = |el: &str| {
        counts
            .iter()
            .find(|(e, _)| *e == el)
            .map(|(_, c)| *c)
            .unwrap_or(0)
    };
    for (el, cnt) in &counts {
        if *cnt >= 3 {
            return (
                format!("{}・単色極致", element_label(el)),
                "同属性×3",
                "ATK +16% / 共鳴バースト初期値 +25%",
            );
        }
    }
    if count_of("light") >= 1 && count_of("dark") >= 1 {
        return (
            "光闇交錯".to_string(),
            "光＋闇を含む",
            "ATK +8% / 弱点ダメージさらに +12%",
        );
    }
    for (el, cnt) in &counts {
        if *cnt >= 2 {
            return (
                format!("{}・双星共鳴", element_label(el)),
                "同属性×2",
                "ATK +9% / SPD +6%",
            );
        }
    }
    let unique_core = counts
        .iter()
        .filter(|(el, _)| matches!(*el, "fire" | "water" | "wind" | "earth"))
        .count();
    if unique_core >= 3 {
        return (
            "四元循環".to_string(),
            "火・水・風・土から3種",
            "SPD +10% / 弱点ダメージさらに +10%",
        );
    }
    (
        "三界調和".to_string(),
        "異なる3属性",
        "ATK +6% / DEF +6% / 回復・シールド +10%",
    )
}

/* ================= Value アクセサ ================= */

pub fn gi(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

pub fn gs<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

pub fn gb(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

fn str_list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn cards_of(profile: &Value) -> Vec<Value> {
    profile
        .get("cards")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
}

fn find_card<'a>(cards: &'a [Value], id: &str) -> Option<&'a Value> {
    cards.iter().find(|c| gs(c, "id") == id)
}

/* ================= アプリ状態 ================= */

#[derive(Clone, PartialEq)]
enum SkillSel {
    Basic,
    Skill(usize),
    Burst,
}

struct Pending {
    skill: SkillSel,
    target_side: &'static str, // "player" | "cpu"
    label: String,
}

#[derive(Clone)]
struct BattleStart {
    shards: i64,
    lumen: i64,
    tickets: i64,
    rating: i64,
    cleared_before: bool,
}

#[derive(Clone)]
struct AppraiseResult {
    card: Option<Value>,
    duplicated: bool,
    shards_gained: i64,
    limit_broken: bool,
    ai_used: bool,
}

struct App {
    root: Element,
    token: Option<String>,
    profile: Option<Value>,
    tab: &'static str,
    error: String,
    busy: bool,
    // 名前編集
    editing_name: bool,
    // バトル
    battle: Option<Value>,
    arena_mode: &'static str,
    selected_tier: usize,
    abyss_floor: i64,
    selected_deck: String,
    pvp_rivals: Vec<Value>,
    selected_rival: Option<String>,
    pending: Option<Pending>,
    auto_mode: bool,
    speed: String,
    use_3d: bool,
    battle_start: Option<BattleStart>,
    guide_battle: bool,
    // 編成
    pending_team: Option<Vec<String>>,
    picked_card_id: Option<String>,
    detail_card_id: Option<String>,
    detail_tab: &'static str,
    dismantle_mode: bool,
    dismantle_ids: Vec<String>,
    filter_element: String,
    filter_tier: String,
    sort_by: String,
    show_relics: bool,
    // スカウト
    appraising: bool,
    appraise_result: Option<AppraiseResult>,
    file_input: Option<HtmlInputElement>,
    // モーダル
    login_bonus: Option<Value>,
    show_rates: bool,
    show_deck_modal: bool,
    deck_counts: BTreeMap<String, i64>,
    // 図鑑
    codex_section: &'static str,
    mission_kind: &'static str,
}

type SharedApp = Rc<RefCell<App>>;

impl App {
    fn profile(&self) -> &Value {
        self.profile.as_ref().expect("profile")
    }
    fn team_ids(&self) -> Vec<String> {
        if let Some(team) = &self.pending_team {
            return team.clone();
        }
        self.profile
            .as_ref()
            .map(|p| str_list(p, "teamIds"))
            .unwrap_or_default()
    }
    fn team_cards(&self) -> Vec<Value> {
        let Some(profile) = &self.profile else {
            return Vec::new();
        };
        let cards = cards_of(profile);
        self.team_ids()
            .iter()
            .filter_map(|id| find_card(&cards, id).cloned())
            .collect()
    }
    fn team_power(&self) -> i64 {
        self.team_cards().iter().map(card_power_score).sum()
    }
    fn resonance(&self) -> (String, &'static str, &'static str) {
        let owned: Vec<String> = self
            .team_cards()
            .iter()
            .map(|c| gs(c, "element").to_string())
            .collect();
        let elements: Vec<&str> = owned.iter().map(|s| s.as_str()).collect();
        evaluate_resonance(&elements)
    }
}

fn storage_get(key: &str) -> Option<String> {
    window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(key).ok().flatten())
}

fn storage_set(key: &str, value: &str) {
    if let Ok(Some(s)) = window().local_storage() {
        let _ = s.set_item(key, value);
    }
}

/* ================= API アクション ================= */

fn rerender(app: &SharedApp) {
    render(app);
}

/// postJson の共通ラッパー。成功時 (status, data)、例外時はエラーをセットして None。
fn post(
    app: &SharedApp,
    url: &'static str,
    body: Value,
    done: impl FnOnce(&mut App, u16, &Value) + 'static,
) {
    let app2 = app.clone();
    spawn_local(async move {
        match post_json(url, &body).await {
            Ok((status, data)) => {
                let mut a = app2.borrow_mut();
                done(&mut a, status, &data);
                drop(a);
                rerender(&app2);
            }
            Err(_) => {
                let mut a = app2.borrow_mut();
                a.error = "通信に失敗しました。".to_string();
                a.busy = false;
                drop(a);
                rerender(&app2);
            }
        }
    });
}

fn bootstrap(app: &SharedApp) {
    let stored = storage_get(TOKEN_KEY);
    let body = match &stored {
        Some(t) => json!({ "token": t }),
        None => json!({}),
    };
    let app2 = app.clone();
    spawn_local(async move {
        let result = post_json("/api/lll/session", &body).await;
        let mut a = app2.borrow_mut();
        match result {
            Ok((status, data)) if (200..300).contains(&status) => {
                let token = gs(&data, "token").to_string();
                let profile = data.get("profile").cloned();
                if !token.is_empty() && profile.is_some() {
                    storage_set(TOKEN_KEY, &token);
                    a.token = Some(token);
                    a.profile = profile;
                    let (deck_opt, best) = match &a.profile {
                        Some(p) => (
                            p.get("tacticDeckId")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string()),
                            gi(p, "abyssBestFloor"),
                        ),
                        None => (None, 0),
                    };
                    if let Some(deck) = &deck_opt {
                        if TACTIC_DECKS.iter().any(|d| d.id == deck) || deck == "custom" {
                            a.selected_deck = deck.clone();
                        }
                    }
                    if best + 1 > a.abyss_floor {
                        a.abyss_floor = best + 1;
                    }
                    if let Some(bonus) = data.get("loginBonus") {
                        if bonus.is_object() {
                            a.login_bonus = Some(bonus.clone());
                            snd::play_se("claim");
                        }
                    }
                }
            }
            _ => {
                a.error = "接続できませんでした。ページを再読み込みしてください。".to_string();
            }
        }
        drop(a);
        rerender(&app2);
    });
}

fn claim_mission(app: &SharedApp, kind: &'static str, id: &str) {
    let (token, busy) = {
        let a = app.borrow();
        (a.token.clone(), a.busy)
    };
    let Some(token) = token else { return };
    if busy {
        return;
    }
    {
        let mut a = app.borrow_mut();
        a.busy = true;
        a.error = String::new();
    }
    let id = id.to_string();
    post(
        app,
        "/api/lll/mission",
        json!({ "token": token, "kind": kind, "id": id }),
        move |a, status, data| {
            a.busy = false;
            if !(200..300).contains(&status) {
                a.error = error_text(data, "報酬を受け取れませんでした。");
                snd::play_se("error");
                return;
            }
            if let Some(p) = data.get("profile") {
                a.profile = Some(p.clone());
            }
            snd::play_se("claim");
        },
    );
}

fn save_player_name(app: &SharedApp, name: &str) {
    let trimmed = name.trim().to_string();
    let (token, busy) = {
        let a = app.borrow();
        (a.token.clone(), a.busy)
    };
    let Some(token) = token else { return };
    if busy || trimmed.is_empty() {
        return;
    }
    {
        let mut a = app.borrow_mut();
        a.busy = true;
        a.error = String::new();
    }
    post(
        app,
        "/api/lll/grow",
        json!({ "token": token, "action": "playerName", "name": trimmed }),
        |a, status, data| {
            a.busy = false;
            if !(200..300).contains(&status) {
                a.error = error_text(data, "名前を変更できませんでした。");
                snd::play_se("error");
                return;
            }
            if let Some(p) = data.get("profile") {
                a.profile = Some(p.clone());
            }
            a.editing_name = false;
            snd::play_se("claim");
        },
    );
}

/// grow 系アクションの共通処理（原本 runGrowAction）。
fn grow_action(app: &SharedApp, mut body: Value, se: &'static str, fallback: &'static str) {
    let (token, busy) = {
        let a = app.borrow();
        (a.token.clone(), a.busy)
    };
    let Some(token) = token else { return };
    if busy {
        return;
    }
    {
        let mut a = app.borrow_mut();
        a.busy = true;
        a.error = String::new();
    }
    if let Some(obj) = body.as_object_mut() {
        obj.insert("token".to_string(), json!(token));
    }
    post(app, "/api/lll/grow", body, move |a, status, data| {
        a.busy = false;
        if !(200..300).contains(&status) {
            a.error = error_text(data, fallback);
            snd::play_se("error");
            return;
        }
        if let Some(p) = data.get("profile") {
            a.profile = Some(p.clone());
        }
        snd::play_se(se);
    });
}

fn fetch_pvp_rivals(app: &SharedApp) {
    let token = app.borrow().token.clone();
    let Some(token) = token else { return };
    post(
        app,
        "/api/lll/pvp",
        json!({ "token": token }),
        |a, status, data| {
            if (200..300).contains(&status) {
                if let Some(list) = data.get("rivals").and_then(|v| v.as_array()) {
                    a.pvp_rivals = list.clone();
                    let first = list.first().map(|r| gs(r, "id").to_string());
                    let keep = a
                        .selected_rival
                        .clone()
                        .filter(|cur| list.iter().any(|r| gs(r, "id") == cur));
                    a.selected_rival = keep.or(first);
                }
            }
        },
    );
}

/* --- チーム保存（原本 saveTeam: 3枚そろうまで pending、そろえば楽観保存） --- */

fn save_team(app: &SharedApp, team_ids: Vec<String>) {
    let mut unique = team_ids.clone();
    unique.sort();
    unique.dedup();
    if team_ids.len() != 3 || unique.len() != 3 {
        app.borrow_mut().pending_team = Some(team_ids);
        rerender(app);
        return;
    }
    let token = app.borrow().token.clone();
    let Some(token) = token else { return };
    {
        let mut a = app.borrow_mut();
        if let Some(p) = &mut a.profile {
            if let Some(obj) = p.as_object_mut() {
                obj.insert("teamIds".to_string(), json!(team_ids));
            }
        }
    }
    rerender(app);
    post(
        app,
        "/api/lll/team",
        json!({ "token": token, "teamIds": team_ids }),
        |a, status, data| {
            if !(200..300).contains(&status) {
                a.error = error_text(data, "チームを保存できませんでした。");
                // 原本は prevProfile へ戻すが、ここでは pending として保持する。
                return;
            }
            if let Some(p) = data.get("profile") {
                a.profile = Some(p.clone());
            }
            a.pending_team = None;
            snd::play_se("tap");
        },
    );
}

fn assign_to_slot(app: &SharedApp, card_id: &str, slot: usize) {
    let base: Vec<String> = {
        let a = app.borrow();
        a.team_ids()
            .into_iter()
            .filter(|id| id != card_id)
            .collect()
    };
    let mut next = base;
    if slot < next.len() {
        next[slot] = card_id.to_string();
    } else {
        next.push(card_id.to_string());
    }
    next.truncate(3);
    app.borrow_mut().picked_card_id = None;
    save_team(app, next);
}

fn remove_from_team(app: &SharedApp, card_id: &str) {
    snd::play_se("tap");
    let next: Vec<String> = {
        let a = app.borrow();
        a.team_ids()
            .into_iter()
            .filter(|id| id != card_id)
            .collect()
    };
    app.borrow_mut().pending_team = Some(next);
    rerender(app);
}

/* --- バトル開始 --- */

fn begin_battle(
    app: &SharedApp,
    mode: &'static str,
    tier: Option<usize>,
    floor: Option<i64>,
    rival: Option<String>,
) {
    let (token, busy, deck) = {
        let a = app.borrow();
        (a.token.clone(), a.busy, a.selected_deck.clone())
    };
    let (Some(token), Some(profile)) = (token, app.borrow().profile.clone()) else {
        return;
    };
    if busy {
        return;
    }
    snd::unlock_audio();
    let cleared_before = match (mode, tier) {
        ("ladder", Some(t)) => {
            let cleared = profile
                .get("clearedTiers")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            cleared.iter().any(|v| v.as_i64() == Some(t as i64))
        }
        _ => false,
    };
    {
        let mut a = app.borrow_mut();
        a.busy = true;
        a.error = String::new();
        a.pending = None;
        a.battle_start = Some(BattleStart {
            shards: gi(&profile, "shards"),
            lumen: gi(&profile, "lumen"),
            tickets: gi(&profile, "tickets"),
            rating: if profile.get("pvpRating").is_some() {
                gi(&profile, "pvpRating")
            } else {
                1000
            },
            cleared_before,
        });
        let tutorial_done = storage_get(TUTORIAL_KEY).as_deref() == Some("done");
        let total_games = gi(&profile, "wins") + gi(&profile, "losses") + gi(&profile, "draws");
        a.guide_battle =
            mode == "ladder" && tier.unwrap_or(0) == 0 && total_games == 0 && !tutorial_done;
    }
    let mut body = json!({
        "token": token,
        "mode": mode,
        "tierIndex": tier.unwrap_or(0),
        "tacticDeckId": deck,
    });
    if let Some(f) = floor {
        body["floor"] = json!(f);
    }
    if let Some(r) = rival {
        body["rivalId"] = json!(r);
    }
    post(app, "/api/lll/battle/start", body, |a, status, data| {
        a.busy = false;
        if !(200..300).contains(&status) {
            a.error = error_text(data, "対戦を開始できませんでした。");
            snd::play_se("error");
            return;
        }
        if let Some(b) = data.get("battle") {
            a.battle = Some(b.clone());
        }
        if let Some(p) = data.get("profile") {
            a.profile = Some(p.clone());
        }
        a.pending = None;
        snd::play_se("flip");
    });
}

/* --- バトル行動 --- */

fn current_actor(battle: &Value) -> Option<Value> {
    if gs(battle, "phase") != "battle" {
        return None;
    }
    let queue = battle.get("queue").and_then(|v| v.as_array())?;
    let pos = gi(battle, "queuePos") as usize;
    let key = queue.get(pos)?.as_str()?;
    battle
        .get("actors")
        .and_then(|v| v.as_array())?
        .iter()
        .find(|a| gs(a, "key") == key)
        .cloned()
}

fn apply_battle_result(a: &mut App, data: &Value) {
    if let Some(b) = data.get("battle") {
        a.battle = Some(b.clone());
    }
    if let Some(p) = data.get("profile") {
        a.profile = Some(p.clone());
    }
    a.pending = None;
}

fn send_battle_action(app: &SharedApp, action: Value, se: &'static str, fallback: &'static str) {
    let (token, busy, battle) = {
        let a = app.borrow();
        (a.token.clone(), a.busy, a.battle.clone())
    };
    let (Some(token), Some(battle)) = (token, battle) else {
        return;
    };
    if busy || gs(&battle, "phase") != "battle" {
        return;
    }
    {
        let mut a = app.borrow_mut();
        a.busy = true;
        a.error = String::new();
        a.pending = None;
    }
    rerender(app);
    let battle_id = gs(&battle, "id").to_string();
    post(
        app,
        "/api/lll/battle/action",
        json!({ "token": token, "battleId": battle_id, "action": action }),
        move |a, status, data| {
            a.busy = false;
            if !(200..300).contains(&status) {
                a.error = error_text(data, fallback);
                snd::play_se("error");
                return;
            }
            apply_battle_result(a, data);
            if let Some(b) = &a.battle {
                if gs(b, "phase") == "finished" {
                    match gs(b, "winner") {
                        "player" => snd::play_se("win"),
                        "draw" => snd::play_se("tap"),
                        _ => snd::play_se("lose"),
                    }
                } else {
                    snd::play_se(se);
                }
            }
        },
    );
}

fn choose_skill(app: &SharedApp, skill: SkillSel) {
    let a = app.borrow();
    let Some(battle) = &a.battle else { return };
    let Some(actor) = current_actor(battle) else {
        return;
    };
    if gs(&actor, "side") != "player" || a.busy {
        return;
    }
    let stunned = actor
        .get("statuses")
        .and_then(|v| v.as_array())
        .map(|ss| ss.iter().any(|s| gs(s, "kind") == "stun"))
        .unwrap_or(false);
    drop(a);
    snd::play_se("tap");
    match skill {
        SkillSel::Basic => {
            let mut a = app.borrow_mut();
            a.pending = Some(Pending {
                skill: SkillSel::Basic,
                target_side: "cpu",
                label: "通常攻撃".to_string(),
            });
            drop(a);
            rerender(app);
        }
        SkillSel::Burst => {
            let burst = {
                let a = app.borrow();
                a.battle
                    .as_ref()
                    .and_then(|b| b.get("burst"))
                    .map(|v| gi(v, "player"))
                    .unwrap_or(0)
            };
            if burst < 100 || stunned {
                snd::play_se("error");
                return;
            }
            let element = {
                let a = app.borrow();
                current_actor(a.battle.as_ref().unwrap())
                    .map(|ac| gs(&ac, "element").to_string())
                    .unwrap_or_default()
            };
            if element == "light" {
                let (name, _) = burst_info("light");
                let mut a = app.borrow_mut();
                a.pending = Some(Pending {
                    skill: SkillSel::Burst,
                    target_side: "cpu",
                    label: name.to_string(),
                });
                drop(a);
                rerender(app);
            } else {
                send_battle_action(
                    app,
                    json!({ "type": "burst", "skill": "burst" }),
                    "hit",
                    "行動できませんでした。",
                );
            }
        }
        SkillSel::Skill(idx) => {
            let (def_kind, def_name, cd) = {
                let a = app.borrow();
                let actor = current_actor(a.battle.as_ref().unwrap()).unwrap();
                let skills = actor
                    .get("skills")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                let Some(def) = skills.get(idx) else { return };
                let cds = actor
                    .get("cooldowns")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                (
                    gs(def, "kind").to_string(),
                    gs(def, "name").to_string(),
                    cds.get(idx).and_then(|v| v.as_i64()).unwrap_or(0),
                )
            };
            if cd > 0 {
                snd::play_se("error");
                return;
            }
            let target_side = if def_kind == "heal" || def_kind == "shield" {
                "player"
            } else {
                "cpu"
            };
            let mut a = app.borrow_mut();
            a.pending = Some(Pending {
                skill: SkillSel::Skill(idx),
                target_side,
                label: def_name,
            });
            drop(a);
            rerender(app);
        }
    }
}

fn tap_actor(app: &SharedApp, actor: &Value) {
    let a = app.borrow();
    let Some(pending) = &a.pending else { return };
    if a.busy || !gb(actor, "alive") {
        return;
    }
    if gs(actor, "side") != pending.target_side {
        return;
    }
    let action = match &pending.skill {
        SkillSel::Basic => {
            json!({ "type": "basic", "skill": "basic", "targetKey": gs(actor, "key") })
        }
        SkillSel::Burst => {
            json!({ "type": "burst", "skill": "burst", "targetKey": gs(actor, "key") })
        }
        SkillSel::Skill(idx) => {
            json!({ "type": "skill", "skill": idx, "targetKey": gs(actor, "key") })
        }
    };
    drop(a);
    send_battle_action(app, action, "hit", "行動できませんでした。");
}

fn send_defend(app: &SharedApp) {
    snd::play_se("tap");
    send_battle_action(
        app,
        json!({ "type": "defend", "skill": "defend" }),
        "guard",
        "行動できませんでした。",
    );
}

fn send_tactic(app: &SharedApp, card_id: &str) {
    send_battle_action(
        app,
        json!({ "type": "tactic", "cardId": card_id }),
        "flip",
        "戦術カードを使えませんでした。",
    );
}

fn send_auto(app: &SharedApp) {
    send_battle_action(
        app,
        json!({ "type": "auto" }),
        "hit",
        "行動できませんでした。",
    );
}

/* ================= カード描画（原本 LllCard） ================= */

struct CardView {
    name: String,
    element: String,
    tier: String,
    level: i64,
    limit_break: i64,
    glyph: Option<String>,
    image: Option<String>,
    hp: i64,
    max_hp: i64,
    atk: i64,
    def: i64,
    spd: i64,
    skills: Vec<Value>,
    trait_name: Option<String>,
    hp_bar: bool,
    cooldowns: Vec<i64>,
    statuses: Vec<Value>,
    shield: i64,
    defending: bool,
    alive: bool,
    favorite: bool,
    locked: bool,
    awakened: bool,
    flavor: Option<String>,
}

fn card_view_from_card(card: &Value, profile: &Value) -> CardView {
    let (hp, atk, def, spd) = effective_stats(card);
    let id = gs(card, "id");
    CardView {
        name: gs(card, "name").to_string(),
        element: gs(card, "element").to_string(),
        tier: gs(card, "tier").to_string(),
        level: gi(card, "level"),
        limit_break: gi(card, "limitBreak"),
        glyph: card
            .get("glyph")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        image: card
            .get("imageDataUrl")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        hp,
        max_hp: hp,
        atk,
        def,
        spd,
        skills: card
            .get("skills")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default(),
        trait_name: card
            .get("trait")
            .and_then(|t| t.get("name"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        hp_bar: false,
        cooldowns: Vec::new(),
        statuses: Vec::new(),
        shield: 0,
        defending: false,
        alive: true,
        favorite: gs(profile, "favoriteCardId") == id && !id.is_empty(),
        locked: str_list(profile, "lockedCardIds").iter().any(|x| x == id),
        awakened: gb(card, "awakened"),
        flavor: Some(gs(card, "flavor").to_string()),
    }
}

fn card_view_from_actor(actor: &Value) -> CardView {
    CardView {
        name: gs(actor, "name").to_string(),
        element: gs(actor, "element").to_string(),
        tier: gs(actor, "tier").to_string(),
        level: gi(actor, "level"),
        limit_break: gi(actor, "limitBreak"),
        glyph: actor
            .get("glyph")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        image: actor
            .get("imageDataUrl")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        hp: gi(actor, "hp"),
        max_hp: gi(actor, "maxHp"),
        atk: gi(actor, "atk"),
        def: gi(actor, "def"),
        spd: gi(actor, "spd"),
        skills: actor
            .get("skills")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default(),
        trait_name: actor
            .get("trait")
            .and_then(|t| t.get("name"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        hp_bar: true,
        cooldowns: actor
            .get("cooldowns")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(|x| x.as_i64().unwrap_or(0)).collect())
            .unwrap_or_default(),
        statuses: actor
            .get("statuses")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default(),
        shield: gi(actor, "shield"),
        defending: gb(actor, "defending"),
        alive: gb(actor, "alive"),
        favorite: false,
        locked: false,
        awakened: false,
        flavor: None,
    }
}

/// LllCard の DOM（article.lll-card）。size は "sm" | "md" | "lg"。
fn render_card(
    view: &CardView,
    size: &str,
    extra_class: &str,
    on_tap: Option<Rc<dyn Fn()>>,
) -> Element {
    let dead = !view.alive;
    let mut classes = format!(
        "lll-card lll-card-{size} lll-tier-{}{}",
        view.tier, extra_class
    );
    if dead {
        classes.push_str(" lll-card-dead");
    }
    if on_tap.is_some() {
        classes.push_str(" lll-card-clickable");
    }
    let card = elc("article", &classes);
    card.set_attribute("aria-label", &view.name).ok();
    if view.tier != "normal" && !dead {
        push(
            &card,
            &elc("span", &format!("lll-foil lll-foil-{}", view.tier)),
        );
    }
    // ヘッダ
    let head = elc("div", "lll-card-head");
    let name_span = elc("span", "lll-card-name");
    name_span.set_text_content(Some(&view.name));
    if view.limit_break > 0 {
        let lb = elt("span", "lll-lb-stars", &format!("+{}", view.limit_break));
        lb.set_attribute("aria-label", &format!("限界突破+{}", view.limit_break))
            .ok();
        push(&name_span, &lb);
    }
    push(&head, &name_span);
    push(&head, &elt("span", "lll-lv", &format!("Lv{}", view.level)));
    push(&card, &head);
    // アート
    let art = elc("div", "lll-card-art");
    if let Some(src) = &view.image {
        let img = elc("img", "lll-card-img");
        img.set_attribute("src", src).ok();
        img.set_attribute("alt", "").ok();
        img.set_attribute("draggable", "false").ok();
        push(&art, &img);
    } else {
        push(
            &art,
            &elt(
                "span",
                "lll-card-glyph",
                view.glyph
                    .as_deref()
                    .unwrap_or_else(|| element_label(&view.element)),
            ),
        );
    }
    push(
        &art,
        &elt(
            "span",
            &format!("lll-element lll-element-{}", view.element),
            element_label(&view.element),
        ),
    );
    if view.favorite || view.locked || view.awakened {
        let icons = elc("span", "lll-card-icons");
        if view.favorite {
            let s = elt("span", "", "★");
            s.set_attribute("title", "お気に入り").ok();
            push(&icons, &s);
        }
        if view.locked {
            let s = elt("span", "", "🔒");
            s.set_attribute("title", "保護中").ok();
            push(&icons, &s);
        }
        if view.awakened {
            let s = elt("span", "", "⚡");
            s.set_attribute("title", "覚醒済み").ok();
            push(&icons, &s);
        }
        push(&art, &icons);
    }
    if view.shield > 0 {
        push(
            &art,
            &elt("span", "lll-shield-badge", &format!("盾{}", view.shield)),
        );
    }
    if view.defending {
        push(
            &art,
            &elt("span", "lll-shield-badge lll-defend-badge", "防御中"),
        );
    }
    push(&card, &art);
    // HP バー
    if view.hp_bar {
        let pct = if view.max_hp > 0 {
            ((view.hp.max(0) as f64 / view.max_hp as f64) * 100.0).round() as i64
        } else {
            0
        }
        .clamp(0, 100);
        let wrap = elc("div", "lll-hpbar-wrap");
        let bar = elc("div", "lll-hpbar");
        let trail = elc("span", "lll-hpbar-trail");
        set_style(&trail, &format!("width: {pct}%"));
        push(&bar, &trail);
        let fill_class = if pct <= 25 {
            "lll-hpbar-fill lll-hpbar-low"
        } else if pct <= 50 {
            "lll-hpbar-fill lll-hpbar-mid"
        } else {
            "lll-hpbar-fill"
        };
        let fill = elc("span", fill_class);
        set_style(&fill, &format!("width: {pct}%"));
        push(&bar, &fill);
        push(&wrap, &bar);
        push(
            &wrap,
            &elt(
                "span",
                "lll-hp-text",
                &format!("HP {}/{}", view.hp.max(0), view.max_hp),
            ),
        );
        push(&card, &wrap);
    }
    // ステータス
    let stats = elc("div", "lll-stats");
    for (label, value) in [
        ("HP", view.max_hp),
        ("ATK", view.atk),
        ("DEF", view.def),
        ("SPD", view.spd),
    ] {
        let s = el("span");
        s.set_inner_html(&format!("{label} <strong>{value}</strong>"));
        push(&stats, &s);
    }
    push(&card, &stats);
    // 技・特性
    if size != "sm" {
        let list = elc("ul", "lll-skills");
        for (i, skill) in view.skills.iter().take(2).enumerate() {
            let cd = view.cooldowns.get(i).copied().unwrap_or(0);
            let li = elc("li", if cd > 0 { "lll-skill-cd" } else { "" });
            push(&li, &elt("span", "lll-skill-name", gs(skill, "name")));
            push(
                &li,
                &elt(
                    "span",
                    "lll-skill-meta",
                    &if cd > 0 {
                        format!("CD {cd}")
                    } else {
                        format!("威力{}", gi(skill, "power"))
                    },
                ),
            );
            push(&list, &li);
        }
        if let Some(trait_name) = &view.trait_name {
            let li = elc("li", "lll-trait");
            push(
                &li,
                &elt("span", "lll-skill-name", &format!("特性：{trait_name}")),
            );
            push(&list, &li);
        }
        push(&card, &list);
    } else if let Some(trait_name) = &view.trait_name {
        push(&card, &elt("div", "lll-trait-sm", trait_name));
    }
    if !view.statuses.is_empty() {
        let box_el = elc("div", "lll-statuses");
        for s in &view.statuses {
            let kind = gs(s, "kind");
            let label = status_label(kind);
            push(
                &box_el,
                &elt(
                    "span",
                    "lll-status-chip",
                    &format!(
                        "{} {}",
                        if label.is_empty() { kind } else { label },
                        gi(s, "turns")
                    ),
                ),
            );
        }
        push(&card, &box_el);
    }
    if size == "lg" {
        if let Some(flavor) = &view.flavor {
            if !flavor.is_empty() {
                push(&card, &elt("p", "lll-flavor", flavor));
            }
        }
    }
    if let Some(handler) = on_tap {
        card.set_attribute("role", "button").ok();
        card.set_attribute("tabindex", "0").ok();
        on_click(&card, move || handler());
    }
    card
}

/* ================= シェル描画 ================= */

fn chip(class: &str, text: &str) -> Element {
    elt("span", &format!("lll-chip {class}"), text)
}

fn render(app: &SharedApp) {
    // BGM シーン同期（原本の effect 相当）
    {
        let a = app.borrow();
        let scene = if a.tab == "arena" {
            match &a.battle {
                Some(b) if gs(b, "phase") == "battle" => {
                    if gs(b, "mode") == "abyss" || gi(b, "tierIndex") >= 6 {
                        "boss"
                    } else {
                        "battle"
                    }
                }
                _ => "home",
            }
        } else if a.tab == "scout" {
            "scout"
        } else {
            "home"
        };
        snd::set_bgm_scene(scene);
    }
    let root = app.borrow().root.clone();
    clear(&root);
    let a = app.borrow();
    if a.profile.is_none() {
        let shell = elc("div", "lll-shell lll-table");
        if a.error.is_empty() {
            push(&shell, &elt("p", "lll-loading", "接続中…"));
        } else {
            let err = elt("p", "lll-error", &a.error);
            err.set_attribute("role", "alert").ok();
            push(&shell, &err);
        }
        push(&root, &shell);
        return;
    }
    let profile = a.profile().clone();
    drop(a);

    let shell = elc("div", "lll-shell lll-table");
    push(&shell, &render_appbar(app, &profile));
    let main = elc("main", "lll-workspace");
    {
        let a = app.borrow();
        if !a.error.is_empty() {
            let err = elt("p", "lll-error", &a.error);
            err.set_attribute("role", "alert").ok();
            push(&main, &err);
        }
    }
    match app.borrow().tab {
        "hub" => push(&main, &render_hub(app, &profile)),
        "scout" => push(&main, &render_scout(app, &profile)),
        "binder" => push(&main, &render_binder(app, &profile)),
        "arena" => push(&main, &render_arena(app, &profile)),
        _ => push(&main, &render_codex(app, &profile)),
    }
    push(&shell, &main);
    // 詳細オーバーレイ
    if let Some(detail) = render_detail_overlay(app, &profile) {
        push(&shell, &detail);
    }
    // モーダル群
    if let Some(modal) = render_modals(app, &profile) {
        push(&shell, &modal);
    }
    push(&shell, &render_footer(app, &profile));
    push(&shell, &render_mobile_nav(app, &profile));
    push(&root, &shell);
}

fn nav_items(app: &SharedApp, profile: &Value) -> Vec<(&'static str, String, Option<String>)> {
    let a = app.borrow();
    let claimable = claimable_count(profile);
    let battle_badge = match &a.battle {
        Some(b) if gs(b, "phase") == "battle" => Some("進行".to_string()),
        _ => None,
    };
    let team_badge = a.pending_team.as_ref().map(|t| format!("{}/3", t.len()));
    let tickets = gi(profile, "tickets");
    vec![
        (
            "hub",
            "ハブ".to_string(),
            if claimable > 0 {
                Some(claimable.to_string())
            } else {
                None
            },
        ),
        ("arena", "出撃".to_string(), battle_badge),
        ("binder", "編成・遺物".to_string(), team_badge),
        (
            "scout",
            "スカウト".to_string(),
            if tickets > 0 {
                Some(tickets.to_string())
            } else {
                None
            },
        ),
        ("codex", "図鑑・規則".to_string(), None),
    ]
}

fn claimable_count(profile: &Value) -> usize {
    let progress = profile.get("dailyProgress").cloned().unwrap_or(Value::Null);
    let daily_claimed = str_list(profile, "dailyClaimed");
    let daily = DAILY_MISSIONS
        .iter()
        .filter(|m| gi(&progress, m.metric) >= m.target && !daily_claimed.iter().any(|x| x == m.id))
        .count();
    let ach_claimed = str_list(profile, "achievementsClaimed");
    let ach = ACHIEVEMENTS
        .iter()
        .filter(|x| achievement_done(profile, x.id) && !ach_claimed.iter().any(|y| y == x.id))
        .count();
    daily + ach
}

fn switch_tab(app: &SharedApp, tab: &'static str) {
    snd::play_se("tap");
    {
        let mut a = app.borrow_mut();
        a.tab = tab;
        a.detail_card_id = None;
        a.picked_card_id = None;
    }
    if tab == "arena" {
        let (mode, has_battle, rivals_empty) = {
            let a = app.borrow();
            (a.arena_mode, a.battle.is_some(), a.pvp_rivals.is_empty())
        };
        if mode == "pvp" && !has_battle && rivals_empty {
            fetch_pvp_rivals(app);
        }
    }
    rerender(app);
}

fn render_appbar(app: &SharedApp, profile: &Value) -> Element {
    let header = elc("header", "lll-appbar");
    let inner = elc("div", "lll-appbar-inner");
    // 左
    let left = elc("div", "lll-appbar-left");
    let back = elc("a", "lll-back-link");
    back.set_attribute("href", "/games").ok();
    push(&back, &elt("span", "", "←"));
    push(&back, &elt("span", "", "ゲーム一覧"));
    push(&left, &back);
    {
        let app2 = app.clone();
        let brand = btn("lll-brand-btn", "LLL");
        on_click(&brand, move || switch_tab(&app2, "hub"));
        push(&left, &brand);
    }
    let editing = app.borrow().editing_name;
    if editing {
        let form = elc("div", "lll-name-form");
        let input = text_input("lll-name-input", "");
        input.set_max_length(16);
        input.set_attribute("aria-label", "プレイヤー名").ok();
        let current = profile
            .get("playerName")
            .and_then(|v| v.as_str())
            .unwrap_or("調律者");
        input.set_value(current);
        push(&form, &input.clone().dyn_into::<Element>().unwrap());
        {
            let app2 = app.clone();
            let input2 = input.clone();
            let save = btn("lll-snd-btn lll-snd-on", "保存");
            on_click(&save, move || {
                save_player_name(&app2, &input2.value());
            });
            push(&form, &save);
        }
        {
            let app2 = app.clone();
            let cancel = btn("lll-snd-btn", "×");
            on_click(&cancel, move || {
                app2.borrow_mut().editing_name = false;
                rerender(&app2);
            });
            push(&form, &cancel);
        }
        push(&left, &form);
    } else {
        let name = profile
            .get("playerName")
            .and_then(|v| v.as_str())
            .unwrap_or("調律者");
        let pill = btn("lll-player-pill", name);
        pill.set_attribute("title", "クリックして調律者名を変更")
            .ok();
        let app2 = app.clone();
        on_click(&pill, move || {
            app2.borrow_mut().editing_name = true;
            rerender(&app2);
        });
        push(&left, &pill);
    }
    push(&inner, &left);
    // 中央ナビ
    let nav = elc("nav", "lll-appbar-nav");
    nav.set_attribute("aria-label", "LLL メインナビゲーション")
        .ok();
    let tab = app.borrow().tab;
    for (key, label, badge) in nav_items(app, profile) {
        let class = if tab == key {
            "lll-nav-btn lll-nav-active"
        } else {
            "lll-nav-btn"
        };
        let b = btn(class, "");
        if tab == key {
            b.set_attribute("aria-current", "page").ok();
        }
        push(&b, &elt("span", "", &label));
        if let Some(badge) = badge {
            push(&b, &elt("span", "lll-count-pill", &badge));
        }
        let app2 = app.clone();
        on_click(&b, move || switch_tab(&app2, key));
        push(&nav, &b);
    }
    push(&inner, &nav);
    // 右
    let right = elc("div", "lll-appbar-right");
    let res = elc("div", "lll-res-group");
    res.set_attribute("aria-label", "所持リソース").ok();
    let shards = chip(
        "lll-chip-shards",
        &format!("欠片 {}", gi(profile, "shards")),
    );
    shards.set_attribute("title", "強化の欠片").ok();
    push(&res, &shards);
    let lumen = chip(
        "lll-chip-lumen",
        &format!("ルーメン {}", gi(profile, "lumen")),
    );
    lumen.set_attribute("title", "ルーメン").ok();
    push(&res, &lumen);
    let ticket = chip("lll-chip-ticket", &format!("券 {}", gi(profile, "tickets")));
    ticket.set_attribute("title", "スカウト券").ok();
    push(&res, &ticket);
    push(&right, &res);
    let soundbar = elc("div", "lll-soundbar");
    soundbar.set_attribute("role", "group").ok();
    soundbar
        .set_attribute("aria-label", "表示とサウンド設定")
        .ok();
    {
        // 3D トグル（3D ビュー未移植のため常に 2D。原本のボタン配置は維持）
        let settings = snd::load_sound_settings();
        let app2 = app.clone();
        let b3d = btn("lll-snd-btn", "3D");
        b3d.set_attribute("aria-pressed", "false").ok();
        b3d.set_attribute("title", "3D / 2D 表示切替").ok();
        on_click(&b3d, move || {
            let next = !app2.borrow().use_3d;
            app2.borrow_mut().use_3d = next;
            storage_set(VIEW3D_KEY, if next { "1" } else { "0" });
            snd::play_se("tap");
            rerender(&app2);
        });
        push(&soundbar, &b3d);
        let app2 = app.clone();
        let bgm_btn = btn(
            if settings.bgm {
                "lll-snd-btn lll-snd-on"
            } else {
                "lll-snd-btn"
            },
            "♪",
        );
        bgm_btn
            .set_attribute("aria-pressed", &settings.bgm.to_string())
            .ok();
        bgm_btn.set_attribute("title", "BGM 切替").ok();
        on_click(&bgm_btn, move || {
            snd::unlock_audio();
            let cur = snd::load_sound_settings();
            let next = snd::SoundSettings {
                bgm: !cur.bgm,
                se: cur.se,
            };
            snd::save_sound_settings(next);
            rerender(&app2);
        });
        push(&soundbar, &bgm_btn);
        let app2 = app.clone();
        let se_btn = btn(
            if settings.se {
                "lll-snd-btn lll-snd-on"
            } else {
                "lll-snd-btn"
            },
            "音",
        );
        se_btn
            .set_attribute("aria-pressed", &settings.se.to_string())
            .ok();
        se_btn.set_attribute("title", "効果音 切替").ok();
        on_click(&se_btn, move || {
            snd::unlock_audio();
            let cur = snd::load_sound_settings();
            let next = snd::SoundSettings {
                bgm: cur.bgm,
                se: !cur.se,
            };
            snd::save_sound_settings(next);
            if next.se {
                snd::play_se("tap");
            }
            rerender(&app2);
        });
        push(&soundbar, &se_btn);
    }
    push(&right, &soundbar);
    push(&inner, &right);
    push(&header, &inner);
    header
}

/* ================= ハブ（原本 LllHomeView） ================= */

fn open_detail(app: &SharedApp, card_id: &str, sub_tab: &'static str) {
    snd::play_se("tap");
    {
        let mut a = app.borrow_mut();
        a.detail_card_id = Some(card_id.to_string());
        a.detail_tab = sub_tab;
    }
    rerender(app);
}

fn launch_arena(app: &SharedApp, mode: &'static str) {
    snd::play_se("tap");
    {
        let mut a = app.borrow_mut();
        a.arena_mode = mode;
        a.tab = "arena";
        a.detail_card_id = None;
        a.picked_card_id = None;
    }
    if mode == "pvp" {
        fetch_pvp_rivals(app);
    }
    rerender(app);
}

fn render_hub(app: &SharedApp, profile: &Value) -> Element {
    let section = elc("section", "lll-hub");
    section.set_attribute("aria-label", "LLL ホームハブ").ok();
    let cards = cards_of(profile);
    let team_cards = app.borrow().team_cards();
    let team_power: i64 = team_cards.iter().map(card_power_score).sum();
    let (res_name, _, res_desc) = app.borrow().resonance();
    let featured = profile
        .get("favoriteCardId")
        .and_then(|v| v.as_str())
        .and_then(|id| find_card(&cards, id))
        .or_else(|| {
            str_list(profile, "teamIds")
                .first()
                .and_then(|id| find_card(&cards, id))
        })
        .or_else(|| cards.first())
        .cloned();

    // 左カラム
    let left = elc("div", "lll-hub-left");
    if let Some(card) = &featured {
        let showcase = elc("div", "lll-showcase");
        let head = elc("div", "lll-showcase-head");
        let title = elc("div", "lll-showcase-title");
        push(
            &title,
            &elt(
                "span",
                &format!("lll-el-pill lll-element-{}", gs(card, "element")),
                element_label(gs(card, "element")),
            ),
        );
        push(&title, &elt("strong", "", gs(card, "name")));
        push(&head, &title);
        let lb = gi(card, "limitBreak");
        push(
            &head,
            &chip(
                "",
                &format!(
                    "{} ・ Lv{}{}",
                    tier_label(gs(card, "tier")),
                    gi(card, "level"),
                    if lb > 0 {
                        format!(" +{lb}")
                    } else {
                        String::new()
                    }
                ),
            ),
        );
        push(&showcase, &head);
        let stage = elc("div", "lll-showcase-stage");
        {
            let app2 = app.clone();
            let cid = gs(card, "id").to_string();
            let view = card_view_from_card(card, profile);
            let el_card = render_card(
                &view,
                "lg",
                "",
                Some(Rc::new(move || {
                    open_detail(&app2, &cid, "grow");
                })),
            );
            push(&stage, &el_card);
        }
        push(&showcase, &stage);
        let meta = elc("div", "lll-showcase-meta");
        let trait_name = card
            .get("trait")
            .and_then(|t| t.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let trait_desc = card
            .get("trait")
            .and_then(|t| t.get("description"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        push(
            &meta,
            &elt(
                "span",
                "lll-mission-meta",
                &format!("特性：{trait_name}（{trait_desc}）"),
            ),
        );
        let actions = elc("div", "lll-showcase-actions");
        {
            let app2 = app.clone();
            let cid = gs(card, "id").to_string();
            let b = btn("lll-btn lll-btn-primary", "強化・調律");
            on_click(&b, move || open_detail(&app2, &cid, "grow"));
            push(&actions, &b);
        }
        {
            let app2 = app.clone();
            let b = btn("lll-btn", "編成・遺物へ");
            on_click(&b, move || switch_tab(&app2, "binder"));
            push(&actions, &b);
        }
        push(&meta, &actions);
        push(&showcase, &meta);
        push(&left, &showcase);
    }
    // 出撃パーティパネル
    {
        let panel = elc("div", "lll-panel");
        let head = elc("div", "lll-panel-head");
        push(&head, &elt("h2", "lll-panel-title", "出撃パーティ"));
        push(
            &head,
            &chip("lll-chip-lumen", &format!("総戦力 {team_power}")),
        );
        push(&panel, &head);
        let strip = elc("div", "lll-party-strip");
        for (i, card) in team_cards.iter().enumerate() {
            let mini = btn("lll-party-mini", "");
            push(&mini, &elt("span", "lll-party-slot", &(i + 1).to_string()));
            let info = elc("div", "lll-party-mini-info");
            push(&info, &elt("strong", "", gs(card, "name")));
            push(
                &info,
                &elt(
                    "small",
                    "",
                    &format!(
                        "{} ・ Lv{} ・ 戦力 {}",
                        element_label(gs(card, "element")),
                        gi(card, "level"),
                        card_power_score(card)
                    ),
                ),
            );
            push(&mini, &info);
            let app2 = app.clone();
            let cid = gs(card, "id").to_string();
            on_click(&mini, move || open_detail(&app2, &cid, "grow"));
            push(&strip, &mini);
        }
        push(&panel, &strip);
        let synergy = elc("div", "lll-synergy-strip");
        let row1 = elc("div", "lll-synergy-row");
        push(&row1, &elt("span", "lll-synergy-label", "属性共鳴"));
        push(&row1, &elt("strong", "lll-synergy-val", &res_name));
        push(&row1, &elt("span", "lll-mission-meta", res_desc));
        push(&synergy, &row1);
        let row2 = elc("div", "lll-synergy-row");
        let equipped = str_list(profile, "equippedRelics");
        push(
            &row2,
            &elt(
                "span",
                "lll-synergy-label",
                &format!("装備遺物 ({}/{})", equipped.len(), MAX_EQUIPPED_RELICS),
            ),
        );
        if equipped.is_empty() {
            let app2 = app.clone();
            let link = btn("lll-inline-link", "遺物工房で鍛造・装備する");
            on_click(&link, move || switch_tab(&app2, "binder"));
            push(&row2, &link);
        } else {
            let currencies = elc("div", "lll-currencies");
            for id in &equipped {
                if let Some(r) = relic_by_id(id) {
                    let c = chip("", r.name);
                    c.set_attribute("title", r.summary).ok();
                    push(&currencies, &c);
                }
            }
            push(&row2, &currencies);
        }
        push(&synergy, &row2);
        push(&panel, &synergy);
        push(&left, &panel);
    }
    push(&section, &left);

    // 右カラム
    let right = elc("div", "lll-hub-right");
    {
        let grid = elc("div", "lll-kpi-grid");
        grid.set_attribute("aria-label", "戦績サマリー").ok();
        for (label, value) in [
            (
                "通算戦績",
                format!("{}勝 {}敗", gi(profile, "wins"), gi(profile, "losses")),
            ),
            (
                "PvPレート",
                format!(
                    "{}",
                    if profile.get("pvpRating").is_some() {
                        gi(profile, "pvpRating")
                    } else {
                        1000
                    }
                ),
            ),
            ("深淵到達", format!("{}F", gi(profile, "abyssBestFloor"))),
            (
                "図鑑・遺物",
                format!(
                    "{}/60 ・ {}個",
                    cards.len(),
                    str_list(profile, "unlockedRelics").len()
                ),
            ),
        ] {
            let box_el = elc("div", "lll-kpi-box");
            push(&box_el, &elt("span", "", label));
            push(&box_el, &elt("strong", "", &value));
            push(&grid, &box_el);
        }
        push(&right, &grid);
    }
    {
        let panel = elc("div", "lll-panel");
        let head = elc("div", "lll-panel-head");
        push(&head, &elt("h2", "lll-panel-title", "出撃・スカウト"));
        push(
            &head,
            &elt("span", "lll-mission-meta", "各モードへ直接移動"),
        );
        push(&panel, &head);
        let grid = elc("div", "lll-mode-grid");
        let max_cleared = profile
            .get("clearedTiers")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_i64()).max().unwrap_or(-1))
            .unwrap_or(-1);
        let next_tier_idx = ((max_cleared + 1).min((TIERS.len() - 1) as i64)).max(0) as usize;
        let next_tier = &TIERS[next_tier_idx];
        let ladder_field = field_for_ladder_tier(next_tier_idx as i64);
        let next_floor = gi(profile, "abyssBestFloor") + 1;
        let abyss_field = field_for_abyss_floor(next_floor);
        let tickets = gi(profile, "tickets");
        let modes: Vec<(String, String, String, String, Option<String>)> = vec![
            (
                "lll-mode-card lll-mode-card-primary".to_string(),
                "ラダー戦".to_string(),
                format!("次目標：{}（敵Lv{}）", next_tier.name, next_tier.enemy_lv),
                format!("地脈：{}（{}）", ladder_field.name, ladder_field.short_tag),
                Some(ladder_field.accent.to_string()),
            ),
            (
                "lll-mode-card".to_string(),
                "深淵の試練".to_string(),
                format!(
                    "挑戦階層：第{next_floor}階層{}",
                    if next_floor % 5 == 0 {
                        "（ボス階・券確定）"
                    } else {
                        ""
                    }
                ),
                format!("地脈：{}", abyss_field.name),
                Some(abyss_field.accent.to_string()),
            ),
            (
                "lll-mode-card".to_string(),
                "模擬 PvP".to_string(),
                format!(
                    "現在レート {} ・ ゴースト対戦",
                    if profile.get("pvpRating").is_some() {
                        gi(profile, "pvpRating")
                    } else {
                        1000
                    }
                ),
                "相手ごとに固有の地脈が発動".to_string(),
                None,
            ),
            (
                "lll-mode-card".to_string(),
                "写真スカウト / 召喚".to_string(),
                if tickets > 0 {
                    format!("SR以上確定スカウト券 ×{tickets}枚")
                } else {
                    "手元の画像から固有カードを鑑定".to_string()
                },
                "同画像の重複時は自動で限界突破 +1".to_string(),
                None,
            ),
        ];
        for (idx, (class, title, sub, tag, accent)) in modes.into_iter().enumerate() {
            let card_btn = btn(&class, "");
            let top = elc("div", "lll-mode-card-top");
            push(&top, &elc("span", "lll-mode-icon"));
            push(&top, &elt("strong", "", &title));
            if idx == 3 && tickets > 0 {
                push(&top, &elt("span", "lll-count-pill", &tickets.to_string()));
            } else {
                push(&top, &elt("span", "lll-mode-arrow", "→"));
            }
            push(&card_btn, &top);
            push(&card_btn, &elt("p", "lll-mode-sub", &sub));
            let tag_el = elc("span", "lll-field-tag");
            if let Some(accent) = accent {
                let dot = elc("span", "lll-field-dot");
                set_style(&dot, &format!("background: {accent}"));
                push(&tag_el, &dot);
            }
            push(&tag_el, &elt("span", "", &tag));
            push(&card_btn, &tag_el);
            let app2 = app.clone();
            on_click(&card_btn, move || match idx {
                0 => launch_arena(&app2, "ladder"),
                1 => launch_arena(&app2, "abyss"),
                2 => launch_arena(&app2, "pvp"),
                _ => switch_tab(&app2, "scout"),
            });
            push(&grid, &card_btn);
        }
        push(&panel, &grid);
        push(&right, &panel);
    }
    {
        let row = elc("div", "lll-shortcut-row");
        let shortcuts: Vec<(&str, &str, String)> = vec![
            (
                "編成・遺物工房",
                "属性共鳴・遺物鍛造・カード調律",
                String::new(),
            ),
            (
                "カスタム戦術デッキ",
                "30枚構成（現在：",
                format!(
                    "{}）",
                    if gs(profile, "tacticDeckId") == "custom" {
                        "カスタム"
                    } else {
                        "標準"
                    }
                ),
            ),
            (
                "図鑑・戦闘規則",
                "属性反応・地脈・バースト一覧",
                String::new(),
            ),
        ];
        for (idx, (title, sub_head, sub_tail)) in shortcuts.into_iter().enumerate() {
            let b = btn("lll-shortcut-btn", "");
            push(&b, &elt("strong", "", title));
            push(&b, &elt("small", "", &format!("{sub_head}{sub_tail}")));
            let app2 = app.clone();
            on_click(&b, move || match idx {
                0 => switch_tab(&app2, "binder"),
                1 => {
                    open_deck_modal(&app2);
                }
                _ => switch_tab(&app2, "codex"),
            });
            push(&row, &b);
        }
        push(&right, &row);
    }
    {
        // 連続ログイン & 報酬
        let panel = elc("div", "lll-panel");
        let head = elc("div", "lll-panel-head");
        push(&head, &elt("h2", "lll-panel-title", "連続ログイン & 報酬"));
        let currencies = elc("div", "lll-currencies");
        let streak = if profile.get("loginStreak").is_some() {
            gi(profile, "loginStreak")
        } else {
            1
        };
        push(
            &currencies,
            &chip("lll-chip-lumen", &format!("連続 {streak}日目")),
        );
        {
            let app2 = app.clone();
            let ready = claimable_count(profile);
            let b = btn(
                "lll-snd-btn",
                &format!(
                    "ミッション一覧{}",
                    if ready > 0 {
                        format!(" ({ready}件受取可)")
                    } else {
                        String::new()
                    }
                ),
            );
            on_click(&b, move || switch_tab(&app2, "codex"));
            push(&currencies, &b);
        }
        push(&head, &currencies);
        push(&panel, &head);
        let login_day = ((streak - 1).rem_euclid(LOGIN_BONUS_REWARDS.len() as i64)) as usize;
        let strip = elc("div", "lll-login-strip");
        for (idx, rew) in LOGIN_BONUS_REWARDS.iter().enumerate() {
            let done = idx <= login_day;
            let today = idx == login_day;
            let class = format!(
                "lll-login-day{}{}",
                if done { " lll-login-day-done" } else { "" },
                if today { " lll-login-day-today" } else { "" }
            );
            let day = elc("div", &class);
            push(
                &day,
                &elt(
                    "strong",
                    "",
                    &if today {
                        "本日".to_string()
                    } else {
                        format!("{}日", idx + 1)
                    },
                ),
            );
            push(&day, &elt("span", "", &format!("欠片{}", rew.shards)));
            push(&day, &elt("span", "", &format!("L{}", rew.lumen)));
            if rew.tickets > 0 {
                push(
                    &day,
                    &elt("span", "lll-login-ticket", &format!("券+{}", rew.tickets)),
                );
            }
            push(&strip, &day);
        }
        push(&panel, &strip);
        // 受取可能なミッション（デイリー最大3・実績最大2）
        let progress = profile.get("dailyProgress").cloned().unwrap_or(Value::Null);
        let daily_claimed = str_list(profile, "dailyClaimed");
        let ach_claimed = str_list(profile, "achievementsClaimed");
        let claimable_daily: Vec<&DailyMission> = DAILY_MISSIONS
            .iter()
            .filter(|m| {
                gi(&progress, m.metric) >= m.target && !daily_claimed.iter().any(|x| x == m.id)
            })
            .collect();
        let claimable_ach: Vec<&Achievement> = ACHIEVEMENTS
            .iter()
            .filter(|x| achievement_done(profile, x.id) && !ach_claimed.iter().any(|y| y == x.id))
            .collect();
        if !claimable_daily.is_empty() || !claimable_ach.is_empty() {
            let list = elc("ul", "lll-mission-list");
            for m in claimable_daily.iter().take(3) {
                push(
                    &list,
                    &mission_row(app, "デイリー達成：", m.title, &m.reward, "daily", m.id),
                );
            }
            for ach in claimable_ach.iter().take(2) {
                push(
                    &list,
                    &mission_row(
                        app,
                        "実績達成：",
                        ach.title,
                        &ach.reward,
                        "achievement",
                        ach.id,
                    ),
                );
            }
            push(&panel, &list);
        }
        push(&right, &panel);
    }
    push(&section, &right);
    section
}

fn mission_row(
    app: &SharedApp,
    prefix: &str,
    title: &str,
    reward: &Reward,
    kind: &'static str,
    id: &'static str,
) -> Element {
    let li = elc("li", "lll-mission-item");
    let info = elc("div", "lll-mission-info");
    push(
        &info,
        &elt("span", "lll-mission-title", &format!("{prefix}{title}")),
    );
    push(
        &info,
        &elt(
            "span",
            "lll-mission-meta",
            &format!(
                "欠片 +{} / ルーメン +{}{}",
                reward.shards,
                reward.lumen,
                if reward.tickets > 0 {
                    format!(" / 券 +{}", reward.tickets)
                } else {
                    String::new()
                }
            ),
        ),
    );
    push(&li, &info);
    let busy = app.borrow().busy;
    let b = btn("lll-btn lll-btn-primary", "受取");
    if busy {
        b.set_disabled(true);
    }
    let app2 = app.clone();
    on_click(&b, move || claim_mission(&app2, kind, id));
    push(&li, &b);
    li
}

fn open_deck_modal(app: &SharedApp) {
    snd::play_se("tap");
    {
        let mut a = app.borrow_mut();
        a.show_deck_modal = true;
        a.deck_counts = a
            .profile
            .as_ref()
            .and_then(|p| p.get("customTacticDeck"))
            .and_then(|v| v.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| v.as_i64().map(|n| (k.clone(), n)))
                    .collect()
            })
            .unwrap_or_default();
    }
    rerender(app);
}

/* ================= スカウト ================= */

fn handle_appraise_response(a: &mut App, status: u16, data: &Value, fallback: &'static str) {
    a.appraising = false;
    if !(200..300).contains(&status) {
        a.error = error_text(data, fallback);
        snd::play_se("error");
        return;
    }
    if let Some(p) = data.get("profile") {
        a.profile = Some(p.clone());
    }
    let result = AppraiseResult {
        card: data.get("card").cloned().filter(|v| !v.is_null()),
        duplicated: gb(data, "duplicated"),
        shards_gained: gi(data, "shardsGained"),
        limit_broken: gb(data, "limitBroken"),
        ai_used: gb(data, "aiUsed"),
    };
    if result.duplicated {
        snd::play_se(if result.limit_broken {
            "awaken"
        } else {
            "coin"
        });
    } else if result.card.as_ref().map(|c| gs(c, "tier")) == Some("legend") {
        snd::play_se("legend");
    } else {
        snd::play_se("stamp");
    }
    a.appraise_result = Some(result);
}

fn summon_with_ticket(app: &SharedApp) {
    let (token, appraising, tickets) = {
        let a = app.borrow();
        (
            a.token.clone(),
            a.appraising,
            a.profile.as_ref().map(|p| gi(p, "tickets")).unwrap_or(0),
        )
    };
    let Some(token) = token else { return };
    if appraising || tickets < 1 {
        return;
    }
    snd::unlock_audio();
    {
        let mut a = app.borrow_mut();
        a.appraising = true;
        a.appraise_result = None;
        a.error = String::new();
    }
    snd::play_se("summon");
    rerender(app);
    // 原本はカードめくり演出のため最低 900ms 待つ
    let app2 = app.clone();
    spawn_local(async move {
        let started = js_sys::Date::now();
        let result = post_json(
            "/api/lll/appraise",
            &json!({ "token": token, "action": "ticket" }),
        )
        .await;
        let wait = 900.0 - (js_sys::Date::now() - started);
        if wait > 0.0 {
            let promise = js_sys::Promise::new(&mut |resolve, _| {
                let _ = window()
                    .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, wait as i32);
            });
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
        }
        let mut a = app2.borrow_mut();
        match result {
            Ok((status, data)) => {
                handle_appraise_response(&mut a, status, &data, "チケット召喚に失敗しました。")
            }
            Err(_) => {
                a.appraising = false;
                a.error = "通信に失敗しました。".to_string();
            }
        }
        drop(a);
        rerender(&app2);
    });
}

fn appraise_file(app: &SharedApp, file: web_sys::File) {
    let (token, appraising) = {
        let a = app.borrow();
        (a.token.clone(), a.appraising)
    };
    let Some(token) = token else { return };
    if appraising {
        return;
    }
    if !file.type_().starts_with("image/") {
        app.borrow_mut().error = "画像ファイルを選んでください。".to_string();
        snd::play_se("error");
        rerender(app);
        return;
    }
    snd::unlock_audio();
    {
        let mut a = app.borrow_mut();
        a.appraising = true;
        a.appraise_result = None;
        a.error = String::new();
    }
    snd::play_se("summon");
    rerender(app);
    let app2 = app.clone();
    spawn_local(async move {
        let processed = process_image(&file).await;
        let mut a = app2.borrow_mut();
        let (image_data_url, features) = match processed {
            Ok(v) => v,
            Err(_) => {
                a.appraising = false;
                a.error = "鑑定に失敗しました。別の画像で試してください。".to_string();
                snd::play_se("error");
                drop(a);
                rerender(&app2);
                return;
            }
        };
        drop(a);
        let started = js_sys::Date::now();
        let result = post_json(
            "/api/lll/appraise",
            &json!({ "token": token, "features": features, "imageDataUrl": image_data_url }),
        )
        .await;
        let wait = 900.0 - (js_sys::Date::now() - started);
        if wait > 0.0 {
            let promise = js_sys::Promise::new(&mut |resolve, _| {
                let _ = window()
                    .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, wait as i32);
            });
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
        }
        let mut a = app2.borrow_mut();
        match result {
            Ok((status, data)) => {
                handle_appraise_response(&mut a, status, &data, "鑑定できませんでした。")
            }
            Err(_) => {
                a.appraising = false;
                a.error = "通信に失敗しました。".to_string();
            }
        }
        drop(a);
        rerender(&app2);
    });
}

/// 画像処理: 512px JPEG 化 + 特徴量抽出（原本 processImage の移植）。
#[allow(unused_assignments)]
async fn process_image(file: &web_sys::File) -> Result<(String, Value), String> {
    // 画像の読み込み（object URL + Image.onload）
    let url = web_sys::Url::create_object_url_with_blob(file)
        .map_err(|_| "image load failed".to_string())?;
    let img = web_sys::HtmlImageElement::new().map_err(|_| "image load failed".to_string())?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let img2 = img.clone();
        let url2 = url.clone();
        let onload = Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&url2);
            let _ = resolve.call1(&wasm_bindgen::JsValue::NULL, &wasm_bindgen::JsValue::NULL);
            let _ = img2;
        });
        let url3 = url.clone();
        let onerror = Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&url3);
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("image load failed"),
            );
        });
        img.set_onload(Some(onload.as_ref().unchecked_ref()));
        img.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    });
    img.set_src(&url);
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|_| "image load failed".to_string())?;

    let natural_w = img.natural_width() as f64;
    let natural_h = img.natural_height() as f64;
    let encode_jpeg = |max_dim: f64, quality: f64| -> Result<String, String> {
        let scale = (max_dim / natural_w.max(natural_h)).min(1.0);
        let canvas = document()
            .create_element("canvas")
            .map_err(|_| "canvas unavailable".to_string())?
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .map_err(|_| "canvas unavailable".to_string())?;
        canvas.set_width((natural_w * scale).round().max(1.0) as u32);
        canvas.set_height((natural_h * scale).round().max(1.0) as u32);
        let ctx = canvas
            .get_context("2d")
            .map_err(|_| "canvas unavailable".to_string())?
            .ok_or("canvas unavailable".to_string())?
            .dyn_into::<web_sys::CanvasRenderingContext2d>()
            .map_err(|_| "canvas unavailable".to_string())?;
        ctx.draw_image_with_html_image_element_and_dw_and_dh(
            &img,
            0.0,
            0.0,
            canvas.width() as f64,
            canvas.height() as f64,
        )
        .map_err(|_| "canvas unavailable".to_string())?;
        canvas
            .to_data_url_with_type_and_encoder_options(
                "image/jpeg",
                &wasm_bindgen::JsValue::from_f64(quality),
            )
            .map_err(|_| "canvas unavailable".to_string())
    };
    let mut image_data_url = encode_jpeg(512.0, 0.82)?;
    if image_data_url.len() > 380_000 {
        image_data_url = encode_jpeg(448.0, 0.7)?;
    }
    if image_data_url.len() > 380_000 {
        image_data_url = encode_jpeg(384.0, 0.6)?;
    }
    if image_data_url.len() > 380_000 {
        image_data_url = encode_jpeg(320.0, 0.55)?;
    }

    // 48x48 サンプリングで特徴量を集計（原本の計算式どおり）
    const S: u32 = 48;
    let sample = document()
        .create_element("canvas")
        .map_err(|_| "canvas unavailable".to_string())?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| "canvas unavailable".to_string())?;
    sample.set_width(S);
    sample.set_height(S);
    let sctx = sample
        .get_context("2d")
        .map_err(|_| "canvas unavailable".to_string())?
        .ok_or("canvas unavailable".to_string())?
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .map_err(|_| "canvas unavailable".to_string())?;
    sctx.draw_image_with_html_image_element_and_dw_and_dh(&img, 0.0, 0.0, S as f64, S as f64)
        .map_err(|_| "canvas unavailable".to_string())?;
    let image_data = sctx
        .get_image_data(0.0, 0.0, S as f64, S as f64)
        .map_err(|_| "canvas unavailable".to_string())?;
    let data = image_data.data();
    let count = (S * S) as usize;
    let (mut sum_r, mut _sum_g, mut sum_b) = (0.0f64, 0.0f64, 0.0f64);
    let (mut sum_sat, mut sum_bright) = (0.0f64, 0.0f64);
    let (mut hue_sin, mut hue_cos) = (0.0f64, 0.0f64);
    let mut lums = vec![0.0f64; count];
    for i in 0..count {
        let r = data[i * 4] as f64;
        let g = data[i * 4 + 1] as f64;
        let b = data[i * 4 + 2] as f64;
        sum_r += r;
        _sum_g += g;
        sum_b += b;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        sum_sat += if mx == 0.0 { 0.0 } else { (mx - mn) / mx };
        let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
        lums[i] = lum;
        sum_bright += lum;
        if mx != mn {
            let mut hue_deg = if mx == r {
                60.0 * (((g - b) / (mx - mn)) % 6.0)
            } else if mx == g {
                60.0 * ((b - r) / (mx - mn) + 2.0)
            } else {
                60.0 * ((r - g) / (mx - mn) + 4.0)
            };
            if hue_deg < 0.0 {
                hue_deg += 360.0;
            }
            let rad = hue_deg * std::f64::consts::PI / 180.0;
            hue_sin += rad.sin();
            hue_cos += rad.cos();
        }
    }
    let avg_bright = sum_bright / count as f64;
    let var_sum: f64 = lums.iter().map(|l| (l - avg_bright).powi(2)).sum();
    let variance = (var_sum / count as f64).sqrt();
    let mut edge_sum = 0.0f64;
    let mut edge_count = 0usize;
    for y in 0..S as usize {
        for x in 0..(S as usize - 1) {
            edge_sum += (lums[y * S as usize + x + 1] - lums[y * S as usize + x]).abs();
            edge_count += 1;
        }
    }
    let edge_complexity = ((edge_sum / edge_count as f64) * 2.5).min(1.0);
    let avg_r = sum_r / count as f64;
    let avg_b = sum_b / count as f64;
    let warmth = ((avg_r - avg_b) / 255.0 + 0.5).clamp(0.0, 1.0);
    let hue_avg = ((hue_sin / count as f64).atan2(hue_cos / count as f64) * 180.0
        / std::f64::consts::PI
        + 360.0)
        % 360.0;
    let saturation = sum_sat / count as f64;
    let features = json!({
        "hue": hue_avg,
        "saturation": saturation,
        "brightness": avg_bright,
        "colorVariance": variance,
        "edgeComplexity": edge_complexity,
        "warmth": warmth,
        "coolness": 1.0 - warmth,
    });
    Ok((image_data_url, features))
}

fn render_scout(app: &SharedApp, profile: &Value) -> Element {
    let section = elc("section", "lll-scout");
    let cards = cards_of(profile);
    let (appraising, has_result) = {
        let a = app.borrow();
        (a.appraising, a.appraise_result.is_some())
    };
    let head = elc("div", "lll-panel-head");
    set_style(&head, "width: 100%");
    push(&head, &chip("", &format!("所持カード {}/60", cards.len())));
    {
        let app2 = app.clone();
        let b = btn("lll-btn", "提供割合・仕様");
        on_click(&b, move || {
            app2.borrow_mut().show_rates = true;
            rerender(&app2);
        });
        push(&head, &b);
    }
    push(&section, &head);

    let scout_cue = cards.len() <= 3 && !appraising && !has_result;
    if scout_cue {
        let ol = elc("ol", "lll-cue");
        ol.set_attribute("aria-label", "はじめの3ステップ").ok();
        push(&ol, &elt("li", "lll-cue-active", "1 画像またはスカウト券"));
        push(&ol, &elt("li", "", "2 鑑定召喚"));
        push(&ol, &elt("li", "", "3 パーティ編成"));
        push(&section, &ol);
    }

    if appraising {
        let wrap = elc("div", "lll-flip-wrap");
        wrap.set_attribute("aria-live", "polite").ok();
        let back = elc("div", "lll-cardback-flip");
        push(&back, &elt("span", "lll-cardback-logo", "LLL"));
        push(&wrap, &back);
        push(&wrap, &elt("p", "lll-appraising", "召喚鑑定中…"));
        push(&section, &wrap);
        return section;
    }

    let result_snapshot = app.borrow().appraise_result.clone();
    if let Some(result) = &result_snapshot {
        let reveal = elc("div", "lll-reveal");
        if result.duplicated || result.card.is_none() {
            let box_el = elc("div", "lll-dup-box");
            push(&box_el, &elt("span", "lll-stamp lll-stamp-dup", "重複"));
            push(
                &box_el,
                &elt(
                    "p",
                    "lll-dup-text",
                    if result.limit_broken {
                        "見覚えのある1枚。同名カードが自動で限界突破しました。"
                    } else {
                        "見覚えのある1枚だった。"
                    },
                ),
            );
            let currencies = elc("div", "lll-currencies");
            push(
                &currencies,
                &chip(
                    "lll-chip-shards",
                    &format!("欠片 +{}", result.shards_gained),
                ),
            );
            if result.limit_broken {
                push(&currencies, &chip("lll-chip-picked", "限界突破 +1"));
            }
            push(&box_el, &currencies);
            push(&reveal, &box_el);
        } else if let Some(card) = &result.card {
            let wrap = elc("div", "lll-reveal-card");
            set_style(&wrap, "width: 100%; max-width: 320px");
            let view = card_view_from_card(card, profile);
            push(&wrap, &render_card(&view, "lg", "", None));
            push(
                &wrap,
                &elt(
                    "span",
                    &format!("lll-stamp lll-stamp-{}", gs(card, "tier")),
                    tier_label(gs(card, "tier")),
                ),
            );
            if gs(card, "tier") == "legend" {
                push(&wrap, &elc("span", "lll-legend-flash"));
            }
            push(&reveal, &wrap);
            let currencies = elc("div", "lll-currencies");
            push(
                &currencies,
                &chip(
                    "",
                    if result.ai_used {
                        "AI鑑定"
                    } else {
                        "召喚鑑定"
                    },
                ),
            );
            push(
                &currencies,
                &chip(
                    "",
                    &format!(
                        "{} ({})",
                        gs(card, "name"),
                        element_label(gs(card, "element"))
                    ),
                ),
            );
            push(&reveal, &currencies);
        }
        let actions = elc("div", "lll-actions");
        {
            let app2 = app.clone();
            let b = btn("lll-btn lll-btn-primary", "画像でもう一度");
            on_click(&b, move || {
                app2.borrow_mut().appraise_result = None;
                rerender(&app2);
                if let Some(input) = &app2.borrow().file_input {
                    input.click();
                }
            });
            push(&actions, &b);
        }
        if gi(profile, "tickets") >= 1 {
            let app2 = app.clone();
            let b = btn(
                "lll-btn lll-btn-primary",
                &format!("券で召喚（残{}）", gi(profile, "tickets")),
            );
            on_click(&b, move || summon_with_ticket(&app2));
            push(&actions, &b);
        }
        if result.card.is_some() {
            let app2 = app.clone();
            let b = btn("lll-btn", "編成・遺物へ");
            on_click(&b, move || switch_tab(&app2, "binder"));
            push(&actions, &b);
        }
        push(&reveal, &actions);
        push(&section, &reveal);
        return section;
    }

    // 入力グリッド
    let grid = elc("div", "lll-scout-grid");
    let drop_class = if scout_cue {
        "lll-dropzone lll-dropzone-cue"
    } else {
        "lll-dropzone"
    };
    let drop = elc("div", drop_class);
    drop.set_attribute("role", "button").ok();
    drop.set_attribute("tabindex", "0").ok();
    drop.set_attribute("aria-label", "画像をドロップ、またはクリックして選択")
        .ok();
    push(&drop, &elt("span", "lll-dropzone-glyph", "◎"));
    push(
        &drop,
        &elt(
            "span",
            "lll-dropzone-label",
            "画像スカウト（ドロップ / 選択）",
        ),
    );
    push(
        &drop,
        &elt(
            "span",
            "lll-dropzone-sub",
            "手元の写真やイラストから固有ステータス・技を鑑定",
        ),
    );
    {
        let app2 = app.clone();
        on_click(&drop, move || {
            if let Some(input) = &app2.borrow().file_input {
                input.click();
            }
        });
    }
    push(&grid, &drop);
    let ticket_card = elc("div", "lll-ticket-card");
    push(&ticket_card, &elt("span", "lll-dropzone-glyph", "券"));
    push(
        &ticket_card,
        &elt("strong", "", "SR以上確定 スカウト券召喚"),
    );
    push(
        &ticket_card,
        &elt(
            "span",
            "lll-mission-meta",
            "エリート80% / レジェンド20%（重複時は限界突破）",
        ),
    );
    push(
        &ticket_card,
        &chip(
            "lll-chip-ticket",
            &format!("所持スカウト券：{}枚", gi(profile, "tickets")),
        ),
    );
    {
        let app2 = app.clone();
        let b = btn("lll-btn lll-btn-primary", "1枚使って召喚");
        if appraising || gi(profile, "tickets") < 1 {
            b.set_disabled(true);
        }
        on_click(&b, move || summon_with_ticket(&app2));
        push(&ticket_card, &b);
    }
    push(&grid, &ticket_card);
    push(&section, &grid);
    // hidden file input（App が保持し、再描画でも同じ要素を使い回す）
    if let Some(input) = &app.borrow().file_input {
        push(&section, &input.clone().dyn_into::<Element>().unwrap());
    }
    section
}

/* ================= 編成・遺物（バインダー） ================= */

fn tap_collection_card(app: &SharedApp, card: &Value) {
    let id = gs(card, "id").to_string();
    let a = app.borrow();
    if a.dismantle_mode {
        drop(a);
        // 分解選択の切替（チーム内・保護ロック中は除外）
        let profile = app.borrow().profile.clone().unwrap();
        let team_ids = app.borrow().team_ids();
        let locked = str_list(&profile, "lockedCardIds");
        if team_ids.iter().any(|x| x == &id) || locked.iter().any(|x| x == &id) {
            snd::play_se("error");
            return;
        }
        snd::play_se("tap");
        {
            let mut a = app.borrow_mut();
            if a.dismantle_ids.iter().any(|x| x == &id) {
                a.dismantle_ids.retain(|x| x != &id);
            } else {
                a.dismantle_ids.push(id);
            }
        }
        rerender(app);
        return;
    }
    if a.picked_card_id.as_deref() == Some(id.as_str()) {
        drop(a);
        open_detail(app, &id, "grow");
        return;
    }
    drop(a);
    snd::play_se("tap");
    app.borrow_mut().picked_card_id = Some(id);
    rerender(app);
}

fn render_binder(app: &SharedApp, profile: &Value) -> Element {
    let section = elc("section", "lll-binder");
    let cards = cards_of(profile);
    let a = app.borrow();
    let team_ids = a.team_ids();
    let team_cards = a.team_cards();
    let team_power: i64 = team_cards.iter().map(card_power_score).sum();
    let (res_name, res_short, res_desc) = a.resonance();
    let picked = a.picked_card_id.clone();
    let dismantle_mode = a.dismantle_mode;
    let dismantle_ids = a.dismantle_ids.clone();
    let busy = a.busy;
    let filter_element = a.filter_element.clone();
    let filter_tier = a.filter_tier.clone();
    let sort_by = a.sort_by.clone();
    let show_relics = a.show_relics;
    let pending_team = a.pending_team.is_some();
    drop(a);

    // ヘッダ
    let head = elc("div", "lll-binder-head");
    push(
        &head,
        &chip(
            "",
            &format!("チーム {}/3 ・ 総戦力 {team_power}", team_cards.len()),
        ),
    );
    if pending_team {
        let n = app
            .borrow()
            .pending_team
            .as_ref()
            .map(|t| t.len())
            .unwrap_or(0);
        push(
            &head,
            &chip(
                "lll-chip-picked",
                &format!("編成中：あと{}枚で確定", 3usize.saturating_sub(n)),
            ),
        );
    }
    push(&head, &chip("", &format!("所持 {}/60", cards.len())));
    if picked.is_some() {
        push(
            &head,
            &chip(
                "lll-chip-picked",
                "置くスロットを選択（再タップで詳細・調律）",
            ),
        );
    }
    {
        let app2 = app.clone();
        let b = btn("lll-btn lll-btn-exchange", "ルーメン両替 50 → 欠片5");
        if busy || gi(profile, "lumen") < 50 {
            b.set_disabled(true);
        }
        on_click(&b, move || {
            grow_action(
                &app2,
                json!({ "action": "exchange" }),
                "coin",
                "両替できませんでした。",
            );
        });
        push(&head, &b);
    }
    push(&section, &head);

    // チームパネル
    let team_panel = elc("div", "lll-team-panel");
    let slots = elc("div", "lll-team-slots");
    for i in 0..3 {
        let slot_class = if picked.is_some() {
            "lll-slot lll-slot-armed"
        } else {
            "lll-slot"
        };
        let slot = elc("div", slot_class);
        if let Some(card) = team_cards.get(i) {
            let view = card_view_from_card(card, profile);
            let card_el = render_card(&view, "md", "", None);
            {
                let app2 = app.clone();
                let cid = gs(card, "id").to_string();
                on_click(&card_el, move || open_detail(&app2, &cid, "grow"));
            }
            let remove = btn("lll-remove-chip", "×");
            remove
                .set_attribute(
                    "aria-label",
                    &format!("{}をチームから外す", gs(card, "name")),
                )
                .ok();
            {
                let app2 = app.clone();
                let cid = gs(card, "id").to_string();
                on_click(&remove, move || remove_from_team(&app2, &cid));
            }
            // LllCard の children として末尾に差す
            push(&card_el, &remove);
            push(&slot, &card_el);
        } else {
            let empty = elc("div", "lll-slot-empty");
            push(&empty, &elt("span", "lll-slot-num", &(i + 1).to_string()));
            push(&empty, &elt("span", "", "空き"));
            push(&slot, &empty);
        }
        if let Some(picked_id) = &picked {
            let app2 = app.clone();
            let pid = picked_id.clone();
            on_click(&slot, move || assign_to_slot(&app2, &pid, i));
        }
        push(&slots, &slot);
    }
    push(&team_panel, &slots);
    let res_bar = elc("div", "lll-resonance-bar");
    let res_title = elc("div", "lll-resonance-title");
    push(
        &res_title,
        &chip("lll-chip-lumen", &format!("属性共鳴：{res_name}")),
    );
    push(&res_title, &chip("", res_short));
    push(&res_bar, &res_title);
    push(&res_bar, &elt("span", "lll-mission-meta", res_desc));
    push(&team_panel, &res_bar);
    push(&section, &team_panel);

    // 遺物工房
    {
        let panel = elc("div", "lll-panel");
        let phead = elc("div", "lll-panel-head");
        push(
            &phead,
            &elt(
                "h2",
                "lll-panel-title",
                &format!(
                    "遺物工房（装備 {}/{}）",
                    str_list(profile, "equippedRelics").len(),
                    MAX_EQUIPPED_RELICS
                ),
            ),
        );
        let currencies = elc("div", "lll-currencies");
        for id in str_list(profile, "equippedRelics") {
            if let Some(r) = relic_by_id(&id) {
                push(&currencies, &chip("lll-chip-lumen", r.name));
            }
        }
        {
            let app2 = app.clone();
            let b = btn(
                "lll-snd-btn",
                if show_relics {
                    "折りたたむ"
                } else {
                    "遺物一覧を開く"
                },
            );
            on_click(&b, move || {
                let mut a = app2.borrow_mut();
                a.show_relics = !a.show_relics;
                drop(a);
                rerender(&app2);
            });
            push(&currencies, &b);
        }
        push(&phead, &currencies);
        push(&panel, &phead);
        if show_relics {
            let grid = elc("div", "lll-relic-grid");
            let owned = str_list(profile, "unlockedRelics");
            let equipped = str_list(profile, "equippedRelics");
            for relic in RELICS {
                let is_owned = owned.iter().any(|x| x == relic.id);
                let is_equipped = equipped.iter().any(|x| x == relic.id);
                let can_afford = gi(profile, "shards") >= relic.craft_shards
                    && gi(profile, "lumen") >= relic.craft_lumen;
                let slots_full = !is_equipped && equipped.len() >= MAX_EQUIPPED_RELICS;
                let card_el = elc(
                    "div",
                    if is_equipped {
                        "lll-relic-card lll-relic-equipped"
                    } else {
                        "lll-relic-card"
                    },
                );
                let rhead = elc("div", "lll-relic-head");
                push(&rhead, &elt("strong", "", relic.name));
                push(&rhead, &chip("", relic_cat_label(relic.category)));
                push(&card_el, &rhead);
                push(&card_el, &elt("p", "lll-mission-meta", relic.summary));
                let foot = elc("div", "lll-relic-foot");
                if is_owned {
                    let b = btn(
                        if is_equipped {
                            "lll-btn lll-btn-primary"
                        } else {
                            "lll-btn"
                        },
                        if is_equipped {
                            "装備中（外す）"
                        } else if slots_full {
                            "枠満杯 (2/2)"
                        } else {
                            "装備する"
                        },
                    );
                    if busy || slots_full {
                        b.set_disabled(true);
                    }
                    let app2 = app.clone();
                    let rid = relic.id;
                    on_click(&b, move || {
                        let current = app2
                            .borrow()
                            .profile
                            .as_ref()
                            .map(|p| str_list(p, "equippedRelics"))
                            .unwrap_or_default();
                        let next: Vec<String> = if current.iter().any(|x| x == rid) {
                            current.into_iter().filter(|x| x != rid).collect()
                        } else {
                            let mut v = current;
                            v.push(rid.to_string());
                            v.into_iter().take(MAX_EQUIPPED_RELICS).collect()
                        };
                        grow_action(
                            &app2,
                            json!({ "action": "equipRelics", "relicIds": next }),
                            "tap",
                            "遺物装備を変更できませんでした。",
                        );
                    });
                    push(&foot, &b);
                } else {
                    let b = btn(
                        "lll-btn",
                        &format!(
                            "鍛造（欠片{} / L{}）",
                            relic.craft_shards, relic.craft_lumen
                        ),
                    );
                    if busy || !can_afford {
                        b.set_disabled(true);
                    }
                    let app2 = app.clone();
                    let rid = relic.id;
                    on_click(&b, move || {
                        grow_action(
                            &app2,
                            json!({ "action": "craftRelic", "relicId": rid }),
                            "awaken",
                            "遺物を鍛造できませんでした。",
                        );
                    });
                    push(&foot, &b);
                }
                push(&card_el, &foot);
                push(&grid, &card_el);
            }
            push(&panel, &grid);
        }
        push(&section, &panel);
    }

    // 絞り込みツールバー
    {
        let bar = elc("div", "lll-filterbar");
        let mk_select = |app: &SharedApp,
                         label: &str,
                         current: &str,
                         options: Vec<(&str, &str)>,
                         key: &'static str|
         -> Element {
            let select = elc("select", "lll-select")
                .dyn_into::<web_sys::HtmlSelectElement>()
                .unwrap();
            select.set_attribute("aria-label", label).ok();
            for (value, text) in &options {
                let opt = elc("option", "");
                opt.set_attribute("value", value).ok();
                opt.set_text_content(Some(text));
                if *value == current {
                    opt.set_attribute("selected", "").ok();
                }
                push(&select.clone().dyn_into::<Element>().unwrap(), &opt);
            }
            let app2 = app.clone();
            let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
                let target = e
                    .target()
                    .unwrap()
                    .dyn_into::<web_sys::HtmlSelectElement>()
                    .unwrap();
                let value = target.value();
                let mut a = app2.borrow_mut();
                match key {
                    "element" => a.filter_element = value,
                    "tier" => a.filter_tier = value,
                    _ => a.sort_by = value,
                }
                drop(a);
                rerender(&app2);
            }) as Box<dyn FnMut(web_sys::Event)>);
            select
                .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
            select.dyn_into::<Element>().unwrap()
        };
        push(
            &bar,
            &mk_select(
                app,
                "属性で絞り込み",
                &filter_element,
                vec![
                    ("all", "全属性"),
                    ("fire", "火属性"),
                    ("water", "水属性"),
                    ("wind", "風属性"),
                    ("earth", "土属性"),
                    ("light", "光属性"),
                    ("dark", "闇属性"),
                ],
                "element",
            ),
        );
        push(
            &bar,
            &mk_select(
                app,
                "ティアで絞り込み",
                &filter_tier,
                vec![
                    ("all", "全ティア"),
                    ("legend", "レジェンド"),
                    ("elite", "エリート"),
                    ("normal", "ノーマル"),
                ],
                "tier",
            ),
        );
        push(
            &bar,
            &mk_select(
                app,
                "並び替え",
                &sort_by,
                vec![
                    ("power", "戦力順"),
                    ("level", "Lv順"),
                    ("tier", "ティア順"),
                    ("recent", "入手順"),
                ],
                "sort",
            ),
        );
        {
            let app2 = app.clone();
            let b = btn(
                if dismantle_mode {
                    "lll-btn lll-btn-danger"
                } else {
                    "lll-btn"
                },
                if dismantle_mode {
                    "分解モード終了"
                } else {
                    "一括分解"
                },
            );
            on_click(&b, move || {
                {
                    let mut a = app2.borrow_mut();
                    a.dismantle_mode = !a.dismantle_mode;
                    a.dismantle_ids.clear();
                    a.picked_card_id = None;
                }
                snd::play_se("tap");
                rerender(&app2);
            });
            push(&bar, &b);
        }
        push(&section, &bar);
    }

    if dismantle_mode {
        let gain: i64 = dismantle_ids
            .iter()
            .filter_map(|id| find_card(&cards, id))
            .map(dismantle_shards)
            .sum();
        let bar = elc("div", "lll-dismantle-bar");
        push(
            &bar,
            &elt(
                "span",
                "",
                &format!(
                    "分解するカードを選択（チーム内・保護ロック中は除外）: {}枚選択中",
                    dismantle_ids.len()
                ),
            ),
        );
        push(&bar, &chip("lll-chip-shards", &format!("獲得予定 +{gain}")));
        {
            let app2 = app.clone();
            let b = btn("lll-btn lll-btn-danger", "選択を分解する");
            if busy || dismantle_ids.is_empty() {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                let ids = app2.borrow().dismantle_ids.clone();
                if ids.is_empty() {
                    return;
                }
                let token = app2.borrow().token.clone();
                let Some(token) = token else { return };
                {
                    let mut a = app2.borrow_mut();
                    a.busy = true;
                    a.error = String::new();
                }
                post(
                    &app2,
                    "/api/lll/grow",
                    json!({ "token": token, "action": "dismantle", "cardIds": ids }),
                    |a, status, data| {
                        a.busy = false;
                        if !(200..300).contains(&status) {
                            a.error = error_text(data, "分解できませんでした。");
                            snd::play_se("error");
                            return;
                        }
                        if let Some(p) = data.get("profile") {
                            a.profile = Some(p.clone());
                        }
                        a.dismantle_ids.clear();
                        a.dismantle_mode = false;
                        snd::play_se("coin");
                    },
                );
            });
            push(&bar, &b);
        }
        push(&section, &bar);
    }

    // コレクション
    let mut filtered: Vec<Value> = cards
        .iter()
        .filter(|c| {
            (filter_element == "all" || gs(c, "element") == filter_element)
                && (filter_tier == "all" || gs(c, "tier") == filter_tier)
        })
        .cloned()
        .collect();
    match sort_by.as_str() {
        "level" => filtered.sort_by_key(|c| -gi(c, "level")),
        "tier" => {
            let rank = |t: &str| match t {
                "legend" => 3,
                "elite" => 2,
                _ => 1,
            };
            filtered.sort_by_key(|c| -rank(gs(c, "tier")));
        }
        "recent" => filtered.sort_by_key(|c| -gi(c, "createdAt")),
        _ => filtered.sort_by_key(|c| -card_power_score(c)),
    }
    let collection = elc("div", "lll-collection");
    for card in &filtered {
        let id = gs(card, "id");
        let in_team = team_ids.iter().any(|x| x == id);
        let dismantle_selected = dismantle_mode && dismantle_ids.iter().any(|x| x == id);
        let mut extra = String::new();
        if dismantle_selected || (!dismantle_mode && picked.as_deref() == Some(id)) {
            extra.push_str(" lll-card-selected");
        }
        if in_team {
            extra.push_str(" lll-card-dimmed");
        }
        let view = card_view_from_card(card, profile);
        let app2 = app.clone();
        let card_owned = card.clone();
        let card_el = render_card(
            &view,
            "sm",
            &extra,
            Some(Rc::new(move || tap_collection_card(&app2, &card_owned))),
        );
        if in_team {
            push(&card_el, &elt("span", "lll-team-badge", "チーム内"));
        }
        if dismantle_selected {
            push(&card_el, &elt("span", "lll-team-badge", "分解選択"));
        }
        push(&collection, &card_el);
    }
    push(&section, &collection);
    section
}

/* ================= 出撃・バトル ================= */

fn render_arena(app: &SharedApp, profile: &Value) -> Element {
    let section = elc("section", "lll-arena");
    let battle_snapshot = app.borrow().battle.clone();
    if let Some(battle) = &battle_snapshot {
        push(&section, &render_battle(app, profile, battle));
        return section;
    }
    let a = app.borrow();
    let mode = a.arena_mode;
    let selected_tier = a.selected_tier;
    let abyss_floor = a.abyss_floor;
    let selected_deck = a.selected_deck.clone();
    let selected_rival = a.selected_rival.clone();
    let rivals = a.pvp_rivals.clone();
    let busy = a.busy;
    drop(a);
    let team_cards = app.borrow().team_cards();
    let (res_name, _, res_desc) = app.borrow().resonance();

    // モード切替 + 通貨
    let top = elc("div", "lll-arena-top");
    let seg = elc("div", "lll-seg");
    seg.set_attribute("role", "tablist").ok();
    seg.set_attribute("aria-label", "対戦モード").ok();
    for (m, label) in [
        ("ladder", "ラダー戦"),
        ("abyss", "深淵の試練"),
        ("pvp", "模擬PvP"),
    ] {
        let b = btn(
            if mode == m {
                "lll-seg-btn lll-seg-active"
            } else {
                "lll-seg-btn"
            },
            label,
        );
        b.set_attribute("role", "tab").ok();
        b.set_attribute("aria-selected", &(mode == m).to_string())
            .ok();
        let app2 = app.clone();
        on_click(&b, move || {
            app2.borrow_mut().arena_mode = m;
            snd::play_se("tap");
            if m == "pvp" {
                fetch_pvp_rivals(&app2);
            }
            rerender(&app2);
        });
        push(&seg, &b);
    }
    push(&top, &seg);
    let currencies = elc("div", "lll-currencies");
    push(
        &currencies,
        &chip(
            "",
            &format!(
                "{}勝 {}敗 {}分",
                gi(profile, "wins"),
                gi(profile, "losses"),
                gi(profile, "draws")
            ),
        ),
    );
    push(
        &currencies,
        &chip(
            "lll-chip-rating",
            &format!(
                "Rate {}",
                if profile.get("pvpRating").is_some() {
                    gi(profile, "pvpRating")
                } else {
                    1000
                }
            ),
        ),
    );
    push(
        &currencies,
        &chip("", &format!("深淵 {}F", gi(profile, "abyssBestFloor"))),
    );
    push(&top, &currencies);
    push(&section, &top);

    // ブリーフィング
    let preview_field = if mode == "abyss" {
        field_for_abyss_floor(abyss_floor)
    } else if mode == "pvp" {
        selected_rival
            .as_deref()
            .map(field_for_pvp_rival)
            .unwrap_or_else(|| field_by_id("neutral"))
    } else {
        field_for_ladder_tier(selected_tier as i64)
    };
    {
        let briefing = elc("div", "lll-briefing");
        let cell1 = elc("div", "lll-briefing-cell");
        push(&cell1, &elt("span", "lll-briefing-label", "戦場地脈"));
        let val1 = elc("strong", "lll-briefing-val");
        let dot = elc("span", "lll-field-dot");
        set_style(&dot, &format!("background: {}", preview_field.accent));
        push(&val1, &dot);
        push(
            &val1,
            &elt(
                "span",
                "",
                &format!("{}（{}）", preview_field.name, preview_field.short_tag),
            ),
        );
        push(&cell1, &val1);
        push(
            &cell1,
            &elt("span", "lll-mission-meta", preview_field.description),
        );
        push(&briefing, &cell1);
        let cell2 = elc("div", "lll-briefing-cell");
        push(
            &cell2,
            &elt(
                "span",
                "lll-briefing-label",
                &format!("属性共鳴（編成 {}/3）", team_cards.len()),
            ),
        );
        push(&cell2, &elt("strong", "lll-briefing-val", &res_name));
        push(&cell2, &elt("span", "lll-mission-meta", res_desc));
        push(&briefing, &cell2);
        let cell3 = elc("div", "lll-briefing-cell");
        let equipped = str_list(profile, "equippedRelics");
        push(
            &cell3,
            &elt(
                "span",
                "lll-briefing-label",
                &format!("装備遺物 ({}/{})", equipped.len(), MAX_EQUIPPED_RELICS),
            ),
        );
        if equipped.is_empty() {
            let app2 = app.clone();
            let link = btn("lll-inline-link", "未装備（編成・遺物タブで装備）");
            on_click(&link, move || switch_tab(&app2, "binder"));
            push(&cell3, &link);
        } else {
            let names: Vec<String> = equipped
                .iter()
                .filter_map(|id| relic_by_id(id).map(|r| r.name.to_string()))
                .collect();
            let summaries: Vec<String> = equipped
                .iter()
                .filter_map(|id| relic_by_id(id).map(|r| r.summary.to_string()))
                .collect();
            push(
                &cell3,
                &elt("strong", "lll-briefing-val", &names.join(" / ")),
            );
            push(
                &cell3,
                &elt("span", "lll-mission-meta", &summaries.join(" ・ ")),
            );
        }
        push(&briefing, &cell3);
        push(&section, &briefing);
    }

    // モード別リスト
    let max_cleared = profile
        .get("clearedTiers")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_i64()).max().unwrap_or(-1))
        .unwrap_or(-1);
    let cleared: Vec<i64> = profile
        .get("clearedTiers")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_i64()).collect())
        .unwrap_or_default();
    match mode {
        "ladder" => {
            let ladder = elc("div", "lll-ladder");
            for (i, tier) in TIERS.iter().enumerate() {
                let unlocked = (i as i64) <= max_cleared + 1;
                let is_cleared = cleared.contains(&(i as i64));
                let field = field_for_ladder_tier(i as i64);
                let class = format!(
                    "lll-tier-row{}{}",
                    if selected_tier == i {
                        " lll-tier-selected"
                    } else {
                        ""
                    },
                    if unlocked { "" } else { " lll-tier-locked" }
                );
                let b = btn(&class, "");
                if !unlocked {
                    b.set_disabled(true);
                }
                b.set_attribute("aria-pressed", &(selected_tier == i).to_string())
                    .ok();
                let name_span = elc("span", "lll-tier-name");
                name_span.set_text_content(Some(tier.name));
                if is_cleared {
                    push(&name_span, &elt("span", "lll-tier-clear", "クリア済"));
                }
                if !unlocked {
                    push(&name_span, &elt("span", "", "（未開放）"));
                }
                push(&b, &name_span);
                push(
                    &b,
                    &elt("span", "lll-tier-meta", &format!("敵 Lv{}", tier.enemy_lv)),
                );
                let field_chip = chip("", field.name);
                let dot = elc("span", "lll-field-dot");
                set_style(&dot, &format!("background: {}", field.accent));
                field_chip
                    .insert_before(&dot, field_chip.first_child().as_ref())
                    .ok();
                push(&b, &field_chip);
                push(
                    &b,
                    &elt(
                        "span",
                        "lll-tier-reward",
                        &format!(
                            "勝利 欠片{} / L{}{} ・ 敗北 欠片{}",
                            tier.win_shards,
                            tier.win_lumen,
                            if is_cleared { "" } else { "（初回2倍）" },
                            tier.lose_shards
                        ),
                    ),
                );
                let app2 = app.clone();
                on_click(&b, move || {
                    app2.borrow_mut().selected_tier = i;
                    snd::play_se("tap");
                    rerender(&app2);
                });
                push(&ladder, &b);
            }
            push(&section, &ladder);
        }
        "abyss" => {
            let card_el = elc("div", "lll-abyss-card");
            let info = elc("div", "lll-mission-info");
            push(
                &info,
                &elt(
                    "strong",
                    "",
                    &format!(
                        "深淵の試練 — 第 {abyss_floor} 階層{}",
                        if abyss_floor % 5 == 0 {
                            "（BOSS）"
                        } else {
                            ""
                        }
                    ),
                ),
            );
            push(
                &info,
                &elt(
                    "span",
                    "lll-mission-meta",
                    &format!(
                        "5階層ごとに強敵ボス登場（スカウト券確定ドロップ）。到達済み最大 {}F まで挑戦可能。",
                        gi(profile, "abyssBestFloor") + 1
                    ),
                ),
            );
            push(&card_el, &info);
            let bar = elc("div", "lll-soundbar");
            {
                let app2 = app.clone();
                let b = btn("lll-snd-btn", "－1F");
                if abyss_floor <= 1 {
                    b.set_disabled(true);
                }
                on_click(&b, move || {
                    let mut a = app2.borrow_mut();
                    a.abyss_floor = (a.abyss_floor - 1).max(1);
                    drop(a);
                    rerender(&app2);
                });
                push(&bar, &b);
            }
            {
                let app2 = app.clone();
                let b = btn("lll-snd-btn lll-snd-on", "＋1F");
                if abyss_floor > gi(profile, "abyssBestFloor") {
                    b.set_disabled(true);
                }
                on_click(&b, move || {
                    let mut a = app2.borrow_mut();
                    let max_floor = a
                        .profile
                        .as_ref()
                        .map(|p| gi(p, "abyssBestFloor") + 1)
                        .unwrap_or(1);
                    a.abyss_floor = (a.abyss_floor + 1).min(max_floor);
                    drop(a);
                    rerender(&app2);
                });
                push(&bar, &b);
            }
            push(&card_el, &bar);
            push(&section, &card_el);
        }
        _ => {
            // pvp
            let ladder = elc("div", "lll-ladder");
            if rivals.is_empty() {
                push(
                    &ladder,
                    &elt("p", "lll-mission-meta", "対戦相手を読み込み中…"),
                );
            }
            for rival in &rivals {
                let rid = gs(rival, "id").to_string();
                let field = field_for_pvp_rival(&rid);
                let class = if selected_rival.as_deref() == Some(rid.as_str()) {
                    "lll-pvp-card lll-pvp-selected"
                } else {
                    "lll-pvp-card"
                };
                let b = btn(class, "");
                let info = elc("div", "lll-mission-info");
                set_style(&info, "text-align: left");
                push(
                    &info,
                    &elt(
                        "strong",
                        "",
                        &format!("{}（{}）", gs(rival, "playerName"), gs(rival, "title")),
                    ),
                );
                let card_names: Vec<String> = rival
                    .get("cards")
                    .and_then(|v| v.as_array())
                    .map(|cs| {
                        cs.iter()
                            .map(|c| format!("{}(Lv{})", gs(c, "name"), gi(c, "level")))
                            .collect()
                    })
                    .unwrap_or_default();
                push(
                    &info,
                    &elt("span", "lll-mission-meta", &card_names.join(" / ")),
                );
                push(&b, &info);
                let currencies = elc("div", "lll-currencies");
                let field_chip = chip("", field.name);
                let dot = elc("span", "lll-field-dot");
                set_style(&dot, &format!("background: {}", field.accent));
                field_chip
                    .insert_before(&dot, field_chip.first_child().as_ref())
                    .ok();
                push(&currencies, &field_chip);
                push(
                    &currencies,
                    &chip("lll-chip-rating", &format!("Rate {}", gi(rival, "rating"))),
                );
                push(
                    &currencies,
                    &chip("", &format!("戦力 {}", gi(rival, "powerScore"))),
                );
                push(&b, &currencies);
                let app2 = app.clone();
                on_click(&b, move || {
                    app2.borrow_mut().selected_rival = Some(rid.clone());
                    snd::play_se("tap");
                    rerender(&app2);
                });
                push(&ladder, &b);
            }
            push(&section, &ladder);
        }
    }

    // 戦術デッキ選択
    {
        let deckpick = elc("div", "lll-deckpick");
        deckpick.set_attribute("role", "group").ok();
        deckpick.set_attribute("aria-label", "戦術デッキ").ok();
        let dhead = elc("div", "lll-panel-head");
        set_style(&dhead, "grid-column: 1 / -1");
        let label = elt("span", "lll-actionbar-label", "戦術デッキ（30枚）");
        set_style(&label, "width: auto; text-align: left");
        push(&dhead, &label);
        {
            let app2 = app.clone();
            let b = btn("lll-btn", "カスタムデッキ編成");
            on_click(&b, move || open_deck_modal(&app2));
            push(&dhead, &b);
        }
        push(&deckpick, &dhead);
        for deck in TACTIC_DECKS {
            let b = btn(
                if selected_deck == deck.id {
                    "lll-deck-btn lll-deck-selected"
                } else {
                    "lll-deck-btn"
                },
                "",
            );
            b.set_attribute("aria-pressed", &(selected_deck == deck.id).to_string())
                .ok();
            push(&b, &elt("span", "lll-deck-name", deck.name));
            push(&b, &elt("span", "lll-deck-desc", deck.description));
            let app2 = app.clone();
            let did = deck.id;
            on_click(&b, move || {
                app2.borrow_mut().selected_deck = did.to_string();
                snd::play_se("tap");
                rerender(&app2);
            });
            push(&deckpick, &b);
        }
        if profile
            .get("customTacticDeck")
            .map(|v| v.is_object())
            .unwrap_or(false)
        {
            let b = btn(
                if selected_deck == "custom" {
                    "lll-deck-btn lll-deck-selected"
                } else {
                    "lll-deck-btn"
                },
                "",
            );
            b.set_attribute("aria-pressed", &(selected_deck == "custom").to_string())
                .ok();
            push(&b, &elt("span", "lll-deck-name", "マイカスタム 30枚"));
            push(
                &b,
                &elt("span", "lll-deck-desc", "自作の30枚戦術デッキで出撃する。"),
            );
            let app2 = app.clone();
            on_click(&b, move || {
                app2.borrow_mut().selected_deck = "custom".to_string();
                snd::play_se("tap");
                rerender(&app2);
            });
            push(&deckpick, &b);
        }
        push(&section, &deckpick);
    }

    // 出撃ボタン
    {
        let actions = elc("div", "lll-actions");
        let label = if mode == "abyss" {
            format!("深淵 第{abyss_floor}階層へ出撃")
        } else if mode == "pvp" {
            "ゴーストライバルと対戦".to_string()
        } else {
            "対戦開始".to_string()
        };
        let b = btn("lll-btn lll-btn-primary lll-btn-big", &label);
        if busy || team_cards.len() < 3 || (mode == "pvp" && selected_rival.is_none()) {
            b.set_disabled(true);
        }
        let app2 = app.clone();
        on_click(&b, move || {
            let a = app2.borrow();
            match a.arena_mode {
                "abyss" => {
                    let f = a.abyss_floor;
                    drop(a);
                    begin_battle(&app2, "abyss", None, Some(f), None);
                }
                "pvp" => {
                    let r = a.selected_rival.clone();
                    drop(a);
                    if let Some(r) = r {
                        begin_battle(&app2, "pvp", None, None, Some(r));
                    }
                }
                _ => {
                    let t = a.selected_tier;
                    drop(a);
                    begin_battle(&app2, "ladder", Some(t), None, None);
                }
            }
        });
        push(&actions, &b);
        if team_cards.len() < 3 {
            push(&actions, &chip("", "編成タブで3枚編成してください"));
        }
        push(&section, &actions);
    }
    section
}

fn render_battle(app: &SharedApp, profile: &Value, battle: &Value) -> Element {
    let wrap = elc("div", "lll-battle");
    let a = app.borrow();
    let busy = a.busy;
    let auto_mode = a.auto_mode;
    let speed = a.speed.clone();
    let pending = a
        .pending
        .as_ref()
        .map(|p| (p.skill.clone(), p.target_side, p.label.clone()));
    let abyss_floor = a.abyss_floor;
    let selected_rival = a.selected_rival.clone();
    drop(a);

    let actors: Vec<Value> = battle
        .get("actors")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let actor_now = current_actor(battle);
    let now_key = actor_now.as_ref().map(|ac| gs(ac, "key").to_string());
    let is_player_turn = actor_now
        .as_ref()
        .map(|ac| gs(ac, "side") == "player")
        .unwrap_or(false);
    let stunned = actor_now
        .as_ref()
        .and_then(|ac| ac.get("statuses"))
        .and_then(|v| v.as_array())
        .map(|ss| ss.iter().any(|s| gs(s, "kind") == "stun"))
        .unwrap_or(false);
    let active_field = field_by_id(gs(battle, "fieldId"));
    let player_burst = battle.get("burst").map(|v| gi(v, "player")).unwrap_or(0);
    let cpu_burst = battle.get("burst").map(|v| gi(v, "cpu")).unwrap_or(0);
    let phase = gs(battle, "phase");

    // 対戦相手ラベル + スピードバー
    let side_label = elc("div", "lll-battle-side-label");
    let title = battle
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            format!(
                "CPU ・ {}",
                TIERS
                    .get(gi(battle, "tierIndex") as usize)
                    .map(|t| t.name)
                    .unwrap_or("")
            )
        });
    push(&side_label, &chip("lll-chip-enemy", &title));
    let field_chip = chip("", &format!("地脈：{}", active_field.name));
    field_chip
        .set_attribute("title", active_field.description)
        .ok();
    let dot = elc("span", "lll-field-dot");
    set_style(&dot, &format!("background: {}", active_field.accent));
    field_chip
        .insert_before(&dot, field_chip.first_child().as_ref())
        .ok();
    push(&side_label, &field_chip);
    if let Some(res) = battle.pointer("/resonance/player") {
        let c = chip("lll-chip-lumen", &format!("共鳴：{}", gs(res, "name")));
        c.set_attribute("title", gs(res, "description")).ok();
        push(&side_label, &c);
    }
    if let Some(tactics) = battle.get("tactics") {
        let cpu = tactics.get("cpu").cloned().unwrap_or(Value::Null);
        let hand_count = if cpu.get("handCount").is_some() {
            gi(&cpu, "handCount")
        } else {
            cpu.get("hand")
                .and_then(|v| v.as_array())
                .map(|a2| a2.len() as i64)
                .unwrap_or(0)
        };
        let reserve_count = if cpu.get("reserveCount").is_some() {
            gi(&cpu, "reserveCount")
        } else {
            cpu.get("reserves")
                .and_then(|v| v.as_array())
                .map(|a2| a2.len() as i64)
                .unwrap_or(0)
        };
        if gi(&cpu, "deckCount") + hand_count > 0 {
            push(
                &side_label,
                &chip(
                    "",
                    &format!(
                        "敵手札 {hand_count} ・ 山札 {}{}",
                        gi(&cpu, "deckCount"),
                        if reserve_count > 0 {
                            format!(" ・ 設置 {reserve_count}")
                        } else {
                            String::new()
                        }
                    ),
                ),
            );
        }
    }
    {
        let speedbar = elc("div", "lll-speedbar");
        speedbar.set_attribute("role", "group").ok();
        speedbar
            .set_attribute("aria-label", "再生・オート操作")
            .ok();
        {
            let app2 = app.clone();
            let b = btn(
                if auto_mode {
                    "lll-snd-btn lll-snd-on"
                } else {
                    "lll-snd-btn"
                },
                &format!("AUTO {}", if auto_mode { "ON" } else { "OFF" }),
            );
            b.set_attribute("aria-pressed", &auto_mode.to_string()).ok();
            on_click(&b, move || {
                let mut a = app2.borrow_mut();
                a.auto_mode = !a.auto_mode;
                drop(a);
                snd::play_se("tap");
                rerender(&app2);
            });
            push(&speedbar, &b);
        }
        {
            let b = btn("lll-snd-btn", "2D");
            b.set_attribute("aria-pressed", "false").ok();
            push(&speedbar, &b);
        }
        for mode_name in ["1x", "2x", "instant"] {
            let app2 = app.clone();
            let b = btn(
                if speed == mode_name {
                    "lll-snd-btn lll-snd-on"
                } else {
                    "lll-snd-btn"
                },
                if mode_name == "instant" {
                    "一斉"
                } else {
                    mode_name
                },
            );
            b.set_attribute("aria-pressed", &(speed == mode_name).to_string())
                .ok();
            on_click(&b, move || {
                app2.borrow_mut().speed = mode_name.to_string();
                storage_set(SPEED_KEY, mode_name);
                snd::play_se("tap");
                rerender(&app2);
            });
            push(&speedbar, &b);
        }
        push(&side_label, &speedbar);
    }
    push(&wrap, &side_label);

    // HUD（地脈 + バーストゲージ）
    let hud = elc("div", "lll-battle-hud");
    let banner = elc("div", "lll-field-banner");
    let dot2 = elc("span", "lll-field-dot");
    set_style(&dot2, &format!("background: {}", active_field.accent));
    push(&banner, &dot2);
    push(
        &banner,
        &elt("span", "lll-mission-meta", active_field.description),
    );
    push(&hud, &banner);
    let meter = elc(
        "div",
        if player_burst >= 100 {
            "lll-burst-meter lll-burst-ready"
        } else {
            "lll-burst-meter"
        },
    );
    meter.set_attribute("aria-label", "共鳴バーストゲージ").ok();
    let bhead = elc("div", "lll-burst-head");
    push(
        &bhead,
        &elt("span", "", &format!("共鳴バースト {player_burst}%")),
    );
    push(
        &bhead,
        &elt("span", "lll-mission-meta", &format!("敵 {cpu_burst}%")),
    );
    push(&meter, &bhead);
    let track = elc("div", "lll-burst-track");
    let fill = elc("span", "lll-burst-fill");
    set_style(&fill, &format!("width: {player_burst}%"));
    push(&track, &fill);
    push(&meter, &track);
    push(&hud, &meter);
    push(&wrap, &hud);

    // 盤面（2D が正）
    let stage = elc("div", "lll-battle-stage");
    for side in ["cpu", "player"] {
        let row = elc("div", "lll-battle-row");
        for actor in actors.iter().filter(|ac| gs(ac, "side") == side) {
            let view = card_view_from_actor(actor);
            let mut extra = String::new();
            if now_key.as_deref() == Some(gs(actor, "key")) {
                extra.push_str(" lll-card-current");
            }
            let targetable = pending
                .as_ref()
                .map(|(_, side2, _)| *side2 == side && gb(actor, "alive"))
                .unwrap_or(false);
            if targetable {
                extra.push_str(" lll-card-targetable");
            }
            let handler: Option<Rc<dyn Fn()>> = if targetable {
                let app2 = app.clone();
                let actor_owned = actor.clone();
                Some(Rc::new(move || tap_actor(&app2, &actor_owned)))
            } else {
                None
            };
            push(&row, &render_card(&view, "md", &extra, handler));
        }
        push(&stage, &row);
    }
    // 対象クイック選択（原本は 3D 時のみだが、タップ経路として 2D でも同じボタンを出す）
    if let Some((_, target_side, _)) = &pending {
        let quick = elc("div", "lll-actions");
        quick.set_attribute("aria-label", "対象クイック選択").ok();
        for actor in actors
            .iter()
            .filter(|ac| gs(ac, "side") == *target_side && gb(ac, "alive"))
        {
            let b = btn(
                "lll-btn lll-btn-primary",
                &format!(
                    "{} (HP {}/{})",
                    gs(actor, "name"),
                    gi(actor, "hp"),
                    gi(actor, "maxHp")
                ),
            );
            let app2 = app.clone();
            let actor_owned = actor.clone();
            on_click(&b, move || tap_actor(&app2, &actor_owned));
            push(&quick, &b);
        }
        push(&stage, &quick);
    }
    push(&wrap, &stage);

    // 行動順
    {
        let queue_el = elc("div", "lll-queue");
        queue_el.set_attribute("aria-label", "行動順").ok();
        let queue: Vec<String> = battle
            .get("queue")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let pos = gi(battle, "queuePos");
        for (i, key) in queue.iter().enumerate() {
            let Some(actor) = actors.iter().find(|ac| gs(ac, "key") == key) else {
                continue;
            };
            let mut class = "lll-queue-chip".to_string();
            if now_key.as_deref() == Some(key.as_str()) {
                class.push_str(" lll-queue-chip-now");
            }
            if (i as i64) < pos {
                class.push_str(" lll-queue-chip-done");
            }
            if !gb(actor, "alive") {
                class.push_str(" lll-queue-chip-dead");
            }
            push(&queue_el, &elt("span", &class, gs(actor, "name")));
        }
        push(&wrap, &queue_el);
    }

    // ログ（最新3件）
    {
        let strip = elc("div", "lll-logstrip");
        strip.set_attribute("aria-live", "polite").ok();
        push(&strip, &chip("", &format!("R{}", gi(battle, "round"))));
        let log: Vec<Value> = battle
            .get("log")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if log.is_empty() {
            push(&strip, &elt("p", "lll-logline", "対戦開始"));
        } else {
            for (i, entry) in log.iter().rev().take(3).enumerate() {
                push(
                    &strip,
                    &elt(
                        "p",
                        if i == 0 {
                            "lll-logline lll-logline-latest"
                        } else {
                            "lll-logline"
                        },
                        gs(entry, "text"),
                    ),
                );
            }
        }
        push(&wrap, &strip);
    }

    if phase == "finished" {
        push(
            &wrap,
            &render_battle_result(app, profile, battle, abyss_floor, &selected_rival),
        );
        return wrap;
    }

    if is_player_turn {
        if let Some(actor) = &actor_now {
            // 戦術カード
            if let Some(tactics) = battle.get("tactics") {
                let player = tactics.get("player").cloned().unwrap_or(Value::Null);
                let tp = gi(&player, "tp");
                let tac = elc("div", "lll-tactics");
                tac.set_attribute("aria-label", "戦術カード").ok();
                push(&tac, &chip("lll-chip-tp", &format!("TP {tp} / 5")));
                let discard_len = player
                    .get("discard")
                    .and_then(|v| v.as_array())
                    .map(|a2| a2.len())
                    .unwrap_or(0);
                push(
                    &tac,
                    &chip(
                        "",
                        &format!("山札 {} ・ 捨札 {}", gi(&player, "deckCount"), discard_len),
                    ),
                );
                let reserves = str_list(&player, "reserves");
                for rid in &reserves {
                    let name = tactic_card(rid).map(|c| c.name).unwrap_or(rid.as_str());
                    push(&tac, &chip("lll-chip-reserve", &format!("設置中：{name}")));
                }
                let hand_el = elc("div", "lll-hand");
                let hand = str_list(&player, "hand");
                if hand.is_empty() {
                    push(&hand_el, &chip("", "手札なし（行動のみ）"));
                }
                for card_id in &hand {
                    let Some(def) = tactic_card(card_id) else {
                        continue;
                    };
                    let b = btn("lll-tactic-btn", "");
                    if busy || def.cost > tp {
                        b.set_disabled(true);
                    }
                    b.set_attribute("title", def.text).ok();
                    push(&b, &elt("span", "lll-tactic-name", def.name));
                    push(
                        &b,
                        &elt(
                            "span",
                            "lll-tactic-meta",
                            &format!(
                                "{} ・ TP{}",
                                if def.reserve {
                                    "設置".to_string()
                                } else {
                                    def.tags.join("・")
                                },
                                def.cost
                            ),
                        ),
                    );
                    let app2 = app.clone();
                    let cid = card_id.clone();
                    on_click(&b, move || send_tactic(&app2, &cid));
                    push(&hand_el, &b);
                }
                push(&tac, &hand_el);
                push(
                    &tac,
                    &elt(
                        "span",
                        "lll-tactics-hint",
                        "戦術カードは行動の前に TP の範囲で何枚でも使用可能。カード名にカーソルを合わせると効果を表示。",
                    ),
                );
                push(&wrap, &tac);
            }
            // 行動バー
            let bar = elc("div", "lll-actionbar");
            push(
                &bar,
                &elt(
                    "span",
                    "lll-actionbar-label",
                    &if stunned {
                        format!(
                            "{} はスタン中：戦術のみ使用可（下のボタンで手番終了）",
                            gs(actor, "name")
                        )
                    } else {
                        format!("{} の行動", gs(actor, "name"))
                    },
                ),
            );
            let pending_skill = pending.as_ref().map(|(s, _, _)| s.clone());
            {
                let app2 = app.clone();
                let b = btn(
                    if pending_skill == Some(SkillSel::Basic) {
                        "lll-btn lll-btn-primary"
                    } else {
                        "lll-btn"
                    },
                    "通常攻撃",
                );
                if busy {
                    b.set_disabled(true);
                }
                on_click(&b, move || choose_skill(&app2, SkillSel::Basic));
                push(&bar, &b);
            }
            let skills: Vec<Value> = actor
                .get("skills")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let cooldowns: Vec<i64> = actor
                .get("cooldowns")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().map(|x| x.as_i64().unwrap_or(0)).collect())
                .unwrap_or_default();
            for idx in 0..2usize {
                let Some(skill) = skills.get(idx) else {
                    continue;
                };
                let cd = cooldowns.get(idx).copied().unwrap_or(0);
                let b = btn(
                    if pending_skill == Some(SkillSel::Skill(idx)) {
                        "lll-btn lll-btn-primary"
                    } else {
                        "lll-btn"
                    },
                    "",
                );
                if busy || cd > 0 {
                    b.set_disabled(true);
                }
                b.set_attribute("title", gs(skill, "description")).ok();
                push(&b, &elt("span", "", gs(skill, "name")));
                push(
                    &b,
                    &elt(
                        "span",
                        "lll-btn-meta",
                        &if cd > 0 {
                            format!("CD {cd}")
                        } else {
                            format!("威力{}", gi(skill, "power"))
                        },
                    ),
                );
                let app2 = app.clone();
                on_click(&b, move || choose_skill(&app2, SkillSel::Skill(idx)));
                push(&bar, &b);
            }
            if player_burst >= 100 {
                let (burst_name, burst_summary) = burst_info(gs(actor, "element"));
                let b = btn(
                    if pending_skill == Some(SkillSel::Burst) {
                        "lll-btn lll-btn-burst lll-btn-primary"
                    } else {
                        "lll-btn lll-btn-burst"
                    },
                    &format!("共鳴バースト：{burst_name}"),
                );
                if busy {
                    b.set_disabled(true);
                }
                b.set_attribute("title", burst_summary).ok();
                let app2 = app.clone();
                on_click(&b, move || choose_skill(&app2, SkillSel::Burst));
                push(&bar, &b);
            }
            {
                let app2 = app.clone();
                let b = btn("lll-btn lll-btn-danger", "防御");
                if busy {
                    b.set_disabled(true);
                }
                on_click(&b, move || send_defend(&app2));
                push(&bar, &b);
            }
            if let Some((_, _, label)) = &pending {
                push(
                    &bar,
                    &chip("lll-chip-picked", &format!("{label}: 対象を選択")),
                );
                let app2 = app.clone();
                let b = btn("lll-btn", "やめる");
                on_click(&b, move || {
                    app2.borrow_mut().pending = None;
                    rerender(&app2);
                });
                push(&bar, &b);
            }
            push(&wrap, &bar);
        }
    } else if phase == "battle" {
        push(&wrap, &elt("p", "lll-loading", "相手の行動中…"));
    }
    wrap
}

fn render_battle_result(
    app: &SharedApp,
    profile: &Value,
    battle: &Value,
    abyss_floor: i64,
    selected_rival: &Option<String>,
) -> Element {
    let result = elc("div", "lll-result");
    let winner = gs(battle, "winner");
    let (stamp_class, stamp_text) = match winner {
        "player" => ("lll-result-stamp lll-result-win", "勝利"),
        "draw" => ("lll-result-stamp lll-result-draw", "引分"),
        _ => ("lll-result-stamp lll-result-lose", "敗北"),
    };
    push(&result, &elt("span", stamp_class, stamp_text));
    let busy = app.borrow().busy;
    if let Some(start) = &app.borrow().battle_start.clone() {
        let currencies = elc("div", "lll-currencies");
        let d_shards = gi(profile, "shards") - start.shards;
        if d_shards != 0 {
            push(
                &currencies,
                &chip("lll-chip-shards", &format!("欠片 +{d_shards}")),
            );
        }
        let d_lumen = gi(profile, "lumen") - start.lumen;
        if d_lumen != 0 {
            push(
                &currencies,
                &chip("lll-chip-lumen", &format!("ルーメン +{d_lumen}")),
            );
        }
        let d_tickets = gi(profile, "tickets") - start.tickets;
        if d_tickets > 0 {
            push(
                &currencies,
                &chip("lll-chip-ticket", &format!("券 +{d_tickets}")),
            );
        }
        let rating = if profile.get("pvpRating").is_some() {
            gi(profile, "pvpRating")
        } else {
            1000
        };
        if gs(battle, "mode") == "pvp" && rating != start.rating {
            let d = rating - start.rating;
            push(
                &currencies,
                &chip(
                    "lll-chip-rating",
                    &format!("Rate {}{}", if d >= 0 { "+" } else { "" }, d),
                ),
            );
        }
        push(&result, &currencies);
    }
    let actions = elc("div", "lll-actions");
    let mode = gs(battle, "mode");
    let tier_index = gi(battle, "tierIndex") as usize;
    let battle_floor = if battle.get("floor").is_some() {
        gi(battle, "floor")
    } else {
        abyss_floor
    };
    match mode {
        "abyss" => {
            if winner == "player" {
                let app2 = app.clone();
                let next_floor = battle_floor + 1;
                let b = btn(
                    "lll-btn lll-btn-primary",
                    &format!("次の階層（{next_floor}F）へ"),
                );
                if busy {
                    b.set_disabled(true);
                }
                on_click(&b, move || {
                    app2.borrow_mut().abyss_floor = next_floor;
                    begin_battle(&app2, "abyss", None, Some(next_floor), None);
                });
                push(&actions, &b);
            }
            let app2 = app.clone();
            let b = btn("lll-btn", "同じ階層へ");
            if busy {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                begin_battle(&app2, "abyss", None, Some(battle_floor), None)
            });
            push(&actions, &b);
        }
        "pvp" => {
            let app2 = app.clone();
            let rival = selected_rival.clone();
            let b = btn("lll-btn lll-btn-primary", "もう一度対戦");
            if busy || rival.is_none() {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                if let Some(r) = &rival {
                    begin_battle(&app2, "pvp", None, None, Some(r.clone()));
                }
            });
            push(&actions, &b);
        }
        _ => {
            let cleared_before = app
                .borrow()
                .battle_start
                .as_ref()
                .map(|s| s.cleared_before)
                .unwrap_or(false);
            if winner == "player" && !cleared_before && tier_index < TIERS.len() - 1 {
                let app2 = app.clone();
                let next_name = TIERS[tier_index + 1].name;
                let b = btn(
                    "lll-btn lll-btn-primary",
                    &format!("次のティア（{next_name}）へ"),
                );
                if busy {
                    b.set_disabled(true);
                }
                on_click(&b, move || {
                    begin_battle(&app2, "ladder", Some(tier_index + 1), None, None)
                });
                push(&actions, &b);
                let app2 = app.clone();
                let b = btn("lll-btn", "もう一度");
                if busy {
                    b.set_disabled(true);
                }
                on_click(&b, move || {
                    begin_battle(&app2, "ladder", Some(tier_index), None, None)
                });
                push(&actions, &b);
            } else {
                let app2 = app.clone();
                let guide = app.borrow().guide_battle;
                let b = btn(
                    "lll-btn lll-btn-primary",
                    if guide && winner == "cpu" {
                        "もう一度（同じ相手）"
                    } else {
                        "もう一度"
                    },
                );
                if busy {
                    b.set_disabled(true);
                }
                on_click(&b, move || {
                    begin_battle(&app2, "ladder", Some(tier_index), None, None)
                });
                push(&actions, &b);
            }
        }
    }
    {
        let app2 = app.clone();
        let b = btn("lll-btn", "出撃画面へ");
        on_click(&b, move || {
            {
                let mut a = app2.borrow_mut();
                a.battle = None;
                a.pending = None;
                a.auto_mode = false;
            }
            snd::play_se("tap");
            rerender(&app2);
        });
        push(&actions, &b);
    }
    push(&result, &actions);
    result
}

/* ================= 図鑑・規則（原本 LllCodexView） ================= */

fn render_codex(app: &SharedApp, profile: &Value) -> Element {
    let section = elc("section", "lll-codex");
    let a = app.borrow();
    let codex_section = a.codex_section;
    let mission_kind = a.mission_kind;
    let busy = a.busy;
    drop(a);
    let progress = profile.get("dailyProgress").cloned().unwrap_or(Value::Null);
    let daily_claimed = str_list(profile, "dailyClaimed");
    let ach_claimed = str_list(profile, "achievementsClaimed");
    let daily_ready = DAILY_MISSIONS
        .iter()
        .filter(|m| gi(&progress, m.metric) >= m.target && !daily_claimed.iter().any(|x| x == m.id))
        .count();
    let ach_ready = ACHIEVEMENTS
        .iter()
        .filter(|x| achievement_done(profile, x.id) && !ach_claimed.iter().any(|y| y == x.id))
        .count();

    let head = elc("div", "lll-codex-head");
    let seg = elc("div", "lll-seg");
    seg.set_attribute("role", "tablist").ok();
    seg.set_attribute("aria-label", "図鑑カテゴリ").ok();
    for (key, label) in [
        ("rules", "戦闘規則・ギミック図鑑"),
        ("missions", "ミッション・実績"),
    ] {
        let b = btn(
            if codex_section == key {
                "lll-seg-btn lll-seg-active"
            } else {
                "lll-seg-btn"
            },
            "",
        );
        b.set_attribute("role", "tab").ok();
        b.set_attribute("aria-selected", &(codex_section == key).to_string())
            .ok();
        push(&b, &elt("span", "", label));
        if key == "missions" && daily_ready + ach_ready > 0 {
            push(
                &b,
                &elt(
                    "span",
                    "lll-count-pill",
                    &(daily_ready + ach_ready).to_string(),
                ),
            );
        }
        let app2 = app.clone();
        on_click(&b, move || {
            app2.borrow_mut().codex_section = key;
            rerender(&app2);
        });
        push(&seg, &b);
    }
    push(&head, &seg);
    push(
        &head,
        &chip(
            "",
            &format!(
                "図鑑登録 {}/60 ・ 遺物 {}/{}",
                cards_of(profile).len(),
                str_list(profile, "unlockedRelics").len(),
                RELICS.len()
            ),
        ),
    );
    push(&section, &head);

    if codex_section == "missions" {
        let panel = elc("div", "lll-panel");
        let phead = elc("div", "lll-panel-head");
        push(
            &phead,
            &elt("h2", "lll-panel-title", "ミッション & 実績一覧"),
        );
        let bar = elc("div", "lll-soundbar");
        for (key, label, ready) in [
            ("daily", "デイリー", daily_ready),
            ("achievement", "実績", ach_ready),
        ] {
            let b = btn(
                if mission_kind == key {
                    "lll-snd-btn lll-snd-on"
                } else {
                    "lll-snd-btn"
                },
                &format!(
                    "{label}{}",
                    if ready > 0 {
                        format!(" ({ready})")
                    } else {
                        String::new()
                    }
                ),
            );
            let app2 = app.clone();
            on_click(&b, move || {
                app2.borrow_mut().mission_kind = key;
                rerender(&app2);
            });
            push(&bar, &b);
        }
        push(&phead, &bar);
        push(&panel, &phead);
        let list = elc("ul", "lll-mission-list");
        if mission_kind == "daily" {
            for m in DAILY_MISSIONS {
                let cur = gi(&progress, m.metric).min(m.target);
                let pct = if m.target > 0 {
                    cur * 100 / m.target
                } else {
                    0
                };
                let claimed = daily_claimed.iter().any(|x| x == m.id);
                let ready = cur >= m.target && !claimed;
                let li = elc("li", "lll-mission-item");
                let info = elc("div", "lll-mission-info");
                push(
                    &info,
                    &elt(
                        "span",
                        "lll-mission-title",
                        &format!("{}（{cur}/{}）", m.title, m.target),
                    ),
                );
                let bar_el = elc("div", "lll-mission-bar");
                bar_el.set_attribute("aria-hidden", "true").ok();
                let fill = el("span");
                set_style(&fill, &format!("width: {pct}%"));
                push(&bar_el, &fill);
                push(&info, &bar_el);
                push(
                    &info,
                    &elt(
                        "span",
                        "lll-mission-meta lll-reward-inline",
                        &format!(
                            "欠片 {} ルーメン {}{}",
                            m.reward.shards,
                            m.reward.lumen,
                            if m.reward.tickets > 0 {
                                format!(" 券 {}", m.reward.tickets)
                            } else {
                                String::new()
                            }
                        ),
                    ),
                );
                push(&li, &info);
                let b = btn(
                    if ready {
                        "lll-btn lll-btn-primary"
                    } else {
                        "lll-btn"
                    },
                    if claimed {
                        "受取済"
                    } else if ready {
                        "受取"
                    } else {
                        "進行中"
                    },
                );
                if busy || !ready {
                    b.set_disabled(true);
                }
                let app2 = app.clone();
                let mid = m.id;
                on_click(&b, move || claim_mission(&app2, "daily", mid));
                push(&li, &b);
                push(&list, &li);
            }
        } else {
            for ach in ACHIEVEMENTS {
                let done = achievement_done(profile, ach.id);
                let claimed = ach_claimed.iter().any(|x| x == ach.id);
                let ready = done && !claimed;
                let li = elc("li", "lll-mission-item");
                let info = elc("div", "lll-mission-info");
                push(&info, &elt("span", "lll-mission-title", ach.title));
                push(
                    &info,
                    &elt(
                        "span",
                        "lll-mission-meta",
                        &format!(
                            "{} ・ 欠片 {} / ルーメン {}{}",
                            ach.description,
                            ach.reward.shards,
                            ach.reward.lumen,
                            if ach.reward.tickets > 0 {
                                format!(" / 券 {}", ach.reward.tickets)
                            } else {
                                String::new()
                            }
                        ),
                    ),
                );
                push(&li, &info);
                let b = btn(
                    if ready {
                        "lll-btn lll-btn-primary"
                    } else {
                        "lll-btn"
                    },
                    if claimed {
                        "受取済"
                    } else if ready {
                        "受取"
                    } else {
                        "未達成"
                    },
                );
                if busy || !ready {
                    b.set_disabled(true);
                }
                let app2 = app.clone();
                let aid = ach.id;
                on_click(&b, move || claim_mission(&app2, "achievement", aid));
                push(&li, &b);
                push(&list, &li);
            }
        }
        push(&panel, &list);
        push(&section, &panel);
        return section;
    }

    // 規則セクション
    let grid = elc("div", "lll-codex-grid");
    let team_cards = app.borrow().team_cards();
    let (res_name, _, _) = app.borrow().resonance();
    // 属性相性サイクル
    {
        let panel = elc("div", "lll-panel");
        let phead = elc("div", "lll-panel-head");
        push(&phead, &elt("h2", "lll-panel-title", "属性相性サイクル"));
        push(&phead, &chip("", "有利 ×1.25 / 不利 ×0.80"));
        push(&panel, &phead);
        let cycle = elc("div", "lll-codex-list");
        for el_name in ["fire", "wind", "earth", "light", "dark", "water"] {
            let row = elc("div", "lll-codex-row");
            let rhead = elc("div", "lll-codex-row-head");
            push(
                &rhead,
                &elt(
                    "strong",
                    "",
                    &format!(
                        "{} → {}",
                        element_label(el_name),
                        element_label(beats(el_name))
                    ),
                ),
            );
            push(
                &rhead,
                &chip(
                    "",
                    &format!(
                        "{}属性は{}属性に有利",
                        element_label(el_name),
                        element_label(beats(el_name))
                    ),
                ),
            );
            push(&row, &rhead);
            push(&cycle, &row);
        }
        push(&panel, &cycle);
        push(
            &panel,
            &elt(
                "p",
                "lll-mission-meta",
                "弱点命中時はダメージ ×1.25 に加え、共鳴バーストゲージの蓄積量も増加します。",
            ),
        );
        push(&grid, &panel);
    }
    // 属性反応表
    {
        let panel = elc("div", "lll-panel");
        let phead = elc("div", "lll-panel-head");
        push(
            &phead,
            &elt("h2", "lll-panel-title", "属性反応（状態異常 × 攻撃属性）"),
        );
        push(&phead, &chip("", &format!("全{}種", REACTIONS.len())));
        push(&panel, &phead);
        let wrap = elc("div", "lll-table-wrap");
        let table = elc("table", "lll-rates-table");
        let thead = el("thead");
        let tr = el("tr");
        for h in ["反応名", "発動条件", "効果"] {
            push(&tr, &elt("th", "", h));
        }
        push(&thead, &tr);
        push(&table, &thead);
        let tbody = el("tbody");
        for r in REACTIONS {
            let tr = el("tr");
            let td1 = el("td");
            push(&td1, &elt("strong", "", r.name));
            push(&tr, &td1);
            let status_jp = status_label(r.status);
            push(
                &tr,
                &elt(
                    "td",
                    "",
                    &format!(
                        "{} × {}",
                        if status_jp.is_empty() {
                            r.status
                        } else {
                            status_jp
                        },
                        if r.trigger == "light_or_dark" {
                            "光 / 闇".to_string()
                        } else {
                            element_label(r.trigger).to_string()
                        }
                    ),
                ),
            );
            push(
                &tr,
                &elt("td", "", &format!("{}（+{}%）", r.extra, r.bonus_pct)),
            );
            push(&tbody, &tr);
        }
        push(&table, &tbody);
        push(&wrap, &table);
        push(&panel, &wrap);
        push(&grid, &panel);
    }
    // 編成の属性共鳴
    {
        let panel = elc("div", "lll-panel");
        let phead = elc("div", "lll-panel-head");
        push(&phead, &elt("h2", "lll-panel-title", "編成の属性共鳴"));
        push(
            &phead,
            &chip("lll-chip-lumen", &format!("現在発動：{res_name}")),
        );
        push(&panel, &phead);
        let list = elc("div", "lll-codex-list");
        let catalog: Vec<(String, &'static str, &'static str)> = vec![
            (
                "{属性}・単色極致".to_string(),
                "同属性×3",
                "ATK +16% / 共鳴バースト初期値 +25%",
            ),
            (
                "光闇交錯".to_string(),
                "光＋闇を含む",
                "ATK +8% / 弱点ダメージさらに +12%",
            ),
            (
                "{属性}・双星共鳴".to_string(),
                "同属性×2",
                "ATK +9% / SPD +6%",
            ),
            (
                "四元循環".to_string(),
                "火・水・風・土から3種",
                "SPD +10% / 弱点ダメージさらに +10%",
            ),
            (
                "三界調和".to_string(),
                "異なる3属性",
                "ATK +6% / DEF +6% / 回復・シールド +10%",
            ),
        ];
        for (name, short, desc) in catalog {
            let row = elc("div", "lll-codex-row");
            let rhead = elc("div", "lll-codex-row-head");
            push(&rhead, &elt("strong", "", &name));
            push(&rhead, &chip("", short));
            push(&row, &rhead);
            push(&row, &elt("p", "lll-mission-meta", desc));
            push(&list, &row);
        }
        push(&panel, &list);
        push(&grid, &panel);
    }
    // 地脈カタログ
    {
        let panel = elc("div", "lll-panel");
        let phead = elc("div", "lll-panel-head");
        push(&phead, &elt("h2", "lll-panel-title", "フィールド地脈"));
        push(&phead, &chip("", "全7種"));
        push(&panel, &phead);
        let list = elc("div", "lll-codex-list");
        for fid in [
            "neutral",
            "inferno",
            "mirror_lake",
            "gale_corridor",
            "monolith",
            "eclipse_sanctum",
            "abyss_miasma",
        ] {
            let f = field_by_id(fid);
            let row = elc("div", "lll-codex-row");
            let rhead = elc("div", "lll-codex-row-head");
            let dot = elc("span", "lll-field-dot");
            set_style(&dot, &format!("background: {}", f.accent));
            dot.set_attribute("aria-hidden", "true").ok();
            push(&rhead, &dot);
            push(&rhead, &elt("strong", "", f.name));
            push(&rhead, &chip("", f.short_tag));
            push(&row, &rhead);
            push(&row, &elt("p", "lll-mission-meta", f.description));
            push(&list, &row);
        }
        push(&panel, &list);
        push(&grid, &panel);
    }
    // 共鳴バーストカタログ
    {
        let panel = elc("div", "lll-panel lll-codex-span");
        let phead = elc("div", "lll-panel-head");
        push(
            &phead,
            &elt("h2", "lll-panel-title", "共鳴バースト（属性別）"),
        );
        push(&phead, &chip("", "ゲージ 100% で発動可能"));
        push(&panel, &phead);
        push(
            &panel,
            &elt(
                "p",
                "lll-mission-meta",
                "行動中のカードの属性に応じた全体技。弱点を突くとゲージの蓄積が増えます。",
            ),
        );
        let catalog = elc("div", "lll-burst-catalog");
        for el_name in ["fire", "water", "wind", "earth", "light", "dark"] {
            let (name, summary) = burst_info(el_name);
            let row = elc("div", "lll-codex-row");
            let rhead = elc("div", "lll-codex-row-head");
            push(&rhead, &elt("strong", "", name));
            push(&rhead, &chip("", element_label(el_name)));
            push(&row, &rhead);
            push(&row, &elt("p", "lll-mission-meta", summary));
            push(&catalog, &row);
        }
        push(&panel, &catalog);
        push(&grid, &panel);
    }
    // 遺物カタログ
    {
        let panel = elc("div", "lll-panel lll-codex-span");
        let phead = elc("div", "lll-panel-head");
        push(&phead, &elt("h2", "lll-panel-title", "遺物図鑑"));
        push(
            &phead,
            &chip(
                "",
                &format!(
                    "解放済 {}/{}",
                    str_list(profile, "unlockedRelics").len(),
                    RELICS.len()
                ),
            ),
        );
        push(&panel, &phead);
        let catalog = elc("div", "lll-burst-catalog");
        let owned = str_list(profile, "unlockedRelics");
        let equipped = str_list(profile, "equippedRelics");
        for r in RELICS {
            let row = elc("div", "lll-codex-row");
            let rhead = elc("div", "lll-codex-row-head");
            push(&rhead, &elt("strong", "", r.name));
            push(
                &rhead,
                &chip(
                    "",
                    if equipped.iter().any(|x| x == r.id) {
                        "装備中"
                    } else if owned.iter().any(|x| x == r.id) {
                        "所持"
                    } else {
                        "未鍛造"
                    },
                ),
            );
            push(&row, &rhead);
            push(&row, &elt("p", "lll-mission-meta", r.summary));
            push(&catalog, &row);
        }
        push(&panel, &catalog);
        push(&grid, &panel);
    }
    let _ = team_cards;
    push(&section, &grid);
    section
}

/* ================= カード詳細オーバーレイ ================= */

fn render_detail_overlay(app: &SharedApp, profile: &Value) -> Option<Element> {
    let a = app.borrow();
    let detail_id = a.detail_card_id.clone()?;
    let detail_tab = a.detail_tab;
    let busy = a.busy;
    drop(a);
    let cards = cards_of(profile);
    let card = find_card(&cards, &detail_id)?.clone();
    let overlay = elc("div", "lll-overlay");
    overlay.set_attribute("role", "dialog").ok();
    overlay
        .set_attribute("aria-label", &format!("{}の詳細", gs(&card, "name")))
        .ok();
    {
        // 原本どおり、オーバーレイ自身（target === currentTarget）のクリックでのみ閉じる
        let app2 = app.clone();
        let overlay2 = overlay.clone();
        let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
            if e.target().as_ref() == Some(overlay2.as_ref()) {
                app2.borrow_mut().detail_card_id = None;
                rerender(&app2);
            }
        }) as Box<dyn FnMut(web_sys::Event)>);
        overlay
            .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    let detail = elc("div", "lll-detail");
    let card_wrap = elc("div", "");
    set_style(&card_wrap, "width: 100%; max-width: 260px");
    let view = card_view_from_card(&card, profile);
    push(&card_wrap, &render_card(&view, "lg", "", None));
    push(&detail, &card_wrap);

    let info = elc("div", "lll-detail-info");
    let phead = elc("div", "lll-panel-head");
    let currencies = elc("div", "lll-currencies");
    push(&currencies, &chip("", tier_label(gs(&card, "tier"))));
    push(&currencies, &chip("", element_label(gs(&card, "element"))));
    push(
        &currencies,
        &chip("", &format!("戦力 {}", card_power_score(&card))),
    );
    push(
        &currencies,
        &chip(
            "",
            &format!("限界突破 +{}/{}", gi(&card, "limitBreak"), MAX_LIMIT_BREAK),
        ),
    );
    push(&phead, &currencies);
    let seg = elc("div", "lll-seg");
    seg.set_attribute("role", "tablist").ok();
    seg.set_attribute("aria-label", "カード詳細タブ").ok();
    for (key, label) in [("grow", "成長・管理"), ("tune", "特性・技2調律")] {
        let b = btn(
            if detail_tab == key {
                "lll-seg-btn lll-seg-active"
            } else {
                "lll-seg-btn"
            },
            label,
        );
        b.set_attribute("role", "tab").ok();
        b.set_attribute("aria-selected", &(detail_tab == key).to_string())
            .ok();
        let app2 = app.clone();
        on_click(&b, move || {
            app2.borrow_mut().detail_tab = key;
            rerender(&app2);
        });
        push(&seg, &b);
    }
    push(&phead, &seg);
    push(&info, &phead);

    if detail_tab == "grow" {
        push(&info, &elt("p", "lll-flavor-lg", gs(&card, "flavor")));
        let list = elc("ul", "lll-detail-skills");
        let skills: Vec<Value> = card
            .get("skills")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for (i, skill) in skills.iter().enumerate() {
            let li = el("li");
            push(
                &li,
                &elt("strong", "", &format!("技{}：{}", i + 1, gs(skill, "name"))),
            );
            push(
                &li,
                &elt(
                    "span",
                    "",
                    &format!(
                        "威力{} ・ CD{} ・ AP{}",
                        gi(skill, "power"),
                        gi(skill, "cooldown"),
                        gi(skill, "ap")
                    ),
                ),
            );
            push(&li, &elt("p", "", gs(skill, "description")));
            push(&list, &li);
        }
        if let Some(trait_v) = card.get("trait") {
            let li = el("li");
            push(
                &li,
                &elt("strong", "", &format!("特性：{}", gs(trait_v, "name"))),
            );
            push(&li, &elt("p", "", gs(trait_v, "description")));
            push(&list, &li);
        }
        push(&info, &list);
        let actions = elc("div", "lll-actions lll-detail-actions");
        let level = gi(&card, "level");
        let lb = gi(&card, "limitBreak");
        {
            let app2 = app.clone();
            let cid = gs(&card, "id").to_string();
            let b = btn(
                "lll-btn lll-btn-primary",
                &if level >= MAX_LEVEL {
                    "Lv MAX".to_string()
                } else {
                    format!("強化（欠片 {}）", level_up_cost(level))
                },
            );
            if busy || level >= MAX_LEVEL || gi(profile, "shards") < level_up_cost(level) {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                grow_action(
                    &app2,
                    json!({ "cardId": cid }),
                    "levelup",
                    "強化できませんでした。",
                );
            });
            push(&actions, &b);
        }
        {
            let app2 = app.clone();
            let cid = gs(&card, "id").to_string();
            let b = btn(
                "lll-btn lll-btn-primary",
                &if lb >= MAX_LIMIT_BREAK {
                    "限界突破 MAX".to_string()
                } else {
                    format!("限界突破 +1（欠片 {}）", limit_break_cost(lb))
                },
            );
            if busy || lb >= MAX_LIMIT_BREAK || gi(profile, "shards") < limit_break_cost(lb) {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                grow_action(
                    &app2,
                    json!({ "action": "limitBreak", "cardId": cid }),
                    "levelup",
                    "限界突破できませんでした。",
                );
            });
            push(&actions, &b);
        }
        if let (Some(next), Some(cost)) =
            (next_tier(gs(&card, "tier")), awaken_cost(gs(&card, "tier")))
        {
            let app2 = app.clone();
            let cid = gs(&card, "id").to_string();
            let b = btn(
                "lll-btn lll-btn-primary",
                &format!("{}へ覚醒（欠片{} / L{}）", tier_label(next), cost.0, cost.1),
            );
            if busy || gi(profile, "shards") < cost.0 || gi(profile, "lumen") < cost.1 {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                grow_action(
                    &app2,
                    json!({ "action": "awaken", "cardId": cid }),
                    "awaken",
                    "覚醒できませんでした。",
                );
            });
            push(&actions, &b);
        }
        {
            let app2 = app.clone();
            let cid = gs(&card, "id").to_string();
            let locked = str_list(profile, "lockedCardIds").iter().any(|x| x == &cid);
            let b = btn(
                "lll-btn",
                if locked {
                    "ロック解除"
                } else {
                    "保護ロック"
                },
            );
            if busy {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                grow_action(
                    &app2,
                    json!({ "action": "lock", "cardId": cid }),
                    "tap",
                    "ロックを変更できませんでした。",
                );
            });
            push(&actions, &b);
        }
        {
            let app2 = app.clone();
            let cid = gs(&card, "id").to_string();
            let is_fav = gs(profile, "favoriteCardId") == cid;
            let b = btn(
                "lll-btn",
                if is_fav {
                    "主力表示中"
                } else {
                    "主力に設定"
                },
            );
            if busy || is_fav {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                grow_action(
                    &app2,
                    json!({ "action": "favorite", "cardId": cid }),
                    "claim",
                    "主力カードに設定できませんでした。",
                );
            });
            push(&actions, &b);
        }
        {
            let team_ids = app.borrow().team_ids();
            let cid = gs(&card, "id").to_string();
            if team_ids.iter().any(|x| x == &cid) {
                let app2 = app.clone();
                let b = btn("lll-btn lll-btn-danger", "チームから外す");
                on_click(&b, move || remove_from_team(&app2, &cid));
                push(&actions, &b);
            } else {
                let app2 = app.clone();
                let slot = team_ids.len();
                let b = btn("lll-btn", "チームに入れる");
                if team_ids.len() >= 3 {
                    b.set_disabled(true);
                }
                on_click(&b, move || assign_to_slot(&app2, &cid, slot));
                push(&actions, &b);
            }
        }
        {
            let app2 = app.clone();
            let b = btn("lll-btn", "閉じる");
            on_click(&b, move || {
                app2.borrow_mut().detail_card_id = None;
                rerender(&app2);
            });
            push(&actions, &b);
        }
        push(&info, &actions);
    } else {
        // 調律タブ
        let panel = elc("div", "lll-tune-panel");
        {
            let block = elc("div", "lll-tune-block");
            let bhead = elc("div", "lll-panel-head");
            push(&bhead, &elt("strong", "", "特性の調律"));
            push(
                &bhead,
                &chip(
                    "",
                    &format!("費用：欠片 {} / L {}", TUNE_TRAIT_COST.0, TUNE_TRAIT_COST.1),
                ),
            );
            push(&block, &bhead);
            let grid = elc("div", "lll-tune-grid");
            let current_kind = card
                .get("trait")
                .and_then(|t| t.get("kind"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let can_afford = gi(profile, "shards") >= TUNE_TRAIT_COST.0
                && gi(profile, "lumen") >= TUNE_TRAIT_COST.1;
            for kind in ALL_TRAIT_KINDS {
                let is_cur = current_kind == kind;
                let b = btn(
                    if is_cur {
                        "lll-tune-opt lll-tune-opt-cur"
                    } else {
                        "lll-tune-opt"
                    },
                    "",
                );
                if busy || is_cur || !can_afford {
                    b.set_disabled(true);
                }
                push(
                    &b,
                    &elt(
                        "strong",
                        "",
                        &format!(
                            "{}{}",
                            trait_default_name(kind),
                            if is_cur { "（現在）" } else { "" }
                        ),
                    ),
                );
                push(&b, &elt("span", "", trait_description(kind)));
                let app2 = app.clone();
                let cid = gs(&card, "id").to_string();
                on_click(&b, move || {
                    grow_action(
                        &app2,
                        json!({ "action": "tuneTrait", "cardId": cid, "traitKind": kind }),
                        "awaken",
                        "特性を調律できませんでした。",
                    );
                });
                push(&grid, &b);
            }
            push(&block, &grid);
            push(&panel, &block);
        }
        {
            let block = elc("div", "lll-tune-block");
            let bhead = elc("div", "lll-panel-head");
            push(&bhead, &elt("strong", "", "技2の種別調律"));
            push(
                &bhead,
                &chip(
                    "",
                    &format!(
                        "費用：欠片 {} / L {}",
                        TUNE_SKILL2_COST.0, TUNE_SKILL2_COST.1
                    ),
                ),
            );
            push(&block, &bhead);
            let grid = elc("div", "lll-tune-grid");
            let current_kind = card
                .get("skills")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.get(1))
                .and_then(|s| s.get("kind"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let can_afford = gi(profile, "shards") >= TUNE_SKILL2_COST.0
                && gi(profile, "lumen") >= TUNE_SKILL2_COST.1;
            for kind in TUNABLE_SKILL2_KINDS {
                let is_cur = current_kind == kind;
                let b = btn(
                    if is_cur {
                        "lll-tune-opt lll-tune-opt-cur"
                    } else {
                        "lll-tune-opt"
                    },
                    "",
                );
                if busy || is_cur || !can_afford {
                    b.set_disabled(true);
                }
                push(
                    &b,
                    &elt(
                        "strong",
                        "",
                        &format!(
                            "{}{}",
                            skill2_kind_label(kind),
                            if is_cur { "（現在）" } else { "" }
                        ),
                    ),
                );
                push(&b, &elt("span", "", skill_description(kind)));
                let app2 = app.clone();
                let cid = gs(&card, "id").to_string();
                on_click(&b, move || {
                    grow_action(
                        &app2,
                        json!({ "action": "tuneSkill2", "cardId": cid, "skillKind": kind }),
                        "awaken",
                        "技2を調律できませんでした。",
                    );
                });
                push(&grid, &b);
            }
            push(&block, &grid);
            push(&panel, &block);
        }
        let actions = elc("div", "lll-actions lll-detail-actions");
        {
            let app2 = app.clone();
            let b = btn("lll-btn", "閉じる");
            on_click(&b, move || {
                app2.borrow_mut().detail_card_id = None;
                rerender(&app2);
            });
            push(&actions, &b);
        }
        push(&panel, &actions);
        push(&info, &panel);
    }
    push(&detail, &info);
    push(&overlay, &detail);
    Some(overlay)
}

/* ================= モーダル群 ================= */

fn render_modals(app: &SharedApp, profile: &Value) -> Option<Element> {
    let a = app.borrow();
    let login_bonus = a.login_bonus.clone();
    let show_rates = a.show_rates;
    let show_deck = a.show_deck_modal;
    let busy = a.busy;
    drop(a);
    if let Some(bonus) = login_bonus {
        let overlay = elc("div", "lll-overlay");
        overlay.set_attribute("role", "dialog").ok();
        overlay.set_attribute("aria-label", "ログインボーナス").ok();
        {
            let app2 = app.clone();
            let overlay2 = overlay.clone();
            let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
                if e.target().as_ref() == Some(overlay2.as_ref()) {
                    app2.borrow_mut().login_bonus = None;
                    rerender(&app2);
                }
            }) as Box<dyn FnMut(web_sys::Event)>);
            overlay
                .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
        let card_el = elc("div", "lll-modal-card");
        push(
            &card_el,
            &elt(
                "h2",
                "lll-panel-title",
                &format!("ログインボーナス {}日目", gi(&bonus, "day")),
            ),
        );
        push(
            &card_el,
            &elt(
                "p",
                "lll-mission-meta",
                "本日のログイン報酬を獲得しました。",
            ),
        );
        let reward = bonus.get("reward").cloned().unwrap_or(Value::Null);
        let currencies = elc("div", "lll-currencies");
        push(
            &currencies,
            &chip(
                "lll-chip-shards",
                &format!("欠片 +{}", gi(&reward, "shards")),
            ),
        );
        push(
            &currencies,
            &chip(
                "lll-chip-lumen",
                &format!("ルーメン +{}", gi(&reward, "lumen")),
            ),
        );
        if gi(&reward, "tickets") > 0 {
            push(
                &currencies,
                &chip(
                    "lll-chip-ticket",
                    &format!("スカウト券 +{}", gi(&reward, "tickets")),
                ),
            );
        }
        push(&card_el, &currencies);
        let actions = elc("div", "lll-actions");
        let app2 = app.clone();
        let b = btn("lll-btn lll-btn-primary", "閉じる");
        on_click(&b, move || {
            app2.borrow_mut().login_bonus = None;
            rerender(&app2);
        });
        push(&actions, &b);
        push(&card_el, &actions);
        push(&overlay, &card_el);
        return Some(overlay);
    }
    if show_rates {
        let overlay = elc("div", "lll-overlay");
        overlay.set_attribute("role", "dialog").ok();
        overlay
            .set_attribute("aria-label", "提供割合・鑑定仕様")
            .ok();
        {
            let app2 = app.clone();
            let overlay2 = overlay.clone();
            let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
                if e.target().as_ref() == Some(overlay2.as_ref()) {
                    app2.borrow_mut().show_rates = false;
                    rerender(&app2);
                }
            }) as Box<dyn FnMut(web_sys::Event)>);
            overlay
                .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
        let card_el = elc("div", "lll-modal-card");
        push(
            &card_el,
            &elt("h2", "lll-panel-title", "提供割合・鑑定仕様"),
        );
        let table = elc("table", "lll-rates-table");
        table.set_inner_html(
            "<thead><tr><th>方式</th><th>レジェンド</th><th>エリート</th><th>ノーマル</th></tr></thead>\
             <tbody>\
             <tr><td>画像スカウト（色彩・複雑度依存）</td><td>〜18%</td><td>〜38%</td><td>残り</td></tr>\
             <tr><td>チケット召喚（エリート以上確定）</td><td>20%</td><td>80%</td><td>0%</td></tr>\
             </tbody>",
        );
        push(&card_el, &table);
        push(
            &card_el,
            &elt(
                "p",
                "lll-mission-meta",
                "同じ画像を再スカウトすると強化の欠片を獲得し、既存の同名カードが自動で限界突破 +1（最大+5）します。",
            ),
        );
        let actions = elc("div", "lll-actions");
        let app2 = app.clone();
        let b = btn("lll-btn lll-btn-primary", "閉じる");
        on_click(&b, move || {
            app2.borrow_mut().show_rates = false;
            rerender(&app2);
        });
        push(&actions, &b);
        push(&card_el, &actions);
        push(&overlay, &card_el);
        return Some(overlay);
    }
    if show_deck {
        let overlay = elc("div", "lll-overlay");
        overlay.set_attribute("role", "dialog").ok();
        overlay
            .set_attribute("aria-label", "カスタム戦術デッキ編成")
            .ok();
        let builder = elc("div", "lll-deck-builder");
        let counts = app.borrow().deck_counts.clone();
        let total: i64 = counts.values().sum();
        let phead = elc("div", "lll-panel-head");
        push(
            &phead,
            &elt(
                "h2",
                "lll-panel-title",
                &format!("カスタム戦術デッキ編成（{total}/30枚）"),
            ),
        );
        {
            let app2 = app.clone();
            let b = btn("lll-btn", "クリア");
            on_click(&b, move || {
                app2.borrow_mut().deck_counts.clear();
                rerender(&app2);
            });
            push(&phead, &b);
        }
        push(&builder, &phead);
        push(
            &builder,
            &elt(
                "p",
                "lll-mission-meta",
                "36種の戦術カードから同名3枚まで、合計ちょうど30枚で組みます。",
            ),
        );
        let list = elc("div", "lll-deck-card-list");
        for card_def in TACTIC_CARDS {
            let count = counts.get(card_def.id).copied().unwrap_or(0);
            let item = elc("div", "lll-deck-card-item");
            let ihead = elc("div", "lll-panel-head");
            push(
                &ihead,
                &elt(
                    "strong",
                    "",
                    &format!("[{}] {}", card_def.id, card_def.name),
                ),
            );
            push(&ihead, &elt("span", "", &format!("TP{}", card_def.cost)));
            push(&item, &ihead);
            push(&item, &elt("span", "lll-mission-meta", card_def.text));
            let iactions = elc("div", "lll-actions");
            set_style(&iactions, "justify-content: space-between; margin-top: 4px");
            push(&iactions, &elt("span", "", &format!("枚数: {count}/3")));
            let bar = elc("div", "lll-soundbar");
            for (delta, label, on) in [(-1i64, "－", false), (1i64, "＋", true)] {
                let b = btn(
                    if on {
                        "lll-snd-btn lll-snd-on"
                    } else {
                        "lll-snd-btn"
                    },
                    label,
                );
                if (delta < 0 && count <= 0) || (delta > 0 && (count >= 3 || total >= 30)) {
                    b.set_disabled(true);
                }
                let app2 = app.clone();
                let cid = card_def.id;
                on_click(&b, move || {
                    let mut a = app2.borrow_mut();
                    let cur = a.deck_counts.get(cid).copied().unwrap_or(0);
                    let next = (cur + delta).clamp(0, 3);
                    a.deck_counts.insert(cid.to_string(), next);
                    drop(a);
                    rerender(&app2);
                });
                push(&bar, &b);
            }
            push(&iactions, &bar);
            push(&item, &iactions);
            push(&list, &item);
        }
        push(&builder, &list);
        let actions = elc("div", "lll-actions");
        {
            let app2 = app.clone();
            let b = btn("lll-btn lll-btn-primary", "30枚で保存して使用");
            if busy || total != 30 {
                b.set_disabled(true);
            }
            on_click(&b, move || {
                let counts_snapshot = app2.borrow().deck_counts.clone();
                let counts_json: serde_json::Map<String, Value> = counts_snapshot
                    .iter()
                    .map(|(k, v)| (k.clone(), json!(v)))
                    .collect();
                let app3 = app2.clone();
                grow_action(
                    &app2,
                    json!({ "action": "customDeck", "counts": counts_json }),
                    "claim",
                    "カスタムデッキを保存できませんでした。",
                );
                // 原本は保存成功時にモーダルを閉じて custom を選択する。
                // grow_action は非同期のため、閉じるのは次回保存ボタン押下時に委ねず即時閉じる
                let mut a = app3.borrow_mut();
                a.selected_deck = "custom".to_string();
                a.show_deck_modal = false;
                drop(a);
                rerender(&app3);
            });
            push(&actions, &b);
        }
        {
            let app2 = app.clone();
            let b = btn("lll-btn", "閉じる");
            on_click(&b, move || {
                app2.borrow_mut().show_deck_modal = false;
                rerender(&app2);
            });
            push(&actions, &b);
        }
        push(&builder, &actions);
        push(&overlay, &builder);
        return Some(overlay);
    }
    let _ = profile;
    None
}

/* ================= フッター / モバイルナビ ================= */

fn render_footer(app: &SharedApp, profile: &Value) -> Element {
    let footer = elc("footer", "lll-footer");
    footer.set_attribute("aria-label", "LLL フッター").ok();
    let inner = elc("div", "lll-footer-inner");
    let brand = elc("div", "lll-footer-brand");
    push(&brand, &elt("span", "lll-footer-logo", "LLL"));
    let team_power = app.borrow().team_power();
    let owned = str_list(profile, "unlockedRelics").len();
    push(
        &brand,
        &elt(
            "p",
            "lll-footer-meta",
            &format!(
                "調律者 {} ・ 総戦力 {} ・ 遺物 {}/{}",
                profile
                    .get("playerName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("調律者"),
                team_power,
                owned,
                RELICS.len()
            ),
        ),
    );
    let stats = elc("div", "lll-footer-stats");
    for text in [
        format!("戦績 {}勝 {}敗", gi(profile, "wins"), gi(profile, "losses")),
        format!(
            "Rate {}",
            if profile.get("pvpRating").is_some() {
                gi(profile, "pvpRating")
            } else {
                1000
            }
        ),
        format!("深淵 {}F", gi(profile, "abyssBestFloor")),
        format!("所持 {}/60", cards_of(profile).len()),
    ] {
        push(&stats, &elt("span", "", &text));
    }
    push(&brand, &stats);
    push(&inner, &brand);

    let groups = elc("div", "lll-footer-groups");
    {
        let group = elc("nav", "lll-footer-group");
        group.set_attribute("aria-label", "規則・編成").ok();
        push(&group, &elt("p", "lll-footer-group-title", "規則・編成"));
        for (idx, label) in [
            "戦闘規則・属性反応図鑑",
            "カスタム戦術デッキ（30枚）",
            "提供割合・鑑定仕様",
        ]
        .into_iter()
        .enumerate()
        {
            let app2 = app.clone();
            let b = btn("lll-footer-link", label);
            on_click(&b, move || match idx {
                0 => switch_tab(&app2, "codex"),
                1 => open_deck_modal(&app2),
                _ => {
                    app2.borrow_mut().show_rates = true;
                    rerender(&app2);
                }
            });
            push(&group, &b);
        }
        push(&groups, &group);
    }
    {
        let group = elc("nav", "lll-footer-group");
        group.set_attribute("aria-label", "表示・サウンド").ok();
        push(
            &group,
            &elt("p", "lll-footer-group-title", "表示・サウンド"),
        );
        let settings = snd::load_sound_settings();
        for (idx, label) in [
            "3D表示：OFF".to_string(),
            format!("BGM：{}", if settings.bgm { "ON" } else { "OFF" }),
            format!("効果音：{}", if settings.se { "ON" } else { "OFF" }),
        ]
        .into_iter()
        .enumerate()
        {
            let app2 = app.clone();
            let b = btn("lll-footer-link", &label);
            on_click(&b, move || {
                snd::unlock_audio();
                let cur = snd::load_sound_settings();
                match idx {
                    1 => snd::save_sound_settings(snd::SoundSettings {
                        bgm: !cur.bgm,
                        se: cur.se,
                    }),
                    2 => snd::save_sound_settings(snd::SoundSettings {
                        bgm: cur.bgm,
                        se: !cur.se,
                    }),
                    _ => {}
                }
                rerender(&app2);
            });
            push(&group, &b);
        }
        push(&groups, &group);
    }
    {
        let group = elc("nav", "lll-footer-group");
        group.set_attribute("aria-label", "AGOBOT").ok();
        push(&group, &elt("p", "lll-footer-group-title", "AGOBOT"));
        let link = elc("a", "lll-footer-link");
        link.set_attribute("href", "/games").ok();
        link.set_text_content(Some("ゲーム一覧へ戻る"));
        push(&group, &link);
        push(&groups, &group);
    }
    push(&inner, &groups);
    push(&footer, &inner);
    let bottom = elc("div", "lll-footer-bottom");
    push(&bottom, &elt("span", "", "LLL — Loci / Lumen / Legacy"));
    let streak = if profile.get("loginStreak").is_some() {
        gi(profile, "loginStreak")
    } else {
        1
    };
    push(
        &bottom,
        &elt("span", "", &format!("連続ログイン {streak}日目")),
    );
    push(&footer, &bottom);
    footer
}

fn render_mobile_nav(app: &SharedApp, profile: &Value) -> Element {
    let nav = elc("nav", "lll-mobile-nav");
    nav.set_attribute("aria-label", "モバイルメニュー").ok();
    let tab = app.borrow().tab;
    for (key, label, badge) in nav_items(app, profile) {
        let b = btn(
            if tab == key {
                "lll-mobile-btn lll-mobile-active"
            } else {
                "lll-mobile-btn"
            },
            "",
        );
        if tab == key {
            b.set_attribute("aria-current", "page").ok();
        }
        push(&b, &elt("span", "", &label));
        if let Some(badge) = badge {
            push(&b, &elt("span", "lll-mobile-badge", &badge));
        }
        let app2 = app.clone();
        on_click(&b, move || switch_tab(&app2, key));
        push(&nav, &b);
    }
    nav
}

/* ================= マウント ================= */

pub fn mount(root: &Element) {
    snd::init();
    // サウンド・速度・3D 設定の初期化（原本の初期化 effect）
    let sound_settings = snd::load_sound_settings();
    let _ = sound_settings;
    let speed = match storage_get(SPEED_KEY).as_deref() {
        Some("2x") => "2x".to_string(),
        Some("instant") => "instant".to_string(),
        _ => "1x".to_string(),
    };
    let use_3d = storage_get(VIEW3D_KEY).as_deref() != Some("0");

    // スカウト用 file input（原本の hidden input。change で鑑定開始）
    let file_input = document()
        .create_element("input")
        .ok()
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok());
    if let Some(input) = &file_input {
        input.set_type("file");
        input.set_accept("image/*");
        input.set_hidden(true);
    }

    let app: SharedApp = Rc::new(RefCell::new(App {
        root: root.clone(),
        token: None,
        profile: None,
        tab: "hub",
        error: String::new(),
        busy: false,
        editing_name: false,
        battle: None,
        arena_mode: "ladder",
        selected_tier: 0,
        abyss_floor: 1,
        selected_deck: "chain".to_string(),
        pvp_rivals: Vec::new(),
        selected_rival: None,
        pending: None,
        auto_mode: false,
        speed,
        use_3d,
        battle_start: None,
        guide_battle: false,
        pending_team: None,
        picked_card_id: None,
        detail_card_id: None,
        detail_tab: "grow",
        dismantle_mode: false,
        dismantle_ids: Vec::new(),
        filter_element: "all".to_string(),
        filter_tier: "all".to_string(),
        sort_by: "power".to_string(),
        show_relics: false,
        appraising: false,
        appraise_result: None,
        file_input: file_input.clone(),
        login_bonus: None,
        show_rates: false,
        show_deck_modal: false,
        deck_counts: BTreeMap::new(),
        codex_section: "rules",
        mission_kind: "daily",
    }));

    if let Some(input) = &file_input {
        let app2 = app.clone();
        let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
            let target = e
                .target()
                .and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
            if let Some(input) = target {
                let file = input.files().and_then(|f| f.get(0));
                input.set_value("");
                if let Some(file) = file {
                    appraise_file(&app2, file);
                }
            }
        }) as Box<dyn FnMut(web_sys::Event)>);
        input
            .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }

    // pointerdown で AudioContext を解錠（原本の unlock リスナー）
    {
        let closure = Closure::wrap(Box::new(|| {
            snd::unlock_audio();
        }) as Box<dyn FnMut()>);
        document()
            .add_event_listener_with_callback("pointerdown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }

    // AUTO バトルの駆動（原本の effect + 240ms タイマー相当を 300ms ティックで近似）
    {
        let app2 = app.clone();
        let closure = Closure::wrap(Box::new(move || {
            let should = {
                let a = app2.borrow();
                if !a.auto_mode || a.busy {
                    false
                } else if let Some(battle) = &a.battle {
                    gs(battle, "phase") == "battle"
                        && current_actor(battle)
                            .map(|ac| gs(&ac, "side") == "player")
                            .unwrap_or(false)
                } else {
                    false
                }
            };
            if should {
                send_auto(&app2);
            }
        }) as Box<dyn FnMut()>);
        let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            300,
        );
        closure.forget();
    }

    render(&app);
    bootstrap(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card_json(level: i64, lb: i64, tier: &str) -> Value {
        json!({
            "id": "c1", "name": "テスト", "flavor": "", "element": "fire", "tier": tier,
            "level": level, "limitBreak": lb, "awakened": false,
            "stats": { "hp": 100, "atk": 50, "def": 30, "spd": 20 },
            "skills": [], "trait": { "name": "t", "kind": "focus", "description": "" }
        })
    }

    #[test]
    fn js_round_matches_js() {
        assert_eq!(js_round(2.5), 3);
        assert_eq!(js_round(2.4), 2);
        assert_eq!(js_round(0.5), 1);
    }

    #[test]
    fn effective_stats_scales() {
        let c = card_json(1, 0, "normal");
        assert_eq!(effective_stats(&c), (100, 50, 30, 20));
        let c5 = card_json(5, 0, "normal");
        // level_scale 1.32, evolution 1.1: hp = round(round(100*1.32)*1.1) = round(132*1.1)=145
        assert_eq!(effective_stats(&c5).0, 145);
        let clb = card_json(1, 2, "normal");
        // lb_scale 1.1: hp = round(100*1.1) = 110
        assert_eq!(effective_stats(&clb).0, 110);
    }

    #[test]
    fn power_score_tier_bonus() {
        let normal = card_power_score(&card_json(1, 0, "normal"));
        let legend = card_power_score(&card_json(1, 0, "legend"));
        assert_eq!(
            normal,
            js_round(100.0 * 0.8 + 50.0 * 1.4 + 30.0 * 1.1 + 20.0 * 1.1)
        );
        assert!(legend > normal);
    }

    #[test]
    fn resonance_rules() {
        let (name, _, _) = evaluate_resonance(&["fire", "fire", "fire"]);
        assert_eq!(name, "火・単色極致");
        let (name, _, _) = evaluate_resonance(&["light", "dark", "fire"]);
        assert_eq!(name, "光闇交錯");
        let (name, _, _) = evaluate_resonance(&["water", "water", "fire"]);
        assert_eq!(name, "水・双星共鳴");
        let (name, _, _) = evaluate_resonance(&["fire", "water", "wind"]);
        assert_eq!(name, "四元循環");
        let (name, _, _) = evaluate_resonance(&["light", "fire", "water"]);
        assert_eq!(name, "三界調和");
    }

    #[test]
    fn field_sequences() {
        assert_eq!(field_for_ladder_tier(0).name, "調律の石盤");
        assert_eq!(field_for_ladder_tier(5).name, "紅蓮の炉心");
        assert_eq!(field_for_abyss_floor(5).name, "深淵の瘴気");
        assert_eq!(field_for_abyss_floor(1).name, "紅蓮の炉心");
        assert_eq!(field_for_pvp_rival("ghost_ren").name, "蒼穹の風廊");
    }

    #[test]
    fn costs() {
        assert_eq!(level_up_cost(3), 24);
        assert_eq!(limit_break_cost(0), 12);
        assert_eq!(awaken_cost("normal"), Some((40, 120)));
        assert_eq!(awaken_cost("legend"), None);
    }

    #[test]
    fn tactic_tables() {
        assert_eq!(TACTIC_CARDS.len(), 36);
        assert_eq!(tactic_card("A1").unwrap().name, "追い風の小太刀");
        assert!(tactic_card("C3").unwrap().reserve);
        assert_eq!(TACTIC_DECKS.len(), 3);
    }

    #[test]
    fn achievement_checks() {
        let profile = json!({ "cards": [], "wins": 5, "abyssBestFloor": 0, "unlockedRelics": [] });
        assert!(achievement_done(&profile, "ach_wins_5"));
        assert!(!achievement_done(&profile, "ach_cards_5"));
    }
}
