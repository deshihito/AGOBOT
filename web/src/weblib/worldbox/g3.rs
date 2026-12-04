//! 原本 web/lib/worldbox/ の純粋ロジック移植（グループ g3）。
//!
//! 担当: items / profile / economy / economy-bridge / trade / stalls /
//! market / guild-shop / shops / fishing / board / requests / achievements。
//! 他グループ担当 lib のうち本グループのルートが必要とする最小限の
//! 純粋関数（presence の ID・解釈、save の解釈、nations / nation-settings
//! の解釈、mapgen/maplogic/objects/weather の釣り関連、vitals の
//! consumeEffect、chat のイベント整形）は shared / fishing に置く
//! （保存形式・名前空間の再現が目的で、担当グループの移植と競合しない）。

pub mod board;
pub mod bridge;
pub mod data;
pub mod economy;
pub mod fishing;
pub mod guild_shop;
pub mod items;
pub mod market;
pub mod profile;
pub mod shared;
pub mod shops;
pub mod stalls;
pub mod trade;
pub mod util;
