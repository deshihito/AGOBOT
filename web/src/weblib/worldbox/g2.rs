//! 原本 web/lib/worldbox/ の純粋ロジック移植（グループ g2）。
//! 対象: tiles, objects, containers, ground-items, machines, rails, warp,
//! instances, mapgen/maplogic, weather, daynight, rng, seasons, acl,
//! lobby/lobby-floors（必要範囲）, profile/vitals（インベントリ基盤の範囲）。

pub mod containers;
pub mod ground_items;
pub mod instances;
pub mod inv;
pub mod items;
pub mod lobby;
pub mod machines;
pub mod mapgen;
pub mod objects;
pub mod rails;
pub mod tiles;
pub mod util;
pub mod warp;
