//! 原本 web/lib/worldbox/ の小物純粋ロジック（rng / weather / seasons /
//! daynight / acl / move の g2 必要範囲）。

use super::mapgen::{is_solid_map_tile, world_tile_at, T_WATER};

// ---------------------------------------------------------------- rng.ts
/// 原本 makeRng（mulberry32）。
pub struct Rng {
    s: i32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { s: seed as i32 }
    }

    /// 次の [0, 1) の値。
    pub fn next_f64(&mut self) -> f64 {
        self.s = self.s.wrapping_add(0x6d2b79f5);
        let mut t = (self.s ^ ((self.s as u32 >> 15) as i32)).wrapping_mul(1 | self.s);
        t = (t.wrapping_add((t ^ ((t as u32 >> 7) as i32)).wrapping_mul(61 | t))) ^ t;
        ((t ^ ((t as u32 >> 14) as i32)) as u32) as f64 / 4294967296.0
    }
}

// ---------------------------------------------------------------- weather.ts
pub const WEATHER_PERIOD_SEC: i64 = 360;
pub const RAIN_CROP_GROWTH_MULT: f64 = 0.75;

/// 原本 weatherAt（"clear" | "rain"）。
pub fn weather_at(unix_sec: i64) -> &'static str {
    let idx = (unix_sec as f64 / WEATHER_PERIOD_SEC as f64).floor() as i64;
    let mut h = idx as i32;
    h = (h ^ ((h as u32 >> 15) as i32)).wrapping_mul(2246822519u32 as i32);
    h ^= (h as u32 >> 13) as i32;
    h = h.wrapping_mul(3266489917u32 as i32);
    h ^= (h as u32 >> 16) as i32;
    if ((h as u32) as f64) / 4294967296.0 < 0.35 {
        "rain"
    } else {
        "clear"
    }
}

/// 原本 weatherGrowthMult。
pub fn weather_growth_mult(unix_sec: i64) -> f64 {
    if weather_at(unix_sec) == "rain" {
        RAIN_CROP_GROWTH_MULT
    } else {
        1.0
    }
}

// ---------------------------------------------------------------- seasons.ts
pub const SEASON_IDS: [&str; 4] = ["spring", "summer", "autumn", "winter"];
pub const SEASON_LENGTH_MS: i64 = 7 * 24 * 3600 * 1000;

/// 原本 seasonIndexOf。
pub fn season_index_of(now: i64) -> i64 {
    ((now as f64 / SEASON_LENGTH_MS as f64).floor() as i64) % 4
}

/// 原本 seasonGrowthMult（cropSeason は season 文字列 or None）。
pub fn season_growth_mult(crop_season: Option<&str>, now: i64) -> f64 {
    let Some(season) = crop_season else {
        return 1.0;
    };
    let cur = season_index_of(now);
    let pref = SEASON_IDS
        .iter()
        .position(|s| *s == season)
        .map(|p| p as i64);
    let Some(pref) = pref else { return 1.0 };
    let diff = (cur - pref + 4) % 4;
    if diff == 0 {
        0.7
    } else if diff == 2 {
        1.4
    } else {
        1.0
    }
}

// ---------------------------------------------------------------- daynight.ts
pub const DAY_CYCLE_SEC: f64 = 240.0;

/// 原本 phaseAtTime。
pub fn phase_at_time(unix_sec: f64) -> f64 {
    let t = (unix_sec / DAY_CYCLE_SEC) % 1.0;
    if t < 0.0 {
        t + 1.0
    } else {
        t
    }
}

/// 原本 nightAmount。
pub fn night_amount(t: f64) -> f64 {
    if t < 0.18 || t > 0.9 {
        return 1.0;
    }
    if t > 0.24 && t < 0.8 {
        return 0.0;
    }
    if t <= 0.24 {
        return 1.0 - (t - 0.18) / 0.06;
    }
    (t - 0.8) / 0.1
}

/// 原本 isNightPhase。
pub fn is_night_phase(t: f64) -> bool {
    night_amount(t) > 0.5
}

// ---------------------------------------------------------------- acl.ts
/// 原本 parseAccessScope（不正値は "public"）。
pub fn parse_access_scope(raw: Option<&str>) -> &'static str {
    match raw {
        Some("union") => "union",
        Some("owner") => "owner",
        _ => "public",
    }
}

/// 原本 isAccessScope。
pub fn is_access_scope(raw: Option<&str>) -> bool {
    matches!(raw, Some("public") | Some("union") | Some("owner"))
}

/// 原本 canAccessScope の引数。
pub struct AccessContext<'a> {
    pub actor_id: &'a str,
    pub owner_id: &'a str,
    pub actor_nation_id: Option<&'a str>,
    pub owner_nation_id: Option<&'a str>,
}

/// 原本 canAccessScope（scope は parse 済み文字列、未設定は "public"）。
pub fn can_access_scope(scope: &str, ctx: &AccessContext) -> bool {
    if scope == "public" {
        return true;
    }
    if ctx.actor_id == ctx.owner_id {
        return true;
    }
    if scope == "owner" {
        return false;
    }
    ctx.actor_nation_id.is_some() && ctx.actor_nation_id == ctx.owner_nation_id
}

// ---------------------------------------------------------------- move.ts
pub const PLAYER_RADIUS: f64 = 0.32;

fn is_solid_for(tx: i64, ty: i64, swim: bool) -> bool {
    let id = world_tile_at(tx, ty);
    if swim && id == T_WATER {
        return false;
    }
    is_solid_map_tile(id)
}

/// 原本 circleHitsSolid（ワールドタイル源版）。
pub fn circle_hits_solid_world(cx: f64, cy: f64, r: f64, swim: bool) -> bool {
    let x0 = (cx - r).floor() as i64;
    let x1 = (cx + r).floor() as i64;
    let y0 = (cy - r).floor() as i64;
    let y1 = (cy + r).floor() as i64;
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            if !is_solid_for(tx, ty, swim) {
                continue;
            }
            let closest_x = (tx as f64).max((tx as f64 + 1.0).min(cx));
            let closest_y = (ty as f64).max((ty as f64 + 1.0).min(cy));
            let dx = cx - closest_x;
            let dy = cy - closest_y;
            if dx * dx + dy * dy < r * r {
                return true;
            }
        }
    }
    false
}

/// 原本 canStandAt（ワールドタイル源版）。
pub fn can_stand_at_world(x: f64, y: f64, swim: bool) -> bool {
    !circle_hits_solid_world(x, y, PLAYER_RADIUS, swim)
}

/// 原本 findFreeNear（ワールドタイル源版）。
pub fn find_free_near_world(x: f64, y: f64, swim: bool) -> (f64, f64) {
    if can_stand_at_world(x, y, swim) {
        return (x, y);
    }
    for ring in 1..=8i64 {
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dy.abs()) != ring {
                    continue;
                }
                let cx = x + dx as f64;
                let cy = y + dy as f64;
                if can_stand_at_world(cx, cy, swim) {
                    return (cx, cy);
                }
            }
        }
    }
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_deterministic() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..5 {
            assert_eq!(a.next_f64(), b.next_f64());
        }
    }

    #[test]
    fn acl_rules() {
        let ctx = AccessContext {
            actor_id: "a",
            owner_id: "b",
            actor_nation_id: Some("n1"),
            owner_nation_id: Some("n1"),
        };
        assert!(can_access_scope("public", &ctx));
        assert!(can_access_scope("union", &ctx));
        assert!(!can_access_scope("owner", &ctx));
    }
}
