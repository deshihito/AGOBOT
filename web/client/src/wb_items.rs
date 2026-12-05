//! アイテム定義の参照（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/items.ts + tiles.ts の設置物判定。
//! 定義データは機械生成の wb_items_data を引く。

use crate::wb_items_data::{FENCE_ITEM_IDS, FLOOR_ITEM_IDS, ITEMS, SEAT_ITEM_IDS};

/// アイテム定義（wb_items_data::ItemDef への参照）。
pub type ItemDef = crate::wb_items_data::ItemDef;

pub fn item_by_id(id: &str) -> Option<&'static ItemDef> {
    ITEMS.iter().find(|i| i.id == id)
}

/// 床ブロック（固体にせず、上に乗れる）。
pub fn is_floor_item(item_id: &str) -> bool {
    FLOOR_ITEM_IDS.contains(&item_id)
}

/// 柵（家具扱いだが固体にする例外）。
pub fn is_fence_item(item_id: &str) -> bool {
    FENCE_ITEM_IDS.contains(&item_id)
}

/// 開閉できる門。
pub fn is_gate_item(item_id: &str) -> bool {
    item_id == "wooden_gate"
}

/// 座席アイテム（ワールド設置分）。
#[allow(dead_code)]
pub fn is_seat_item(item_id: &str) -> bool {
    SEAT_ITEM_IDS.contains(&item_id)
}

/// 設置物が移動の当たり判定を持つか（tiles.ts の placedBlockSolid）。
pub fn placed_block_solid(item_id: &str) -> bool {
    if is_floor_item(item_id) {
        return false;
    }
    if is_fence_item(item_id) {
        return true;
    }
    match item_by_id(item_id) {
        Some(def) => !def.facility,
        None => false,
    }
}

/// 床の歩行速度倍率（小道は速く、はちみつは遅い）。
pub fn floor_speed_multiplier(item_id: Option<&str>) -> f64 {
    match item_id {
        Some("path_block") => 1.3,
        Some("honey_block") => 0.5,
        _ => 1.0,
    }
}

/// ブロックの最大 HP の既定値。
pub const DEFAULT_BLOCK_HP: f64 = 10.0;

/// 要塞化で上乗せできる最大 HP の上限。
pub const FORTIFY_MAX_BONUS: f64 = 100.0;

/// そのブロックの要塞化ボーナス（上限で丸める）。
pub fn fort_bonus(fort: Option<f64>) -> f64 {
    match fort {
        Some(f) if f.is_finite() && f > 0.0 => f.floor().min(FORTIFY_MAX_BONUS),
        _ => 0.0,
    }
}

/// 設置ブロックの最大 HP（要塞化の上乗せ込み）。
pub fn block_max_hp_for(item_id: &str, fort: Option<f64>) -> f64 {
    let base = item_by_id(item_id)
        .and_then(|d| d.durability)
        .map(|d| d as f64)
        .unwrap_or(DEFAULT_BLOCK_HP);
    base + fort_bonus(fort)
}

/// 設置ブロックの残り HP 割合（1 = 無傷）。hp 未設定の旧データは満タン。
/// 定義の無いアイテムも満タン扱い（tiles.ts の blockHpFraction）。
pub fn block_hp_fraction(item_id: &str, hp: Option<f64>, fort: Option<f64>) -> f64 {
    if item_by_id(item_id).is_none() {
        return 1.0;
    }
    let Some(hp) = hp else {
        return 1.0;
    };
    let max = block_max_hp_for(item_id, fort);
    if max <= 0.0 {
        return 1.0;
    }
    (hp / max).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_rules_match_oracle() {
        // 原本 TS を Node で実行した placedBlockSolid の値。
        let cases = [
            ("torch", false),
            ("lamp", false),
            ("rug", false),
            ("bed", false),
            ("stone_block", true),
            ("rail", false),
            ("wooden_gate", false),
            ("wooden_axe", true),
            ("workbench", false),
            ("fence_wood", true),
            ("stone_fence", true),
            ("path_block", false),
            ("tent", false),
            ("chest_box", false),
            ("unknown_xyz", false),
        ];
        for (id, want) in cases {
            assert_eq!(placed_block_solid(id), want, "{id}");
        }
    }

    #[test]
    fn item_lookup() {
        assert_eq!(
            item_by_id("ancient_relic").map(|d| d.name),
            Some("古代の遺物")
        );
        assert!(item_by_id("nope").is_none());
        assert_eq!(ITEMS.len(), 332);
    }
}
