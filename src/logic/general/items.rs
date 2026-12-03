//! アイテム基盤の定義・効果定数・宝箱抽選（Discord 非依存の純粋部分）。
//! 元: core/general/items/items.py
//!
//! 所持・効果の保存（ItemStore の JSON 入出力）とコインの実移動は対象外。
//! ここに置くのは宣言的定義テーブル、効果IDと倍率、宝箱のドロップ
//! テーブルと期待値、状態を持たない抽選（roll_box）と文言生成だけ。

use rand::Rng;
use std::collections::BTreeMap;

/// コインの単位表記。
pub const COIN_NAME: &str = "AGO";

/// 手数料パスの効果IDと割引率（有効期間中、市場手数料がこの倍率になる）。
pub const FEE_DISCOUNT_EFFECT: &str = "fee_discount";
pub const FEE_DISCOUNT_MULTIPLIER: f64 = 0.5;

/// 採掘ドリンク: 採掘1回ごとに通常テーブルを追加でもう1回引ける。
pub const MINING_BOOST_EFFECT: &str = "mining_boost";
/// 合成触媒: 合成・委託のレア結果の重み倍率（委託の倍率と乗算し、
/// 合計は craft の RARE_BOOST_CAP でキャップ）。
pub const CRAFT_CATALYST_EFFECT: &str = "craft_catalyst";
pub const CRAFT_CATALYST_MULTIPLIER: f64 = 1.5;
/// 防犯チャーム: 自分を対象とする steal が自動で失敗する。
pub const STEAL_GUARD_EFFECT: &str = "steal_guard";
/// 没収ガード: スロットの全額没収を1回だけペナルティ相当に変換する。
pub const CONFISCATION_GUARD_EFFECT: &str = "confiscation_guard";
/// 加速オイル: 工房の生産決済で経過時間がこの倍率で数えられる。
pub const WORKSHOP_HASTE_EFFECT: &str = "workshop_haste";
pub const WORKSHOP_HASTE_MULTIPLIER: f64 = 2.0;
/// 優待パス: 市場の1回取引上限のプール比（手数料パスとは別効果）。
pub const TRADE_VIP_EFFECT: &str = "trade_vip";
pub const TRADE_VIP_CAP_RATIO: f64 = 0.02;
/// 大怪盗: 使うと期間中、steal の成功率と奪える額が上がる。
pub const THIEF_EFFECT: &str = "master_thief";
pub const THIEF_RATE_BONUS: f64 = 0.30;
pub const THIEF_AMOUNT_MULTIPLIER: f64 = 2.0;

/// お祓い棒: 有効期間中、スロットで「6」の出目が出にくくなる。
pub const SIX_SUPPRESS_EFFECT: &str = "six_suppress";
pub const SIX_SUPPRESS_MULTIPLIER: f64 = 0.5;
/// 落盤対策: 有効期間中、採掘の空振り（失敗）が無効になる。
pub const MINING_NO_FAIL_EFFECT: &str = "mining_no_fail";
/// 直下掘り: 使うと、次の採掘セッション1回だけ特殊ダイスになる窓が開く。
pub const DIRECT_DIG_EFFECT: &str = "direct_dig";

/// 所持で効く特殊アイテム群のアイテムID。
pub const DEVIL_REWARD_ITEM: &str = "devil_reward";
pub const PRISON_MINER_ITEM: &str = "prison_miner";
/// 悪魔的な報酬: 全額没収が発生したときに限ってこの確率で没収額の
/// この倍率が戻る（1回で消滅）。
pub const DEVIL_REWARD_RATE: f64 = 0.25;
pub const DEVIL_REWARD_MULTIPLIER: i64 = 2;

/// steal 攻防アイテムのアイテムID。
pub const MUD_HAT_ITEM: &str = "mud_hat";
pub const DAI_MUD_HAT_ITEM: &str = "dai_mud_hat";
pub const BATON_ITEM: &str = "baton";
pub const DAI_BATON_ITEM: &str = "dai_baton";
pub const MASTER_THIEF_ITEM: &str = "master_thief";

/// 泥帽系の成功時上乗せ率（対象残高に対する一様乱数の範囲）と成功率補正。
pub const MUD_HAT_BONUS_MIN_RATE: f64 = 0.10;
pub const MUD_HAT_BONUS_MAX_RATE: f64 = 1.00;
pub const DAI_MUD_HAT_BONUS_MIN_RATE: f64 = 0.30;
pub const DAI_MUD_HAT_BONUS_MAX_RATE: f64 = 1.50;
pub const DAI_MUD_HAT_RATE_BONUS: f64 = 0.20;
/// 警棒の撃退率（大警棒は常時撃退）。
pub const BATON_REPEL_RATE: f64 = 0.50;

/// 宝箱1個の価格（ショップ購入）。
pub const BOX_PRICE: i64 = 1000;

/// アイテムの種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Material,
    Collectible,
    Consumable,
    Box,
}

/// アイテム定義（Python 版 ITEM_DEFS の1件）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    /// ショップ購入価格（購入不可アイテムは合成・工房での価値の目安）。
    pub price: i64,
    /// 「使う」と発動して効果が続く時間。None は時間効果なし。
    pub duration_hours: Option<i64>,
    pub kind: ItemKind,
    pub purchasable: bool,
    /// 能動効果の効果ID。
    pub effect: Option<&'static str>,
    /// 宝箱の抽選候補に入れてよいか。
    pub box_drop: bool,
}

impl ItemDef {
    /// 売却額。全アイテム共通で購入価格の 1/2（切り捨て）。
    pub fn sell_price(&self) -> i64 {
        self.price / 2
    }
}

/// アイテム定義テーブル（Python 版 ITEM_DEFS、宣言順）。
pub const ITEM_DEFS: &[ItemDef] = &[
    ItemDef {
        id: "scrap",
        name: "スクラップ",
        desc: "最下位の素材。合成の材料。",
        price: 50,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: true,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "metal_piece",
        name: "金属片",
        desc: "合成の材料になる金属素材。",
        price: 400,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: true,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "circuit_piece",
        name: "回路片",
        desc: "合成の材料になる電子部品。",
        price: 1200,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: true,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "reinforced_alloy",
        name: "強化合金",
        desc: "上位素材。合成でのみ作れる。",
        price: 5000,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: false,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "mystery_crystal",
        name: "謎の結晶",
        desc: "レア素材。宝箱や合成で手に入る。",
        price: 20000,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: false,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "alloy_plate",
        name: "合金プレート",
        desc: "中間素材。合成で作る。",
        price: 2500,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: false,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "circuit_board",
        name: "電子基板",
        desc: "中間素材。合成で作る。",
        price: 3500,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: false,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "precision_parts",
        name: "精密部品",
        desc: "上位素材。合成で作る。",
        price: 6000,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: false,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "reinforced_frame",
        name: "強化フレーム",
        desc: "上位素材。合成で作る。",
        price: 9000,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: false,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "ago_core",
        name: "アゴコア",
        desc: "合成チェーンの最終素材。売却額が高い。",
        price: 100000,
        duration_hours: None,
        kind: ItemKind::Collectible,
        purchasable: false,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "gold_scrap",
        name: "金のスクラップ",
        desc: "換金用コレクション。",
        price: 10000,
        duration_hours: None,
        kind: ItemKind::Collectible,
        purchasable: true,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "silver_scrap",
        name: "銀のスクラップ",
        desc: "換金用コレクション。",
        price: 2000,
        duration_hours: None,
        kind: ItemKind::Collectible,
        purchasable: false,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "platinum_scrap",
        name: "プラチナスクラップ",
        desc: "換金用コレクション。滅多に出ない。",
        price: 50000,
        duration_hours: None,
        kind: ItemKind::Collectible,
        purchasable: false,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "computing_unit",
        name: "演算ユニット",
        desc: "上位素材。合成で作る。",
        price: 12000,
        duration_hours: None,
        kind: ItemKind::Material,
        purchasable: false,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "enhanced_ago_core",
        name: "強化アゴコア",
        desc: "アゴコアの上位。売却額が最も高い。",
        price: 300000,
        duration_hours: None,
        kind: ItemKind::Collectible,
        purchasable: false,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "mining_drink",
        name: "採掘ドリンク",
        desc: "使うと1時間、採掘で追加でもう1回掘れる。",
        price: 500,
        duration_hours: Some(1),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("mining_boost"),
        box_drop: true,
    },
    ItemDef {
        id: "craft_catalyst",
        name: "合成触媒",
        desc: "使うと2時間、合成でレアな結果が出やすくなる。",
        price: 1500,
        duration_hours: Some(2),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("craft_catalyst"),
        box_drop: true,
    },
    ItemDef {
        id: "steal_charm",
        name: "防犯チャーム",
        desc: "使うと24時間、自分への盗みが自動で失敗する。",
        price: 2000,
        duration_hours: Some(24),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("steal_guard"),
        box_drop: false,
    },
    ItemDef {
        id: "confiscation_guard",
        name: "没収ガード",
        desc: "使うと24時間、スロットの全額没収を1回だけ防ぐ。",
        price: 5000,
        duration_hours: Some(24),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("confiscation_guard"),
        box_drop: false,
    },
    ItemDef {
        id: "workshop_oil",
        name: "加速オイル",
        desc: "使うと4時間、工房の生産が速く貯まる。",
        price: 2000,
        duration_hours: Some(4),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("workshop_haste"),
        box_drop: true,
    },
    ItemDef {
        id: "trade_vip",
        name: "優待パス",
        desc: "使うと24時間、市場の取引上限が広がる。",
        price: 4000,
        duration_hours: Some(24),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("trade_vip"),
        box_drop: false,
    },
    ItemDef {
        id: "fee_pass",
        name: "手数料パス",
        desc: "使うと24時間、市場の売買手数料が半額になる。",
        price: 3000,
        duration_hours: Some(24),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("fee_discount"),
        box_drop: true,
    },
    ItemDef {
        id: "mud_hat",
        name: "泥帽",
        desc: "持って盗むと成功時に大きく上乗せして奪える。失敗すると逮捕される。盗み1回で消滅。",
        price: 8000,
        duration_hours: None,
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "dai_mud_hat",
        name: "大泥帽",
        desc:
            "泥帽の上位。成功時の上乗せと成功率がさらに上がる。失敗時の逮捕も長い。盗み1回で消滅。",
        price: 80000,
        duration_hours: None,
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "baton",
        name: "警棒",
        desc: "持っていると、盗みに来た相手を撃退して逮捕できることがある。発動で消滅。",
        price: 5000,
        duration_hours: None,
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: None,
        box_drop: true,
    },
    ItemDef {
        id: "dai_baton",
        name: "大警棒",
        desc: "警棒の上位。盗みに来た相手を必ず撃退し、長く逮捕する。発動で消滅。",
        price: 100000,
        duration_hours: None,
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "master_thief",
        name: "大怪盗",
        desc: "使うと12時間、盗みの成功率と奪える額が上がる。",
        price: 50000,
        duration_hours: Some(12),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("master_thief"),
        box_drop: false,
    },
    ItemDef {
        id: "oharai_bou",
        name: "お祓い棒",
        desc: "使うと1時間、スロットで不穏な数字が出にくくなる。",
        price: 2000,
        duration_hours: Some(1),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("six_suppress"),
        box_drop: true,
    },
    ItemDef {
        id: "devil_reward",
        name: "悪魔的な報酬",
        desc: "持っていると、全額没収のときに一度だけ思いがけない見返りがあるかもしれない。",
        price: 5000,
        duration_hours: None,
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "anti_cavein",
        name: "落盤対策",
        desc: "使うと1時間、採掘で空振りしなくなる。",
        price: 1500,
        duration_hours: Some(1),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("mining_no_fail"),
        box_drop: true,
    },
    ItemDef {
        id: "direct_dig",
        name: "直下掘り",
        desc: "次の採掘1回だけ真下へ一気に掘る。大きく当たるか、大きく外すか。",
        price: 2000,
        duration_hours: Some(24),
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: Some("direct_dig"),
        box_drop: false,
    },
    ItemDef {
        id: "prison_miner",
        name: "プリズンマイナー",
        desc: "逮捕中でも採掘だけはできる不思議な許可証。採掘1回ごとに1枚使う。",
        price: 3000,
        duration_hours: None,
        kind: ItemKind::Consumable,
        purchasable: true,
        effect: None,
        box_drop: false,
    },
    ItemDef {
        id: "treasure_box",
        name: "宝箱",
        desc: "開けるとコインや素材が出る。",
        price: 1000,
        duration_hours: None,
        kind: ItemKind::Box,
        purchasable: true,
        effect: None,
        box_drop: false,
    },
];

/// IDからアイテム定義を引く。
pub fn item_def(item_id: &str) -> Option<&'static ItemDef> {
    ITEM_DEFS.iter().find(|d| d.id == item_id)
}

/// アイテムIDまたは名前からIDを引く（モーダル入力用）。
pub fn resolve_item_id(text: &str) -> Option<&'static str> {
    let text = text.trim();
    if let Some(d) = item_def(text) {
        return Some(d.id);
    }
    ITEM_DEFS.iter().find(|d| d.name == text).map(|d| d.id)
}

/// 宝箱から絶対に出ないアイテム（定義側 box_drop=false と二重の防御）。
pub const BOX_NEVER_DROP: &[&str] = &["treasure_box"];

/// 宝箱ドロップの1行（各行が独立に抽選される）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoxDrop {
    Coins {
        chance: f64,
        min: i64,
        max: i64,
    },
    Item {
        item: &'static str,
        chance: f64,
        min: i64,
        max: i64,
    },
}

/// 宝箱ドロップテーブル（Python 版 BOX_DROPS）。
pub const BOX_DROPS: &[BoxDrop] = &[
    BoxDrop::Coins {
        chance: 1.0,
        min: 30,
        max: 300,
    },
    BoxDrop::Item {
        item: "scrap",
        chance: 0.35,
        min: 1,
        max: 3,
    },
    BoxDrop::Item {
        item: "metal_piece",
        chance: 0.15,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "circuit_piece",
        chance: 0.06,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "fee_pass",
        chance: 0.04,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "gold_scrap",
        chance: 0.02,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "reinforced_alloy",
        chance: 0.015,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "mystery_crystal",
        chance: 0.003,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "silver_scrap",
        chance: 0.01,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "platinum_scrap",
        chance: 0.0005,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "mining_drink",
        chance: 0.02,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "craft_catalyst",
        chance: 0.015,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "workshop_oil",
        chance: 0.01,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "baton",
        chance: 0.01,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "mud_hat",
        chance: 0.005,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "oharai_bou",
        chance: 0.01,
        min: 1,
        max: 1,
    },
    BoxDrop::Item {
        item: "anti_cavein",
        chance: 0.01,
        min: 1,
        max: 1,
    },
];

/// 宝箱1個の期待値（AGO 換算）。コインは額面、アイテムは売却価格で評価。
pub fn box_expected_value() -> f64 {
    let mut total = 0.0;
    for row in BOX_DROPS {
        match *row {
            BoxDrop::Coins { chance, min, max } => {
                total += chance * (min + max) as f64 / 2.0;
            }
            BoxDrop::Item {
                item,
                chance,
                min,
                max,
            } => {
                let value = item_def(item).map(|d| d.sell_price()).unwrap_or(0);
                total += chance * (min + max) as f64 / 2.0 * value as f64;
            }
        }
    }
    total
}

/// 宝箱抽選の結果（状態は変えない。Python 版 ItemStore.roll_box）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BoxRoll {
    pub coins: i64,
    pub items: BTreeMap<&'static str, i64>,
}

/// 宝箱1個の抽選を行う。
pub fn roll_box<R: Rng>(rng: &mut R) -> BoxRoll {
    let mut roll = BoxRoll::default();
    for row in BOX_DROPS {
        let (chance, min, max) = match *row {
            BoxDrop::Coins { chance, min, max } => (chance, min, max),
            BoxDrop::Item {
                chance, min, max, ..
            } => (chance, min, max),
        };
        if rng.gen::<f64>() >= chance {
            continue;
        }
        let amount = rng.gen_range(min..=max);
        match *row {
            BoxDrop::Coins { .. } => roll.coins += amount,
            BoxDrop::Item { item, .. } => {
                // 除外リストと定義フラグのどちらかで止まっていたら出さない。
                if BOX_NEVER_DROP.contains(&item) {
                    continue;
                }
                match item_def(item) {
                    Some(d) if d.box_drop => {}
                    _ => continue,
                }
                *roll.items.entry(item).or_insert(0) += amount;
            }
        }
    }
    roll
}

/// 期間発動型の受動効果の発動文言（Python 版 EFFECT_HANDLERS の文言）。
/// 対応する能動効果が無いアイテムは None。
pub fn use_effect_message(item_id: &str) -> Option<String> {
    let d = item_def(item_id)?;
    let effect = d.effect?;
    let hours = d.duration_hours.unwrap_or(0);
    if effect == FEE_DISCOUNT_EFFECT {
        return Some(format!(
            "{}を使いました。{}時間、市場の売買手数料が半額になります。",
            d.name, hours
        ));
    }
    let verb = match effect {
        MINING_BOOST_EFFECT => "採掘で追加でもう一掘りできます",
        CRAFT_CATALYST_EFFECT => "合成でレアな結果が出やすくなります",
        STEAL_GUARD_EFFECT => "盗みから自分のコインを守れます",
        CONFISCATION_GUARD_EFFECT => "スロットの全額没収を1回だけ防げます",
        WORKSHOP_HASTE_EFFECT => "工房の加工機の生産が速く進みます",
        TRADE_VIP_EFFECT => "市場で一度に取引できる上限が広がります",
        THIEF_EFFECT => "盗みの成功率と奪える額が上がります",
        SIX_SUPPRESS_EFFECT => "スロットで不穏な数字が出にくくなります",
        MINING_NO_FAIL_EFFECT => "採掘で空振りしなくなります",
        DIRECT_DIG_EFFECT => "次の採掘1回だけ真下へ一気に掘れます",
        _ => return None,
    };
    Some(format!("{}を使いました。{}時間、{}。", d.name, hours, verb))
}

/// 効果の期限を積み増しした新しい期限（UNIX秒）。
/// 既に発動中なら「現在の期限＋duration」と「now＋duration」の遅い方
/// （Python 版 _activate_effect_locked の上書き回避）。
pub fn stacked_effect_expiry(now: i64, current: Option<i64>, duration_hours: f64) -> i64 {
    let fresh = now + (duration_hours * 3600.0) as i64;
    match current {
        Some(cur) => fresh.max(cur + (duration_hours * 3600.0) as i64),
        None => fresh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn defs_table_shape() {
        // Python 版 ITEM_DEFS は33件（原本で実測）。
        assert_eq!(ITEM_DEFS.len(), 33);
        // 全IDが一意で、全定義が引ける。
        for d in ITEM_DEFS {
            assert_eq!(item_def(d.id).unwrap().name, d.name);
        }
        let scrap = item_def("scrap").unwrap();
        assert_eq!(scrap.price, 50);
        assert_eq!(scrap.sell_price(), 25);
        let core = item_def("enhanced_ago_core").unwrap();
        assert_eq!(core.price, 300000);
        assert_eq!(core.sell_price(), 150000);
        // 売却額は価格の半分（切り捨て）。
        let drink = item_def("mining_drink").unwrap();
        assert_eq!(drink.sell_price(), 250);
        assert_eq!(drink.duration_hours, Some(1));
        assert_eq!(drink.effect, Some(MINING_BOOST_EFFECT));
    }

    #[test]
    fn box_expected_value_matches_python() {
        // Python 実測: 587.25（宝箱価格 1000 未満 = 開け続けて増えない）。
        assert!((box_expected_value() - 587.25).abs() < 1e-9);
        assert!(box_expected_value() < BOX_PRICE as f64);
    }

    #[test]
    fn resolve_by_id_and_name() {
        assert_eq!(resolve_item_id("scrap"), Some("scrap"));
        assert_eq!(resolve_item_id(" スクラップ "), Some("scrap"));
        assert_eq!(resolve_item_id("宝箱"), Some("treasure_box"));
        assert_eq!(resolve_item_id("存在しない"), None);
        assert_eq!(resolve_item_id(""), None);
    }

    #[test]
    fn roll_box_bounds_and_never_drop() {
        let mut rng = StdRng::seed_from_u64(42);
        for _ in 0..2000 {
            let roll = roll_box(&mut rng);
            // コイン行は常時抽選され 30..=300、それ以外は出ない。
            assert!((30..=300).contains(&roll.coins));
            for (item, count) in &roll.items {
                assert!(!BOX_NEVER_DROP.contains(item));
                assert!(item_def(item).unwrap().box_drop);
                assert!(*count >= 1);
            }
        }
    }

    #[test]
    fn use_effect_messages() {
        assert_eq!(
            use_effect_message("fee_pass").unwrap(),
            "手数料パスを使いました。24時間、市場の売買手数料が半額になります。"
        );
        assert_eq!(
            use_effect_message("mining_drink").unwrap(),
            "採掘ドリンクを使いました。1時間、採掘で追加でもう一掘りできます。"
        );
        // 効果の無いアイテム・存在しないアイテムは None。
        assert_eq!(use_effect_message("scrap"), None);
        assert_eq!(use_effect_message("mud_hat"), None);
        assert_eq!(use_effect_message("nope"), None);
    }

    #[test]
    fn stacked_expiry_extends() {
        // 未発動: now + duration。
        assert_eq!(
            stacked_effect_expiry(1_000_000, None, 24.0),
            1_000_000 + 86400
        );
        // 発動中: 現在の期限 + duration の方が遅ければそちら。
        assert_eq!(
            stacked_effect_expiry(1_000_000, Some(1_050_000), 24.0),
            1_050_000 + 86400
        );
        // 発動中は残りが短くても現在の期限に丸ごと積み増す。
        assert_eq!(
            stacked_effect_expiry(1_000_000, Some(1_001_000), 24.0),
            1_001_000 + 86400
        );
    }
}
