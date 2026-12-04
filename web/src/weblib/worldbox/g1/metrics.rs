//! 原本 web/lib/worldbox/metrics.ts の移植（計測基盤・純粋ロジック）。

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct DayMetrics {
    pub date: String,
    /// その日に活動した所有者キー（上限つき）。
    pub dau: Vec<String>,
    /// 同時接続の最大値。
    pub peak: i64,
    pub blocks_placed: i64,
    pub harvests: i64,
    pub chats_near: i64,
    pub chats_global: i64,
    pub chats_union: i64,
    pub guild_shop_volume: i64,
    /// その日にユニオンに所属していたプレイヤー数（DAU のうち）。
    pub union_members: i64,
}

impl DayMetrics {
    pub fn to_json(&self) -> Value {
        json!({
            "date": self.date,
            "dau": self.dau,
            "peak": self.peak,
            "blocksPlaced": self.blocks_placed,
            "harvests": self.harvests,
            "chatsNear": self.chats_near,
            "chatsGlobal": self.chats_global,
            "chatsUnion": self.chats_union,
            "guildShopVolume": self.guild_shop_volume,
            "unionMembers": self.union_members,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserFirstSteps {
    pub first_at: i64,
    pub gather_at: Option<i64>,
    pub place_at: Option<i64>,
    pub lobby_at: Option<i64>,
}

impl UserFirstSteps {
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("firstAt".into(), json!(self.first_at));
        if let Some(v) = self.gather_at {
            map.insert("gatherAt".into(), json!(v));
        }
        if let Some(v) = self.place_at {
            map.insert("placeAt".into(), json!(v));
        }
        if let Some(v) = self.lobby_at {
            map.insert("lobbyAt".into(), json!(v));
        }
        Value::Object(map)
    }
}

pub const METRICS_DAU_CAP: usize = 2000;
pub const FUNNEL_WINDOW_MS: i64 = 5 * 60 * 1000;

pub fn empty_day_metrics(date: &str) -> DayMetrics {
    DayMetrics {
        date: date.to_string(),
        dau: Vec::new(),
        peak: 0,
        blocks_placed: 0,
        harvests: 0,
        chats_near: 0,
        chats_global: 0,
        chats_union: 0,
        guild_shop_volume: 0,
        union_members: 0,
    }
}

fn num(v: Option<&Value>) -> i64 {
    match v.and_then(|v| v.as_f64()) {
        Some(n) if n.is_finite() && n > 0.0 => n.floor() as i64,
        _ => 0,
    }
}

fn as_data(raw: &Value) -> Option<Value> {
    match raw {
        Value::String(s) => serde_json::from_str(s).ok(),
        other => Some(other.clone()),
    }
}

/// 原本 parseDayMetrics。
pub fn parse_day_metrics(raw: &Value, date: &str) -> DayMetrics {
    let mut out = empty_day_metrics(date);
    let Some(data) = as_data(raw) else { return out };
    if !data.is_object() {
        return out;
    }
    if let Some(dau) = data.get("dau").and_then(|v| v.as_array()) {
        out.dau = dau
            .iter()
            .filter_map(|k| k.as_str().map(str::to_string))
            .take(METRICS_DAU_CAP)
            .collect();
    }
    out.peak = num(data.get("peak"));
    out.blocks_placed = num(data.get("blocksPlaced"));
    out.harvests = num(data.get("harvests"));
    out.chats_near = num(data.get("chatsNear"));
    out.chats_global = num(data.get("chatsGlobal"));
    out.chats_union = num(data.get("chatsUnion"));
    out.guild_shop_volume = num(data.get("guildShopVolume"));
    out.union_members = num(data.get("unionMembers"));
    out
}

/// 原本 parseUserFirstSteps。
pub fn parse_user_first_steps(raw: &Value) -> Option<UserFirstSteps> {
    let data = as_data(raw)?;
    if !data.is_object() {
        return None;
    }
    let first = data.get("firstAt").and_then(|v| v.as_f64())?;
    if !first.is_finite() || first <= 0.0 {
        return None;
    }
    let step = |key: &str| match data.get(key).and_then(|v| v.as_f64()) {
        Some(n) if n.is_finite() && n > 0.0 => Some(n.floor() as i64),
        _ => None,
    };
    Some(UserFirstSteps {
        first_at: first.floor() as i64,
        gather_at: step("gatherAt"),
        place_at: step("placeAt"),
        lobby_at: step("lobbyAt"),
    })
}

/// 原本 dayKeyOf（UTC の YYYY-MM-DD）。
pub fn day_key_of(now_ms: i64) -> String {
    let days = now_ms.div_euclid(86_400_000);
    let (y, m, d) = crate::weblib::civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 初回5分ファネルの到達率。
#[derive(Debug, Clone, PartialEq)]
pub struct FunnelRates {
    pub users: i64,
    pub gather: f64,
    pub place: f64,
    pub lobby: f64,
}

pub fn funnel_rates(users: &[UserFirstSteps]) -> FunnelRates {
    let n = users.len() as i64;
    if n == 0 {
        return FunnelRates {
            users: 0,
            gather: 0.0,
            place: 0.0,
            lobby: 0.0,
        };
    }
    let within = |at: Option<i64>, base: i64| -> i64 {
        match at {
            Some(at) if at - base <= FUNNEL_WINDOW_MS => 1,
            _ => 0,
        }
    };
    let (mut gather, mut place, mut lobby) = (0_i64, 0_i64, 0_i64);
    for u in users {
        gather += within(u.gather_at, u.first_at);
        place += within(u.place_at, u.first_at);
        lobby += within(u.lobby_at, u.first_at);
    }
    let n_f = n as f64;
    FunnelRates {
        users: n,
        gather: gather as f64 / n_f,
        place: place as f64 / n_f,
        lobby: lobby as f64 / n_f,
    }
}

/// 7日継続率: dayA の DAU のうち dayB にもいた割合。dayA が空なら None。
pub fn retention_rate(day_a: &DayMetrics, day_b: &DayMetrics) -> Option<f64> {
    if day_a.dau.is_empty() {
        return None;
    }
    let set_b: std::collections::HashSet<&str> = day_b.dau.iter().map(String::as_str).collect();
    let kept = day_a
        .dau
        .iter()
        .filter(|k| set_b.contains(k.as_str()))
        .count();
    Some(kept as f64 / day_a.dau.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_key_is_utc() {
        assert_eq!(day_key_of(0), "1970-01-01");
        // 2026-01-01T00:00:00Z
        assert_eq!(day_key_of(1_767_225_600_000), "2026-01-01");
    }

    #[test]
    fn funnel_and_retention() {
        let users = vec![
            UserFirstSteps {
                first_at: 0,
                gather_at: Some(60_000),
                place_at: None,
                lobby_at: Some(400_000),
            },
            UserFirstSteps {
                first_at: 0,
                gather_at: None,
                place_at: None,
                lobby_at: None,
            },
        ];
        let f = funnel_rates(&users);
        assert_eq!(f.users, 2);
        assert_eq!(f.gather, 0.5);
        assert_eq!(f.lobby, 0.0);
        let mut a = empty_day_metrics("2026-01-01");
        a.dau = vec!["x".into(), "y".into()];
        let mut b = empty_day_metrics("2026-01-08");
        b.dau = vec!["x".into()];
        assert_eq!(retention_rate(&a, &b), Some(0.5));
    }
}
