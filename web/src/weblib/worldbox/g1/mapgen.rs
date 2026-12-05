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

/// JS の `| 0`（ToInt32）: 切り捨てて 2^32 で剰余を取り、符号付きへ寄せる。
/// 積が 2^53 を超えると f64 の丸めで下位ビットが変わるため、i64 の厳密な
/// 積では JS と一致しない。必ず f64 経由で再現する（クライアント側
/// web/client/src/wb_mapgen.rs と同じ方式・同じオラクル値で照合済み）。
fn js_to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    let m = v.trunc().rem_euclid(4_294_967_296.0);
    let m = if m >= 2_147_483_648.0 {
        m - 4_294_967_296.0
    } else {
        m
    };
    m as i32
}

/// JS の i32 XOR（`seed ^ 0x9e3779b9` 等は符号付き 32bit で計算される）。
fn js_seed_xor(seed: i64, k: u32) -> i64 {
    (seed as i32 ^ k as i32) as i64
}

/// 整数格子点の決定的ハッシュ → [0, 1)。JS の f64 演算 + `| 0` /
/// Math.imul 意味論をそのまま再現する。
fn lattice_hash(ix: i64, iy: i64, seed: i64) -> f64 {
    let sum = ix as f64 * 374_761_393.0 + iy as f64 * 668_265_263.0 + seed as f64 * 974_634_211.0;
    let mut h = js_to_int32(sum);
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
    SNOW_BASE_Y + (fbm(x * 0.006, 13.7, js_seed_xor(seed, 0x53c1), 2) - 0.5) * 2.0 * SNOW_EDGE_AMP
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
    RIVER_CENTER_Y
        + (fbm(x * RIVER_FREQ, RIVER_PHASE, js_seed_xor(seed, 0x51ab), 3) - 0.5) * 2.0 * RIVER_AMP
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
            js_seed_xor(seed, 0x9e3779b9),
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

    // ------------------------------------------------------------ オラクル照合
    // 原本 TS（mapgen.ts）を Node で実行した値。クライアント側
    // web/client/src/wb_mapgen.rs のオラクルと同一のものを含む。

    #[test]
    fn tile_at_matches_oracle() {
        let cases: &[(i64, i64, i64)] = &[
            (0, 0, 2),
            (512, 512, 0),
            (100, 100, 7),
            (1023, 1023, 1),
            (512, 480, 2),
            (512, 300, 0),
            (10, 50, 2),
            (300, 700, 3),
            (700, 200, 1),
            (55, 999, 0),
            (999, 55, 7),
            (256, 256, 1),
            (640, 480, 3),
            (0, 1023, 3),
            (1023, 0, 6),
            (400, 479, 3),
            (400, 481, 3),
            (123, 456, 1),
            (876, 654, 0),
            (1, 1, 2),
            (-5, -5, 2),
            (-100, 2000, 0),
            (2000, -100, 7),
            (-1000, -1000, 6),
            (100000, 100000, 5),
            (-99999, 54321, 0),
            (777, -333, 6),
            (2048, 225, 6),
            (33, 226, 1),
            (-42, -42, 6),
            (5000, 480, 5),
            (5000, 481, 5),
            (-5000, 479, 0),
            (8192, -8192, 6),
            (12345, 6789, 3),
        ];
        for &(x, y, want) in cases {
            assert_eq!(tile_at(x, y, MAP_SEED), want, "tileAt({x},{y})");
        }
    }

    #[test]
    fn chunk_sums_match_oracle() {
        let cases: &[(i64, i64, i64)] = &[
            (0, 0, 3238),
            (1, 0, 1499),
            (0, 1, 3370),
            (-1, -1, 5820),
            (3, -2, 4081),
            (-5, 4, 6144),
            (10, 10, 495),
            (-31, 17, 1124),
        ];
        for &(cx, cy, want) in cases {
            let mut sum = 0i64;
            for y in 0..32 {
                for x in 0..32 {
                    sum += tile_at(cx * 32 + x, cy * 32 + y, MAP_SEED);
                }
            }
            assert_eq!(sum, want, "chunk({cx},{cy}) sum");
        }
    }

    #[test]
    fn snow_boundary_matches_oracle() {
        let cases: &[(f64, f64)] = &[
            (0.0, 223.97598898714782),
            (100.0, 223.89206167801666),
            (256.0, 237.7523193598717),
            (512.0, 212.85543995710884),
            (768.0, 241.56669335455365),
            (1023.0, 225.74975765344607),
            (-500.0, 228.56397797104964),
            (3000.0, 219.36577166427668),
        ];
        for &(x, want) in cases {
            let got = snow_boundary_at(MAP_SEED, x);
            assert!(
                (got - want).abs() < 1e-9,
                "snowBoundaryAt({x}) = {got}, want {want}"
            );
        }
    }

    #[test]
    fn value_noise_and_fbm_match_oracle() {
        // seed -1627228078 は JS の MAP_SEED ^ 0x9e3779b9（int32 XOR）。
        let vn: &[(f64, f64, i64, f64)] = &[
            (0.0, 0.0, MAP_SEED, 0.2954628283623606),
            (3.25, 7.5, MAP_SEED, 0.5049060614182963),
            (-12.75, 100.125, -1627228078, 0.42033901461118717),
            (1000.5, -999.5, 12345, 0.8562321916688234),
        ];
        for &(x, y, s, want) in vn {
            let got = value_noise(x, y, s);
            assert!(
                (got - want).abs() < 1e-12,
                "valueNoise({x},{y},{s}) = {got}, want {want}"
            );
        }
        let fb: &[(f64, f64, i64, i64, f64)] = &[
            (1.5, 2.5, MAP_SEED, 4, 0.2901697305807223),
            (100.25, -50.75, MAP_SEED, 3, 0.4152281832839435),
            (0.1, 0.2, -1627228078, 3, 0.6970757634259227),
            (-777.75, 333.25, MAP_SEED, 2, 0.47766968866517345),
        ];
        for &(x, y, s, o, want) in fb {
            let got = fbm(x, y, s, o);
            assert!(
                (got - want).abs() < 1e-12,
                "fbm({x},{y},{s},{o}) = {got}, want {want}"
            );
        }
    }
}
