//! 原本 lib/worldbox/items.ts の移植（データ表は data.rs の機械抽出 JSON）。
//! アイテム定義・レシピ・売却価格・steal/労働の定数だけを扱う。

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

use super::data::{ITEMS_JSON, RECIPES_JSON, RECIPE_KINDS_JSON, SELL_PRICES_JSON};

fn parse_list(json: &str) -> Vec<Value> {
    serde_json::from_str(json).unwrap_or_default()
}

pub fn items() -> &'static [Value] {
    static ITEMS: OnceLock<Vec<Value>> = OnceLock::new();
    ITEMS.get_or_init(|| parse_list(ITEMS_JSON))
}

pub fn recipes() -> &'static [Value] {
    static RECIPES: OnceLock<Vec<Value>> = OnceLock::new();
    RECIPES.get_or_init(|| parse_list(RECIPES_JSON))
}

fn sell_prices() -> &'static HashMap<String, i64> {
    static PRICES: OnceLock<HashMap<String, i64>> = OnceLock::new();
    PRICES.get_or_init(|| {
        let v: Value = serde_json::from_str(SELL_PRICES_JSON).unwrap_or(Value::Null);
        let mut out = HashMap::new();
        if let Some(map) = v.as_object() {
            for (k, val) in map {
                if let Some(n) = val.as_i64() {
                    out.insert(k.clone(), n);
                }
            }
        }
        out
    })
}

fn recipe_kinds() -> &'static HashMap<String, String> {
    static KINDS: OnceLock<HashMap<String, String>> = OnceLock::new();
    KINDS.get_or_init(|| {
        let v: Value = serde_json::from_str(RECIPE_KINDS_JSON).unwrap_or(Value::Null);
        let mut out = HashMap::new();
        if let Some(map) = v.as_object() {
            for (k, val) in map {
                if let Some(s) = val.as_str() {
                    out.insert(k.clone(), s.to_string());
                }
            }
        }
        out
    })
}

/// 原本 itemById。文字列でない・未知の ID は None。
pub fn item_by_id(id: &Value) -> Option<&'static Value> {
    let id = id.as_str()?;
    items()
        .iter()
        .find(|item| item.get("id").and_then(|v| v.as_str()) == Some(id))
}

pub fn item_by_id_str(id: &str) -> Option<&'static Value> {
    item_by_id(&Value::String(id.to_string()))
}

/// 定義の文字列フィールド。
pub fn item_str<'a>(def: &'a Value, key: &str) -> Option<&'a str> {
    def.get(key).and_then(|v| v.as_str())
}

/// 定義の数値フィールド（整数化）。
pub fn item_i64(def: &Value, key: &str) -> Option<i64> {
    def.get(key).and_then(|v| v.as_f64()).map(|n| n as i64)
}

/// 定義の数値フィールド（f64 のまま）。
pub fn item_f64(def: &Value, key: &str) -> Option<f64> {
    def.get(key).and_then(|v| v.as_f64())
}

/// 原本 sellPrice(item)（items.ts の SELL_RATE 適用済み価格）。
pub fn sell_price(def: &Value) -> i64 {
    let id = item_str(def, "id").unwrap_or("");
    sell_prices().get(id).copied().unwrap_or(0)
}

/// 原本 recipeById。
pub fn recipe_by_id(id: &Value) -> Option<&'static Value> {
    let id = id.as_str()?;
    recipes()
        .iter()
        .find(|r| r.get("id").and_then(|v| v.as_str()) == Some(id))
}

/// 原本 recipeKind(recipe)（未指定は "craft"）。
pub fn recipe_kind(recipe: &Value) -> String {
    let id = item_str(recipe, "id").unwrap_or("");
    recipe_kinds()
        .get(id)
        .cloned()
        .unwrap_or_else(|| "craft".to_string())
}

// items.ts の steal / 労働定数（原本値そのまま）。
pub const STEAL_SUCCESS_RATE: f64 = 0.4;
pub const STEAL_BALANCE_RATE: f64 = 0.05;
pub const STEAL_MAX_AMOUNT: i64 = 50;
pub const STEAL_TARGET_MIN_COINS: i64 = 50;
pub const STEAL_FINE_AMOUNT: i64 = 20;
pub const STEAL_ACTOR_COOLDOWN_SECONDS: i64 = 600;
pub const STEAL_TARGET_COOLDOWN_SECONDS: i64 = 3600;
pub const THIEF_MASK_BONUS: f64 = 0.15;
pub const WORK_HUNGER_COST: f64 = 10.0;
pub const WORK_REWARD_COINS: i64 = 20;
