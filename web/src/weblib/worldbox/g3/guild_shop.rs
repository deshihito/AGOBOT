//! 原本 lib/worldbox/guild-shop.ts の移植（ギルドショップの純粋ロジック）。
//! 状態は JSON 値: { plots: (plot|null)[6], listingSeq, feeSeq }。

use serde_json::{json, Value};

pub const WORLDBOX_GUILD_SHOP_NAMESPACE: &str = "worldbox_guild_shop";
pub const GUILD_PLOT_COUNT: usize = 6;
pub const GUILD_PLOT_FEE: i64 = 500;
pub const GUILD_SHOP_FEE_RATE: f64 = 0.05;
pub const GUILD_LISTING_MAX: usize = 12;

/// 区画カウンターの中心タイル。
pub const GUILD_PLOT_ANCHORS: [(i64, i64); 6] =
    [(4, 51), (9, 51), (14, 51), (4, 57), (9, 57), (14, 57)];

pub fn empty_guild_shop_state() -> Value {
    json!({
        "plots": [null, null, null, null, null, null],
        "listingSeq": 0, "feeSeq": 0,
    })
}

fn parse_listing(raw: &Value) -> Option<Value> {
    let v = raw.as_object()?;
    let id = v.get("id").and_then(|x| x.as_str())?;
    let seller_key = v.get("sellerKey").and_then(|x| x.as_str())?;
    let item_id = v.get("itemId").and_then(|x| x.as_str())?;
    let count = v
        .get("count")
        .and_then(|x| x.as_f64())
        .filter(|n| n.is_finite())
        .map(|n| n.floor() as i64)
        .unwrap_or(0);
    let sold = v
        .get("sold")
        .and_then(|x| x.as_f64())
        .filter(|n| n.is_finite())
        .map(|n| n.floor() as i64)
        .unwrap_or(0);
    let price = v
        .get("price")
        .and_then(|x| x.as_f64())
        .filter(|n| n.is_finite())
        .map(|n| n.floor() as i64)
        .unwrap_or(0);
    if count <= 0 || price <= 0 || sold < 0 || sold > count {
        return None;
    }
    Some(json!({
        "id": id, "sellerKey": seller_key, "itemId": item_id,
        "count": count, "sold": sold, "price": price,
    }))
}

/// 保存値をギルドショップ状態へ戻す。
pub fn parse_guild_shop_state(raw: &Value) -> Value {
    let value: Value = match raw {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    let mut out = empty_guild_shop_state();
    let Some(v) = value.as_object() else {
        return out;
    };
    if let Some(plots_raw) = v.get("plots").and_then(|x| x.as_array()) {
        let mut plots: Vec<Value> = (0..GUILD_PLOT_COUNT).map(|_| Value::Null).collect();
        for raw_plot in plots_raw {
            let Some(p) = raw_plot.as_object() else {
                continue;
            };
            let idx = p
                .get("idx")
                .and_then(|x| x.as_f64())
                .map(|n| n.floor() as i64)
                .unwrap_or(-1);
            if idx < 0 || idx as usize >= GUILD_PLOT_COUNT {
                continue;
            }
            let Some(guild_id) = p.get("guildId").and_then(|x| x.as_str()) else {
                continue;
            };
            let listings: Vec<Value> = p
                .get("listings")
                .and_then(|x| x.as_array())
                .map(|arr| arr.iter().filter_map(parse_listing).collect())
                .unwrap_or_default();
            plots[idx as usize] = json!({
                "idx": idx, "guildId": guild_id, "listings": listings,
            });
        }
        if let Some(obj) = out.as_object_mut() {
            obj.insert("plots".to_string(), Value::Array(plots));
        }
    }
    for key in ["listingSeq", "feeSeq"] {
        if let Some(n) = v
            .get(key)
            .and_then(|x| x.as_f64())
            .filter(|n| n.is_finite())
        {
            if let Some(obj) = out.as_object_mut() {
                obj.insert(key.to_string(), json!((n.floor() as i64).max(0)));
            }
        }
    }
    out
}

pub fn listing_available(listing: &Value) -> i64 {
    let count = listing.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
    let sold = listing.get("sold").and_then(|v| v.as_i64()).unwrap_or(0);
    (count - sold).max(0)
}

/// 売り手の取り分（手数料を引いた額、切り捨て）。
pub fn seller_proceeds(price: i64, count: i64, fee_rate: f64) -> i64 {
    let rate = if fee_rate.is_finite() {
        fee_rate.clamp(0.0, 0.9)
    } else {
        GUILD_SHOP_FEE_RATE
    };
    (price as f64 * count as f64 * (1.0 - rate)).floor() as i64
}

/// 売上から差し引かれる税額。
pub fn sale_tax_amount(price: i64, count: i64, fee_rate: f64) -> i64 {
    (price * count - seller_proceeds(price, count, fee_rate)).max(0)
}

/// そのギルドの区画（無ければ None）。
pub fn plot_of_guild<'a>(state: &'a Value, guild_id: &str) -> Option<&'a Value> {
    state
        .get("plots")
        .and_then(|v| v.as_array())?
        .iter()
        .find(|p| p.get("guildId").and_then(|v| v.as_str()) == Some(guild_id))
}

/// 出品を探す。戻り値: (plot, listing)。
pub fn find_listing<'a>(state: &'a Value, listing_id: &str) -> Option<(&'a Value, &'a Value)> {
    for plot in state.get("plots").and_then(|v| v.as_array())?.iter() {
        if plot.is_null() {
            continue;
        }
        if let Some(listings) = plot.get("listings").and_then(|v| v.as_array()) {
            if let Some(listing) = listings
                .iter()
                .find(|l| l.get("id").and_then(|v| v.as_str()) == Some(listing_id))
            {
                return Some((plot, listing));
            }
        }
    }
    None
}
