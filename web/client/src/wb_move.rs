//! 見下ろし型の移動・当たり判定と固定式ジョイスティック（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/move.ts + stick.ts。
//! プレイヤーは半径 PLAYER_RADIUS の円として、固体タイルと軸分離で衝突する。
//! タイル源はワールドの純関数（wb_mapgen::world_tile_at）に固定する
//! （ロビー等の有限空間は本バッチの対象外）。

use crate::wb_mapgen::{is_solid_map_tile, world_tile_at, T_WATER};

/// 歩行速度（タイル/秒）。
pub const WALK_SPEED: f64 = 4.4;
/// ダッシュ速度（タイル/秒）。
pub const DASH_SPEED: f64 = 7.0;
/// 泳ぎ速度（タイル/秒）。
pub const SWIM_SPEED: f64 = 3.0;
/// ダッシュ泳ぎ速度（タイル/秒）。
pub const SWIM_DASH_SPEED: f64 = 5.4;
/// プレイヤーの当たり半径（タイル）。
pub const PLAYER_RADIUS: f64 = 0.32;

#[allow(dead_code)]
fn is_solid_for(tx: i64, ty: i64, swim: bool) -> bool {
    let id = world_tile_at(tx, ty);
    if swim && id == T_WATER {
        return false;
    }
    is_solid_map_tile(id)
}

/// 任意の固体述語での円衝突（空間ごとにタイル源を差し替えるための汎用版）。
pub fn circle_hits_solid_with(cx: f64, cy: f64, r: f64, solid: &dyn Fn(i64, i64) -> bool) -> bool {
    let x0 = (cx - r).floor() as i64;
    let x1 = (cx + r).floor() as i64;
    let y0 = (cy - r).floor() as i64;
    let y1 = (cy + r).floor() as i64;
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            if !solid(tx, ty) {
                continue;
            }
            let closest_x = (tx as f64).max((cx).min(tx as f64 + 1.0));
            let closest_y = (ty as f64).max((cy).min(ty as f64 + 1.0));
            let dx = cx - closest_x;
            let dy = cy - closest_y;
            if dx * dx + dy * dy < r * r {
                return true;
            }
        }
    }
    false
}

/// 汎用版 stepMove（軸分離）。
pub fn step_move_with(
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    dt: f64,
    solid: &dyn Fn(i64, i64) -> bool,
) -> MoveResult {
    let r = PLAYER_RADIUS;
    let (mut x, mut y) = (x, y);
    let mut hit_x = false;
    let mut hit_y = false;
    let nx = x + vx * dt;
    if circle_hits_solid_with(nx, y, r, solid) {
        hit_x = true;
    } else {
        x = nx;
    }
    let ny = y + vy * dt;
    if circle_hits_solid_with(x, ny, r, solid) {
        hit_y = true;
    } else {
        y = ny;
    }
    MoveResult { x, y, hit_x, hit_y }
}

/// 汎用版 canStandAt。
pub fn can_stand_at_with(x: f64, y: f64, solid: &dyn Fn(i64, i64) -> bool) -> bool {
    !circle_hits_solid_with(x, y, PLAYER_RADIUS, solid)
}

/// 汎用版 findFreeNear。
pub fn find_free_near_with(x: f64, y: f64, solid: &dyn Fn(i64, i64) -> bool) -> (f64, f64) {
    if can_stand_at_with(x, y, solid) {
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
                if can_stand_at_with(cx, cy, solid) {
                    return (cx, cy);
                }
            }
        }
    }
    (x, y)
}

/// 円（中心 cx, cy・半径 r）が固体タイルに触れているか。
#[allow(dead_code)]
pub fn circle_hits_solid(cx: f64, cy: f64, r: f64, swim: bool) -> bool {
    let x0 = (cx - r).floor() as i64;
    let x1 = (cx + r).floor() as i64;
    let y0 = (cy - r).floor() as i64;
    let y1 = (cy + r).floor() as i64;
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            if !is_solid_for(tx, ty, swim) {
                continue;
            }
            let closest_x = (tx as f64).max((cx).min(tx as f64 + 1.0));
            let closest_y = (ty as f64).max((cy).min(ty as f64 + 1.0));
            let dx = cx - closest_x;
            let dy = cy - closest_y;
            if dx * dx + dy * dy < r * r {
                return true;
            }
        }
    }
    false
}

/// stepMove の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveResult {
    pub x: f64,
    pub y: f64,
    pub hit_x: bool,
    pub hit_y: bool,
}

/// 速度 vel（タイル/秒）で dt 秒進める。軸分離で壁に沿って滑る。
#[allow(dead_code)]
pub fn step_move(x: f64, y: f64, vx: f64, vy: f64, dt: f64, swim: bool) -> MoveResult {
    let r = PLAYER_RADIUS;
    let (mut x, mut y) = (x, y);
    let mut hit_x = false;
    let mut hit_y = false;

    let nx = x + vx * dt;
    if circle_hits_solid(nx, y, r, swim) {
        hit_x = true;
    } else {
        x = nx;
    }

    let ny = y + vy * dt;
    if circle_hits_solid(x, ny, r, swim) {
        hit_y = true;
    } else {
        y = ny;
    }

    MoveResult { x, y, hit_x, hit_y }
}

/// その地点に立てるか（固体にめり込んでいないか）。
#[allow(dead_code)]
pub fn can_stand_at(x: f64, y: f64, swim: bool) -> bool {
    !circle_hits_solid(x, y, PLAYER_RADIUS, swim)
}

/// 固体に埋まっていたら、近くの立てる場所を探す（ロード時の救済）。
#[allow(dead_code)]
pub fn find_free_near(x: f64, y: f64, swim: bool) -> (f64, f64) {
    if can_stand_at(x, y, swim) {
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
                if can_stand_at(cx, cy, swim) {
                    return (cx, cy);
                }
            }
        }
    }
    (x, y)
}

/// その地点の足元が水か（中心タイルで判定）。
#[allow(dead_code)]
pub fn is_water_at(x: f64, y: f64) -> bool {
    world_tile_at(x.floor() as i64, y.floor() as i64) == T_WATER
}

// ---------------------------------------------------------------- スティック

/// スティック基点の半径（描画・倒し量の正規化に使う）。
pub const STICK_RADIUS: f64 = 52.0;
/// 基点の中心から画面の左端・下端までの距離。
pub const STICK_CENTER_OFFSET: f64 = 78.0;
/// タッチ開始をスティックとみなす基点からの距離。
pub const STICK_HIT_RADIUS: f64 = 68.0;

/// キャンバス寸法からスティック基点（左下固定）を返す。
/// 基点の x は左端からの固定距離で、幅には依存しない（stick.ts と同じ）。
pub fn stick_base(_width: f64, height: f64) -> (f64, f64) {
    (
        STICK_CENTER_OFFSET,
        STICK_CENTER_OFFSET.max(height - STICK_CENTER_OFFSET),
    )
}

/// タッチ開始点がスティック基点の円の中か。
pub fn is_stick_touch(x: f64, y: f64, base: (f64, f64)) -> bool {
    (x - base.0).hypot(y - base.1) <= STICK_HIT_RADIUS
}

/// タッチ点 → スティックの倒し量（長さ1でクランプ）。
pub fn stick_vector(x: f64, y: f64, base: (f64, f64)) -> (f64, f64) {
    let mut dx = (x - base.0) / STICK_RADIUS;
    let mut dy = (y - base.1) / STICK_RADIUS;
    let len = dx.hypot(dy);
    if len > 1.0 {
        dx /= len;
        dy /= len;
    }
    (dx, dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_base_and_vector() {
        let base = stick_base(800.0, 600.0);
        assert_eq!(base, (78.0, 522.0));
        assert!(is_stick_touch(78.0, 522.0, base));
        assert!(!is_stick_touch(300.0, 300.0, base));
        let (dx, dy) = stick_vector(78.0 + 26.0, 522.0, base);
        assert!((dx - 0.5).abs() < 1e-9 && dy.abs() < 1e-9);
        let (dx, dy) = stick_vector(78.0 + 520.0, 522.0, base);
        assert!((dx - 1.0).abs() < 1e-9 && dy.abs() < 1e-9);
    }

    #[test]
    fn water_is_solid_without_swim() {
        // (256.5, 256.5) は水タイル（オラクル tileAt(256,256)=1）。
        assert!(circle_hits_solid(256.5, 256.5, PLAYER_RADIUS, false));
        assert!(!circle_hits_solid(256.5, 256.5, PLAYER_RADIUS, true));
        assert!(is_water_at(256.5, 256.5));
    }

    #[test]
    fn step_move_free_on_grass() {
        // (512.5, 512.5) は草（オラクル tileAt(512,512)=0）。
        let r = step_move(512.5, 512.5, WALK_SPEED, 0.0, 0.25, true);
        assert!(!r.hit_x && !r.hit_y);
        assert!((r.x - (512.5 + WALK_SPEED * 0.25)).abs() < 1e-9);
        assert!((r.y - 512.5).abs() < 1e-9);
    }

    #[test]
    fn find_free_near_rescues_from_water_without_swim() {
        // (273,256) は水、その東隣 (274,256) は砂（オラクル確認済み）。
        // 湖の中心 (256.5,256.5) は半径 8 リング内に陸が無いため救済不能で
        // 原本どおり元の位置が返る。岸辺では東隣へ救済される。
        let (x, y) = find_free_near(273.5, 256.5, false);
        assert!(can_stand_at(x, y, false));
        assert!((x - 273.5).abs() <= 1.0 && (y - 256.5).abs() <= 1.0);
    }
}
