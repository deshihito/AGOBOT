//! 原本 web/lib/worldbox/ の純粋ロジック移植（グループ別）。
//!
//! - g1: save / spawn / presence / mapgen / chat / metrics / ops 系
//! - g2: tiles / objects / containers / ground-items / machines / rails /
//!   warp / instances 系
//! - g3: items / profile / economy / trade / stalls / market / guild-shop /
//!   fishing / board / requests 系
//! - g4: nations / roles / party / war / pvp / mobs / arena / tournament /
//!   casino / racing / vitals 系

pub mod g1;
pub mod g2;
pub mod g3;
pub mod g4;
