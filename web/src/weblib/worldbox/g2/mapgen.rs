//! 原本 web/lib/worldbox/mapgen.ts + maplogic.ts（g2 が必要とする範囲）の移植。
//! 決定的生成は JS の f64 演算＋ToInt32 意味論まで再現する（積が 2^53 を
//! 超える箇所では i64 の厳密な積と下位ビットがずれるため）。クライアント側
//! web/client/src/wb_mapgen.rs と同じ方式・同じオラクル値で照合済み。

pub const T_GRASS: i64 = 0;
pub const T_WATER: i64 = 1;
pub const T_SAND: i64 = 2;
pub const T_TREE: i64 = 3;
pub const T_ROCK: i64 = 4;
pub const T_DIRT: i64 = 5;
pub const T_SNOW: i64 = 6;
pub const T_SNOW_TREE: i64 = 7;

/** 全ユーザー共通の固定マップシード。 */
pub const MAP_SEED: i32 = 20251115;
/** 座標の健全な絶対上限。 */
pub const WORLD_COORD_LIMIT: i64 = 1_000_000;
/** チャンクの一辺（タイル）。 */
pub const CHUNK_SIZE: i64 = 32;

/// JS の `| 0`（ToInt32）: 切り捨てて 2^32 で剰余を取り、符号付きへ寄せる。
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

/// 原本 valueNoise。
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

/// 原本 fbm。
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

// ---------------------------------------------------------------- マスの個体値
const IV_ELEV_CELLS: f64 = 7.0;
const IV_SPAN: f64 = 1024.0;

fn iv_clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn iv_stretch(v: f64) -> f64 {
    iv_clamp01(0.5 + (v - 0.5) * 1.7)
}

/// 原本 tileIvsAt の戻り値。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileIvs {
    pub fertility: i64,
    pub purity: i64,
    pub altitude: i64,
}

/// 原本 tileIvsAt。
pub fn tile_ivs_at(x: i64, y: i64) -> TileIvs {
    let seed = MAP_SEED as i64;
    let altitude = fbm(
        (x as f64 * IV_ELEV_CELLS) / IV_SPAN,
        (y as f64 * IV_ELEV_CELLS) / IV_SPAN,
        seed,
        4,
    );
    let jitter = lattice_hash(x, y, js_seed_xor(seed, 0x27d4eb2d));
    let soil = fbm(
        (x as f64 * 15.0) / IV_SPAN + 71.25,
        (y as f64 * 15.0) / IV_SPAN + 13.5,
        js_seed_xor(seed, 0x3f4a5b6),
        3,
    );
    let fertility = (100.0 * iv_clamp01(0.9 * iv_stretch(soil) + 0.1 * jitter)).round() as i64;
    let pure_noise = fbm(
        (x as f64 * 25.0) / IV_SPAN + 11.75,
        (y as f64 * 25.0) / IV_SPAN + 53.5,
        js_seed_xor(seed, 0x51ab3c7),
        3,
    );
    let purity = (100.0 * iv_clamp01(0.6 * iv_stretch(pure_noise) + 0.4 * iv_stretch(altitude)))
        .round() as i64;
    TileIvs {
        fertility,
        purity,
        altitude: (100.0 * iv_clamp01(altitude)).round() as i64,
    }
}

/// 原本 isSolidMapTile。
pub fn is_solid_map_tile(id: i64) -> bool {
    id == T_WATER || id == T_TREE || id == T_ROCK || id == T_SNOW_TREE
}

// ---------------------------------------------------------------- 地形
const ELEV_FREQ: f64 = 7.0 / 1024.0;
const MOIST_FREQ: f64 = 9.5 / 1024.0;
pub const SNOW_BASE_Y: f64 = 1024.0 * 0.22;
const SNOW_EDGE_AMP: f64 = 26.0;

const RIVER_CENTER_Y: f64 = 480.0;
const RIVER_AMP: f64 = 190.0;
const RIVER_FREQ: f64 = 0.0035;
const RIVER_PHASE: f64 = 7.3;
const RIVER_HALF: f64 = 0.9;
const RIVER_BANK: f64 = 2.1;

/// 原本 snowBoundaryAt。
pub fn snow_boundary_at(seed: i64, x: i64) -> f64 {
    SNOW_BASE_Y
        + (fbm(x as f64 * 0.006, 13.7, js_seed_xor(seed, 0x53c1), 2) - 0.5) * 2.0 * SNOW_EDGE_AMP
}

fn river_center_at(seed: i64, x: i64) -> f64 {
    RIVER_CENTER_Y
        + (fbm(
            x as f64 * RIVER_FREQ,
            RIVER_PHASE,
            js_seed_xor(seed, 0x51ab),
            3,
        ) - 0.5)
            * 2.0
            * RIVER_AMP
}

/// 原本 tileAt（ワールド地形の純関数）。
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
    if (y as f64) < snow_boundary_at(seed, x) {
        if id == T_GRASS || id == T_DIRT {
            id = T_SNOW;
        } else if id == T_TREE {
            id = T_SNOW_TREE;
        }
    }
    let d = (y as f64 - river_center_at(seed, x)).abs();
    if d <= RIVER_HALF {
        id = T_WATER;
    } else if d <= RIVER_BANK && id != T_WATER {
        id = T_SAND;
    }
    id
}

/// 原本 worldTileSource().tileAt（MAP_SEED 固定）。
pub fn world_tile_at(x: i64, y: i64) -> i64 {
    tile_at(x, y, MAP_SEED as i64)
}

// ---------------------------------------------------------------- maplogic（バイオーム・チャンク）
/// 原本 elevationAt（maplogic）。
pub fn elevation_at(seed: i64, x: i64, y: i64) -> f64 {
    fbm(
        (x as f64 * 7.0) / 1024.0,
        (y as f64 * 7.0) / 1024.0,
        seed,
        4,
    )
}

/// 原本 moistureAt（maplogic）。
pub fn moisture_at(seed: i64, x: i64, y: i64) -> f64 {
    fbm(
        (x as f64 * 9.5) / 1024.0 + 37.5,
        (y as f64 * 9.5) / 1024.0 + 91.25,
        js_seed_xor(seed, 0x9e3779b9),
        3,
    )
}

/// 原本 classifyBiome。
pub fn classify_biome(elevation: f64, moisture: f64, snow: bool, tile: i64) -> &'static str {
    if tile == T_WATER || elevation < 0.35 {
        return "lake";
    }
    if tile == T_SAND || elevation < 0.385 {
        return "beach";
    }
    if tile == T_ROCK || elevation > 0.745 {
        return "highland";
    }
    if snow {
        return if tile == T_SNOW_TREE {
            "snow_forest"
        } else {
            "snowfield"
        };
    }
    if tile == T_TREE {
        return if moisture > 0.68 {
            "dense_forest"
        } else {
            "forest"
        };
    }
    if moisture > 0.68 {
        return "dense_forest";
    }
    if moisture > 0.585 {
        return "forest";
    }
    if moisture < 0.30 {
        return "dryland";
    }
    if elevation < 0.45 && moisture > 0.5 {
        return "wetland";
    }
    "plains"
}

/// 原本 biomeAt（タイル省略時は標高・湿度から推定タイルを使う）。
pub fn biome_at(seed: i64, x: i64, y: i64) -> &'static str {
    let e = elevation_at(seed, x, y);
    let m = moisture_at(seed, x, y);
    let t = if e < 0.35 {
        T_WATER
    } else if e < 0.385 {
        T_SAND
    } else if e > 0.745 {
        T_ROCK
    } else if m > 0.585 {
        T_TREE
    } else {
        T_GRASS
    };
    classify_biome(e, m, (y as f64) < snow_boundary_at(seed, x), t)
}

/// 原本 chunkHash。lattice_hash と同じく f64 経由で JS と揃える。
pub fn chunk_hash(seed: i64, cx: i64, cy: i64, salt: i64) -> f64 {
    let sum = cx as f64 * 374_761_393.0
        + cy as f64 * 668_265_263.0
        + seed as f64 * 974_634_211.0
        + salt as f64 * 2_246_822_519.0;
    let mut h = js_to_int32(sum);
    h = (h ^ (((h as u32) >> 13) as i32)).wrapping_mul(1_274_126_177);
    ((h ^ (((h as u32) >> 16) as i32)) as u32) as f64 / 4_294_967_296.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_at_is_deterministic() {
        for (x, y) in [(0, 0), (100, 200), (-50, 999), (32, 480)] {
            assert_eq!(world_tile_at(x, y), tile_at(x, y, MAP_SEED as i64));
        }
    }

    #[test]
    fn ivs_range() {
        let ivs = tile_ivs_at(10, 20);
        assert!((0..=100).contains(&ivs.fertility));
        assert!((0..=100).contains(&ivs.purity));
        assert!((0..=100).contains(&ivs.altitude));
    }

    // ------------------------------------------------------------ オラクル照合
    // 原本 TS（mapgen.ts / maplogic.ts）を Node で実行した値。クライアント側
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
            assert_eq!(tile_at(x, y, MAP_SEED as i64), want, "tileAt({x},{y})");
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
            for y in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    sum += tile_at(cx * CHUNK_SIZE + x, cy * CHUNK_SIZE + y, MAP_SEED as i64);
                }
            }
            assert_eq!(sum, want, "chunk({cx},{cy}) sum");
        }
    }

    #[test]
    fn snow_boundary_matches_oracle() {
        let cases: &[(i64, f64)] = &[
            (0, 223.97598898714782),
            (100, 223.89206167801666),
            (256, 237.7523193598717),
            (512, 212.85543995710884),
            (768, 241.56669335455365),
            (1023, 225.74975765344607),
            (-500, 228.56397797104964),
            (3000, 219.36577166427668),
        ];
        for &(x, want) in cases {
            let got = snow_boundary_at(MAP_SEED as i64, x);
            assert!(
                (got - want).abs() < 1e-9,
                "snowBoundaryAt({x}) = {got}, want {want}"
            );
        }
    }

    #[test]
    fn tile_ivs_matches_oracle() {
        // (x, y, fertility, purity, altitude)
        let cases: &[(i64, i64, i64, i64, i64)] = &[
            (0, 0, 41, 32, 35),
            (10, 20, 54, 42, 38),
            (100, 100, 25, 36, 45),
            (-50, 999, 22, 70, 58),
            (1234, -567, 43, 37, 27),
            (9999, 9999, 55, 30, 47),
            (-1000, -2000, 55, 56, 46),
            (31, 479, 40, 44, 55),
        ];
        for &(x, y, f, p, a) in cases {
            let ivs = tile_ivs_at(x, y);
            assert_eq!(
                (ivs.fertility, ivs.purity, ivs.altitude),
                (f, p, a),
                "tileIvsAt({x},{y})"
            );
        }
    }

    #[test]
    fn chunk_hash_matches_oracle() {
        let cases: &[(i64, i64, i64, i64, f64)] = &[
            (MAP_SEED as i64, 0, 0, 11, 0.3089338813442737),
            (MAP_SEED as i64, 0, 0, 37, 0.6009425872471184),
            (MAP_SEED as i64, 1, -1, 23, 0.18133846926502883),
            (MAP_SEED as i64, -3, 5, 41, 0.6168922102078795),
            (MAP_SEED as i64, 11, -16, 53, 0.008310543140396476),
            (MAP_SEED as i64, 100, 200, 7, 0.29364331625401974),
            (MAP_SEED as i64, -1000, 999, 977, 0.12188978702761233),
            (12345, 3, 4, 11, 0.9684716302435845),
        ];
        for &(s, cx, cy, salt, want) in cases {
            let got = chunk_hash(s, cx, cy, salt);
            assert!(
                (got - want).abs() < 1e-12,
                "chunkHash({s},{cx},{cy},{salt}) = {got}, want {want}"
            );
        }
    }

    #[test]
    fn elevation_moisture_biome_match_oracle() {
        let pts: &[(i64, i64)] = &[
            (0, 0),
            (100, 100),
            (512, 480),
            (-300, 700),
            (5000, -5000),
            (361, -508),
            (44, -459),
            (282, -207),
        ];
        let elev: &[f64] = &[
            0.3524752829534312,
            0.45058977793138527,
            0.3524854026653391,
            0.531115941572928,
            0.4074655906855699,
            0.6435229687444909,
            0.3626190403762344,
            0.3516133062347792,
        ];
        let moist: &[f64] = &[
            0.5981376871204702,
            0.6870794937616427,
            0.5997806118128162,
            0.17176280447913944,
            0.636350037947225,
            0.6297457925037134,
            0.6328678854824474,
            0.5116749638346871,
        ];
        let biomes: &[&str] = &[
            "beach",
            "snowfield",
            "beach",
            "dryland",
            "snowfield",
            "snowfield",
            "beach",
            "beach",
        ];
        for (i, &(x, y)) in pts.iter().enumerate() {
            let e = elevation_at(MAP_SEED as i64, x, y);
            assert!(
                (e - elev[i]).abs() < 1e-12,
                "elevationAt({x},{y}) = {e}, want {}",
                elev[i]
            );
            let m = moisture_at(MAP_SEED as i64, x, y);
            assert!(
                (m - moist[i]).abs() < 1e-12,
                "moistureAt({x},{y}) = {m}, want {}",
                moist[i]
            );
            assert_eq!(
                biome_at(MAP_SEED as i64, x, y),
                biomes[i],
                "biomeAt({x},{y})"
            );
        }
    }
}
