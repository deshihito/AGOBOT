//! 原本 web/lib/worldbox/maplogic.ts の structuresForChunk 移植。
//!
//! 構造物配置はスーパーセル方式: セルに候補は最大1つ。最初に一致した
//! 種類だけを返す（最大1つ）。

use super::super::g2::mapgen::{biome_at, chunk_hash, CHUNK_SIZE, MAP_SEED};

pub struct StructureDef {
    pub id: &'static str,
    pub cell_chunks: i64,
    pub chance: f64,
    pub biomes: &'static [&'static str],
}

pub const STRUCTURES: &[StructureDef] = &[
    StructureDef {
        id: "cave_entrance",
        cell_chunks: 3,
        chance: 0.55,
        biomes: &["highland", "forest", "dense_forest"],
    },
    StructureDef {
        id: "dungeon_entrance",
        cell_chunks: 6,
        chance: 0.4,
        biomes: &["highland", "dense_forest", "snowfield"],
    },
    StructureDef {
        id: "ruins_entrance",
        cell_chunks: 5,
        chance: 0.45,
        biomes: &["plains", "forest", "dryland"],
    },
    StructureDef {
        id: "abandoned_camp",
        cell_chunks: 4,
        chance: 0.5,
        biomes: &["plains", "forest", "beach"],
    },
    StructureDef {
        id: "ancient_shrine",
        cell_chunks: 5,
        chance: 0.4,
        biomes: &["forest", "dense_forest", "snow_forest", "plains"],
    },
    StructureDef {
        id: "watchtower_ruins",
        cell_chunks: 6,
        chance: 0.35,
        biomes: &["plains", "highland", "dryland"],
    },
    StructureDef {
        id: "sunken_ruins",
        cell_chunks: 6,
        chance: 0.3,
        biomes: &["beach", "wetland", "lake"],
    },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedStructure {
    pub structure_id: &'static str,
    pub x: i64,
    pub y: i64,
    pub biome: &'static str,
}

/// 原本 structuresForChunk（そのチャンクに置かれる構造物を最大1つ返す）。
pub fn structures_for_chunk(seed: i64, cx: i64, cy: i64) -> Vec<PlacedStructure> {
    for def in STRUCTURES {
        let cell_x = cx.div_euclid(def.cell_chunks);
        let cell_y = cy.div_euclid(def.cell_chunks);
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

/// 原本 dungeonEntranceNear（party ルート）: 自分のチャンク±1 の3×3を
/// 走査し、範囲内の最初のダンジョン入口を返す。
pub fn dungeon_entrance_near(x: f64, y: f64, range: f64) -> Option<PlacedStructure> {
    let pcx = (x.floor() as i64).div_euclid(CHUNK_SIZE);
    let pcy = (y.floor() as i64).div_euclid(CHUNK_SIZE);
    for cy in (pcy - 1)..=(pcy + 1) {
        for cx in (pcx - 1)..=(pcx + 1) {
            for st in structures_for_chunk(MAP_SEED as i64, cx, cy) {
                if st.structure_id != "dungeon_entrance" {
                    continue;
                }
                let d = ((st.x as f64 + 0.5 - x).powi(2) + (st.y as f64 + 0.5 - y).powi(2)).sqrt();
                if d <= range {
                    return Some(st);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structures_deterministic() {
        let mut total = 0;
        for cy in -10..10 {
            for cx in -10..10 {
                let a = structures_for_chunk(MAP_SEED as i64, cx, cy);
                let b = structures_for_chunk(MAP_SEED as i64, cx, cy);
                assert_eq!(a, b);
                assert!(a.len() <= 1);
                total += a.len();
            }
        }
        assert!(total > 0);
    }

    /// 原本 TS（maplogic.ts）を Node で実行したオラクル値。
    /// クライアント側 web/client/src/wb_mapgen.rs のオラクルと同一。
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
            ((3, 3), None),
            ((-7, 2), None),
            ((20, -20), None),
        ];
        for &((cx, cy), want) in cases {
            let got = structures_for_chunk(MAP_SEED as i64, cx, cy);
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

    #[test]
    fn dungeon_entrance_found_near_itself() {
        // どこかにダンジョン入口があることと、その中心では検出できること
        let mut found = None;
        'outer: for cy in -30..30 {
            for cx in -30..30 {
                for st in structures_for_chunk(MAP_SEED as i64, cx, cy) {
                    if st.structure_id == "dungeon_entrance" {
                        found = Some(st);
                        break 'outer;
                    }
                }
            }
        }
        let st = found.expect("dungeon entrance exists in range");
        let near = dungeon_entrance_near(st.x as f64 + 0.5, st.y as f64 + 0.5, 5.0);
        assert_eq!(near, Some(st));
        assert_eq!(dungeon_entrance_near(-100000.0, -100000.0, 5.0), None);
    }
}
