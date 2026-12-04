//! 原本 web/lib/worldbox/mapgen.ts + maplogic.ts（g2 が必要とする範囲）の移植。
//! 決定的生成は JS の `| 0` / Math.imul セマンティクスを i32 の wrapping で再現する。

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

fn lattice_hash(ix: i64, iy: i64, seed: i64) -> f64 {
    let mut h = ((ix.wrapping_mul(374761393))
        .wrapping_add(iy.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(974634211))) as i32;
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1274126177);
    ((h ^ ((h as u32 >> 16) as i32)) as u32) as f64 / 4294967296.0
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
    let jitter = lattice_hash(x, y, seed ^ 0x27d4eb2d);
    let soil = fbm(
        (x as f64 * 15.0) / IV_SPAN + 71.25,
        (y as f64 * 15.0) / IV_SPAN + 13.5,
        seed ^ 0x3f4a5b6,
        3,
    );
    let fertility = (100.0 * iv_clamp01(0.9 * iv_stretch(soil) + 0.1 * jitter)).round() as i64;
    let pure_noise = fbm(
        (x as f64 * 25.0) / IV_SPAN + 11.75,
        (y as f64 * 25.0) / IV_SPAN + 53.5,
        seed ^ 0x51ab3c7,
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
    SNOW_BASE_Y + (fbm(x as f64 * 0.006, 13.7, seed ^ 0x53c1, 2) - 0.5) * 2.0 * SNOW_EDGE_AMP
}

fn river_center_at(seed: i64, x: i64) -> f64 {
    RIVER_CENTER_Y
        + (fbm(x as f64 * RIVER_FREQ, RIVER_PHASE, seed ^ 0x51ab, 3) - 0.5) * 2.0 * RIVER_AMP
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
            seed ^ 0x9e3779b9,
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
        seed ^ 0x9e3779b9,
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

/// 原本 chunkHash。
pub fn chunk_hash(seed: i64, cx: i64, cy: i64, salt: i64) -> f64 {
    let mut h = (cx
        .wrapping_mul(374761393)
        .wrapping_add(cy.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(974634211))
        .wrapping_add(salt.wrapping_mul(2246822519))) as i32;
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1274126177);
    ((h ^ ((h as u32 >> 16) as i32)) as u32) as f64 / 4294967296.0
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
}
