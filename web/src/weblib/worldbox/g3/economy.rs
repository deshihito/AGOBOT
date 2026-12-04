//! 原本 lib/worldbox/economy.ts の移植（状態遷移の純粋ロジック）。
//! コインが動く遷移は CoinMovement を返し、適用はブリッジ側が担う。
//! eatItem の効果式は原本 vitals.ts の consumeEffect が正（ここに写す）。

use serde_json::{json, Value};

use super::items::{
    item_by_id, item_by_id_str, item_f64, item_i64, item_str, recipe_by_id, recipes, sell_price,
    STEAL_ACTOR_COOLDOWN_SECONDS, STEAL_BALANCE_RATE, STEAL_FINE_AMOUNT, STEAL_MAX_AMOUNT,
    STEAL_SUCCESS_RATE, STEAL_TARGET_COOLDOWN_SECONDS, STEAL_TARGET_MIN_COINS, THIEF_MASK_BONUS,
};
use super::profile::{add_item, count_item, max_hp_for, remove_item, HP_MAX, HUNGER_MAX};

/// 遷移に伴うコインの移動（ブリッジのオプ材料）。
#[derive(Debug, Clone, PartialEq)]
pub struct CoinMovement {
    pub kind: &'static str, // "spend" | "earn"
    pub amount: i64,
    pub reason: String,
}

pub type Transition<T> = Result<T, &'static str>;

pub struct CoinTransition {
    pub profile: Value,
    pub coin: Option<CoinMovement>,
}

fn clamp_count(v: Option<&Value>) -> Option<i64> {
    match v {
        None => Some(1),
        Some(v) => {
            let n = v.as_f64()?;
            if !n.is_finite() {
                return None;
            }
            let n = n.floor() as i64;
            if (1..=99).contains(&n) {
                Some(n)
            } else {
                None
            }
        }
    }
}

/// ショップで買う。
pub fn buy_item(
    profile: &Value,
    item_id: &Value,
    count_raw: Option<&Value>,
    balance: i64,
    unit_price: Option<f64>,
) -> Transition<CoinTransition> {
    let item = item_by_id(item_id).ok_or("unknown_item")?;
    let count = clamp_count(count_raw).ok_or("invalid_count")?;
    let price = match unit_price {
        Some(p) if p.is_finite() && p > 0.0 => p.floor() as i64,
        _ => item_i64(item, "price").unwrap_or(0),
    };
    let cost = price * count;
    if balance < cost {
        return Err("not_enough_coins");
    }
    Ok(CoinTransition {
        profile: add_item(profile, item_str(item, "id").unwrap_or(""), count),
        coin: Some(CoinMovement {
            kind: "spend",
            amount: cost,
            reason: "shop_buy".to_string(),
        }),
    })
}

/// かばんのアイテムを売る。
pub fn sell_item(
    profile: &Value,
    item_id: &Value,
    count_raw: Option<&Value>,
) -> Transition<CoinTransition> {
    let item = item_by_id(item_id).ok_or("unknown_item")?;
    if item_str(item, "id") == Some("ago_token") {
        return Err("not_sellable");
    }
    let count = clamp_count(count_raw).ok_or("invalid_count")?;
    let removed = remove_item(profile, item_str(item, "id").unwrap_or(""), count)
        .ok_or("not_enough_items")?;
    let has_accessory = removed
        .get("items")
        .and_then(|i| i.get("accessory"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        > 0
        || profile
            .get("items")
            .and_then(|i| i.get("accessory"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            > 0;
    let bonus = if has_accessory { 1.1 } else { 1.0 };
    let amount = (sell_price(item) as f64 * count as f64 * bonus).floor() as i64;
    Ok(CoinTransition {
        profile: removed,
        coin: Some(CoinMovement {
            kind: "earn",
            amount,
            reason: "shop_sale".to_string(),
        }),
    })
}

/// かばんからアイテムを捨てる。
pub fn drop_item(
    profile: &Value,
    item_id: &Value,
    count_raw: Option<&Value>,
) -> Transition<(Value, String, i64)> {
    let item = item_by_id(item_id).ok_or("unknown_item")?;
    let count = clamp_count(count_raw).ok_or("invalid_count")?;
    let id = item_str(item, "id").unwrap_or("").to_string();
    let removed = remove_item(profile, &id, count).ok_or("not_enough_items")?;
    Ok((removed, id, count))
}

// ---------------------------------------------------------- vitals の写し
/// バフ持続（ms）。原本 vitals.ts BUFF_DURATION_MS（カタログ由来）。
fn buff_duration_ms(kind: &str) -> i64 {
    let fallback = if kind == "warm" { 10 } else { 5 };
    for item in super::items::items() {
        if let Some(buff) = item.get("buff") {
            if buff.get("kind").and_then(|v| v.as_str()) == Some(kind) {
                let minutes = buff
                    .get("minutes")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(fallback as f64);
                return (minutes * 60_000.0) as i64;
            }
        }
    }
    fallback * 60_000
}

fn status_list(profile: &Value) -> Vec<Value> {
    profile
        .get("status")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
}

/// vitals.consumeEffect の写し。効果が無ければ None。
pub fn consume_effect(profile: &Value, item_id: &str, now: i64) -> Option<Value> {
    let item = item_by_id_str(item_id)?;
    let hunger = item_f64(item, "hunger");
    let heal = item_f64(item, "heal");
    let cure = item.get("curePoison").and_then(|v| v.as_bool()) == Some(true);
    let buff = item.get("buff");
    if hunger.is_none() && heal.is_none() && !cure && buff.is_none() {
        return None;
    }
    let mut next = profile.clone();
    if cure {
        let kept: Vec<Value> = status_list(&next)
            .into_iter()
            .filter(|e| e.get("kind").and_then(|v| v.as_str()) != Some("poison"))
            .collect();
        set_field(&mut next, "status", Value::Array(kept));
    }
    let cur_hunger = next.get("hunger").and_then(|v| v.as_f64()).unwrap_or(0.0);
    // 原本: Math.min(HUNGER_MAX, next.hunger + item.hunger) - next.hunger
    let hunger_gain = match hunger {
        Some(h) => HUNGER_MAX.min(cur_hunger + h) - cur_hunger,
        None => 0.0,
    };
    let cur_hp = next.get("hp").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let heal_amount = match heal {
        Some(h) => {
            h * if next.get("role").and_then(|v| v.as_str()) == Some("medic") {
                1.5
            } else {
                1.0
            }
        }
        None => 0.0,
    };
    let hp_gain = match heal {
        Some(_) => max_hp_for(&next).min(cur_hp + heal_amount) - cur_hp,
        None => 0.0,
    };
    set_field(
        &mut next,
        "hunger",
        super::profile::js_num(cur_hunger + hunger_gain),
    );
    set_field(&mut next, "hp", super::profile::js_num(cur_hp + hp_gain));
    if let Some(buff) = buff {
        if let Some(kind) = buff.get("kind").and_then(|v| v.as_str()) {
            let mut status: Vec<Value> = status_list(&next)
                .into_iter()
                .filter(|e| e.get("kind").and_then(|v| v.as_str()) != Some(kind))
                .collect();
            status.push(json!({ "kind": kind, "until": now + buff_duration_ms(kind) }));
            set_field(&mut next, "status", Value::Array(status));
        }
    }
    Some(next)
}

fn set_field(profile: &mut Value, key: &str, value: Value) {
    if let Some(obj) = profile.as_object_mut() {
        obj.insert(key.to_string(), value);
    }
}

/// かばんの食事・飲み物を消費する。戻り値: (遷移, アイテム定義)。
pub fn eat_item(profile: &Value, item_id: &Value, now: i64) -> Transition<(CoinTransition, Value)> {
    let item = item_by_id(item_id).ok_or("unknown_item")?;
    let has_effect = item.get("hunger").is_some()
        || item.get("heal").is_some()
        || item.get("curePoison").and_then(|v| v.as_bool()) == Some(true)
        || item.get("buff").is_some();
    if !has_effect {
        return Err("unknown_item");
    }
    let poisoned = status_list(profile)
        .iter()
        .any(|e| e.get("kind").and_then(|v| v.as_str()) == Some("poison"));
    let hunger = profile
        .get("hunger")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let hp = profile.get("hp").and_then(|v| v.as_f64()).unwrap_or(HP_MAX);
    let heal = item_f64(item, "heal");
    let cure = item.get("curePoison").and_then(|v| v.as_bool()) == Some(true);
    if hunger >= HUNGER_MAX && (heal.is_none() || hp >= max_hp_for(profile)) && (!cure || !poisoned)
    {
        return Err("hunger_full");
    }
    let id = item_str(item, "id").unwrap_or("");
    let removed = remove_item(profile, id, 1).ok_or("not_enough_items")?;
    let effected = consume_effect(&removed, id, now).ok_or("unknown_item")?;
    let with_container = match item_str(item, "containerReturn") {
        Some(ret) => add_item(&effected, ret, 1),
        None => effected,
    };
    Ok((
        CoinTransition {
            profile: with_container,
            coin: None,
        },
        item.clone(),
    ))
}

/// 合成する。戻り値: (遷移, レシピ, レアアイテム定義 Option)。
pub fn craft_item(
    profile: &Value,
    recipe_id: &Value,
    rng: &mut dyn FnMut() -> f64,
) -> Transition<(CoinTransition, Value, Option<Value>)> {
    let recipe = recipe_by_id(recipe_id).ok_or("unknown_recipe")?;
    let mut next = profile.clone();
    if let Some(inputs) = recipe.get("inputs").and_then(|v| v.as_object()) {
        for (input_id, need) in inputs {
            let need = need.as_i64().unwrap_or(0);
            next = remove_item(&next, input_id, need).ok_or("not_enough_items")?;
        }
    }
    let output = recipe.get("output").and_then(|v| v.as_str()).unwrap_or("");
    let output_count = recipe
        .get("outputCount")
        .and_then(|v| v.as_i64())
        .unwrap_or(1);
    next = add_item(&next, output, output_count);
    let mut rare = None;
    if let (Some(rare_id), Some(chance)) = (
        recipe.get("rareItem").and_then(|v| v.as_str()),
        recipe.get("rareChance").and_then(|v| v.as_f64()),
    ) {
        if rng() < chance {
            if let Some(def) = item_by_id_str(rare_id) {
                next = add_item(&next, rare_id, 1);
                rare = Some(def.clone());
            }
        }
    }
    Ok((
        CoinTransition {
            profile: next,
            coin: None,
        },
        recipe.clone(),
        rare,
    ))
}

pub const CRAFT_FAILURE_ITEM_ID: &str = "mystery_lump";
pub const CRAFT_MAX_KINDS: usize = 4;
pub const CRAFT_MAX_PER_KIND: i64 = 6;

pub struct CraftFromInputs {
    pub profile: Value,
    pub recipe: Option<Value>,
    pub result_id: String,
    pub rare: Option<Value>,
    pub hint: &'static str, // "exact" | "near" | "far"
    pub matched: bool,
}

/// 自由セット式の合成。
pub fn craft_from_inputs(
    profile: &Value,
    inputs_raw: &Value,
    rng: &mut dyn FnMut() -> f64,
) -> Transition<CraftFromInputs> {
    let Some(obj) = inputs_raw.as_object() else {
        return Err("invalid_request");
    };
    if obj.is_empty() || obj.len() > CRAFT_MAX_KINDS {
        return Err("invalid_request");
    }
    let mut inputs: Vec<(String, i64)> = Vec::new();
    for (id, count_raw) in obj {
        if item_by_id_str(id).is_none() {
            return Err("unknown_item");
        }
        let Some(n) = count_raw
            .as_f64()
            .filter(|n| n.is_finite() && n.fract() == 0.0)
        else {
            return Err("invalid_request");
        };
        let n = n as i64;
        if !(1..=CRAFT_MAX_PER_KIND).contains(&n) {
            return Err("invalid_request");
        }
        inputs.push((id.clone(), n));
    }
    // 完全一致するレシピを探す
    let matched = recipes().iter().find(|recipe| {
        let Some(rinputs) = recipe.get("inputs").and_then(|v| v.as_object()) else {
            return false;
        };
        rinputs.len() == inputs.len()
            && rinputs.iter().all(|(k, v)| {
                inputs
                    .iter()
                    .any(|(id, n)| id == k && *n == v.as_i64().unwrap_or(0))
            })
    });
    if let Some(recipe) = matched {
        let recipe = recipe.clone();
        let (transition, _, rare) = craft_item(
            profile,
            &Value::String(
                recipe
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            ),
            rng,
        )?;
        return Ok(CraftFromInputs {
            profile: transition.profile,
            result_id: recipe
                .get("output")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            recipe: Some(recipe),
            rare,
            hint: "exact",
            matched: true,
        });
    }
    for (id, need) in &inputs {
        if count_item(profile, id) < *need {
            return Err("not_enough_items");
        }
    }
    let mut next = profile.clone();
    for (id, need) in &inputs {
        next = remove_item(&next, id, *need).ok_or("not_enough_items")?;
    }
    next = add_item(&next, CRAFT_FAILURE_ITEM_ID, 1);
    let input_kinds: Vec<&str> = inputs.iter().map(|(id, _)| id.as_str()).collect();
    let near = recipes().iter().any(|recipe| {
        let Some(rinputs) = recipe.get("inputs").and_then(|v| v.as_object()) else {
            return false;
        };
        let shared = rinputs
            .keys()
            .filter(|k| input_kinds.contains(&k.as_str()))
            .count();
        shared as f64 > rinputs.len() as f64 / 2.0
    });
    Ok(CraftFromInputs {
        profile: next,
        recipe: None,
        result_id: CRAFT_FAILURE_ITEM_ID.to_string(),
        rare: None,
        hint: if near { "near" } else { "far" },
        matched: false,
    })
}

// ---------------------------------------------------------------- steal
pub struct StealOutcome {
    pub success: bool,
    pub amount: i64,
    pub actor: Value,
    pub target: Value,
    pub coin: Option<CoinMovement>,
}

/// steal の解決。
pub fn resolve_steal(
    actor: &Value,
    target: &Value,
    now: i64,
    rng: &mut dyn FnMut() -> f64,
    actor_coins: i64,
    target_coins: i64,
) -> Transition<StealOutcome> {
    let actor_at = actor
        .get("stealActorAt")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if now - actor_at < STEAL_ACTOR_COOLDOWN_SECONDS * 1000 {
        return Err("steal_cooldown");
    }
    if target_coins < STEAL_TARGET_MIN_COINS || count_item(target, "guard_charm") > 0 {
        return Err("target_protected");
    }
    let target_at = target
        .get("stealTargetAt")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if now - target_at < STEAL_TARGET_COOLDOWN_SECONDS * 1000 {
        return Err("target_recently_stolen");
    }
    let rate = STEAL_SUCCESS_RATE
        + if count_item(actor, "thief_mask") > 0 {
            THIEF_MASK_BONUS
        } else {
            0.0
        };
    let mut stamped_actor = actor.clone();
    set_field(&mut stamped_actor, "stealActorAt", json!(now));
    let mut stamped_target = target.clone();
    set_field(&mut stamped_target, "stealTargetAt", json!(now));
    if rng() < rate {
        let amount =
            ((target_coins as f64 * STEAL_BALANCE_RATE).floor() as i64).clamp(1, STEAL_MAX_AMOUNT);
        return Ok(StealOutcome {
            success: true,
            amount,
            actor: stamped_actor,
            target: stamped_target,
            coin: None,
        });
    }
    let fine = STEAL_FINE_AMOUNT.min(actor_coins);
    Ok(StealOutcome {
        success: false,
        amount: fine,
        actor: stamped_actor,
        target: stamped_target,
        coin: if fine > 0 {
            Some(CoinMovement {
                kind: "spend",
                amount: fine,
                reason: "steal_fine".to_string(),
            })
        } else {
            None
        },
    })
}
