//! オンライン対戦ゲームの共通インターフェースとレジストリ。
//!
//! 原本: deshihito/BOT web/lib/online/types.ts + lib/online/registry.ts
//! ゲーム固有の状態・アクション・ビューはすべて JSON 化可能な値
//! （serde_json::Value）で受け渡す。乱数は 0.0〜1.0 の一様乱数を注入する。
//!
//! 原本レジストリの全26本を移植済み（reversi, connect4, battleship,
//! daifugo, werewolf, babanuki, territory, speed, quizbattle, wordwolf,
//! drawguess, bombpass, shiritori, majority, texas, nanja, liarsdice,
//! countdown, cheat, hagetaka, burst, stopbattle, calcrace,
//! musicalchairs, wordbasket, typerace）。

use serde::Serialize;
use serde_json::Value;

pub mod babanuki;
pub mod battleship;
pub mod bombpass;
pub mod burst;
pub mod calcrace;
pub mod cheat;
pub mod connect4;
pub mod countdown;
pub mod daifugo;
pub mod drawguess;
pub mod hagetaka;
pub mod liarsdice;
pub mod majority;
pub mod musicalchairs;
pub mod nanja;
pub mod quizbattle;
pub mod reversi;
pub mod shiritori;
pub mod speed;
pub mod stopbattle;
pub mod territory;
pub mod texas;
pub mod typerace;
pub mod werewolf;
pub mod wordbasket;
pub mod wordwolf;

/// 注入用乱数（Math.random 相当: 0.0 以上 1.0 未満）。
pub type Rng<'a> = &'a mut (dyn FnMut() -> f64 + Send + 'a);

/// 席情報（原本 SeatInfo）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SeatInfo {
    pub seat: i64,
    pub name: String,
}

/// オンライン対戦の1モジュール（原本 OnlineGameModule）。
/// 状態は JSON 値で持ち回り、モジュールは純粋関数として実装する。
pub trait OnlineGame: Send + Sync {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    fn min_players(&self) -> usize;
    fn max_players(&self) -> usize;
    fn cpu_supported(&self) -> bool;
    fn chat_enabled(&self) -> bool;

    /// 開始状態を作る。不正な人数などは Err（日本語メッセージ）。
    fn create_state(
        &self,
        players: &[SeatInfo],
        options: &Value,
        rng: Rng,
    ) -> Result<Value, String>;
    /// 手を適用する。不正な手は Err（日本語メッセージ）。
    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        rng: Rng,
    ) -> Result<Value, String>;
    /// 秘匿フィルタ済みビューを返す。
    fn view_for(&self, state: &Value, seat: i64) -> Value;
    /// 形式不正は None。
    fn parse_action(&self, raw: &Value) -> Option<Value>;
    /// オプション検証を持つゲームだけ Some を返す（原本 parseOptions）。
    /// None は「検証なし（入力をそのまま使う）」。
    fn parse_options(&self, _raw: &Value) -> Option<Result<Value, String>> {
        None
    }
    fn phase_of(&self, state: &Value) -> String;
    fn is_finished(&self, state: &Value) -> bool;
    /// 対戦中の退出をゲーム側で処理する。未実装なら None。
    fn on_player_left(&self, _state: &Value, _seat: i64) -> Option<Result<Value, String>> {
        None
    }
    /// その seat が CPU で今打つべき手。無ければ None。
    fn cpu_action(&self, _state: &Value, _seat: i64, _rng: Rng) -> Option<Value> {
        None
    }
    /// 時間進行。変化があれば Some（原本 tick: 変化なければ同一参照）。
    fn tick(&self, _state: &Value, _now: i64) -> Option<Value> {
        None
    }
}

pub fn get_online_game(id: &str) -> Option<&'static dyn OnlineGame> {
    match id {
        "reversi" => Some(&reversi::REVERSI),
        "connect4" => Some(&connect4::CONNECT4),
        "battleship" => Some(&battleship::BATTLESHIP),
        "daifugo" => Some(&daifugo::DAIFUGO),
        "werewolf" => Some(&werewolf::WEREWOLF),
        "babanuki" => Some(&babanuki::BABANUKI),
        "territory" => Some(&territory::TERRITORY),
        "speed" => Some(&speed::SPEED),
        "quizbattle" => Some(&quizbattle::QUIZBATTLE),
        "wordwolf" => Some(&wordwolf::WORDWOLF),
        "drawguess" => Some(&drawguess::DRAWGUESS),
        "bombpass" => Some(&bombpass::BOMBPASS),
        "shiritori" => Some(&shiritori::SHIRITORI),
        "majority" => Some(&majority::MAJORITY),
        "texas" => Some(&texas::TEXAS),
        "nanja" => Some(&nanja::NANJA),
        "liarsdice" => Some(&liarsdice::LIARSDICE),
        "countdown" => Some(&countdown::COUNTDOWN),
        "cheat" => Some(&cheat::CHEAT),
        "hagetaka" => Some(&hagetaka::HAGETAKA),
        "burst" => Some(&burst::BURST),
        "stopbattle" => Some(&stopbattle::STOPBATTLE),
        "calcrace" => Some(&calcrace::CALCRACE),
        "musicalchairs" => Some(&musicalchairs::MUSICALCHAIRS),
        "wordbasket" => Some(&wordbasket::WORDBASKET),
        "typerace" => Some(&typerace::TYPERACE),
        _ => None,
    }
}

pub fn list_online_games() -> Vec<&'static dyn OnlineGame> {
    vec![
        &reversi::REVERSI,
        &connect4::CONNECT4,
        &battleship::BATTLESHIP,
        &daifugo::DAIFUGO,
        &werewolf::WEREWOLF,
        &babanuki::BABANUKI,
        &territory::TERRITORY,
        &speed::SPEED,
        &quizbattle::QUIZBATTLE,
        &wordwolf::WORDWOLF,
        &drawguess::DRAWGUESS,
        &bombpass::BOMBPASS,
        &shiritori::SHIRITORI,
        &majority::MAJORITY,
        &texas::TEXAS,
        &nanja::NANJA,
        &liarsdice::LIARSDICE,
        &countdown::COUNTDOWN,
        &cheat::CHEAT,
        &hagetaka::HAGETAKA,
        &burst::BURST,
        &stopbattle::STOPBATTLE,
        &calcrace::CALCRACE,
        &musicalchairs::MUSICALCHAIRS,
        &wordbasket::WORDBASKET,
        &typerace::TYPERACE,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_ported_games() {
        assert!(get_online_game("reversi").is_some());
        assert!(get_online_game("connect4").is_some());
        assert!(get_online_game("werewolf").is_some());
        assert!(get_online_game("nosuchgame").is_none());
        assert_eq!(list_online_games().len(), 26);
    }
}
