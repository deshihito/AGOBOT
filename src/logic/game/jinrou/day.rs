//! 昼フェーズ（投票・追放）と勝敗・レートの純ロジック。
//!
//! 元: core/game/jinrou/results.py（run_voting_phase の集計、_execute_player、
//!     _record_team_win、_check_koumorimuni_win）
//!     core/game/jinrou/gameloop.py（check_victory）
//!     core/game/jinrou/ratings.py（calculate_elo_change / can_end_game /
//!     surrender_winner_is_wolf）
//!
//! 投票パネル・結果送信・DB への戦績/レート記録は配線側の責務。

use super::roles::*;
use super::state::{JinrouGame, PlayerId, RevealEvent};
use std::collections::HashMap;

/// 投票の集計結果（run_voting_phase の分岐に対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoteOutcome {
    /// 投票が1件もない（「投票なし。追放はありません。」）。
    NoVotes,
    /// 最多票が同数（「同数票のためスキップされました。」）。
    Tie,
    /// スキップが最多票（「投票の結果、スキップされました。」）。
    Skip,
    /// 追放対象が決まった。
    Execute(PlayerId),
}

/// 投票を集計する（results.run_voting_phase の Counter 集計部）。
/// game.voted_count は {投票者: "skip" または対象IDの文字列}。
pub fn tally_votes(game: &JinrouGame) -> VoteOutcome {
    if game.voted_count.is_empty() {
        return VoteOutcome::NoVotes;
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for v in game.voted_count.values() {
        *counts.entry(v.as_str()).or_insert(0) += 1;
    }
    let top = *counts.values().max().unwrap();
    let leaders: Vec<&str> = counts
        .iter()
        .filter(|(_, &c)| c == top)
        .map(|(&k, _)| k)
        .collect();
    if leaders.len() > 1 {
        return VoteOutcome::Tie;
    }
    match leaders[0] {
        "skip" => VoteOutcome::Skip,
        s => match s.parse::<PlayerId>() {
            Ok(id) => VoteOutcome::Execute(id),
            Err(_) => VoteOutcome::NoVotes,
        },
    }
}

/// 追放の結果。
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionOutcome {
    /// 実際に追放されたプレイヤー（肩代わり後は奴隷）。
    pub actual_target: PlayerId,
    /// 貴族の処刑が奴隷に肩代わりされた場合の元の貴族。
    pub substituted_from: Option<PlayerId>,
    /// 追放された者の霊媒結果（色）。霊媒師への通知用。
    pub reibai_color: &'static str,
    /// 追放された者の役職（大霊媒師への通知用）。
    pub executed_role: &'static str,
    /// ハゲが追放されて個人勝利したか（この場合ゲーム終了）。
    pub hage_win: bool,
    /// リア充の道連れで追放された相方。
    pub partner_died: Option<PlayerId>,
    /// もくもくが全滅して役職構成が公開される場合のリスト。
    pub mokumoku_reveal: Option<Vec<&'static str>>,
}

/// 処刑の実処理（results._execute_player）。
/// 貴族の肩代わり → 追放 → 裏役職の判明 → ハゲ勝利判定 → リア充の道連れ。
/// 対象が参加者でない場合は何もせず None を返す。
///
/// Python 版の肩代わりは「奴隷が guild メンバーとして存在し、かつ生存」
/// が条件。ここでは「参加者であり、かつ生存」で近似する（guild 存在確認は
/// 配線側の責務。AI 席など guild にいない参加者では挙動が異なりうる）。
pub fn execute_player(game: &mut JinrouGame, target_id: PlayerId) -> Option<ExecutionOutcome> {
    let mut actual_target_id = target_id;
    let mut substituted_from = None;

    if game.role_of(actual_target_id) == Some(NOBLE) {
        if let Some(&slave_id) = game.kizoku_slave.get(&actual_target_id) {
            if game.players.contains(&slave_id) && game.alive_players.contains(&slave_id) {
                substituted_from = Some(actual_target_id);
                actual_target_id = slave_id;
            }
        }
    }

    if !game.players.contains(&actual_target_id) {
        return None;
    }

    game.last_executed = Some(actual_target_id);
    game.silenced_players.insert(actual_target_id);
    game.alive_players.retain(|&p| p != actual_target_id);

    // 裏役職の判明トリガー（死亡時）
    game.check_and_reveal_ura(actual_target_id, RevealEvent::Death);

    let executed_role = game.role_of(actual_target_id).unwrap_or("不明");
    let mut out = ExecutionOutcome {
        actual_target: actual_target_id,
        substituted_from,
        reibai_color: reibai_color(executed_role),
        executed_role,
        hage_win: false,
        partner_died: None,
        mokumoku_reveal: game.mokumoku_reveal_roles(actual_target_id),
    };

    if executed_role == HAGE {
        // ハゲが追放されたらハゲの個人勝利でゲーム終了（道連れ処理は行わない）。
        out.hage_win = true;
        game.is_running = false;
        return Some(out);
    }

    for &(a, b) in &game.riacchu_pairs.clone() {
        if a == actual_target_id || b == actual_target_id {
            let partner_id = if a == actual_target_id { b } else { a };
            if game.alive_players.contains(&partner_id) {
                out.partner_died = Some(partner_id);
                game.silenced_players.insert(partner_id);
                game.alive_players.retain(|&p| p != partner_id);
            }
            break;
        }
    }

    Some(out)
}

/// 勝敗（gameloop.check_victory）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Victory {
    /// 人狼（人狼/デカ狼）が全滅 → 村人陣営の勝利。
    Village,
    /// 人狼側の生存数が非人狼側以上 → 人狼陣営の勝利。
    Wolf,
}

/// 勝敗判定。決着していなければ None。
/// Python 版は is_running でない場合も true（終了扱い）を返すが、
/// ここでは呼び出し側が is_running を先に確認する前提で勝敗だけを返す。
pub fn check_victory(game: &JinrouGame) -> Option<Victory> {
    let wolves_alive = game
        .alive_players
        .iter()
        .filter(|&&p| matches!(game.role_of(p), Some(WEREWOLF) | Some(BIG_WOLF)))
        .count();
    if wolves_alive == 0 {
        return Some(Victory::Village);
    }
    let (wolves, non_wolves) = game.side_counts();
    if wolves >= non_wolves {
        return Some(Victory::Wolf);
    }
    None
}

/// 陣営勝利時の勝者一覧（results._record_team_win）。
/// ハゲは常に対象外。コウモリむには生存していれば陣営によらず個人勝利。
/// それ以外は _is_wolf_side が winner_is_wolf と一致する全参加者（死亡者含む）。
pub fn team_winners(game: &JinrouGame, winner_is_wolf: bool) -> Vec<PlayerId> {
    let mut winners = Vec::new();
    for &p in &game.players {
        match game.role_of(p) {
            Some(HAGE) => continue,
            Some(BAT_MUNI) => {
                if game.alive_players.contains(&p) {
                    winners.push(p);
                }
            }
            _ => {
                if game.is_wolf_side(p) == winner_is_wolf {
                    winners.push(p);
                }
            }
        }
    }
    winners
}

/// 生存中のコウモリむに（results._check_koumorimuni_win の対象者）。
/// 陣営の勝敗確定時に追加で個人勝利する。
pub fn koumori_winners(game: &JinrouGame) -> Vec<PlayerId> {
    game.alive_players
        .iter()
        .copied()
        .filter(|&p| game.role_of(p) == Some(BAT_MUNI))
        .collect()
}

/// Elo 式レート変動（ratings.calculate_elo_change）。
/// 戻り値は (勝者の変動, 敗者の変動)。人狼陣営の勝利時は K=48、それ以外は K=32。
pub fn elo_change(winner_rating: f64, loser_rating: f64, winner_is_wolf: bool) -> (f64, f64) {
    let k = if winner_is_wolf {
        ELO_WOLF_WIN_K
    } else {
        ELO_BASE_K
    };
    let expected_score = 1.0 / (1.0 + 10f64.powf((loser_rating - winner_rating) / 400.0));
    let rating_change = k * (1.0 - expected_score);
    (rating_change, -rating_change)
}

/// 人狼を途中で終了できるか（ratings.can_end_game）。
/// 参加者・ホスト・サーバー管理者（administrator / manage_guild）。
/// has_admin_perms は呼び出し側が権限オブジェクトから判定して渡す。
pub fn can_end_game(game: &JinrouGame, user_id: PlayerId, has_admin_perms: bool) -> bool {
    if has_admin_perms {
        return true;
    }
    game.host_id == Some(user_id) || game.players.contains(&user_id)
}

/// 投了時の勝者陣営（ratings.surrender_winner_is_wolf）。
/// 開始前・役職未確定・非参加者なら None（記録しない）。
/// Some(true) は人狼陣営の勝ち、Some(false) は村人陣営の勝ち。
/// 投了者と反対側が勝者になるため、投了者は必ず敗北として記録される。
pub fn surrender_winner_is_wolf(game: &JinrouGame, user_id: PlayerId) -> Option<bool> {
    if !game.started {
        return None;
    }
    if game.roles.is_empty() {
        return None;
    }
    if !game.players.contains(&user_id) {
        return None;
    }
    Some(!game.is_wolf_side(user_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_with(roles: &[(PlayerId, &'static str)], alive: &[PlayerId]) -> JinrouGame {
        let mut g = JinrouGame::new();
        g.players = roles.iter().map(|&(id, _)| id).collect();
        g.roles = roles.iter().copied().collect();
        g.alive_players = alive.to_vec();
        g.started = true;
        g.is_running = true;
        g
    }

    #[test]
    fn tally_votes_cases() {
        let mut g = game_with(&[(1, SEER), (2, WEREWOLF), (3, VILLAGER)], &[1, 2, 3]);
        assert_eq!(tally_votes(&g), VoteOutcome::NoVotes);
        g.voted_count.insert(1, "2".to_string());
        g.voted_count.insert(3, "2".to_string());
        g.voted_count.insert(2, "skip".to_string());
        assert_eq!(tally_votes(&g), VoteOutcome::Execute(2));
        // 同数なら Tie
        let mut g = game_with(&[(1, SEER), (2, WEREWOLF), (3, VILLAGER)], &[1, 2, 3]);
        g.voted_count.insert(1, "2".to_string());
        g.voted_count.insert(3, "skip".to_string());
        assert_eq!(tally_votes(&g), VoteOutcome::Tie);
        // スキップ最多なら Skip
        let mut g = game_with(&[(1, SEER), (2, WEREWOLF), (3, VILLAGER)], &[1, 2, 3]);
        g.voted_count.insert(1, "skip".to_string());
        g.voted_count.insert(3, "skip".to_string());
        g.voted_count.insert(2, "1".to_string());
        assert_eq!(tally_votes(&g), VoteOutcome::Skip);
    }

    #[test]
    fn execute_player_plain_and_reibai() {
        let mut g = game_with(&[(1, SEER), (2, BIG_WOLF), (3, VILLAGER)], &[1, 2, 3]);
        let out = execute_player(&mut g, 2).unwrap();
        assert_eq!(out.actual_target, 2);
        assert_eq!(out.substituted_from, None);
        assert_eq!(out.executed_role, BIG_WOLF);
        assert_eq!(out.reibai_color, "黒"); // デカ狼は霊媒では黒
        assert!(!out.hage_win);
        assert_eq!(g.last_executed, Some(2));
        assert!(!g.alive_players.contains(&2));
        assert!(g.silenced_players.contains(&2));
        // 参加者でない対象は None
        assert!(execute_player(&mut g, 99).is_none());
    }

    #[test]
    fn execute_noble_substitutes_slave() {
        let mut g = game_with(&[(1, SEER), (2, NOBLE), (3, SLAVE)], &[1, 2, 3]);
        g.kizoku_slave.insert(2, 3);
        let out = execute_player(&mut g, 2).unwrap();
        assert_eq!(out.actual_target, 3);
        assert_eq!(out.substituted_from, Some(2));
        assert!(g.alive_players.contains(&2));
        assert!(!g.alive_players.contains(&3));
        assert_eq!(g.last_executed, Some(3));
    }

    #[test]
    fn execute_hage_wins_and_stops_game() {
        let mut g = game_with(
            &[(1, SEER), (2, HAGE), (3, LOVERS), (4, LOVERS)],
            &[1, 2, 3, 4],
        );
        g.riacchu_pairs.push((3, 4));
        let out = execute_player(&mut g, 2).unwrap();
        assert!(out.hage_win);
        assert!(!g.is_running);
        // ハゲ勝利で即終了するため道連れ処理は走らない
        let mut g = game_with(&[(1, LOVERS), (2, LOVERS), (3, HAGE)], &[1, 2, 3]);
        g.riacchu_pairs.push((1, 2));
        let out = execute_player(&mut g, 1).unwrap();
        assert_eq!(out.partner_died, Some(2));
        assert!(!g.alive_players.contains(&2));
        assert!(g.silenced_players.contains(&2));
    }

    #[test]
    fn victory_rules() {
        // 人狼全滅 → 村人勝利（狂人が残っていても人狼/デカ狼がいなければ村人）
        let g = game_with(&[(1, MADMAN), (2, SEER), (3, VILLAGER)], &[1, 2, 3]);
        assert_eq!(check_victory(&g), Some(Victory::Village));
        // 人狼側 >= 非人狼側 → 人狼勝利（狂人も人狼側に数える）
        let g = game_with(&[(1, WEREWOLF), (2, MADMAN), (3, SEER)], &[1, 2, 3]);
        assert_eq!(check_victory(&g), Some(Victory::Wolf));
        // 人狼1・村人側2 → 継続
        let g = game_with(&[(1, WEREWOLF), (2, SEER), (3, VILLAGER)], &[1, 2, 3]);
        assert_eq!(check_victory(&g), None);
        // ワンころ（飼い主死亡）は人狼側に数える
        let mut g = game_with(
            &[(1, WEREWOLF), (2, WANKORO), (3, SEER), (4, KNIGHT)],
            &[1, 2, 3],
        );
        g.wan_owner.insert(2, 4);
        assert_eq!(check_victory(&g), Some(Victory::Wolf));
    }

    // オラクル: Python results._record_team_win の勝者集合と照合。
    #[test]
    fn team_winners_match_python_oracle() {
        let roles = &[
            (1, WEREWOLF),
            (2, SEER),
            (3, HAGE),
            (4, BAT_MUNI),
            (5, MADMAN),
        ];
        // 村人勝利時: 勝者は [2, 4]（占い師 + 生存コウモリむに。ハゲは除外）
        let g = game_with(roles, &[2, 4]);
        assert_eq!(team_winners(&g, false), vec![2, 4]);
        // 人狼勝利時: 勝者は [1, 5]（人狼 + 狂人）
        let g = game_with(roles, &[1, 5]);
        assert_eq!(team_winners(&g, true), vec![1, 5]);
        // コウモリむにが死んでいれば人狼勝利でも勝者に入らない
        let g = game_with(&[(1, WEREWOLF), (2, BAT_MUNI)], &[1]);
        assert_eq!(team_winners(&g, true), vec![1]);
        assert_eq!(koumori_winners(&g), Vec::<PlayerId>::new());
        let g = game_with(&[(1, WEREWOLF), (2, BAT_MUNI)], &[1, 2]);
        assert_eq!(koumori_winners(&g), vec![2]);
    }

    // オラクル: Python ratings.calculate_elo_change の実測値と照合。
    #[test]
    fn elo_change_matches_python_oracle() {
        let cases = [
            (1500.0, 1500.0, false, 16.0),
            (1500.0, 1500.0, true, 24.0),
            (1600.0, 1500.0, false, 11.5179200063),
            (1600.0, 1500.0, true, 17.2768800095),
            (1500.0, 1600.0, false, 20.4820799937),
            (1500.0, 1600.0, true, 30.7231199905),
            (2000.0, 1200.0, false, 0.3168316832),
            (2000.0, 1200.0, true, 0.4752475248),
            (1200.0, 2000.0, false, 31.6831683168),
            (1200.0, 2000.0, true, 47.5247524752),
        ];
        for (wr, lr, wolf, expect) in cases {
            let (win, lose) = elo_change(wr, lr, wolf);
            assert!(
                (win - expect).abs() < 1e-9,
                "elo {wr}/{lr}/{wolf}: {win} != {expect}"
            );
            assert_eq!(lose, -win);
        }
    }

    // オラクル: Python ratings.can_end_game / surrender_winner_is_wolf と照合。
    #[test]
    fn can_end_and_surrender_match_python_oracle() {
        let mut g = game_with(&[(1, WEREWOLF), (2, SEER)], &[1, 2]);
        g.host_id = Some(50);
        assert!(can_end_game(&g, 1, false)); // 参加者
        assert!(can_end_game(&g, 50, false)); // ホスト
        assert!(can_end_game(&g, 99, true)); // 管理者
        assert!(!can_end_game(&g, 99, false)); // 部外者

        assert_eq!(surrender_winner_is_wolf(&g, 1), Some(false)); // 狼が投了 → 村人の勝ち
        assert_eq!(surrender_winner_is_wolf(&g, 2), Some(true)); // 村人が投了 → 狼の勝ち
        assert_eq!(surrender_winner_is_wolf(&g, 99), None); // 非参加者
        g.started = false;
        assert_eq!(surrender_winner_is_wolf(&g, 1), None); // 開始前
    }
}
