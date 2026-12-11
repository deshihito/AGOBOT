//! 人狼の「振り返り表」: ゲーム中の夜の行動と昼の追放を記録し、終了時に 1 つの埋め込みにまとめる。
//!
//! - 記録はメモリだけ（``game.review``）。新しいゲームでは JinrouGame.__init__ で空に戻る。
//! - ゲームのルールや判定には一切関わらない。cogs/jinrou.py の決まった場所から呼ぶだけ。
//! - 名前は ``game.players`` の Member から取るので、グローバル（複数サーバー）のゲームでも
//!   ゲームのチャンネルのサーバーにいない人の名前が出せる。

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/jinrou/jinrou_review.py:9:0)

pub use crate::core::support::emojis::JINROU;
pub use crate::core::support::emojis::LOUPE;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

pub use crate::core::game::hub::game_v2::text_panel;

pub const COLOR: i64 = 16777215;

pub const WOLF_ROLES: (&str, &str) = ("人狼", "デカ狼");

pub const ACTION_TEXT: &[(&str, &str)] = &[
    ("騎士", "🛡 {a} が {t} を護衛"),
    ("罠師", "🪤 {a} が {t} に罠"),
    ("マサイ族", "👀 {a} が {t} を観察"),
    ("陽キャ", "🎉 {a} が {t} を誘う"),
    ("あごむに破道砲", "💥 {a} が {t} に破道砲"),
    ("ワンころ", "🐶 {a} が {t} を飼い主に"),
    ("大霊媒師", "🔮 {a} が {t} を霊視"),
];

pub const ATTACK_TEXT: &[(&str, &str)] = &[
    ("success", "成功"),
    ("guarded", "護衛で失敗"),
    ("party", "パーティで失敗"),
    ("trapped", "罠で返り討ち"),
    ("evaded", "マサイ族が回避"),
    ("attacker_dead", "襲撃者が先に死亡"),
];

// UNIMPLEMENTED: function `_log` has unannotated parameter(s): game (core/game/jinrou/jinrou_review.py:37:0)

// UNIMPLEMENTED: function `name_of` has unannotated parameter(s): game, uid (core/game/jinrou/jinrou_review.py:43:0)

// UNIMPLEMENTED: function `note_divine` has unannotated parameter(s): game, seer_id, target_id, result (core/game/jinrou/jinrou_review.py:50:0)

// UNIMPLEMENTED: function `record_night` has unannotated parameter(s): game, actions, cancelled, attacks, died (core/game/jinrou/jinrou_review.py:57:0)

// UNIMPLEMENTED: function `record_day` has unannotated parameter(s): game, executed (core/game/jinrou/jinrou_review.py:89:0)

// UNIMPLEMENTED: function `build_view` has unannotated parameter(s): game (core/game/jinrou/jinrou_review.py:98:0)

fn main() {}
