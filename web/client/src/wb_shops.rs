//! ショップのジャンル分けと取引所の見積もり（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/shops.ts + market.ts。
//! 店の品目はホワイトリスト方式（種カテゴリ全種＋ SHOP_STOCK_IDS）で、
//! 価格と品目は日次で決定的に回る。取引所は Bot 側 quote と同じ式の
//! 表示用見積もりだけを持つ。

use crate::wb_items::{item_by_id, ItemCategory, ItemDef, ITEMS};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShopGenre {
    pub id: &'static str,
    pub name: &'static str,
    pub categories: &'static [ItemCategory],
}

pub const SHOP_GENRES: &[ShopGenre] = &[
    ShopGenre {
        id: "tools",
        name: "道具屋",
        categories: &[ItemCategory::Tool],
    },
    ShopGenre {
        id: "blocks",
        name: "建築屋",
        categories: &[ItemCategory::Block],
    },
    ShopGenre {
        id: "furniture",
        name: "家具屋",
        categories: &[ItemCategory::Furniture],
    },
    ShopGenre {
        id: "food",
        name: "食料屋",
        categories: &[ItemCategory::Food, ItemCategory::Crop],
    },
    ShopGenre {
        id: "farm",
        name: "種・素材屋",
        categories: &[ItemCategory::Seed, ItemCategory::Material],
    },
    ShopGenre {
        id: "smith",
        name: "鍛冶屋",
        categories: &[ItemCategory::Crafted, ItemCategory::Special],
    },
];

pub fn genre_by_id(id: &str) -> Option<&'static ShopGenre> {
    SHOP_GENRES.iter().find(|g| g.id == id)
}

/// shopDayKeyOf: UTC 日付（toISOString の先頭 10 文字）。
pub fn shop_day_key_of(now_ms: i64) -> String {
    let days = now_ms.div_euclid(86_400_000);
    // Howard Hinnant の civil-from-days。
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn genre_for_category(category: ItemCategory) -> Option<&'static ShopGenre> {
    SHOP_GENRES
        .iter()
        .find(|g| g.categories.contains(&category))
}

/// アイテムが売られているジャンル。未知のアイテムは None。
pub fn genre_of_item(item_id: &str) -> Option<&'static str> {
    let item = item_by_id(item_id)?;
    genre_for_category(item.category).map(|g| g.id)
}

const SHOP_STOCK_IDS: &[&str] = &[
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

/// 店で売っていない品目か（種カテゴリは一括許可）。
pub fn is_shop_excluded(item: &ItemDef) -> bool {
    if item.category == ItemCategory::Seed {
        return false;
    }
    !SHOP_STOCK_IDS.contains(&item.id)
}

/// そのジャンルで売られている品目（カタログ順、ホワイトリスト内のみ）。
pub fn items_for_genre(genre_id: &str) -> Vec<&'static ItemDef> {
    ITEMS
        .iter()
        .filter(|item| genre_of_item(item.id) == Some(genre_id) && !is_shop_excluded(item))
        .collect()
}

/// FNV-1a（shops.ts の shopHash、>>> 0）。
pub fn shop_hash(text: &str) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for c in text.encode_utf16() {
        h ^= c as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

/// その日の価格（決定的）。基準価格から 5% 刻みで ±10% の範囲で揺れる。
pub fn daily_price_for(item: &ItemDef, day_key: &str) -> i64 {
    let step = (shop_hash(&format!("{day_key}:{}", item.id)) % 5) as i64 - 2;
    let price = (item.price as f64 * (1.0 + step as f64 * 0.05)).round() as i64;
    price.max(1)
}

/// その日の品目（決定的ローテーション）。品目が多い店では毎日 75% の
/// 窓が回り、少ない店（8以下）では全品目が出る。
pub fn daily_stock_for_genre(genre_id: &str, day_key: &str) -> Vec<&'static ItemDef> {
    let all = items_for_genre(genre_id);
    if all.len() <= 8 {
        return all;
    }
    let window = (all.len() as f64 * 0.75).ceil() as usize;
    let offset = (shop_hash(&format!("{day_key}:stock:{genre_id}")) as usize) % all.len();
    (0..window).map(|i| all[(offset + i) % all.len()]).collect()
}

// ---------------------------------------------------------------- 取引所

/// 売買手数料（Bot 側 FEE_RATE と一致）。
pub const MARKET_FEE_RATE: f64 = 0.01;

/// トークン量を 0.01 単位へ切り捨てる。
pub fn quantize_tokens(amount: f64) -> f64 {
    (amount * 100.0).floor() / 100.0
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuyQuote {
    pub fee: i64,
    pub net_aga: i64,
    pub tokens: f64,
}

/// 買い見積もり（Bot 側 quote_buy と同じ式。表示用）。
pub fn quote_buy_tokens(aga_amount: i64, rate: f64) -> BuyQuote {
    let fee = (aga_amount as f64 * MARKET_FEE_RATE).trunc() as i64;
    let net_aga = aga_amount - fee;
    let tokens = if rate > 0.0 {
        quantize_tokens(net_aga as f64 / rate)
    } else {
        0.0
    };
    BuyQuote {
        fee,
        net_aga,
        tokens,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SellQuote {
    pub gross_aga: i64,
    pub fee: i64,
    pub net_aga: i64,
}

/// 売り見積もり（Bot 側 quote_sell と同じ式。表示用）。
pub fn quote_sell_aga(token_amount: f64, rate: f64) -> SellQuote {
    let gross_aga = (token_amount * rate).trunc() as i64;
    let fee = (gross_aga as f64 * MARKET_FEE_RATE).trunc() as i64;
    SellQuote {
        gross_aga,
        fee,
        net_aga: gross_aga - fee,
    }
}

/// トークン量の表示（ja-JP・小数最大2桁）。
pub fn fmt_tokens(v: f64) -> String {
    let q = quantize_tokens(v);
    if (q.fract() - 0.0).abs() < f64::EPSILON {
        format!("{}", q as i64)
    } else {
        let s = format!("{q:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genres_and_stock() {
        assert_eq!(genre_of_item("wooden_axe"), Some("tools"));
        assert_eq!(genre_of_item("onigiri"), Some("food"));
        assert_eq!(genre_of_item("unknown_xyz"), None);
        // 種はカテゴリで許可、合成品はホワイトリスト外。
        let seed = ITEMS
            .iter()
            .find(|i| i.category == ItemCategory::Seed)
            .unwrap();
        assert!(!is_shop_excluded(seed));
        let tools = items_for_genre("tools");
        assert_eq!(tools.len(), 13);
        assert!(tools.iter().all(|i| i.id != "mithril_axe"));
        // 鍛冶屋ジャンルは販売品目ゼロ。
        assert!(items_for_genre("smith").is_empty());
        // 建築屋は窓ローテーション（8品目超）。
        let blocks = items_for_genre("blocks");
        assert_eq!(blocks.len(), 23);
        let stock = daily_stock_for_genre("blocks", "2026-12-05");
        assert_eq!(stock.len(), 18); // ceil(23*0.75)
        let stock2 = daily_stock_for_genre("blocks", "2026-12-05");
        assert_eq!(
            stock.iter().map(|i| i.id).collect::<Vec<_>>(),
            stock2.iter().map(|i| i.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn daily_price_range() {
        let item = item_by_id("wooden_axe").unwrap();
        for day in ["2026-01-01", "2026-06-15", "2026-12-05", "2027-03-03"] {
            let p = daily_price_for(item, day);
            let lo = (item.price as f64 * 0.9).round() as i64;
            let hi = (item.price as f64 * 1.1).round() as i64;
            assert!(p >= lo.max(1) && p <= hi, "{day}: {p} not in {lo}..={hi}");
            assert_eq!(p, daily_price_for(item, day));
        }
    }

    #[test]
    fn market_quotes() {
        let buy = quote_buy_tokens(1000, 250.0);
        assert_eq!(buy.fee, 10);
        assert_eq!(buy.net_aga, 990);
        assert_eq!(buy.tokens, 3.96);
        let sell = quote_sell_aga(3.96, 250.0);
        assert_eq!(sell.gross_aga, 990);
        assert_eq!(sell.fee, 9);
        assert_eq!(sell.net_aga, 981);
        assert_eq!(quantize_tokens(1.239), 1.23);
        assert_eq!(fmt_tokens(3.0), "3");
        assert_eq!(fmt_tokens(3.5), "3.5");
    }
}
