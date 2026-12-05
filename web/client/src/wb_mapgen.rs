//! ワールド地形の決定的生成と構造物配置（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/mapgen.ts + maplogic.ts。
//! 固定シードと整数座標から任意のタイルを返す純関数が地形の正で、
//! サーバー側移植（web/src/weblib/worldbox/g1/mapgen.rs）と独立に、JS の
//! f64 演算＋ToInt32 意味論まで再現する（積が 2^53 を超える箇所では i64 の
//! 厳密な積と下位ビットがずれるため）。オラクル値は原本 TS を Node で
//! 実行して取得し、テストに固定している。

/// タイル ID（原本 T_* と同じ値）。
pub const T_GRASS: i64 = 0;
pub const T_WATER: i64 = 1;
pub const T_SAND: i64 = 2;
pub const T_TREE: i64 = 3;
pub const T_ROCK: i64 = 4;
pub const T_DIRT: i64 = 5;
pub const T_SNOW: i64 = 6;
pub const T_SNOW_TREE: i64 = 7;

/// 全ユーザー共通の固定マップシード。
pub const MAP_SEED: i64 = 20251115;
/// 座標の健全な絶対上限。
pub const WORLD_COORD_LIMIT: i64 = 1_000_000;
/// チャンクの一辺（タイル）。
pub const CHUNK_SIZE: i64 = 32;

/// 雪原バイオームの基準緯度。
pub const SNOW_BASE_Y: f64 = 1024.0 * 0.22;
const SNOW_EDGE_AMP: f64 = 26.0;

const ELEV_FREQ: f64 = 7.0 / 1024.0;
const MOIST_FREQ: f64 = 9.5 / 1024.0;

/// 座標の矩形範囲（プレゼンス・予測位置のクランプ用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoordBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

/// ワールド全体の範囲（実質無制限）。
pub fn world_bounds() -> CoordBounds {
    CoordBounds {
        min_x: -WORLD_COORD_LIMIT as f64,
        max_x: WORLD_COORD_LIMIT as f64,
        min_y: -WORLD_COORD_LIMIT as f64,
        max_y: WORLD_COORD_LIMIT as f64,
    }
}

/// JS の `| 0`（ToInt32）: 切り捨てて 2^32 で剰余を取り、符号付きへ寄せる。
/// 積が 2^53 を超えると f64 の丸めで下位ビットが変わるため、i64 の厳密な
/// 積では JS と一致しない。必ず f64 経由で再現する（サーバー側移植
/// web/src/weblib/worldbox/g1/mapgen.rs は i64 ラップで計算しており、
/// この点が原本とずれる可能性がある。クライアントはこちらが正）。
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

/// JS の i32 XOR（`seed ^ 0x9e3779b9` 等は符号付き 32bit で計算される）。
fn js_seed_xor(seed: i64, k: u32) -> i64 {
    (seed as i32 ^ k as i32) as i64
}

/// 雪原帯の南端（この行より北＝小さい y が雪原）。
pub fn snow_boundary_at(seed: i64, x: f64) -> f64 {
    SNOW_BASE_Y + (fbm(x * 0.006, 13.7, js_seed_xor(seed, 0x53c1), 2) - 0.5) * 2.0 * SNOW_EDGE_AMP
}

const RIVER_CENTER_Y: f64 = 480.0;
const RIVER_AMP: f64 = 190.0;
const RIVER_FREQ: f64 = 0.0035;
const RIVER_PHASE: f64 = 7.3;
const RIVER_HALF: f64 = 0.9;
const RIVER_BANK: f64 = 2.1;

fn river_center_at(seed: i64, x: f64) -> f64 {
    RIVER_CENTER_Y
        + (fbm(x * RIVER_FREQ, RIVER_PHASE, js_seed_xor(seed, 0x51ab), 3) - 0.5) * 2.0 * RIVER_AMP
}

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

/// 既定シードでのタイル取得。
pub fn world_tile_at(x: i64, y: i64) -> i64 {
    tile_at(x, y, MAP_SEED)
}

/// タイル ID の通行可否（水・木・岩・雪の木は固体）。
pub fn is_solid_map_tile(id: i64) -> bool {
    id == T_WATER || id == T_TREE || id == T_ROCK || id == T_SNOW_TREE
}

// ---------------------------------------------------------------- バイオーム
// maplogic.ts の分類層。構造物配置の前提として使う分だけを移植する。

/// バイオーム ID（maplogic.ts の BiomeId と同じ文字列）。
pub type BiomeId = &'static str;

/// 標高 [0,1)。mapgen の地形生成と同じ式。
pub fn elevation_at(seed: i64, x: i64, y: i64) -> f64 {
    fbm(
        (x as f64 * 7.0) / 1024.0,
        (y as f64 * 7.0) / 1024.0,
        seed,
        4,
    )
}

/// 湿度 [0,1)。mapgen の地形生成と同じ式。
pub fn moisture_at(seed: i64, x: i64, y: i64) -> f64 {
    fbm(
        (x as f64 * 9.5) / 1024.0 + 37.5,
        (y as f64 * 9.5) / 1024.0 + 91.25,
        js_seed_xor(seed, 0x9e3779b9),
        3,
    )
}

// ---------------------------------------------------------------- マスの個体値
// mapgen.ts の tileIvsAt（仕様書 §3.1 / §4.2）。座標と固定シードからの
// 決定的な純関数で、保存はしない。

/// マスの個体値（豊穣度・純度・標高、各 0〜100）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileIvs {
    pub fertility: i64,
    pub purity: i64,
    pub altitude: i64,
}

const IV_ELEV_CELLS: f64 = 7.0;
const IV_SPAN: f64 = 1024.0;

fn iv_clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// fbm は中央（0.5）に寄るため、裾を広げて 0〜100 の全体を使えるようにする。
fn iv_stretch(v: f64) -> f64 {
    iv_clamp01(0.5 + (v - 0.5) * 1.7)
}

/// JS の Math.round（0.5 は切り上げ）。
fn js_round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// そのタイルの個体値。
pub fn tile_ivs_at(x: i64, y: i64) -> TileIvs {
    let (tx, ty) = (x as f64, y as f64);
    let altitude = fbm(
        (tx * IV_ELEV_CELLS) / IV_SPAN,
        (ty * IV_ELEV_CELLS) / IV_SPAN,
        MAP_SEED,
        4,
    );
    let jitter = lattice_hash(x, y, js_seed_xor(MAP_SEED, 0x27d4eb2d));
    let soil = fbm(
        (tx * 15.0) / IV_SPAN + 71.25,
        (ty * 15.0) / IV_SPAN + 13.5,
        js_seed_xor(MAP_SEED, 0x3f4a5b6),
        3,
    );
    let fertility = js_round(100.0 * iv_clamp01(0.9 * iv_stretch(soil) + 0.1 * jitter));
    let pure_noise = fbm(
        (tx * 25.0) / IV_SPAN + 11.75,
        (ty * 25.0) / IV_SPAN + 53.5,
        js_seed_xor(MAP_SEED, 0x51ab3c7),
        3,
    );
    let purity =
        js_round(100.0 * iv_clamp01(0.6 * iv_stretch(pure_noise) + 0.4 * iv_stretch(altitude)));
    TileIvs {
        fertility,
        purity,
        altitude: js_round(100.0 * iv_clamp01(altitude)),
    }
}

/// その座標が雪原帯か。
pub fn is_snow_zone(seed: i64, x: i64, y: i64) -> bool {
    (y as f64) < snow_boundary_at(seed, x as f64)
}

/// (標高, 湿度, 雪) からバイオームを分類する純粋関数。
pub fn classify_biome(elevation: f64, moisture: f64, snow: bool, tile: i64) -> BiomeId {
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

/// 座標からバイオームを決める（タイル未指定時は標高・湿度から推定）。
pub fn biome_at(seed: i64, x: i64, y: i64) -> BiomeId {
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
    classify_biome(e, m, is_snow_zone(seed, x, y), t)
}

// ---------------------------------------------------------------- 構造物

/// 決定的チャンクハッシュ [0,1)。lattice_hash と同じく f64 経由で JS と揃える。
pub fn chunk_hash(seed: i64, cx: i64, cy: i64, salt: i64) -> f64 {
    let sum = cx as f64 * 374_761_393.0
        + cy as f64 * 668_265_263.0
        + seed as f64 * 974_634_211.0
        + salt as f64 * 2_246_822_519.0;
    let mut h = js_to_int32(sum);
    h = (h ^ (((h as u32) >> 13) as i32)).wrapping_mul(1_274_126_177);
    ((h ^ (((h as u32) >> 16) as i32)) as u32) as f64 / 4_294_967_296.0
}

/// 構造物の定義（maplogic.ts の STRUCTURES）。
pub struct StructureDef {
    pub id: &'static str,
    /// 表示名（近接ラベル等で使う。コアの描画では未使用）。
    #[allow(dead_code)]
    pub name: &'static str,
    /// "entrance" | "ruin" | "site"
    pub kind: &'static str,
    pub biomes: &'static [BiomeId],
    pub cell_chunks: i64,
    pub chance: f64,
}

pub const STRUCTURES: &[StructureDef] = &[
    StructureDef {
        id: "cave_entrance",
        name: "洞窟の入口",
        kind: "entrance",
        biomes: &["highland", "forest", "dense_forest"],
        cell_chunks: 3,
        chance: 0.55,
    },
    StructureDef {
        id: "dungeon_entrance",
        name: "ダンジョンの入口",
        kind: "entrance",
        biomes: &["highland", "dense_forest", "snowfield"],
        cell_chunks: 6,
        chance: 0.4,
    },
    StructureDef {
        id: "ruins_entrance",
        name: "遺跡の入口",
        kind: "entrance",
        biomes: &["plains", "forest", "dryland"],
        cell_chunks: 5,
        chance: 0.45,
    },
    StructureDef {
        id: "abandoned_camp",
        name: "廃れた野営地",
        kind: "site",
        biomes: &["plains", "forest", "beach"],
        cell_chunks: 4,
        chance: 0.5,
    },
    StructureDef {
        id: "ancient_shrine",
        name: "古い祠",
        kind: "site",
        biomes: &["forest", "dense_forest", "snow_forest", "plains"],
        cell_chunks: 5,
        chance: 0.4,
    },
    StructureDef {
        id: "watchtower_ruins",
        name: "見張り塔の跡",
        kind: "ruin",
        biomes: &["plains", "highland", "dryland"],
        cell_chunks: 6,
        chance: 0.35,
    },
    StructureDef {
        id: "sunken_ruins",
        name: "水辺の遺構",
        kind: "ruin",
        biomes: &["beach", "wetland", "lake"],
        cell_chunks: 6,
        chance: 0.3,
    },
];

/// 配置された構造物。
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedStructure {
    pub structure_id: &'static str,
    pub x: i64,
    pub y: i64,
    pub biome: BiomeId,
}

fn floor_div(a: i64, b: i64) -> i64 {
    a.div_euclid(b)
}

/// そのチャンクに置かれる構造物を決定的に返す（最大1つ）。
pub fn structures_for_chunk(seed: i64, cx: i64, cy: i64) -> Vec<PlacedStructure> {
    for def in STRUCTURES {
        let cell_x = floor_div(cx, def.cell_chunks);
        let cell_y = floor_div(cy, def.cell_chunks);
        let cand_cx = cell_x * def.cell_chunks
            + (chunk_hash(seed, cell_x, cell_y, 11) * def.cell_chunks as f64).floor() as i64;
        let cand_cy = cell_y * def.cell_chunks
            + (chunk_hash(seed, cell_x, cell_y, 23) * def.cell_chunks as f64).floor() as i64;
        if cand_cx != cx || cand_cy != cy {
            continue;
        }
        if chunk_hash(seed, cx, cy, 37) >= def.chance {
            continue;
        }
        let lx = 4 + (chunk_hash(seed, cx, cy, 41) * (CHUNK_SIZE - 8) as f64).floor() as i64;
        let ly = 4 + (chunk_hash(seed, cx, cy, 53) * (CHUNK_SIZE - 8) as f64).floor() as i64;
        let x = cx * CHUNK_SIZE + lx;
        let y = cy * CHUNK_SIZE + ly;
        let biome = biome_at(seed, x, y);
        if !def.biomes.contains(&biome) {
            continue;
        }
        return vec![PlacedStructure {
            structure_id: def.id,
            x,
            y,
            biome,
        }];
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 原本 TS（mapgen.ts）を Node で実行したオラクル値。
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
        ];
        for &(x, y, want) in cases {
            assert_eq!(world_tile_at(x, y), want, "tileAt({x},{y})");
        }
    }

    #[test]
    fn tile_ivs_matches_oracle() {
        // (x, y, fertility, purity, altitude)。サーバー側 g2 の
        // オラクルテストと同一値（原本 TS の Node 実行値）。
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
    fn snow_boundary_matches_oracle() {
        let cases: &[(f64, f64)] = &[
            (0.0, 223.975989),
            (100.0, 223.892062),
            (256.0, 237.752319),
            (512.0, 212.855440),
            (768.0, 241.566693),
            (1023.0, 225.749758),
        ];
        for &(x, want) in cases {
            let got = snow_boundary_at(MAP_SEED, x);
            assert!(
                (got - want).abs() < 1e-4,
                "snowBoundaryAt({x}) = {got}, want {want}"
            );
        }
    }

    #[test]
    fn chunk_zero_sum_matches_oracle() {
        // generateChunk(0,0) のタイル合計（原本 Node 実行値）。
        let mut sum = 0i64;
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                sum += world_tile_at(x, y);
            }
        }
        assert_eq!(sum, 3238);
    }

    /// 原本 TS（maplogic.ts）を Node で実行したオラクル値。
    #[test]
    #[allow(clippy::type_complexity)]
    fn structures_match_oracle() {
        let cases: &[((i64, i64), Option<(&str, i64, i64, &str)>)] = &[
            ((0, 0), None),
            ((5, 5), None),
            ((-1, -1), None),
            ((32, 0), None),
            (
                (11, -16),
                Some(("dungeon_entrance", 361, -508, "snowfield")),
            ),
            ((1, -15), Some(("abandoned_camp", 44, -459, "beach"))),
            (
                (-10, -14),
                Some(("dungeon_entrance", -294, -443, "snowfield")),
            ),
            ((0, -13), Some(("dungeon_entrance", 13, -411, "snowfield"))),
            ((8, -7), Some(("sunken_ruins", 282, -207, "beach"))),
        ];
        for &((cx, cy), want) in cases {
            let got = structures_for_chunk(MAP_SEED, cx, cy);
            match want {
                None => assert!(got.is_empty(), "chunk ({cx},{cy}) should be empty: {got:?}"),
                Some((id, x, y, biome)) => {
                    assert_eq!(got.len(), 1, "chunk ({cx},{cy})");
                    assert_eq!(got[0].structure_id, id);
                    assert_eq!((got[0].x, got[0].y), (x, y));
                    assert_eq!(got[0].biome, biome);
                }
            }
        }
    }
}
