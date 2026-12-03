//! 夜フェーズの純ロジック。
//!
//! 元: core/game/jinrou/gameloop.py（run_night_phase の要求アクション数計算、
//!     process_night_results の解決処理）
//!     core/game/jinrou/views.py（占い結果の確定・大霊媒師の調査・マサイ族の観察、
//!     あごむに破道砲の使用可能日）
//!     core/game/jinrou/autoplay.py（代打ち時の占い結果計算も同式）
//!
//! Discord への送信・削除・待機ループは配線側の責務。ここでは
//! 「集まった night_actions をどう解決するか」だけを扱う。

use super::roles::*;
use super::state::{JinrouGame, PlayerId, RevealEvent, NO_TARGET};
use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::{HashMap, HashSet};

/// フェーズの長さ（秒）。Python 版の固定値。
pub const DISCUSSION_SECONDS: u64 = 150;
pub const NIGHT_SECONDS: u64 = 60;
pub const VOTE_SECONDS: u64 = 40;
pub const CHAIRMAN_VOTE_SECONDS: u64 = 60;

/// あごむに破道砲が使用可能になる夜（第3夜以降）。
pub const HADOUHOU_MIN_DAY: u32 = 3;
/// ミュージシャンのパーティ招待人数。
pub const MUSICIAN_PARTY_SIZE: usize = 4;
/// パーティに狼が混じっていた場合に非狼が死ぬ確率。
pub const MUSICIAN_PARTY_KILL_CHANCE: f64 = 0.3;
/// マサイ族の襲撃回避確率。
pub const MAASAI_EVASION_CHANCE: f64 = 0.5;
/// ビー玉ブレイカー生存時の占い逆転確率。
pub const MARBLE_FLIP_CHANCE: f64 = 0.3;

/// 1人で夜アクションを要求される役職（run_night_phase の req_roles_single）。
/// ワンころは初日のみ追加される。
pub const SINGLE_ACTION_ROLES: [&str; 6] = [SEER, KNIGHT, TRAPPER, CANNON, MAASAI, PARTY_PERSON];

/// 夜フェーズが完了するために必要なアクション数（run_night_phase の req 計算）。
/// - SINGLE_ACTION_ROLES の生存者数
/// - 人狼/デカ狼が1人でも生存していれば +1（狼陣営で1アクション）
/// - 死者がいる場合のみ、大霊媒師の生存者数
/// - パーティ未開催の場合のみ、ミュージシャンの生存者数
pub fn required_night_actions(game: &JinrouGame) -> usize {
    let mut roles_single: Vec<&str> = SINGLE_ACTION_ROLES.to_vec();
    if game.day_count == 1 {
        roles_single.push(WANKORO);
    }
    let mut req = game
        .alive_players
        .iter()
        .filter(|&&p| roles_single.contains(&game.role_of(p).unwrap_or("")))
        .count();
    if game
        .alive_players
        .iter()
        .any(|&p| matches!(game.role_of(p), Some(WEREWOLF) | Some(BIG_WOLF)))
    {
        req += 1;
    }
    let alive_set: HashSet<PlayerId> = game.alive_players.iter().copied().collect();
    let has_dead = game.players.iter().any(|p| !alive_set.contains(p));
    if has_dead {
        req += game.alive_with_role(GREAT_MEDIUM);
    }
    if !game.musician_party_used {
        req += game.alive_with_role(MUSICIAN);
    }
    req
}

/// 占い結果の確定（views.py の ActionSelectView / autoplay の代打ちと同式）。
/// デカ狼は常に「白」。ビー玉ブレイカーが生存していれば 30% で逆転する
/// （コメントには「もくもく生存で」とあるが、Python の実装条件は
/// ビー玉ブレイカーのみ。そのまま再現する）。
pub fn divine_result<R: Rng>(
    game: &JinrouGame,
    target_role: Option<&str>,
    rng: &mut R,
) -> &'static str {
    let mut res = match target_role {
        Some(BIG_WOLF) => "白",
        Some(role) => uranai_color(role),
        None => "白",
    };
    if game.alive_with_role(MARBLE_BREAKER) > 0 && rng.gen_bool(MARBLE_FLIP_CHANCE) {
        res = if res == "黒" { "白" } else { "黒" };
    }
    res
}

/// 大霊媒師が死者を調べた結果（views.py: reibai_color + 役職そのもの）。
pub fn great_medium_result(
    game: &JinrouGame,
    target: PlayerId,
) -> Option<(&'static str, &'static str)> {
    game.role_of(target).map(|r| (reibai_color(r), r))
}

/// マサイ族の観察（views.py）: 対象が人狼/デカ狼なら回避準備が整う。
/// 準備が新たに整ったら true。
pub fn observe_target(game: &mut JinrouGame, observer: PlayerId, target: PlayerId) -> bool {
    if matches!(game.role_of(target), Some(WEREWOLF) | Some(BIG_WOLF)) {
        game.masai_evasion.insert(observer, true);
        return true;
    }
    false
}

/// あごむに破道砲が今夜使えるか（views.py のチェック）。
pub fn hadouhou_usable(game: &JinrouGame) -> bool {
    game.day_count >= HADOUHOU_MIN_DAY
}

/// 襲撃1件の結果（jinrou_review の attack_results の文字列に対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackOutcome {
    /// 襲撃者自身が（メンヘラ返り討ち・破道砲などで）死亡していた。
    AttackerDead,
    /// 罠師の罠にかかった（狼が死亡）。
    Trapped,
    /// 騎士に守られた。
    Guarded,
    /// ミュージシャンのパーティに招待されていて殺されなかった。
    PartyProtected,
    /// マサイ族が回避した。
    Evaded,
    /// 襲撃成功（対象が死亡）。
    Success,
}

impl AttackOutcome {
    /// Python 版 jinrou_review が記録する結果文字列。
    pub fn as_review_str(&self) -> &'static str {
        match self {
            AttackOutcome::AttackerDead => "attacker_dead",
            AttackOutcome::Trapped => "trapped",
            AttackOutcome::Guarded => "guarded",
            AttackOutcome::PartyProtected => "party",
            AttackOutcome::Evaded => "evaded",
            AttackOutcome::Success => "success",
        }
    }
}

/// 夜の解決結果。文言の送信は配線側がこの内容から組み立てる。
#[derive(Debug, Clone, Default)]
pub struct NightResolution {
    /// 最終的な死者（タフむにの道連れを含む。生存者リストから除かれた順）。
    pub deaths: Vec<PlayerId>,
    /// 襲撃結果 {人狼: (対象, 結果)}。
    pub attack_results: HashMap<PlayerId, (PlayerId, AttackOutcome)>,
    /// 夜アクションをキャンセルされたプレイヤー（パーティ招待・陽キャの酔い潰し）。
    pub cancelled: HashSet<PlayerId>,
    /// パーティ招待で守られたプレイヤー。
    pub musician_protected: HashSet<PlayerId>,
    /// ミュージシャンのパーティが開催された場合の招待者。
    pub musician_party: Option<Vec<PlayerId>>,
    /// パーティで狼に殺された招待者。
    pub musician_victim: Option<PlayerId>,
    /// メンヘラ/ヤンデレの返り討ちが発生したか。
    pub menhera_triggered: bool,
    /// 陽キャが狼を誘って返り討ちにあったか。
    pub youkya_countered: Option<PlayerId>,
    /// 陽キャとメンヘラがリア充に変化した場合のペア。
    pub lovers_formed: Option<(PlayerId, PlayerId)>,
    /// 破道砲が発射されたか。
    pub hadouhou_fired: bool,
    /// タフむにの反撃で道連れになったプレイヤー。
    pub tough_counter_kill: Option<PlayerId>,
    /// 貴族の死亡が奴隷に肩代わりされた (貴族, 奴隷) の組。
    pub noble_substitutions: Vec<(PlayerId, PlayerId)>,
    /// ワンころの飼い主が決まった (ワンころ, 飼い主) の組。
    pub wan_owner_set: Vec<(PlayerId, PlayerId)>,
    /// この夜の解決でもくもくが全滅し、役職構成が公開される場合のリスト。
    pub mokumoku_reveal: Option<Vec<&'static str>>,
}

/// 夜のアクションを解決する（process_night_results の純ロジック部）。
///
/// game.night_actions を読み、死亡・役職変化（陽キャ/メンヘラ→リア充）・
/// 飼い主決定・パーティ開催済み・破道砲使用済み・生存者リスト・
/// もくもくターン数を更新する。ログ送信はしない。
///
/// Python 版は dict の挿入順に処理するが、各役職の処理は互いに独立で
/// （単独役職は最大1人、襲撃は狼ごとに独立）、結果は順序に依存しない。
/// ここでは参加順に処理して決定的にしている。
pub fn resolve_night<R: Rng>(game: &mut JinrouGame, rng: &mut R) -> NightResolution {
    let mut out = NightResolution::default();
    let actions_snapshot: HashMap<PlayerId, PlayerId> = game.night_actions.clone();
    // 参加順に処理する。
    let ordered_actors: Vec<PlayerId> = game
        .players
        .iter()
        .copied()
        .filter(|p| actions_snapshot.contains_key(p))
        .collect();

    let mut dead_ids: HashSet<PlayerId> = HashSet::new();
    let mut wolf_attacks: HashMap<PlayerId, PlayerId> = HashMap::new();
    let mut knight_targets: HashSet<PlayerId> = HashSet::new();
    let mut trap_targets: HashMap<PlayerId, PlayerId> = HashMap::new();

    // メンヘラ（物理消去の判定用）とヤンデレに紐づく人狼の集合。
    let mut psycho_killer_ids: HashSet<PlayerId> = game
        .alive_players
        .iter()
        .copied()
        .filter(|&p| game.role_of(p) == Some(MENHERA))
        .collect();
    let alive_set: HashSet<PlayerId> = game.alive_players.iter().copied().collect();
    let yandere_triggered_by: HashSet<PlayerId> = game
        .yandere_targets
        .iter()
        .filter(|(&y, _)| alive_set.contains(&y))
        .map(|(_, &w)| w)
        .collect();

    // --- ミュージシャンのパーティ ---
    for &p_id in &ordered_actors {
        let t_id = actions_snapshot[&p_id];
        if game.role_of(p_id) == Some(MUSICIAN) && t_id == NO_TARGET && !game.musician_party_used {
            game.musician_party_used = true;
            let candidates: Vec<PlayerId> = game
                .alive_players
                .iter()
                .copied()
                .filter(|&p| p != p_id)
                .collect();
            let party_count = MUSICIAN_PARTY_SIZE.min(candidates.len());
            if party_count > 0 {
                let party: Vec<PlayerId> = candidates
                    .choose_multiple(rng, party_count)
                    .copied()
                    .collect();
                for &pid in &party {
                    out.cancelled.insert(pid);
                    out.musician_protected.insert(pid);
                }
                let wolf_in_party: Vec<PlayerId> = party
                    .iter()
                    .copied()
                    .filter(|&pid| matches!(game.role_of(pid), Some(WEREWOLF) | Some(BIG_WOLF)))
                    .collect();
                if !wolf_in_party.is_empty() && rng.gen_bool(MUSICIAN_PARTY_KILL_CHANCE) {
                    let non_wolf: Vec<PlayerId> = party
                        .iter()
                        .copied()
                        .filter(|&pid| {
                            !matches!(game.role_of(pid), Some(WEREWOLF) | Some(BIG_WOLF))
                        })
                        .collect();
                    if let Some(&victim) = non_wolf.choose(rng) {
                        dead_ids.insert(victim);
                        out.musician_victim = Some(victim);
                    }
                }
                out.musician_party = Some(party);
            }
            break;
        }
    }

    // --- 陽キャ ---
    for &p_id in &ordered_actors {
        if game.role_of(p_id) != Some(PARTY_PERSON) || out.cancelled.contains(&p_id) {
            continue;
        }
        let t_id = actions_snapshot[&p_id];
        match game.role_of(t_id) {
            Some(WEREWOLF) | Some(BIG_WOLF) => {
                dead_ids.insert(p_id);
                out.youkya_countered = Some(p_id);
            }
            Some(MENHERA) => {
                game.roles.insert(p_id, LOVERS);
                game.roles.insert(t_id, LOVERS);
                game.riacchu_pairs.push((p_id, t_id));
                psycho_killer_ids.remove(&t_id);
                out.lovers_formed = Some((p_id, t_id));
            }
            _ => {
                out.cancelled.insert(t_id);
            }
        }
    }

    // --- 各役職のアクション精査 ---
    for &p_id in &ordered_actors {
        if out.cancelled.contains(&p_id) {
            continue;
        }
        let t_id = actions_snapshot[&p_id];
        if t_id == NO_TARGET {
            continue;
        }
        let role = game.role_of(p_id);

        // メンヘラへの直接関与、またはヤンデレ対象の人狼への関与は返り討ち。
        if psycho_killer_ids.contains(&t_id) || yandere_triggered_by.contains(&t_id) {
            dead_ids.insert(p_id);
            out.menhera_triggered = true;
        }

        match role {
            Some(WEREWOLF) | Some(BIG_WOLF) => {
                wolf_attacks.insert(p_id, t_id);
            }
            Some(KNIGHT) => {
                knight_targets.insert(t_id);
            }
            Some(TRAPPER) => {
                trap_targets.insert(t_id, p_id);
            }
            Some(CANNON) => {
                dead_ids.insert(p_id);
                dead_ids.insert(t_id);
                game.used_hadouhou = true;
                out.hadouhou_fired = true;
                let others: Vec<PlayerId> = game
                    .alive_players
                    .iter()
                    .copied()
                    .filter(|&p| p != p_id && p != t_id)
                    .collect();
                if let Some(&extra) = others.choose(rng) {
                    dead_ids.insert(extra);
                }
            }
            Some(WANKORO) if game.day_count == 1 => {
                game.wan_owner.insert(p_id, t_id);
                out.wan_owner_set.push((p_id, t_id));
            }
            _ => {}
        }
    }

    // --- 人狼の襲撃 ---
    for &wolf_id in &ordered_actors {
        let target_id = match wolf_attacks.get(&wolf_id) {
            Some(&t) => t,
            None => continue,
        };
        if dead_ids.contains(&wolf_id) {
            out.attack_results
                .insert(wolf_id, (target_id, AttackOutcome::AttackerDead));
            continue;
        }
        if trap_targets.contains_key(&target_id) {
            dead_ids.insert(wolf_id);
            out.attack_results
                .insert(wolf_id, (target_id, AttackOutcome::Trapped));
            continue;
        }
        if knight_targets.contains(&target_id) || out.musician_protected.contains(&target_id) {
            let outcome = if knight_targets.contains(&target_id) {
                AttackOutcome::Guarded
            } else {
                AttackOutcome::PartyProtected
            };
            out.attack_results.insert(wolf_id, (target_id, outcome));
            continue;
        }
        if game.role_of(target_id) == Some(MAASAI)
            && game.masai_evasion.get(&target_id).copied().unwrap_or(false)
            && rng.gen_bool(MAASAI_EVASION_CHANCE)
        {
            out.attack_results
                .insert(wolf_id, (target_id, AttackOutcome::Evaded));
            continue;
        }
        out.attack_results
            .insert(wolf_id, (target_id, AttackOutcome::Success));
        dead_ids.insert(target_id);
    }

    // --- 貴族の肩代わり（リア充の道連れより先） ---
    let mut final_dead: HashSet<PlayerId> = HashSet::new();
    let mut already_substituted: HashSet<PlayerId> = HashSet::new();
    for &d_id in &ordered_dead(game, &dead_ids) {
        if already_substituted.contains(&d_id) {
            continue;
        }
        if game.role_of(d_id) == Some(NOBLE) {
            if let Some(&slave_id) = game.kizoku_slave.get(&d_id) {
                if game.alive_players.contains(&slave_id) && !dead_ids.contains(&slave_id) {
                    out.noble_substitutions.push((d_id, slave_id));
                    final_dead.insert(slave_id);
                    already_substituted.insert(slave_id);
                    continue;
                }
            }
        }
        final_dead.insert(d_id);
    }

    // --- リア充の道連れ ---
    for &(a, b) in &game.riacchu_pairs.clone() {
        if final_dead.contains(&a) || final_dead.contains(&b) {
            final_dead.insert(a);
            final_dead.insert(b);
        }
    }

    // --- 生存者リスト更新（タフむにの反撃を含む） ---
    if !final_dead.is_empty() {
        for &d_id in &ordered_dead(game, &final_dead) {
            if !game.alive_players.contains(&d_id) {
                continue;
            }
            // 裏役職の判明トリガー（死亡時）
            game.check_and_reveal_ura(d_id, RevealEvent::Death);
            if game.role_of(d_id) == Some(TOUGH_MUNI) {
                let alive_now: HashSet<PlayerId> = game.alive_players.iter().copied().collect();
                let killers: Vec<PlayerId> = ordered_actors
                    .iter()
                    .copied()
                    .filter(|&pid| {
                        actions_snapshot.get(&pid) == Some(&d_id)
                            && !final_dead.contains(&pid)
                            && alive_now.contains(&pid)
                    })
                    .collect();
                if let Some(&k_id) = killers.choose(rng) {
                    game.alive_players.retain(|&p| p != k_id);
                    out.tough_counter_kill = Some(k_id);
                    out.deaths.push(k_id);
                }
            }
            game.alive_players.retain(|&p| p != d_id);
            out.deaths.push(d_id);
            if out.mokumoku_reveal.is_none() {
                out.mokumoku_reveal = game.mokumoku_reveal_roles(d_id);
            }
        }
    }

    // --- もくもくの経過ターン ---
    if game.alive_with_role(MOKUMOKU) > 0 {
        game.mokumoku_turns += 1;
    }

    out
}

/// 死者集合を参加順に並べる（Python 版は set の反復順だが、結果は順序非依存。
/// ここでは決定的に参加順にする）。
fn ordered_dead(game: &JinrouGame, dead: &HashSet<PlayerId>) -> Vec<PlayerId> {
    game.players
        .iter()
        .copied()
        .filter(|p| dead.contains(p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn game_with(roles: &[(PlayerId, &'static str)], day: u32) -> JinrouGame {
        let mut g = JinrouGame::new();
        g.players = roles.iter().map(|&(id, _)| id).collect();
        g.roles = roles.iter().copied().collect();
        g.alive_players = g.players.clone();
        g.started = true;
        g.is_running = true;
        g.day_count = day;
        g
    }

    #[test]
    fn required_actions_count() {
        // 占い師+騎士+人狼: 2 (single) + 1 (狼) = 3
        let g = game_with(&[(1, SEER), (2, KNIGHT), (3, WEREWOLF), (4, VILLAGER)], 2);
        assert_eq!(required_night_actions(&g), 3);
        // 初日はワンころも数える
        let g = game_with(&[(1, WANKORO), (2, WEREWOLF), (3, VILLAGER)], 1);
        assert_eq!(required_night_actions(&g), 2);
        // 2日目のワンころは数えない
        let g = game_with(&[(1, WANKORO), (2, WEREWOLF), (3, VILLAGER)], 2);
        assert_eq!(required_night_actions(&g), 1);
        // 大霊媒師は死者がいるときだけ数える
        let mut g = game_with(&[(1, GREAT_MEDIUM), (2, WEREWOLF), (3, VILLAGER)], 2);
        assert_eq!(required_night_actions(&g), 1); // 狼の分だけ
        g.alive_players.retain(|&p| p != 3);
        assert_eq!(required_night_actions(&g), 2); // 死者あり → +1
                                                   // ミュージシャンはパーティ未開催のときだけ数える
        let mut g = game_with(&[(1, MUSICIAN), (2, WEREWOLF), (3, VILLAGER)], 2);
        assert_eq!(required_night_actions(&g), 2);
        g.musician_party_used = true;
        assert_eq!(required_night_actions(&g), 1);
    }

    #[test]
    fn divine_result_rules() {
        let mut rng = StdRng::seed_from_u64(1);
        let g = game_with(&[(1, SEER), (2, VILLAGER)], 1);
        // デカ狼は常に白、入狼/人狼は黒、その他は白（ビー玉なし＝逆転なし）
        assert_eq!(divine_result(&g, Some(BIG_WOLF), &mut rng), "白");
        assert_eq!(divine_result(&g, Some(NYUROU), &mut rng), "黒");
        assert_eq!(divine_result(&g, Some(WEREWOLF), &mut rng), "黒");
        assert_eq!(divine_result(&g, Some(VILLAGER), &mut rng), "白");
        assert_eq!(divine_result(&g, None, &mut rng), "白");
        // ビー玉ブレイカー生存時は 30% で逆転する（分布の確認）
        let g = game_with(&[(1, SEER), (2, MARBLE_BREAKER), (3, VILLAGER)], 1);
        let mut flips = 0;
        for seed in 0..1000u64 {
            let mut r = StdRng::seed_from_u64(seed);
            if divine_result(&g, Some(VILLAGER), &mut r) == "黒" {
                flips += 1;
            }
        }
        assert!((250..=350).contains(&flips), "flips={flips}");
    }

    #[test]
    fn wolf_attack_success_and_guard() {
        // 素の襲撃は成功する
        let mut g = game_with(&[(1, WEREWOLF), (2, VILLAGER), (3, SEER)], 1);
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.deaths, vec![2]);
        assert_eq!(res.attack_results[&1], (2, AttackOutcome::Success));
        assert!(!g.alive_players.contains(&2));

        // 騎士の護衛で防がれる
        let mut g = game_with(&[(1, WEREWOLF), (2, VILLAGER), (3, KNIGHT)], 1);
        g.night_actions.insert(1, 2);
        g.night_actions.insert(3, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert!(res.deaths.is_empty());
        assert_eq!(res.attack_results[&1], (2, AttackOutcome::Guarded));

        // 罠師の罠で狼が返り討ち
        let mut g = game_with(&[(1, WEREWOLF), (2, VILLAGER), (3, TRAPPER)], 1);
        g.night_actions.insert(1, 2);
        g.night_actions.insert(3, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.deaths, vec![1]);
        assert_eq!(res.attack_results[&1], (2, AttackOutcome::Trapped));
    }

    #[test]
    fn menhera_counter_and_youkya() {
        // 占い師がメンヘラを占うと返り討ち（占い師が死ぬ）
        let mut g = game_with(&[(1, SEER), (2, MENHERA), (3, WEREWOLF), (4, VILLAGER)], 1);
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert!(res.menhera_triggered);
        assert_eq!(res.deaths, vec![1]);

        // 陽キャがメンヘラを誘うと2人ともリア充になる
        let mut g = game_with(
            &[
                (1, PARTY_PERSON),
                (2, MENHERA),
                (3, WEREWOLF),
                (4, VILLAGER),
            ],
            1,
        );
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.lovers_formed, Some((1, 2)));
        assert_eq!(g.role_of(1), Some(LOVERS));
        assert_eq!(g.role_of(2), Some(LOVERS));
        assert_eq!(g.riacchu_pairs, vec![(1, 2)]);

        // 陽キャが狼を誘うと陽キャが死ぬ
        let mut g = game_with(&[(1, PARTY_PERSON), (2, WEREWOLF), (3, VILLAGER)], 1);
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.youkya_countered, Some(1));
        assert_eq!(res.deaths, vec![1]);

        // 陽キャが村人を誘うとその人の夜アクションがキャンセルされる
        let mut g = game_with(
            &[(1, PARTY_PERSON), (2, SEER), (3, WEREWOLF), (4, VILLAGER)],
            1,
        );
        g.night_actions.insert(1, 2); // 陽キャ → 占い師を酔い潰す
        g.night_actions.insert(2, 3); // 占い師 → 狼を占う（キャンセルされても占い自体は記録外）
        g.night_actions.insert(3, 4); // 狼 → 村人襲撃
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert!(res.cancelled.contains(&2));
        assert_eq!(res.deaths, vec![4]);
    }

    #[test]
    fn hadouhou_and_wankoro() {
        // 破道砲: 本人+対象+ランダム1人が死ぬ
        let mut g = game_with(
            &[
                (1, CANNON),
                (2, VILLAGER),
                (3, VILLAGER),
                (4, WEREWOLF),
                (5, SEER),
            ],
            3,
        );
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert!(res.hadouhou_fired && g.used_hadouhou);
        assert_eq!(res.deaths.len(), 3);
        assert!(res.deaths.contains(&1) && res.deaths.contains(&2));

        // ワンころ初日: 飼い主が決まる
        let mut g = game_with(&[(1, WANKORO), (2, VILLAGER), (3, WEREWOLF)], 1);
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.wan_owner_set, vec![(1, 2)]);
        assert_eq!(g.wan_owner.get(&1), Some(&2));
        assert!(res.deaths.is_empty());
    }

    #[test]
    fn noble_substitution_and_lovers_drag() {
        // 貴族が襲撃されると奴隷が代わりに死ぬ
        let mut g = game_with(&[(1, WEREWOLF), (2, NOBLE), (3, SLAVE), (4, VILLAGER)], 1);
        g.kizoku_slave.insert(2, 3);
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.noble_substitutions, vec![(2, 3)]);
        assert_eq!(res.deaths, vec![3]);
        assert!(g.alive_players.contains(&2));

        // リア充の片方が死ぬともう片方も道連れ
        let mut g = game_with(&[(1, WEREWOLF), (2, LOVERS), (3, LOVERS), (4, VILLAGER)], 1);
        g.riacchu_pairs.push((2, 3));
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.deaths.len(), 2);
        assert!(res.deaths.contains(&2) && res.deaths.contains(&3));
    }

    #[test]
    fn tough_muni_counter_kill() {
        // タフむにが襲撃で死ぬと、襲撃者（関与者）を道連れにする
        let mut g = game_with(&[(1, WEREWOLF), (2, TOUGH_MUNI), (3, VILLAGER)], 1);
        g.night_actions.insert(1, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert_eq!(res.tough_counter_kill, Some(1));
        assert!(res.deaths.contains(&1) && res.deaths.contains(&2));
        assert_eq!(g.alive_players, vec![3]);
    }

    #[test]
    fn maasai_evasion_uses_observe_flag() {
        // 観察で回避準備が整う
        let mut g = game_with(&[(1, MAASAI), (2, WEREWOLF), (3, VILLAGER)], 1);
        assert!(observe_target(&mut g, 1, 2));
        assert!(!observe_target(&mut g, 1, 3));
        // 回避は 50%: 両方の結果が起きることを分布で確認
        let mut evaded = 0;
        for seed in 0..200u64 {
            let mut g = game_with(&[(1, MAASAI), (2, WEREWOLF), (3, VILLAGER)], 1);
            g.masai_evasion.insert(1, true);
            g.night_actions.insert(2, 1);
            let mut rng = StdRng::seed_from_u64(seed);
            let res = resolve_night(&mut g, &mut rng);
            if res.attack_results[&2].1 == AttackOutcome::Evaded {
                evaded += 1;
            }
        }
        assert!((70..=130).contains(&evaded), "evaded={evaded}");
    }

    #[test]
    fn musician_party_protects_and_cancels() {
        // パーティ招待者は襲撃されず、夜アクションもキャンセルされる
        let mut found = false;
        for seed in 0..200u64 {
            let mut g = game_with(
                &[
                    (1, MUSICIAN),
                    (2, WEREWOLF),
                    (3, VILLAGER),
                    (4, VILLAGER),
                    (5, VILLAGER),
                    (6, VILLAGER),
                ],
                1,
            );
            g.night_actions.insert(1, NO_TARGET); // パーティ開催
            g.night_actions.insert(2, 3); // 狼 → 3 を襲撃
            let mut rng = StdRng::seed_from_u64(seed);
            let res = resolve_night(&mut g, &mut rng);
            let party = res.musician_party.clone().unwrap();
            assert_eq!(party.len(), 4);
            assert!(g.musician_party_used);
            if party.contains(&3) {
                found = true;
                // 招待された 3 は襲撃を免れる（パーティ保護。狼自身も招待されて
                // 襲撃がキャンセルされた場合は attack_results 自体がない）
                if let Some((_, outcome)) = res.attack_results.get(&2) {
                    assert_ne!(*outcome, AttackOutcome::Success);
                }
            }
            if party.contains(&2) {
                // 狼が招待されると襲撃自体がキャンセルされる
                assert!(!res.attack_results.contains_key(&2));
            }
        }
        assert!(found);
    }

    #[test]
    fn yandere_curse_counters_interaction() {
        // ヤンデレに紐づく人狼を占うと占い師が返り討ち
        let mut g = game_with(&[(1, YANDERE), (2, WEREWOLF), (3, SEER), (4, VILLAGER)], 1);
        g.yandere_targets.insert(1, 2);
        g.night_actions.insert(3, 2);
        let mut rng = StdRng::seed_from_u64(7);
        let res = resolve_night(&mut g, &mut rng);
        assert!(res.menhera_triggered);
        assert_eq!(res.deaths, vec![3]);
    }
}
