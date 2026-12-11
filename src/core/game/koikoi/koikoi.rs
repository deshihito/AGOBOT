//! 花札こいこい（2人・3局戦）の純粋ロジック。
//!
//! 札は月（1〜12）×4枚の48枚。種別は 光／種／短冊／カス で、役判定に使う
//! 固有タグ（鶴・幕・月・雨・鳳凰・猪・蝶・鹿・盃など）を持つ。
//!
//! 役（主要役のみ）:
//! - 五光10 / 四光8（雨入りは7）/ 三光5（雨は含まない3枚）
//! - 猪鹿蝶5（種が1枚増えるごとに+1）
//! - 赤短5・青短5（短冊が1枚増えるごとに+1）
//! - 短冊5枚5（+1/枚）/ 種5枚5（+1/枚）/ カス10枚5（+1/枚）
//! - 月見5（月＋盃）/ 花見5（幕＋盃）
//! 複数の役は合算する。
//!
//! 進行: 手札から1枚出す（同じ月の札が場にあれば取り、2枚あれば選ぶ、
//! 3枚あれば全部取る）→ 山から1枚めくって同じ処理 → 役が増えていたら
//! 「こいこい（続行）」か「勝負（確定）」を選ぶ。勝負で局終了。
//! 得点の倍加: 相手がこいこいしていたら×2、勝者の役点が7点以上でも×2
//! （両方なら×4）。手札が尽きたら、役のある側（両方あれば高得点側）が
//! その点数で局を取り、両方なければ流局。3局の合計点で勝敗を決める。
//! 場に同じ月が3枚配られた場合は配り直す。

use std::collections::HashMap;

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const MONTH_NAMES: &[(i64, &str)] = &[
    (1, "松"),
    (2, "梅"),
    (3, "桜"),
    (4, "藤"),
    (5, "菖蒲"),
    (6, "牡丹"),
    (7, "萩"),
    (8, "芒"),
    (9, "菊"),
    (10, "紅葉"),
    (11, "雨"),
    (12, "桐"),
];

pub const KIND_VALUES: &[(&str, i64)] =
    &[("hikari", 20), ("tane", 10), ("tanzaku", 5), ("kasu", 1)];

pub const TOTAL_ROUNDS: i64 = 3;

pub fn card_label(card_id: i64) -> String {
    let mut c = CARDS[card_id as usize];
    format!("{}月・{}", c["month"], c["name"])
}

// UNIMPLEMENTED: function `evaluate` has unannotated parameter(s): cards (core/game/koikoi/koikoi.py:55:0)

// UNIMPLEMENTED: class KoikoiMatch: field `players` has no usable type annotation (from the __init__ parameter) (core/game/koikoi/koikoi.py:114:0)

// UNIMPLEMENTED: function `_capture_gain` has unannotated parameter(s): player, take_id (core/game/koikoi/koikoi.py:307:0)

// UNIMPLEMENTED: function `cpu_choose_play` has unannotated parameter(s): player (core/game/koikoi/koikoi.py:315:0)

// UNIMPLEMENTED: function `cpu_choose_capture` has unannotated parameter(s): player, candidates (core/game/koikoi/koikoi.py:334:0)

// UNIMPLEMENTED: function `cpu_decide` has unannotated parameter(s): player (core/game/koikoi/koikoi.py:338:0)

pub fn main() {
    let mut _CARD_TABLE = vec![
        (1, "hikari", "松に鶴", "crane"),
        (1, "tanzaku", "松の赤短", "redtan"),
        (1, "kasu", "松のカス", ()),
        (1, "kasu", "松のカス", ()),
        (2, "tane", "梅に鶯", "bird"),
        (2, "tanzaku", "梅の赤短", "redtan"),
        (2, "kasu", "梅のカス", ()),
        (2, "kasu", "梅のカス", ()),
        (3, "hikari", "桜に幕", "curtain"),
        (3, "tanzaku", "桜の赤短", "redtan"),
        (3, "kasu", "桜のカス", ()),
        (3, "kasu", "桜のカス", ()),
        (4, "tane", "藤に郭公", ()),
        (4, "tanzaku", "藤の短冊", ()),
        (4, "kasu", "藤のカス", ()),
        (4, "kasu", "藤のカス", ()),
        (5, "tane", "菖蒲に八橋", ()),
        (5, "tanzaku", "菖蒲の短冊", ()),
        (5, "kasu", "菖蒲のカス", ()),
        (5, "kasu", "菖蒲のカス", ()),
        (6, "tane", "牡丹に蝶", "butterfly"),
        (6, "tanzaku", "牡丹の青短", "bluetan"),
        (6, "kasu", "牡丹のカス", ()),
        (6, "kasu", "牡丹のカス", ()),
        (7, "tane", "萩に猪", "boar"),
        (7, "tanzaku", "萩の短冊", ()),
        (7, "kasu", "萩のカス", ()),
        (7, "kasu", "萩のカス", ()),
        (8, "hikari", "芒に月", "moon"),
        (8, "tane", "芒に雁", ()),
        (8, "kasu", "芒のカス", ()),
        (8, "kasu", "芒のカス", ()),
        (9, "tane", "菊に盃", "sake"),
        (9, "tanzaku", "菊の青短", "bluetan"),
        (9, "kasu", "菊のカス", ()),
        (9, "kasu", "菊のカス", ()),
        (10, "tane", "紅葉に鹿", "deer"),
        (10, "tanzaku", "紅葉の青短", "bluetan"),
        (10, "kasu", "紅葉のカス", ()),
        (10, "kasu", "紅葉のカス", ()),
        (11, "hikari", "雨（小野道風）", "rain"),
        (11, "tane", "柳に燕", ()),
        (11, "tanzaku", "柳の短冊", ()),
        (11, "kasu", "柳のカス", ()),
        (12, "hikari", "桐に鳳凰", "phoenix"),
        (12, "kasu", "桐のカス", ()),
        (12, "kasu", "桐のカス", ()),
        (12, "kasu", "桐のカス", ()),
    ];
    let mut CARDS = _CARD_TABLE
        .iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|__comp_item| {
            let (i, (m, k, n, t)) = __comp_item.clone();
            Some((
                i,
                serde_json::json!({ "month": m, "kind": k, "name": n, "tag": t }),
            ))
        })
        .collect::<std::collections::HashMap<_, _>>();
}
