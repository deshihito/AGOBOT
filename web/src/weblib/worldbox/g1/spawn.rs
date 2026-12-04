//! 原本 web/lib/worldbox/spawn.ts の移植（初期スポーン・純粋ロジック）。

use super::mapgen::{tile_at, MAP_SEED, T_DIRT, T_GRASS, T_SAND, T_SNOW};

/// 初期スポーンの抽選範囲（原点からの半径、タイル）。
pub const SPAWN_RADIUS: i64 = 2000;
/// 抽選の試行回数。これで当たらなければ決定的スキャンに落ちる。
const SPAWN_TRIES: i64 = 256;

/// スポーンできるタイル（陸の歩行可能タイル）。
pub fn is_spawnable_tile(id: i64) -> bool {
    id == T_GRASS || id == T_DIRT || id == T_SAND || id == T_SNOW
}

/// ランダムなスポーン地点（タイル中心座標）を返す。
/// rand は [0, 1) の乱数源。
pub fn pick_random_spawn(rand: &mut dyn FnMut() -> f64, seed: i64) -> (f64, f64) {
    let span = SPAWN_RADIUS * 2 + 1;
    for _ in 0..SPAWN_TRIES {
        let tx = (rand() * span as f64).floor() as i64 - SPAWN_RADIUS;
        let ty = (rand() * span as f64).floor() as i64 - SPAWN_RADIUS;
        if is_spawnable_tile(tile_at(tx, ty, seed)) {
            return (tx as f64 + 0.5, ty as f64 + 0.5);
        }
    }
    // 決定的フォールバック: 原点からリング状に最初のスポーン可能タイルを探す
    for r in 0..=256_i64 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                if is_spawnable_tile(tile_at(dx, dy, seed)) {
                    return (dx as f64 + 0.5, dy as f64 + 0.5);
                }
            }
        }
    }
    (0.5, 0.5)
}

/// 既定シード版。
pub fn pick_random_spawn_default(rand: &mut dyn FnMut() -> f64) -> (f64, f64) {
    pick_random_spawn(rand, MAP_SEED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::worldbox::g1::rng::make_rng;

    #[test]
    fn spawn_lands_on_spawnable_tile() {
        let mut rng = make_rng(7);
        let (x, y) = pick_random_spawn(&mut || rng.next_f64(), MAP_SEED);
        let id = tile_at(x.floor() as i64, y.floor() as i64, MAP_SEED);
        assert!(is_spawnable_tile(id), "tile {id} not spawnable");
        assert_eq!(x.fract(), 0.5);
    }
}
