//! 人狼（AGO 人狼）の純粋ロジック（Discord 非依存）。
//!
//! 元: core/game/jinrou/（common.py / game.py / lifecycle.py の assign_roles /
//!     gameloop.py の役職・勝敗・フェーズ遷移 / results.py / ratings.py /
//!     helpers.py / views.py の夜アクション確定部）
//!
//! 構成:
//! - roles: 役職定義・定数・白黒判定・裏役職表・発展表
//! - state: JinrouGame の状態と表示役職・裏役職の判明・人狼側判定
//! - assign: 役職配布
//! - night: 夜フェーズの要求数計算と夜アクションの解決
//! - day: 投票集計・追放・勝敗判定・Elo・投了
//!
//! 対象外（配線・実行側の責務）:
//! - AI 補完（ai_fill.py の生成実行と固定プリセット配布、autoplay.py の
//!   LLM 代打ち実行。ただし代打ちが使う占い結果の計算式は night に含む）
//! - 画像・パネル・View（views.py の描画と操作受付）
//! - DB 保存（戦績・レートの記録、スナップショットによる対局復旧）
//! - フェーズの待機ループと Discord への送信（gameloop.py の async 実行部）
//! - 募集・参加受付（entry.py、lifecycle.py のパネル操作）

pub mod assign;
pub mod day;
pub mod night;
pub mod roles;
pub mod state;

pub use assign::assign_roles;
pub use day::{
    can_end_game, check_victory, elo_change, execute_player, koumori_winners,
    surrender_winner_is_wolf, tally_votes, team_winners, Victory, VoteOutcome,
};
pub use night::{divine_result, required_night_actions, resolve_night, NightResolution};
pub use roles::*;
pub use state::{JinrouGame, PlayerId, RevealEvent, NO_TARGET};
