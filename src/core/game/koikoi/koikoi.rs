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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:23:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:25:0)

const MONTH_NAMES: &[(i64, &str)] = &[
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

const KIND_VALUES: &[(&str, i64)] = &[("hikari", 20), ("tane", 10), ("tanzaku", 5), ("kasu", 1)];

const TOTAL_ROUNDS: i64 = 3;

fn card_label(card_id: i64) -> String {
    let mut c = CARDS[(card_id) as usize];
    format!("{}月・{}", c["month"], c["name"])
}

// UNIMPLEMENTED: function evaluate: parameter `cards` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:55:0)

// UNIMPLEMENTED: class KoikoiMatch: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:114:0)

// UNIMPLEMENTED: function _capture_gain: parameter `player` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:307:0)

// UNIMPLEMENTED: function cpu_choose_play: parameter `player` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:315:0)

// UNIMPLEMENTED: function cpu_choose_capture: parameter `player` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:334:0)

// UNIMPLEMENTED: function cpu_decide: parameter `player` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/koikoi/koikoi.py:338:0)

fn main() {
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
    let mut CARDS = unimplemented!();
}
