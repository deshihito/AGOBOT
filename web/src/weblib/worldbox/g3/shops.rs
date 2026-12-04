//! 原本 lib/worldbox/shops.ts の移植（ショップのジャンル分け・日次価格）。

use serde_json::Value;

use super::items::{item_by_id, item_by_id_str, item_str, items};

/// ジャンル定義（カテゴリ割り当て）。原本 SHOP_GENRES。
const GENRES: [(&str, &[&str]); 6] = [
    ("tools", &["tool"]),
    ("blocks", &["block"]),
    ("furniture", &["furniture"]),
    ("food", &["food", "crop"]),
    ("farm", &["seed", "material"]),
    ("smith", &["crafted", "special"]),
];

/// 店で売る品目のホワイトリスト（種カテゴリは一括許可）。原本 SHOP_STOCK_IDS。
const SHOP_STOCK_IDS: [&str; 60] = [
    "wooden_axe",
    "wooden_pickaxe",
    "wooden_sword",
    "wooden_hoe",
    "stone_axe",
    "stone_pickaxe",
    "stone_sword",
    "stone_hoe",
    "iron_axe",
    "iron_pickaxe",
    "iron_sword",
    "iron_hoe",
    "explorer_compass",
    "dirt_block",
    "sand_block",
    "snow_block",
    "mud_block",
    "grass_block",
    "gravel_block",
    "moss_block",
    "clay_block",
    "packed_snow_block",
    "ice_block",
    "leaves_block",
    "path_block",
    "forest_floor_block",
    "cactus_block",
    "flower_block",
    "oak_log",
    "pine_log",
    "birch_log",
    "sakura_log",
    "dark_log",
    "autumn_log",
    "dead_log",
    "log_block",
    "torch",
    "workbench",
    "furnace",
    "storage_chest",
    "chest_box",
    "bed",
    "onigiri",
    "energy_drink",
    "meal",
    "cake",
    "bento",
    "feast",
    "wood",
    "stone",
    "stick",
    "clay",
    "glass",
    "paper",
    "bamboo",
    "charcoal",
    "sugar",
    "iron_ingot",
    "copper_ingot",
    "salt",
];

fn genre_for_category(category: &str) -> Option<&'static str> {
    GENRES
        .iter()
        .find(|(_, cats)| cats.contains(&category))
        .map(|(id, _)| *id)
}

/// アイテムが売られているジャンル。未知のアイテムは None。
pub fn genre_of_item(item_id: &Value) -> Option<&'static str> {
    let item = item_by_id(item_id)?;
    genre_for_category(item_str(item, "category")?)
}

fn is_shop_excluded(item: &Value) -> bool {
    if item_str(item, "category") == Some("seed") {
        return false;
    }
    !SHOP_STOCK_IDS.contains(&item_str(item, "id").unwrap_or(""))
}

/// そのジャンルで売られている品目 ID（カタログ順）。
fn items_for_genre(genre_id: &str) -> Vec<&'static Value> {
    items()
        .iter()
        .filter(|item| {
            genre_of_item(&Value::String(
                item_str(item, "id").unwrap_or("").to_string(),
            )) == Some(genre_id)
                && !is_shop_excluded(item)
        })
        .collect()
}

/// 購入のジャンル検証。
pub fn check_buy_genre(shop_genre: Option<&str>, item_id: &Value) -> Option<&'static str> {
    let shop_genre = shop_genre?;
    let item_genre = genre_of_item(item_id)?;
    if item_genre == shop_genre {
        None
    } else {
        Some("wrong_shop")
    }
}

/// 購入の在庫検証（ホワイトリスト外は "not_sold"）。
pub fn check_buy_sold(item_id: &Value) -> Option<&'static str> {
    let item = item_by_id(item_id)?;
    if is_shop_excluded(item) {
        Some("not_sold")
    } else {
        None
    }
}

/// 日次ローテーション用の日キー（UTC の日付）。原本 shopDayKeyOf。
pub fn shop_day_key_of(now_ms: i64) -> String {
    crate::db::bot_api::iso_from_unix_ms(now_ms)[..10].to_string()
}

fn shop_hash(text: &str) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for unit in text.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

/// その日の価格（決定的）。
pub fn daily_price_for(item: &Value, day_key: &str) -> i64 {
    let id = item_str(item, "id").unwrap_or("");
    let price = super::items::item_i64(item, "price").unwrap_or(0) as f64;
    let step = (shop_hash(&format!("{day_key}:{id}")) % 5) as i64 - 2;
    (price * (1.0 + step as f64 * 0.05)).round().max(1.0) as i64
}

/// その日の品目（決定的ローテーション）。
fn daily_stock_for_genre(genre_id: &str, day_key: &str) -> Vec<String> {
    let all = items_for_genre(genre_id);
    let ids: Vec<String> = all
        .iter()
        .map(|i| item_str(i, "id").unwrap_or("").to_string())
        .collect();
    if ids.len() <= 8 {
        return ids;
    }
    let window = (ids.len() as f64 * 0.75).ceil() as usize;
    let offset = (shop_hash(&format!("{day_key}:stock:{genre_id}")) as usize) % ids.len();
    (0..window)
        .map(|i| ids[(offset + i) % ids.len()].clone())
        .collect()
}

/// その日その店で買えるか。
pub fn check_daily_stock(
    genre_id: Option<&str>,
    item_id: &Value,
    day_key: &str,
) -> Option<&'static str> {
    let genre_id = genre_id?;
    let item_id = item_id.as_str()?;
    if daily_stock_for_genre(genre_id, day_key)
        .iter()
        .any(|id| id == item_id)
    {
        None
    } else {
        Some("not_sold")
    }
}

/// itemById の再公開（ルート側の便宜）。
pub fn item_def(item_id: &str) -> Option<&'static Value> {
    item_by_id_str(item_id)
}
