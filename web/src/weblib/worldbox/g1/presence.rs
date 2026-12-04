//! 原本 web/lib/worldbox/presence.ts の移植（プレゼンス純粋ロジック）。

use serde_json::{json, Value};

use super::mapgen::CoordBounds;
use super::save::is_instance_space;

/// ハートビートが「在席」とみなせる上限（ミリ秒）。
pub const PRESENCE_FRESH_MS: i64 = 10_000;
/// 一度に返すプレイヤー数の上限。
pub const PRESENCE_MAX_PLAYERS: usize = 32;
/// デッドレコニングで外挿してよい上限（秒）。
pub const EXTRAPOLATE_CAP_SEC: f64 = 2.0;
/// 描画位置が予測位置からこの距離以上ずれたら即座に合わせる。
pub const SNAP_DISTANCE: f64 = 6.0;
/// 速度の絶対値上限（タイル/秒）。
const MAX_VELOCITY: f64 = 16.0;
/// 表示名の上限文字数。
pub const PRESENCE_NAME_MAX: usize = 24;
/// 装備称号の上限文字数。
pub const PRESENCE_TITLE_MAX: usize = 12;
/// 移動連続性: 正規の最大移動速度（タイル/秒）。
pub const MAX_MOVE_SPEED: f64 = 10.0;
/// 移動連続性: 許容距離に足す余裕（タイル）。
pub const MOVEMENT_MARGIN_TILES: f64 = 3.0;
/// 移動連続性: 保管位置がこの時間（ミリ秒）より古ければ新規入室として受け入れる。
pub const MOVEMENT_RESET_MS: i64 = 30_000;
/// 移動連続性: プレゼンスが無いときのセーブ基準の許容距離（タイル）。
pub const SAVE_FALLBACK_MAX_TILES: f64 = 12.0;
/// 登録済みワープ対: 着地点の許容誤差（タイル）。
pub const WARP_LANDING_TOLERANCE_TILES: f64 = 2.5;
/// 登録済みワープ対: セーブ基準でのワープ元タイルへの到達範囲（タイル）。
pub const WARP_FALLBACK_SOURCE_REACH_TILES: f64 = 5.0;
/// 近傍限定の間引き半径（タイル）。
pub const PRESENCE_NEAR_RADIUS: f64 = 48.0;

const PRESENCE_COORD_LIMIT: f64 = 1_000_000.0;

fn fallback_bounds() -> CoordBounds {
    CoordBounds {
        min_x: -PRESENCE_COORD_LIMIT,
        max_x: PRESENCE_COORD_LIMIT,
        min_y: -PRESENCE_COORD_LIMIT,
        max_y: PRESENCE_COORD_LIMIT,
    }
}

/// 空間つき位置（移動連続性の判定対象）。
#[derive(Debug, Clone, PartialEq)]
pub struct PositionLike {
    pub x: f64,
    pub y: f64,
    pub space: String,
}

/// 移動連続性の基準（保管位置＋保管時刻）。
#[derive(Debug, Clone, PartialEq)]
pub struct MovementBaseline {
    pub x: f64,
    pub y: f64,
    pub space: String,
    pub ts: i64,
}

struct WarpPair {
    space: &'static str,
    sources: &'static [(f64, f64)],
    landing: (f64, f64),
}

/// 同一空間内のクライアント駆動ワープ（登録済みワープ対）。
/// 値の正は原本 lobby.ts の階段定義（presence.ts が複製して明示）。
const SAME_SPACE_WARPS: &[WarpPair] = &[
    WarpPair {
        space: "lobby",
        sources: &[(17.0, 29.0), (18.0, 29.0)],
        landing: (17.5, 60.5),
    },
    WarpPair {
        space: "lobby",
        sources: &[(17.0, 62.0), (18.0, 62.0)],
        landing: (17.5, 27.5),
    },
    WarpPair {
        space: "lobby",
        sources: &[(187.0, 127.0), (188.0, 127.0)],
        landing: (199.5, 128.5),
    },
    WarpPair {
        space: "lobby",
        sources: &[(199.0, 130.0), (200.0, 130.0)],
        landing: (187.5, 125.5),
    },
];

fn dist(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    (x1 - x2).hypot(y1 - y2)
}

/// 登録済みワープ対による正当な不連続か。
pub fn is_registered_warp_jump(
    baseline: &PositionLike,
    next: &PositionLike,
    reach_tiles: f64,
) -> bool {
    if baseline.space != next.space {
        return false;
    }
    for warp in SAME_SPACE_WARPS {
        if warp.space != next.space {
            continue;
        }
        if dist(next.x, next.y, warp.landing.0, warp.landing.1) > WARP_LANDING_TOLERANCE_TILES {
            continue;
        }
        for src in warp.sources {
            if dist(baseline.x, baseline.y, src.0 + 0.5, src.1 + 0.5) <= reach_tiles {
                return true;
            }
        }
    }
    false
}

/// 移動連続性の判定（時刻基準）。true = 受け入れる。
pub fn check_movement_continuity(
    baseline: Option<&MovementBaseline>,
    next: &PositionLike,
    now: i64,
) -> bool {
    let Some(baseline) = baseline else {
        return true;
    };
    if baseline.space != next.space {
        return true;
    }
    if now - baseline.ts >= MOVEMENT_RESET_MS {
        return true;
    }
    let elapsed_sec = ((now - baseline.ts) as f64 / 1000.0).max(0.0);
    let allowed = MAX_MOVE_SPEED * elapsed_sec + MOVEMENT_MARGIN_TILES;
    let d = dist(next.x, next.y, baseline.x, baseline.y);
    if d <= allowed {
        return true;
    }
    is_registered_warp_jump(
        &PositionLike {
            x: baseline.x,
            y: baseline.y,
            space: baseline.space.clone(),
        },
        next,
        allowed,
    )
}

/// 移動連続性の判定（セーブ基準・固定距離）。true = 受け入れる。
pub fn check_save_fallback_continuity(saved: Option<&PositionLike>, next: &PositionLike) -> bool {
    let Some(saved) = saved else { return true };
    if saved.space != next.space {
        return true;
    }
    let d = dist(next.x, next.y, saved.x, saved.y);
    if d <= SAVE_FALLBACK_MAX_TILES {
        return true;
    }
    is_registered_warp_jump(saved, next, WARP_FALLBACK_SOURCE_REACH_TILES)
}

/// 空間の指定として解釈する。不正な値はワールドに寄せる。
pub fn sanitize_presence_space(raw: Option<&Value>) -> String {
    match raw.and_then(|v| v.as_str()) {
        Some(s @ ("lobby" | "lobby2" | "lobby3" | "tent")) => s.to_string(),
        Some(s) if is_instance_space(s) => s.to_string(),
        _ => "world".to_string(),
    }
}

/// ハートビート（検証・整形済み）。
#[derive(Debug, Clone, PartialEq)]
pub struct Heartbeat {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// 向き: 左 -1 / 右 1。
    pub face: i64,
    pub space: String,
    pub role: String,
    pub rank: i64,
    pub party: String,
    pub title: Option<String>,
    pub sit: bool,
    pub tab: Option<String>,
    pub tab_at: Option<i64>,
}

impl Heartbeat {
    /// 保存・応答用の JSON（原本のオブジェクト形。任意項目は有るときだけ）。
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("name".into(), json!(self.name));
        map.insert("x".into(), json!(self.x));
        map.insert("y".into(), json!(self.y));
        map.insert("vx".into(), json!(self.vx));
        map.insert("vy".into(), json!(self.vy));
        map.insert("face".into(), json!(self.face));
        map.insert("space".into(), json!(self.space));
        map.insert("role".into(), json!(self.role));
        map.insert("rank".into(), json!(self.rank));
        map.insert("party".into(), json!(self.party));
        if let Some(title) = &self.title {
            map.insert("title".into(), json!(title));
        }
        if self.sit {
            map.insert("sit".into(), json!(true));
        }
        if let Some(tab) = &self.tab {
            map.insert("tab".into(), json!(tab));
        }
        if let Some(tab_at) = self.tab_at {
            map.insert("tabAt".into(), json!(tab_at));
        }
        Value::Object(map)
    }

    pub fn position(&self) -> PositionLike {
        PositionLike {
            x: self.x,
            y: self.y,
            space: self.space.clone(),
        }
    }
}

/// 保存済みプレゼンス1件。
#[derive(Debug, Clone, PartialEq)]
pub struct PresenceEntry {
    pub heartbeat: Heartbeat,
    /// 所有者キーから作る不透明な短い ID。
    pub id: String,
    /// サーバー受信時刻（ミリ秒）。
    pub ts: i64,
    /// サーバー側テレポートの時刻。
    pub tp_ts: Option<i64>,
}

impl PresenceEntry {
    pub fn baseline(&self) -> MovementBaseline {
        MovementBaseline {
            x: self.heartbeat.x,
            y: self.heartbeat.y,
            space: self.heartbeat.space.clone(),
            ts: self.ts,
        }
    }
}

/// 所有者キー → 不透明な短い ID（FNV-1a ハッシュ、UTF-16 コード単位）。
pub fn presence_id_for(owner_key: &str) -> String {
    let mut h: i32 = 0x811c9dc5_u32 as i32;
    for unit in owner_key.encode_utf16() {
        h ^= unit as i32;
        h = h.wrapping_mul(0x01000193);
    }
    format!("{:08x}", h as u32)
}

fn clamp_num(v: f64, min: f64, max: f64) -> f64 {
    v.max(min).min(max)
}

/// JS の String.prototype.slice(0, n)（UTF-16 コード単位で切る）。
pub fn slice_utf16(s: &str, n: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

/// 制御文字を空白へ置換する（原本の /[\u0000-\u001f\u007f]/g → " "）。
pub fn replace_control_chars(s: &str) -> String {
    s.chars()
        .map(|c| {
            if (c as u32) <= 0x1f || (c as u32) == 0x7f {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn sanitize_name(raw: Option<&Value>) -> String {
    let Some(s) = raw.and_then(|v| v.as_str()) else {
        return String::new();
    };
    slice_utf16(replace_control_chars(s).trim(), PRESENCE_NAME_MAX)
}

fn sanitize_title(raw: Option<&Value>) -> String {
    let Some(s) = raw.and_then(|v| v.as_str()) else {
        return String::new();
    };
    slice_utf16(replace_control_chars(s).trim(), PRESENCE_TITLE_MAX)
}

fn num_field(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_f64()).filter(|n| n.is_finite())
}

/// ハートビート body を検証・整形する。位置が数値でなければ None。
pub fn sanitize_heartbeat(raw: &Value, bounds: &CoordBounds) -> Option<Heartbeat> {
    if !raw.is_object() {
        return None;
    }
    let x = num_field(raw.get("x"))?;
    let y = num_field(raw.get("y"))?;
    let vel = |v: Option<&Value>| match num_field(v) {
        Some(n) => clamp_num(n, -MAX_VELOCITY, MAX_VELOCITY),
        None => 0.0,
    };
    let title = sanitize_title(raw.get("title"));
    let role = match raw.get("role").and_then(|v| v.as_str()) {
        Some(r @ ("blade" | "guard" | "scout" | "miner" | "medic" | "teleporter")) => r.to_string(),
        _ => "free".to_string(),
    };
    let rank = match num_field(raw.get("rank")) {
        Some(n) => (n.floor() as i64).clamp(1, 5),
        None => 1,
    };
    let party = raw
        .get("party")
        .and_then(|v| v.as_str())
        .map(|s| slice_utf16(s, 48))
        .unwrap_or_default();
    let tab = raw
        .get("tab")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| slice_utf16(s, 64));
    let tab_at = num_field(raw.get("tabAt"))
        .filter(|n| *n > 0.0)
        .map(|n| n as i64);
    Some(Heartbeat {
        name: sanitize_name(raw.get("name")),
        x: clamp_num(x, bounds.min_x, bounds.max_x),
        y: clamp_num(y, bounds.min_y, bounds.max_y),
        vx: vel(raw.get("vx")),
        vy: vel(raw.get("vy")),
        face: if raw.get("face").and_then(|v| v.as_f64()) == Some(-1.0) {
            -1
        } else {
            1
        },
        space: sanitize_presence_space(raw.get("space")),
        role,
        rank,
        party,
        title: if title.is_empty() { None } else { Some(title) },
        sit: raw.get("sit") == Some(&Value::Bool(true)),
        tab,
        tab_at,
    })
}

/// タブ世代の判定。true = incoming を受理してよい。
pub fn tab_accept(
    stored: Option<&PresenceEntry>,
    incoming_tab: Option<&str>,
    incoming_tab_at: Option<i64>,
    now: i64,
) -> bool {
    let (Some(tab), Some(tab_at)) = (incoming_tab, incoming_tab_at) else {
        return true;
    };
    let Some(stored) = stored else { return true };
    if !is_fresh_presence(stored, now) {
        return true;
    }
    let (Some(stored_tab), Some(stored_tab_at)) = (&stored.heartbeat.tab, stored.heartbeat.tab_at)
    else {
        return true;
    };
    if stored_tab == tab {
        return true;
    }
    if tab_at != stored_tab_at {
        return tab_at > stored_tab_at;
    }
    tab > stored_tab.as_str()
}

/// bot_kv に保存された1件をエントリへ戻す。壊れていれば None。
pub fn parse_presence_entry(id: &str, raw: &Value) -> Option<PresenceEntry> {
    let data: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    if !data.is_object() {
        return None;
    }
    let ts = num_field(data.get("ts"))? as i64;
    let hb = sanitize_heartbeat(&data, &fallback_bounds())?;
    let tp_ts = num_field(data.get("tpTs"))
        .filter(|n| *n > 0.0)
        .map(|n| n as i64);
    Some(PresenceEntry {
        heartbeat: hb,
        id: id.to_string(),
        ts,
        tp_ts,
    })
}

/// サーバー時刻とクライアント時刻のずれ（ミリ秒）の推定。
pub fn clock_offset_estimate(server_now: f64, client_before: f64, client_after: f64) -> f64 {
    server_now - (client_before + client_after) / 2.0
}

/// 鮮度判定（未来時刻の多少のずれは許容する）。
pub fn is_fresh_presence(entry: &PresenceEntry, now: i64) -> bool {
    entry.ts <= now + 5_000 && now - entry.ts <= PRESENCE_FRESH_MS
}

/// 表示対象の選別: 新鮮な他者だけを新しい順に並べ、上限で切る。
pub fn select_visible_players(
    entries: Vec<PresenceEntry>,
    self_id: Option<&str>,
    now: i64,
    limit: usize,
    space: Option<&str>,
) -> Vec<PresenceEntry> {
    let mut visible: Vec<PresenceEntry> = entries
        .into_iter()
        .filter(|e| Some(e.id.as_str()) != self_id && is_fresh_presence(e, now))
        .filter(|e| space.is_none_or(|s| e.heartbeat.space == s))
        .collect();
    visible.sort_by_key(|e| std::cmp::Reverse(e.ts));
    visible.truncate(limit);
    visible
}

/// ワールド空間では自分の近傍だけを返す（近い順、上限まで）。
pub fn thin_presence_near(
    entries: Vec<PresenceEntry>,
    self_entry: Option<&PresenceEntry>,
    radius: f64,
    limit: usize,
) -> Vec<PresenceEntry> {
    let Some(self_entry) = self_entry else {
        return entries.into_iter().take(limit).collect();
    };
    let mut with_dist: Vec<(f64, PresenceEntry)> = entries
        .into_iter()
        .map(|e| {
            (
                dist(
                    e.heartbeat.x,
                    e.heartbeat.y,
                    self_entry.heartbeat.x,
                    self_entry.heartbeat.y,
                ),
                e,
            )
        })
        .filter(|(d, _)| *d <= radius)
        .collect();
    with_dist.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.ts.cmp(&a.1.ts))
    });
    with_dist.into_iter().take(limit).map(|(_, e)| e).collect()
}

/// デッドレコニング: 最終ハートビート位置を速度で外挿する。
pub fn predict_position(entry: &PresenceEntry, now: i64, bounds: &CoordBounds) -> (f64, f64) {
    let dt = clamp_num((now - entry.ts) as f64 / 1000.0, 0.0, EXTRAPOLATE_CAP_SEC);
    (
        clamp_num(
            entry.heartbeat.x + entry.heartbeat.vx * dt,
            bounds.min_x,
            bounds.max_x,
        ),
        clamp_num(
            entry.heartbeat.y + entry.heartbeat.vy * dt,
            bounds.min_y,
            bounds.max_y,
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(owner: &str, x: f64, y: f64, ts: i64) -> PresenceEntry {
        let hb = sanitize_heartbeat(
            &json!({ "name": "p", "x": x, "y": y, "space": "world" }),
            &fallback_bounds(),
        )
        .unwrap();
        PresenceEntry {
            heartbeat: hb,
            id: presence_id_for(owner),
            ts,
            tp_ts: None,
        }
    }

    #[test]
    fn presence_id_is_fnv1a_hex() {
        // FNV-1a("a") = 0xe40c292c
        assert_eq!(presence_id_for("a"), "e40c292c");
        assert_eq!(presence_id_for("discord:42").len(), 8);
    }

    #[test]
    fn heartbeat_sanitizes_and_clamps() {
        let hb = sanitize_heartbeat(
            &json!({ "x": 5, "y": 6, "vx": 99, "face": -1, "role": "bad", "rank": 9, "space": "lobby" }),
            &CoordBounds { min_x: 0.0, max_x: 10.0, min_y: 0.0, max_y: 10.0 },
        )
        .unwrap();
        assert_eq!(hb.vx, 16.0);
        assert_eq!(hb.face, -1);
        assert_eq!(hb.role, "free");
        assert_eq!(hb.rank, 5);
        assert_eq!(hb.space, "lobby");
        assert!(sanitize_heartbeat(&json!({ "x": "a", "y": 1 }), &fallback_bounds()).is_none());
    }

    #[test]
    fn movement_continuity_rejects_teleport() {
        let base = MovementBaseline {
            x: 0.0,
            y: 0.0,
            space: "world".into(),
            ts: 1_000,
        };
        let far = PositionLike {
            x: 500.0,
            y: 0.0,
            space: "world".into(),
        };
        assert!(!check_movement_continuity(Some(&base), &far, 2_000));
        let near = PositionLike {
            x: 5.0,
            y: 0.0,
            space: "world".into(),
        };
        assert!(check_movement_continuity(Some(&base), &near, 2_000));
        // 空間が変われば常に許可。
        let other = PositionLike {
            x: 500.0,
            y: 0.0,
            space: "lobby".into(),
        };
        assert!(check_movement_continuity(Some(&base), &other, 2_000));
        // 古い基準はリセット。
        assert!(check_movement_continuity(Some(&base), &far, 31_000));
    }

    #[test]
    fn visible_players_filters_self_and_stale() {
        let now = 100_000;
        let entries = vec![
            entry("discord:1", 0.0, 0.0, now),
            entry("discord:2", 1.0, 0.0, now),
            entry("discord:3", 2.0, 0.0, now - 60_000),
        ];
        let self_id = presence_id_for("discord:1");
        let visible = select_visible_players(entries, Some(&self_id), now, 32, Some("world"));
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, presence_id_for("discord:2"));
    }
}
