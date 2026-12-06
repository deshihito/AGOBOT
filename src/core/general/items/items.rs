//! アイテム基盤（定義・インベントリ・ショップ・宝箱）の単一の置き場。
//!
//! パンBot 資産移植 Phase 2。原典の「アイテム辞書＋所持 {count, expires}＋
//! 期限切れの自動削除＋宝箱のドロップテーブル分離」という構造を採るが、
//! 中身（名前・説明・価格）は AGO 用に新規作成し、効果が未実装のアイテムは
//! 作らない（原典で説明が「実装中」のままだった11種の轍を踏まない）。
//!
//! 設計の要点:
//! - 所持はユーザー単位・全ギルド共通。保存は core/general/market/market.py と同じ流儀:
//!   専用 JSON（既定 data/items.json、環境変数 ITEMS_DATA_PATH で変更可）に、
//!   メモリ主体＋バッチフラッシュ＋原子差し替え。市場とはファイルを分ける。
//! - AGO コインの増減そのものはここでは行わない（cogs/wallet.py の安全な
//!   残高更新経路に委ねる）。ここで扱うのは所持・効果・抽選までで、購入／売却／
//!   宝箱コインの実移動は呼び出し側（cogs/items.py）が wallet 経由で行う。
//! - 効果は2層に分ける:
//!   1. 能動効果（使うと発動）: EFFECT_HANDLERS に「効果ID → ハンドラ」を登録
//!      する方式。ハンドラは (store, user_id, item_def, now) を受け取り、
//!      発動結果の文言を返す。Phase 3 の合成・既存ゲームはこちらに登録する。
//!   2. 受動効果（発動中かどうかを他システムが引く）: has_effect(user_id, 効果ID)。
//!      市場手数料の割引（FEE_DISCOUNT_EFFECT）が最初の接続例で、cogs/market.py
//!      が売買時に引いて手数料率を決める。

use std::collections::HashMap;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:24:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:26:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:28:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:30:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:31:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:32:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:33:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:35:0)

// UNIMPLEMENTED: import core.store_flush (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:37:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:38:0)

const COIN_NAME: &str = "AGO";

const FEE_DISCOUNT_EFFECT: &str = "fee_discount";

const FEE_DISCOUNT_MULTIPLIER: f64 = 0.5;

const MINING_BOOST_EFFECT: &str = "mining_boost";

const CRAFT_CATALYST_EFFECT: &str = "craft_catalyst";

const CRAFT_CATALYST_MULTIPLIER: f64 = 1.5;

const STEAL_GUARD_EFFECT: &str = "steal_guard";

const CONFISCATION_GUARD_EFFECT: &str = "confiscation_guard";

const WORKSHOP_HASTE_EFFECT: &str = "workshop_haste";

const WORKSHOP_HASTE_MULTIPLIER: f64 = 2.0;

const TRADE_VIP_EFFECT: &str = "trade_vip";

const TRADE_VIP_CAP_RATIO: f64 = 0.02;

const THIEF_EFFECT: &str = "master_thief";

const THIEF_RATE_BONUS: f64 = 0.3;

const THIEF_AMOUNT_MULTIPLIER: f64 = 2.0;

const SIX_SUPPRESS_EFFECT: &str = "six_suppress";

const SIX_SUPPRESS_MULTIPLIER: f64 = 0.5;

const MINING_NO_FAIL_EFFECT: &str = "mining_no_fail";

const DIRECT_DIG_EFFECT: &str = "direct_dig";

const DEVIL_REWARD_ITEM: &str = "devil_reward";

const PRISON_MINER_ITEM: &str = "prison_miner";

const DEVIL_REWARD_RATE: f64 = 0.25;

const DEVIL_REWARD_MULTIPLIER: i64 = 2;

const MUD_HAT_ITEM: &str = "mud_hat";

const DAI_MUD_HAT_ITEM: &str = "dai_mud_hat";

const BATON_ITEM: &str = "baton";

const DAI_BATON_ITEM: &str = "dai_baton";

const MASTER_THIEF_ITEM: &str = "master_thief";

const MUD_HAT_BONUS_MIN_RATE: f64 = 0.1;

const MUD_HAT_BONUS_MAX_RATE: f64 = 1.0;

const DAI_MUD_HAT_BONUS_MIN_RATE: f64 = 0.3;

const DAI_MUD_HAT_BONUS_MAX_RATE: f64 = 1.5;

const DAI_MUD_HAT_RATE_BONUS: f64 = 0.2;

const BATON_REPEL_RATE: f64 = 0.5;

const BOX_PRICE: i64 = 1000;

const FLUSH_EVERY_EVENTS: i64 = 20;

const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

fn box_expected_value() -> f64 {
    "宝箱1個の期待値（AGO 換算）。コインは額面、アイテムは売却価格→購入価格の順で評価。";
    let mut total = 0.0;
    for row in BOX_DROPS {
        if row["kind"] == "coins" {
            total += row["chance"] * row["min"] + row["max"] / 2;
        } else {
            let mut item = ITEM_DEFS[(row["item"]) as usize];
            let mut value = if item["sell_price"] != () {
                item["sell_price"]
            } else {
                item["price"]
            };
            total += row["chance"] * row["min"] + row["max"] / 2 * value;
        }
    }
    total
}

fn item_def(item_id: String) -> Option<HashMap<String, Any>> {
    Some(ITEM_DEFS.get(item_id))
}

fn resolve_item_id(text: String) -> Option<String> {
    "アイテムIDまたは名前からIDを引く（モーダル入力用）。";
    text = text || "".strip();
    if ITEM_DEFS.contains(&text) {
        return Some(text);
    }
    for (item_id, definition) in ITEM_DEFS.items() {
        if definition["name"] == text {
            return Some(item_id);
        }
    }
    None
}

// UNIMPLEMENTED: class ItemError: inheritance from Exception is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:543:0)

fn default_path() -> Path {
    std::path::PathBuf::from(os.environ.get("ITEMS_DATA_PATH") || _DEFAULT_PATH)
}

fn _empty_state() -> HashMap<String, Any> {
    HashMap::from([("users", HashMap::new()), ("effects", HashMap::new())])
}

fn _clean_state(raw: Any) -> HashMap<String, Any> {
    let mut state = _empty_state();
    if !isinstance(raw, dict) {
        return state;
    }
    let mut users = raw.get("users");
    if isinstance(users, dict) {
        for (uid, entries) in users.items() {
            if !isinstance(entries, dict) {
                continue;
            }
            let mut cleaned = HashMap::new();
            for (item_id, entry) in entries.items() {
                if !ITEM_DEFS.contains(&item_id) || !isinstance(entry, dict) {
                    continue;
                }
                let mut count = entry.get("count");
                if !isinstance(count, (int, float)) || (count as i64) <= 0 {
                    continue;
                }
                let mut expires = entry.get("expires");
                cleaned[item_id] = HashMap::from([
                    ("count", (count as i64)),
                    (
                        "expires",
                        if isinstance(expires, str) {
                            expires
                        } else {
                            ()
                        },
                    ),
                ]);
            }
            if __truthy(&cleaned) {
                state["users"][(uid.to_string()) as usize] = cleaned;
            }
        }
    }
    let mut effects = raw.get("effects");
    if isinstance(effects, dict) {
        for (uid, user_effects) in effects.items() {
            if !isinstance(user_effects, dict) {
                continue;
            }
            cleaned = unimplemented!();
            if __truthy(&cleaned) {
                state["effects"][(uid.to_string()) as usize] = cleaned;
            }
        }
    }
    state
}

fn __data_EFFECT_HANDLERS() -> &'static HashMap<String, EffectHandler> {
    static DATA: std::sync::OnceLock<HashMap<String, EffectHandler>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

// UNIMPLEMENTED: function register_effect: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:610:0)

// UNIMPLEMENTED: decorator @register_effect(FEE_DISCOUNT_EFFECT) (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:619:0)
// UNIMPLEMENTED: function _fee_discount_handler: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:619:0)

fn _timed_effect_handler(verb: String) -> EffectHandler {
    "期間発動型の受動効果に共通の発動文言ハンドラを作る。";
    // UNIMPLEMENTED: function handler: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:627:4)
    handler
}

// UNIMPLEMENTED: class ItemStore: inheritance from DirtyFlushMixin is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:657:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut JST = timezone(timedelta());
    let mut ITEM_DEFS: HashMap<String, HashMap<String, Any>> = HashMap::from([("scrap", HashMap::from([("name", "スクラップ"), ("desc", "最下位の素材。合成の材料。"), ("price", 50), ("duration_hours", ()), ("kind", "material"), ("purchasable", true), ("effect", ()), ("box_drop", true)])), ("metal_piece", HashMap::from([("name", "金属片"), ("desc", "合成の材料になる金属素材。"), ("price", 400), ("duration_hours", ()), ("kind", "material"), ("purchasable", true), ("effect", ()), ("box_drop", true)])), ("circuit_piece", HashMap::from([("name", "回路片"), ("desc", "合成の材料になる電子部品。"), ("price", 1200), ("duration_hours", ()), ("kind", "material"), ("purchasable", true), ("effect", ()), ("box_drop", true)])), ("reinforced_alloy", HashMap::from([("name", "強化合金"), ("desc", "上位素材。合成でのみ作れる。"), ("price", 5000), ("duration_hours", ()), ("kind", "material"), ("purchasable", false), ("effect", ()), ("box_drop", true)])), ("mystery_crystal", HashMap::from([("name", "謎の結晶"), ("desc", "レア素材。宝箱や合成で手に入る。"), ("price", 20000), ("duration_hours", ()), ("kind", "material"), ("purchasable", false), ("effect", ()), ("box_drop", true)])), ("alloy_plate", HashMap::from([("name", "合金プレート"), ("desc", "中間素材。合成で作る。"), ("price", 2500), ("duration_hours", ()), ("kind", "material"), ("purchasable", false), ("effect", ()), ("box_drop", false)])), ("circuit_board", HashMap::from([("name", "電子基板"), ("desc", "中間素材。合成で作る。"), ("price", 3500), ("duration_hours", ()), ("kind", "material"), ("purchasable", false), ("effect", ()), ("box_drop", false)])), ("precision_parts", HashMap::from([("name", "精密部品"), ("desc", "上位素材。合成で作る。"), ("price", 6000), ("duration_hours", ()), ("kind", "material"), ("purchasable", false), ("effect", ()), ("box_drop", false)])), ("reinforced_frame", HashMap::from([("name", "強化フレーム"), ("desc", "上位素材。合成で作る。"), ("price", 9000), ("duration_hours", ()), ("kind", "material"), ("purchasable", false), ("effect", ()), ("box_drop", false)])), ("ago_core", HashMap::from([("name", "アゴコア"), ("desc", "合成チェーンの最終素材。売却額が高い。"), ("price", 100000), ("duration_hours", ()), ("kind", "collectible"), ("purchasable", false), ("effect", ()), ("box_drop", false)])), ("gold_scrap", HashMap::from([("name", "金のスクラップ"), ("desc", "換金用コレクション。"), ("price", 10000), ("duration_hours", ()), ("kind", "collectible"), ("purchasable", true), ("effect", ()), ("box_drop", true)])), ("silver_scrap", HashMap::from([("name", "銀のスクラップ"), ("desc", "換金用コレクション。"), ("price", 2000), ("duration_hours", ()), ("kind", "collectible"), ("purchasable", false), ("effect", ()), ("box_drop", true)])), ("platinum_scrap", HashMap::from([("name", "プラチナスクラップ"), ("desc", "換金用コレクション。滅多に出ない。"), ("price", 50000), ("duration_hours", ()), ("kind", "collectible"), ("purchasable", false), ("effect", ()), ("box_drop", true)])), ("computing_unit", HashMap::from([("name", "演算ユニット"), ("desc", "上位素材。合成で作る。"), ("price", 12000), ("duration_hours", ()), ("kind", "material"), ("purchasable", false), ("effect", ()), ("box_drop", false)])), ("enhanced_ago_core", HashMap::from([("name", "強化アゴコア"), ("desc", "アゴコアの上位。売却額が最も高い。"), ("price", 300000), ("duration_hours", ()), ("kind", "collectible"), ("purchasable", false), ("effect", ()), ("box_drop", false)])), ("mining_drink", HashMap::from([("name", "採掘ドリンク"), ("desc", "使うと1時間、採掘で追加でもう1回掘れる。"), ("price", 500), ("duration_hours", 1), ("kind", "consumable"), ("purchasable", true), ("effect", MINING_BOOST_EFFECT), ("box_drop", true)])), ("craft_catalyst", HashMap::from([("name", "合成触媒"), ("desc", "使うと2時間、合成でレアな結果が出やすくなる。"), ("price", 1500), ("duration_hours", 2), ("kind", "consumable"), ("purchasable", true), ("effect", CRAFT_CATALYST_EFFECT), ("box_drop", true)])), ("steal_charm", HashMap::from([("name", "防犯チャーム"), ("desc", "使うと24時間、自分への盗みが自動で失敗する。"), ("price", 2000), ("duration_hours", 24), ("kind", "consumable"), ("purchasable", true), ("effect", STEAL_GUARD_EFFECT), ("box_drop", false)])), ("confiscation_guard", HashMap::from([("name", "没収ガード"), ("desc", "使うと24時間、スロットの全額没収を1回だけ防ぐ。"), ("price", 5000), ("duration_hours", 24), ("kind", "consumable"), ("purchasable", true), ("effect", CONFISCATION_GUARD_EFFECT), ("box_drop", false)])), ("workshop_oil", HashMap::from([("name", "加速オイル"), ("desc", "使うと4時間、工房の生産が速く貯まる。"), ("price", 2000), ("duration_hours", 4), ("kind", "consumable"), ("purchasable", true), ("effect", WORKSHOP_HASTE_EFFECT), ("box_drop", true)])), ("trade_vip", HashMap::from([("name", "優待パス"), ("desc", "使うと24時間、市場の取引上限が広がる。"), ("price", 4000), ("duration_hours", 24), ("kind", "consumable"), ("purchasable", true), ("effect", TRADE_VIP_EFFECT), ("box_drop", false)])), ("fee_pass", HashMap::from([("name", "手数料パス"), ("desc", "使うと24時間、市場の売買手数料が半額になる。"), ("price", 3000), ("duration_hours", 24), ("kind", "consumable"), ("purchasable", true), ("effect", FEE_DISCOUNT_EFFECT), ("box_drop", true)])), ("mud_hat", HashMap::from([("name", "泥帽"), ("desc", "持って盗むと成功時に大きく上乗せして奪える。失敗すると逮捕される。盗み1回で消滅。"), ("price", 8000), ("duration_hours", ()), ("kind", "consumable"), ("purchasable", true), ("effect", ()), ("box_drop", true)])), ("dai_mud_hat", HashMap::from([("name", "大泥帽"), ("desc", "泥帽の上位。成功時の上乗せと成功率がさらに上がる。失敗時の逮捕も長い。盗み1回で消滅。"), ("price", 80000), ("duration_hours", ()), ("kind", "consumable"), ("purchasable", true), ("effect", ()), ("box_drop", false)])), ("baton", HashMap::from([("name", "警棒"), ("desc", "持っていると、盗みに来た相手を撃退して逮捕できることがある。発動で消滅。"), ("price", 5000), ("duration_hours", ()), ("kind", "consumable"), ("purchasable", true), ("effect", ()), ("box_drop", true)])), ("dai_baton", HashMap::from([("name", "大警棒"), ("desc", "警棒の上位。盗みに来た相手を必ず撃退し、長く逮捕する。発動で消滅。"), ("price", 100000), ("duration_hours", ()), ("kind", "consumable"), ("purchasable", true), ("effect", ()), ("box_drop", false)])), ("master_thief", HashMap::from([("name", "大怪盗"), ("desc", "使うと12時間、盗みの成功率と奪える額が上がる。"), ("price", 50000), ("duration_hours", 12), ("kind", "consumable"), ("purchasable", true), ("effect", THIEF_EFFECT), ("box_drop", false)])), ("oharai_bou", HashMap::from([("name", "お祓い棒"), ("desc", "使うと1時間、スロットで不穏な数字が出にくくなる。"), ("price", 2000), ("duration_hours", 1), ("kind", "consumable"), ("purchasable", true), ("effect", SIX_SUPPRESS_EFFECT), ("box_drop", true)])), ("devil_reward", HashMap::from([("name", "悪魔的な報酬"), ("desc", "持っていると、全額没収のときに一度だけ思いがけない見返りがあるかもしれない。"), ("price", 5000), ("duration_hours", ()), ("kind", "consumable"), ("purchasable", true), ("effect", ()), ("box_drop", false)])), ("anti_cavein", HashMap::from([("name", "落盤対策"), ("desc", "使うと1時間、採掘で空振りしなくなる。"), ("price", 1500), ("duration_hours", 1), ("kind", "consumable"), ("purchasable", true), ("effect", MINING_NO_FAIL_EFFECT), ("box_drop", true)])), ("direct_dig", HashMap::from([("name", "直下掘り"), ("desc", "次の採掘1回だけ真下へ一気に掘る。大きく当たるか、大きく外すか。"), ("price", 2000), ("duration_hours", 24), ("kind", "consumable"), ("purchasable", true), ("effect", DIRECT_DIG_EFFECT), ("box_drop", false)])), ("prison_miner", HashMap::from([("name", "プリズンマイナー"), ("desc", "逮捕中でも採掘だけはできる不思議な許可証。採掘1回ごとに1枚使う。"), ("price", 3000), ("duration_hours", ()), ("kind", "consumable"), ("purchasable", true), ("effect", ()), ("box_drop", false)])), ("treasure_box", HashMap::from([("name", "宝箱"), ("desc", "開けるとコインや素材が出る。"), ("price", BOX_PRICE), ("duration_hours", ()), ("kind", "box"), ("purchasable", true), ("effect", ()), ("box_drop", false)]))]);
    for _definition in ITEM_DEFS.values() {
        _definition["sell_price"] = (_definition["price"] as i64) / 2;
    }
    // UNIMPLEMENTED: statement Delete is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:477:0)
    let mut BOX_NEVER_DROP = frozenset(unimplemented!());
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/items/items.py:494:0)
    let mut _DEFAULT_PATH = data_paths.data_path("items.json");
    let mut _STRAY_PATH = data_paths.stray_path(
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .join("items.py"),
        "items.json",
    );
    let mut EffectHandler = Callable[((
        vec!["ItemStore", str, dict[((str, Any)) as usize], datetime],
        str,
    )) as usize];
    register_effect(MINING_BOOST_EFFECT.to_string())(_timed_effect_handler(
        "採掘で追加でもう一掘りできます".to_string(),
    ));
    register_effect(CRAFT_CATALYST_EFFECT.to_string())(_timed_effect_handler(
        "合成でレアな結果が出やすくなります".to_string(),
    ));
    register_effect(STEAL_GUARD_EFFECT.to_string())(_timed_effect_handler(
        "盗みから自分のコインを守れます".to_string(),
    ));
    register_effect(CONFISCATION_GUARD_EFFECT.to_string())(_timed_effect_handler(
        "スロットの全額没収を1回だけ防げます".to_string(),
    ));
    register_effect(WORKSHOP_HASTE_EFFECT.to_string())(_timed_effect_handler(
        "工房の加工機の生産が速く進みます".to_string(),
    ));
    register_effect(TRADE_VIP_EFFECT.to_string())(_timed_effect_handler(
        "市場で一度に取引できる上限が広がります".to_string(),
    ));
    register_effect(THIEF_EFFECT.to_string())(_timed_effect_handler(
        "盗みの成功率と奪える額が上がります".to_string(),
    ));
    register_effect(SIX_SUPPRESS_EFFECT.to_string())(_timed_effect_handler(
        "スロットで不穏な数字が出にくくなります".to_string(),
    ));
    register_effect(MINING_NO_FAIL_EFFECT.to_string())(_timed_effect_handler(
        "採掘で空振りしなくなります".to_string(),
    ));
    register_effect(DIRECT_DIG_EFFECT.to_string())(_timed_effect_handler(
        "次の採掘1回だけ真下へ一気に掘れます".to_string(),
    ));
}
