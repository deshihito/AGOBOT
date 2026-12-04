//! 原本 web/lib/worldbox/mapgen.ts の移植（spawn / presence が依存する範囲）。
//!
//! 地形の純関数 tileAt と座標境界だけを移植する。タイル源・チャンク・
//! 個体値（tileIvsAt）は g1 の担当ルートでは未使用のため対象外。

pub const T_GRASS: i64 = 0;
pub const T_WATER: i64 = 1;
pub const T_SAND: i64 = 2;
pub const T_TREE: i64 = 3;
pub const T_ROCK: i64 = 4;
pub const T_DIRT: i64 = 5;
pub const T_SNOW: i64 = 6;
pub const T_SNOW_TREE: i64 = 7;

/// 全ユーザー共通の固定マップシード。
pub const MAP_SEED: i64 = 20_251_115;

/// 座標の健全な絶対上限。
pub const WORLD_COORD_LIMIT: f64 = 1_000_000.0;

/// 座標の矩形範囲（プレゼンス・予測位置のクランプ用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoordBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

/// 原点を含む幅・高さの矩形（ロビーなど有限空間の範囲）。
pub fn rect_bounds(width: f64, height: f64) -> CoordBounds {
    CoordBounds {
        min_x: 0.0,
        max_x: width,
        min_y: 0.0,
        max_y: height,
    }
}

/// ワールド全体の範囲（実質無制限）。
pub fn world_bounds() -> CoordBounds {
    CoordBounds {
        min_x: -WORLD_COORD_LIMIT,
        max_x: WORLD_COORD_LIMIT,
        min_y: -WORLD_COORD_LIMIT,
        max_y: WORLD_COORD_LIMIT,
    }
}

/// 整数格子点の決定的ハッシュ → [0, 1)。
fn lattice_hash(ix: i64, iy: i64, seed: i64) -> f64 {
    // JS: (ix * 374761393 + iy * 668265263 + seed * 974634211) | 0
    let mut h = (ix
        .wrapping_mul(374_761_393)
        .wrapping_add(iy.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(974_634_211))) as i32;
    h = (h ^ (((h as u32) >> 13) as i32)).wrapping_mul(1_274_126_177);
    ((h ^ (((h as u32) >> 16) as i32)) as u32) as f64 / 4_294_967_296.0
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// バリューノイズ（格子ハッシュの smoothstep 補間）。
pub fn value_noise(x: f64, y: f64, seed: i64) -> f64 {
    let ix = x.floor();
    let iy = y.floor();
    let fx = smooth(x - ix);
    let fy = smooth(y - iy);
    let (ix, iy) = (ix as i64, iy as i64);
    let a = lattice_hash(ix, iy, seed);
    let b = lattice_hash(ix + 1, iy, seed);
    let c = lattice_hash(ix, iy + 1, seed);
    let d = lattice_hash(ix + 1, iy + 1, seed);
    a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
}

/// フラクタル合成ノイズ。[0, 1) に正規化して返す。
pub fn fbm(x: f64, y: f64, seed: i64, octaves: i64) -> f64 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut total = 0.0;
    let mut freq = 1.0;
    for o in 0..octaves {
        sum += amp * value_noise(x * freq, y * freq, seed + o * 101);
        total += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / total
}

/// 雪原バイオームの基準緯度（この y より北＝小さい y が雪原）。
pub const SNOW_BASE_Y: f64 = 1024.0 * 0.22;
/// 雪原境界の南北の揺れ幅（タイル）。
const SNOW_EDGE_AMP: f64 = 26.0;

/// 雪原帯の南端（この行より北＝小さい y が雪原）。
pub fn snow_boundary_at(seed: i64, x: f64) -> f64 {
    SNOW_BASE_Y + (fbm(x * 0.006, 13.7, seed ^ 0x53c1, 2) - 0.5) * 2.0 * SNOW_EDGE_AMP
}

// 川: 中心線を低周波ノイズで蛇行させ、その帯を水・両岸を砂にする。
const RIVER_CENTER_Y: f64 = 480.0;
const RIVER_AMP: f64 = 190.0;
const RIVER_FREQ: f64 = 0.0035;
const RIVER_PHASE: f64 = 7.3;
/// 川の半幅（この距離内は水）。
const RIVER_HALF: f64 = 0.9;
/// 両岸の砂の外端（この距離内は砂、水は除く）。
const RIVER_BANK: f64 = 2.1;

fn river_center_at(seed: i64, x: f64) -> f64 {
    RIVER_CENTER_Y + (fbm(x * RIVER_FREQ, RIVER_PHASE, seed ^ 0x51ab, 3) - 0.5) * 2.0 * RIVER_AMP
}

/// 標高ノイズの周波数。
const ELEV_FREQ: f64 = 7.0 / 1024.0;
/// 湿度ノイズの周波数。
const MOIST_FREQ: f64 = 9.5 / 1024.0;

/// ワールド地形の純関数: 整数座標 (x, y) のタイルをシードから決定的に返す。
pub fn tile_at(x: i64, y: i64, seed: i64) -> i64 {
    let e = fbm(x as f64 * ELEV_FREQ, y as f64 * ELEV_FREQ, seed, 4);
    let mut id = T_GRASS;
    if e < 0.35 {
        id = T_WATER;
    } else if e < 0.385 {
        id = T_SAND;
    } else if e > 0.745 {
        id = T_ROCK;
    } else {
        let m = fbm(
            x as f64 * MOIST_FREQ + 37.5,
            y as f64 * MOIST_FREQ + 91.25,
            seed ^ 0x9e3779b9_u32 as i32 as i64,
            3,
        );
        if m > 0.585 {
            id = T_TREE;
        } else if m < 0.30 {
            id = T_DIRT;
        }
    }
    if (y as f64) < snow_boundary_at(seed, x as f64) {
        if id == T_GRASS || id == T_DIRT {
            id = T_SNOW;
        } else if id == T_TREE {
            id = T_SNOW_TREE;
        }
    }
    let d = ((y as f64) - river_center_at(seed, x as f64)).abs();
    if d <= RIVER_HALF {
        id = T_WATER;
    } else if d <= RIVER_BANK && id != T_WATER {
        id = T_SAND;
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_at_is_deterministic() {
        for (x, y) in [(0, 0), (100, -50), (-2000, 333), (9999, 9999)] {
            assert_eq!(tile_at(x, y, MAP_SEED), tile_at(x, y, MAP_SEED));
            assert!((0..=7).contains(&tile_at(x, y, MAP_SEED)));
        }
    }

    #[test]
    fn bounds_match_original() {
        assert_eq!(world_bounds().min_x, -1_000_000.0);
        assert_eq!(rect_bounds(40.0, 28.0).max_y, 28.0);
    }
}
