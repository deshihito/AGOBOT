//! プレゼンス（他プレイヤーの位置共有）と遠隔描画トラック（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/presence.ts + remote.ts。
//! REST のみで成立させる（WS 中継は Next 外の別プロセスで、Rust サーバーに
//! は無いため、原本でも WS 不健全時は REST ポーリングが正になる）。

use serde_json::Value;

use crate::wb_mapgen::CoordBounds;

/// エントリの鮮度（ミリ秒）。
pub const PRESENCE_FRESH_MS: f64 = 10_000.0;
/// 同時表示する他プレイヤーの上限。
pub const PRESENCE_MAX_PLAYERS: usize = 32;
/// 予測の上限（秒）。
pub const EXTRAPOLATE_CAP_SEC: f64 = 2.0;
/// 近傍限定の間引き半径（タイル）。間引き自体はサーバー側 GET が行うため
/// クライアントでは定数のみ原本と揃える。
#[allow(dead_code)]
pub const PRESENCE_NEAR_RADIUS: f64 = 48.0;

/// プレゼンスの1件（サーバーが返す形）。
#[derive(Debug, Clone, PartialEq)]
pub struct PresenceEntry {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// 向き: 左 -1 / 右 1。
    pub face: i32,
    pub space: String,
    pub role: Option<String>,
    pub rank: Option<i64>,
    pub party: Option<String>,
    pub sit: bool,
    pub title: Option<String>,
    /// サーバー受信時刻（ミリ秒）。
    pub ts: f64,
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|n| n.as_f64())
}

fn clamp_num(v: f64, lo: f64, hi: f64) -> f64 {
    if !v.is_finite() {
        return lo;
    }
    v.clamp(lo, hi)
}

/// サーバー応答の players 配列の1件を解釈する（sanitizeHeartbeat 相当の
/// 要点: 数値の有限性と座標クランプ、space の正規化）。
pub fn parse_presence_entry(raw: &Value) -> Option<PresenceEntry> {
    let id = raw.get("id")?.as_str()?.to_string();
    let ts = num(raw, "ts")?;
    if !ts.is_finite() {
        return None;
    }
    let bounds = crate::wb_mapgen::world_bounds();
    let x = clamp_num(num(raw, "x")?, bounds.min_x, bounds.max_x);
    let y = clamp_num(num(raw, "y")?, bounds.min_y, bounds.max_y);
    let vx = clamp_num(num(raw, "vx").unwrap_or(0.0), -10.0, 10.0);
    let vy = clamp_num(num(raw, "vy").unwrap_or(0.0), -10.0, 10.0);
    let face = if num(raw, "face").unwrap_or(1.0) < 0.0 {
        -1
    } else {
        1
    };
    let space_raw = raw.get("space").and_then(|s| s.as_str()).unwrap_or("");
    let space = sanitize_presence_space(space_raw).to_string();
    let name = raw
        .get("name")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .chars()
        .take(24)
        .collect();
    Some(PresenceEntry {
        id,
        name,
        x,
        y,
        vx,
        vy,
        face,
        space,
        role: raw
            .get("role")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string()),
        rank: raw.get("rank").and_then(|n| n.as_i64()),
        party: raw
            .get("party")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string()),
        sit: raw.get("sit").and_then(|b| b.as_bool()).unwrap_or(false),
        title: raw
            .get("title")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string()),
        ts,
    })
}

/// 空間の指定として解釈する。不正な値はワールドに寄せる。
pub fn sanitize_presence_space(raw: &str) -> &str {
    match raw {
        "lobby" | "lobby2" | "lobby3" | "tent" => raw,
        _ => {
            // インスタンス空間 cave|ruins|dungeon:<x>,<y>:<n>
            let valid = (|| {
                let (kind, rest) = raw.split_once(':')?;
                if !matches!(kind, "cave" | "ruins" | "dungeon") {
                    return None;
                }
                let (coords, n) = rest.rsplit_once(':')?;
                let (xs, ys) = coords.split_once(',')?;
                xs.parse::<i64>().ok()?;
                ys.parse::<i64>().ok()?;
                if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                Some(())
            })();
            if valid.is_some() {
                raw
            } else {
                "world"
            }
        }
    }
}

/// サーバー時刻とクライアント時刻のずれ（ミリ秒）の推定。
pub fn clock_offset_estimate(server_now: f64, client_before: f64, client_after: f64) -> f64 {
    server_now - (client_before + client_after) / 2.0
}

/// 鮮度判定（未来時刻の多少のずれは許容する）。
pub fn is_fresh_presence(entry: &PresenceEntry, now: f64) -> bool {
    entry.ts <= now + 5_000.0 && now - entry.ts <= PRESENCE_FRESH_MS
}

/// エントリの予測位置（速度で外挿し、上限と範囲でクランプ）。
pub fn predict_position(entry: &PresenceEntry, now: f64, bounds: &CoordBounds) -> (f64, f64) {
    let dt = ((now - entry.ts) / 1000.0).clamp(0.0, EXTRAPOLATE_CAP_SEC);
    (
        (entry.x + entry.vx * dt).clamp(bounds.min_x, bounds.max_x),
        (entry.y + entry.vy * dt).clamp(bounds.min_y, bounds.max_y),
    )
}

/// 表示対象の選別: 新鮮な他者だけを新しい順に並べ、上限で切る。
pub fn select_visible_players(
    entries: &[PresenceEntry],
    self_id: Option<&str>,
    now: f64,
    space: Option<&str>,
) -> Vec<PresenceEntry> {
    let mut out: Vec<PresenceEntry> = entries
        .iter()
        .filter(|e| Some(e.id.as_str()) != self_id && is_fresh_presence(e, now))
        .filter(|e| space.is_none() || e.space == space.unwrap())
        .cloned()
        .collect();
    out.sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(PRESENCE_MAX_PLAYERS);
    out
}

// ---------------------------------------------------------------- 遠隔トラック

/// この距離（タイル）を超える更新はワープとみなして即座に合わせる。
pub const REMOTE_SNAP_DISTANCE: f64 = 8.0;
/// バネの追従時間（秒）。
pub const REMOTE_SMOOTH_TIME_SEC: f64 = 0.16;

/// 他プレイヤーの描画トラック。
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteTrack {
    pub entry: PresenceEntry,
    /// 描画位置（タイル座標）。
    pub rx: f64,
    pub ry: f64,
    /// 描画速度（タイル/秒、バネの状態）。
    pub rvx: f64,
    pub rvy: f64,
}

/// 初めて見えたプレイヤーのトラック（予測位置から始める）。
pub fn create_remote_track(entry: PresenceEntry, now: f64, bounds: &CoordBounds) -> RemoteTrack {
    let (px, py) = predict_position(&entry, now, bounds);
    RemoteTrack {
        rvx: entry.vx,
        rvy: entry.vy,
        entry,
        rx: px,
        ry: py,
    }
}

/// 新しいスナップショットを受け取る。予測位置が描画位置から
/// REMOTE_SNAP_DISTANCE を超えて離れていたら描画状態ごと合わせ直す。
pub fn update_remote_track(
    track: &RemoteTrack,
    entry: PresenceEntry,
    now: f64,
    bounds: &CoordBounds,
) -> RemoteTrack {
    let (px, py) = predict_position(&entry, now, bounds);
    if (px - track.rx).hypot(py - track.ry) > REMOTE_SNAP_DISTANCE {
        return RemoteTrack {
            rvx: entry.vx,
            rvy: entry.vy,
            entry,
            rx: px,
            ry: py,
        };
    }
    RemoteTrack {
        entry,
        rx: track.rx,
        ry: track.ry,
        rvx: track.rvx,
        rvy: track.rvy,
    }
}

fn smooth_damp_axis(current: f64, target: f64, vel: f64, smooth_time: f64, dt: f64) -> (f64, f64) {
    if dt <= 0.0 {
        return (current, vel);
    }
    let omega = 2.0 / smooth_time.max(0.01);
    let x = omega * dt;
    let exp = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
    let change = current - target;
    let temp = (vel + omega * change) * dt;
    let v = (vel - omega * temp) * exp;
    (target + (change + temp) * exp, v)
}

/// dt 秒ぶん描画位置を進める（目標はスナップショットからの予測位置）。
pub fn step_remote_track(
    track: &RemoteTrack,
    now: f64,
    dt: f64,
    bounds: &CoordBounds,
) -> RemoteTrack {
    let (tx, ty) = predict_position(&track.entry, now, bounds);
    let (rx, rvx) = smooth_damp_axis(track.rx, tx, track.rvx, REMOTE_SMOOTH_TIME_SEC, dt);
    let (ry, rvy) = smooth_damp_axis(track.ry, ty, track.rvy, REMOTE_SMOOTH_TIME_SEC, dt);
    RemoteTrack {
        entry: track.entry.clone(),
        rx,
        ry,
        rvx,
        rvy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wb_mapgen::world_bounds;

    fn entry(x: f64, vx: f64, ts: f64) -> PresenceEntry {
        PresenceEntry {
            id: "abc".into(),
            name: "Taro".into(),
            x,
            y: 100.0,
            vx,
            vy: 0.0,
            face: 1,
            space: "world".into(),
            role: None,
            rank: None,
            party: None,
            sit: false,
            title: None,
            ts,
        }
    }

    /// 原本 TS（remote.ts）を Node で実行したオラクル値。
    #[test]
    fn remote_track_matches_oracle() {
        let b = world_bounds();
        let e1 = entry(100.0, 4.4, 1_000_000.0);
        let mut tr = create_remote_track(e1, 1_000_000.0, &b);
        assert!((tr.rx - 100.0).abs() < 1e-9 && (tr.ry - 100.0).abs() < 1e-9);
        for i in 1..=10 {
            tr = step_remote_track(&tr, 1_000_000.0 + i as f64 * 100.0, 0.1, &b);
        }
        assert!((tr.rx - 103.9065).abs() < 1e-3, "rx = {}", tr.rx);
        assert!((tr.ry - 100.0).abs() < 1e-9);
        assert!((tr.rvx - 3.9325).abs() < 1e-3, "rvx = {}", tr.rvx);
        // 30 タイル先の更新はスナップする。
        let e2 = entry(130.0, 4.4, 1_010_000.0);
        let tr = update_remote_track(&tr, e2, 1_010_000.0, &b);
        assert!((tr.rx - 130.0).abs() < 1e-9);
    }

    #[test]
    fn clock_offset_and_freshness() {
        assert_eq!(clock_offset_estimate(1050.0, 1000.0, 1100.0), 0.0);
        assert_eq!(clock_offset_estimate(2000.0, 1000.0, 1100.0), 950.0);
        let e = entry(0.0, 0.0, 10_000.0);
        assert!(is_fresh_presence(&e, 15_000.0));
        assert!(!is_fresh_presence(&e, 25_001.0));
    }

    #[test]
    fn parse_entry_normalizes() {
        let raw = serde_json::json!({
            "id": "deadbeef", "name": "あ", "x": 12.5, "y": -3.0, "vx": 99.0, "vy": 0.0,
            "face": -1, "space": "変な空間", "ts": 1234.0, "sit": true
        });
        let e = parse_presence_entry(&raw).expect("entry");
        assert_eq!(e.space, "world");
        assert_eq!(e.vx, 10.0);
        assert_eq!(e.face, -1);
        assert!(e.sit);
        let bad = serde_json::json!({"id": "x", "x": 1.0, "y": 2.0});
        assert!(parse_presence_entry(&bad).is_none());
    }

    #[test]
    fn space_sanitize() {
        assert_eq!(sanitize_presence_space("lobby"), "lobby");
        assert_eq!(sanitize_presence_space("cave:3,-2:1"), "cave:3,-2:1");
        assert_eq!(sanitize_presence_space("cave:x"), "world");
        assert_eq!(sanitize_presence_space(""), "world");
    }
}
