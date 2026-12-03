//! 役職配布（lifecycle.assign_roles の純ロジック）。
//!
//! 元: core/game/jinrou/lifecycle.py の assign_roles
//!
//! Python 版は OS エントロピーの SystemRandom を使うため乱数列は再現しない
//! （本移植も呼び出し側が渡す Rng で抽選する）。配布の構造・確率は同一:
//! - 人狼数 = max(1, 人数 // 4)（必須役職の人狼で充当可）
//! - 発展職への昇格は各 35%（ベーシックモードでは発生しない）
//! - 残り枠は候補プール（65%で候補を順に採用 / 35%で一般通過あごむに）
//! - プロモード・8人以上・30% でリア充ペア or 貴族奴隷ペアが差し込まれる
//!
//! AI 補完戦の固定プリセット配布（ai_fill.assign_preset_roles）は
//! AI 実行側の責務として対象外。

use super::roles::*;
use super::state::{JinrouGame, PlayerId, MODE_BASIC, MODE_PRO};
use rand::seq::{index, SliceRandom};
use rand::Rng;

/// 人狼の数（Python: max(1, num // 4)）。
pub fn wolf_count(num_players: usize) -> usize {
    (num_players / 4).max(1)
}

fn maybe_promote<R: Rng>(game_mode: &str, role: &'static str, rng: &mut R) -> &'static str {
    if game_mode == MODE_BASIC {
        return role;
    }
    match promotion_of(role) {
        Some(promoted) if rng.gen_bool(PROMOTION_CHANCE) => promoted,
        _ => role,
    }
}

/// 役職を配る。game.players / required_roles / excluded_roles / game_mode を読み、
/// roles / display_roles / ura_reveal_triggers / aho_fake_role /
/// yandere_targets / riacchu_pairs / kizoku_slave を設定する。
pub fn assign_roles<R: Rng>(game: &mut JinrouGame, rng: &mut R) {
    let num = game.players.len();
    let num_wolves = wolf_count(num);

    let excluded: Vec<&'static str> = game.excluded_roles.clone();
    let required: Vec<&'static str> = game.required_roles.clone();
    let mode = game.game_mode;

    let mut pool: Vec<&'static str> = required.clone();

    let wolf_in_req = required
        .iter()
        .filter(|&&r| r == WEREWOLF || r == BIG_WOLF)
        .count();
    let additional_wolves = num_wolves.saturating_sub(wolf_in_req);
    if num > pool.len() {
        for _ in 0..additional_wolves.min(num - pool.len()) {
            let w = maybe_promote(mode, WEREWOLF, rng);
            pool.push(w);
        }
    }

    // 候補プール（必須・除外を除く）をシャッフルして順に採用する。
    let mut candidates: Vec<&'static str> = CANDIDATE_ROLES
        .iter()
        .copied()
        .filter(|r| !excluded.contains(r) && !required.contains(r))
        .collect();
    candidates.shuffle(rng);
    let mut ci = 0usize;

    while pool.len() < num {
        if rng.gen_bool(CANDIDATE_PICK_CHANCE) && ci < candidates.len() {
            let r = candidates[ci];
            ci += 1;
            pool.push(maybe_promote(mode, r, rng));
        } else {
            pool.push(maybe_promote(mode, VILLAGER, rng));
        }
    }
    pool.truncate(num);

    // 2人役職はプロモード時（発展職が有効な設定）のみ発生させる。
    if mode == MODE_PRO && num >= PAIR_MIN_PLAYERS && rng.gen_bool(PAIR_CHANCE) {
        let pair_roles: [&'static str; 2] = match ["リア充", "貴族奴隷"].choose(rng) {
            Some(&"リア充") => [LOVERS, LOVERS],
            _ => [NOBLE, SLAVE],
        };
        let replaceable: Vec<usize> = pool
            .iter()
            .enumerate()
            .filter(|(_, &r)| r == VILLAGER || r == TOUGH_MUNI)
            .map(|(i, _)| i)
            .collect();
        if replaceable.len() >= 2 {
            let idxs = index::sample(rng, replaceable.len(), 2);
            for (k, j) in idxs.iter().enumerate() {
                pool[replaceable[j]] = pair_roles[k];
            }
        } else if replaceable.len() == 1 {
            pool[replaceable[0]] = pair_roles[0];
            if pool.len() < num {
                pool.push(pair_roles[1]);
            } else {
                // Python 版の癖: 置き換え対象が末尾だと pair_roles[0] が
                // pair_roles[1] で上書きされ、片方だけが残ることがある。
                let last = pool.len() - 1;
                pool[last] = pair_roles[1];
            }
        } else {
            let safe: Vec<usize> = pool
                .iter()
                .enumerate()
                .filter(|(_, &r)| r != WEREWOLF && r != BIG_WOLF && r != SEER)
                .map(|(i, _)| i)
                .collect();
            if safe.len() >= 2 {
                let idxs = index::sample(rng, safe.len(), 2);
                for (k, j) in idxs.iter().enumerate() {
                    pool[safe[j]] = pair_roles[k];
                }
            }
        }
    }

    pool.truncate(num);
    pool.shuffle(rng);

    game.roles.clear();
    game.display_roles.clear();
    game.ura_reveal_triggers.clear();
    game.aho_fake_role.clear();
    for (i, &p) in game.players.iter().enumerate() {
        let role = pool[i];
        game.roles.insert(p, role);
        game.display_roles.insert(p, role); // 最初は表示用も本当の役職
        game.ura_reveal_triggers.insert(p, false); // 裏役職は未判明
        if role == AHO {
            let fake = *AHO_FAKE_CANDIDATES.choose(rng).unwrap();
            game.aho_fake_role.insert(p, fake);
        }
    }

    // ヤンデレがいる場合、生存している人狼陣営（人狼/デカ狼）から対象を選ぶ。
    let wolf_ids: Vec<PlayerId> = game
        .players
        .iter()
        .copied()
        .filter(|&p| matches!(game.role_of(p), Some(WEREWOLF) | Some(BIG_WOLF)))
        .collect();
    game.yandere_targets.clear();
    if !wolf_ids.is_empty() {
        let yandere_ids: Vec<PlayerId> = game
            .players
            .iter()
            .copied()
            .filter(|&p| game.role_of(p) == Some(YANDERE))
            .collect();
        for y in yandere_ids {
            let target = *wolf_ids.choose(rng).unwrap();
            game.yandere_targets.insert(y, target);
        }
    }

    let riacchu_ids: Vec<PlayerId> = game
        .players
        .iter()
        .copied()
        .filter(|&p| game.role_of(p) == Some(LOVERS))
        .collect();
    game.riacchu_pairs.clear();
    if riacchu_ids.len() >= 2 {
        game.riacchu_pairs.push((riacchu_ids[0], riacchu_ids[1]));
    }

    game.kizoku_slave.clear();
    let kizoku_id = game
        .players
        .iter()
        .copied()
        .find(|&p| game.role_of(p) == Some(NOBLE));
    let dorei_id = game
        .players
        .iter()
        .copied()
        .find(|&p| game.role_of(p) == Some(SLAVE));
    if let (Some(k), Some(d)) = (kizoku_id, dorei_id) {
        game.kizoku_slave.insert(k, d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::jinrou::state::MODE_BASIC;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::collections::HashSet;

    fn game_with_n(n: usize, mode: &'static str) -> JinrouGame {
        let mut g = JinrouGame::new();
        g.players = (1..=n as PlayerId).collect();
        g.game_mode = mode;
        g
    }

    #[test]
    fn wolf_count_formula() {
        // オラクル: Python 実測（5〜7人→1, 8〜11人→2, 12〜14人→3）
        assert_eq!(wolf_count(5), 1);
        assert_eq!(wolf_count(7), 1);
        assert_eq!(wolf_count(8), 2);
        assert_eq!(wolf_count(11), 2);
        assert_eq!(wolf_count(12), 3);
        assert_eq!(wolf_count(24), 6);
        assert_eq!(wolf_count(3), 1); // max(1, 0)
    }

    #[test]
    fn assign_pro_invariants_over_many_seeds() {
        // Python 原本を 300 試合走らせた観測と同等の不変条件:
        // - 役職数は人数と一致、人狼/デカ狼の合計は wolf_count と一致
        // - リア充は現れるなら必ず2人、ペア登録される
        // - display_roles は初期状態では roles と一致、裏役職フラグは全員 false
        let mut seen: HashSet<&'static str> = HashSet::new();
        let mut pair_games = 0;
        for seed in 0..300u64 {
            let n = 5 + (seed % 10) as usize;
            let mut g = game_with_n(n, MODE_PRO);
            let mut rng = StdRng::seed_from_u64(seed);
            assign_roles(&mut g, &mut rng);
            assert_eq!(g.roles.len(), n);
            let wolves = g
                .roles
                .values()
                .filter(|&&r| r == WEREWOLF || r == BIG_WOLF)
                .count();
            assert_eq!(wolves, wolf_count(n), "seed {seed} n {n}");
            seen.extend(g.roles.values().copied());
            let lovers = g.roles.values().filter(|&&r| r == LOVERS).count();
            if lovers > 0 {
                pair_games += 1;
                assert_eq!(lovers, 2, "seed {seed}");
                assert_eq!(g.riacchu_pairs.len(), 1);
                let (a, b) = g.riacchu_pairs[0];
                assert_eq!(g.role_of(a), Some(LOVERS));
                assert_eq!(g.role_of(b), Some(LOVERS));
            }
            // 貴族と奴隷は基本ペアだが、Python の末尾上書きの癖で
            // 片方だけになることがある（オラクルでも 300 試合中 1 件観測）。
            if let Some((&k, &d)) = g.kizoku_slave.iter().next() {
                assert_eq!(g.role_of(k), Some(NOBLE));
                assert_eq!(g.role_of(d), Some(SLAVE));
            }
            for &p in &g.players {
                assert_eq!(g.display_roles.get(&p), g.roles.get(&p));
                assert_eq!(g.ura_reveal_triggers.get(&p), Some(&false));
                if g.role_of(p) == Some(AHO) {
                    let fake = g.aho_fake_role.get(&p).unwrap();
                    assert!(AHO_FAKE_CANDIDATES.contains(fake));
                }
                if g.role_of(p) == Some(YANDERE) {
                    let t = g.yandere_targets.get(&p).unwrap();
                    assert!(matches!(g.role_of(*t), Some(WEREWOLF) | Some(BIG_WOLF)));
                }
            }
        }
        assert!(pair_games > 0, "300 seeds should include pair games");
        // Python の観測済み役職集合（30役職中、配布で出現しうるもの）
        for r in [
            VILLAGER,
            TOUGH_MUNI,
            SEER,
            MEDIUM,
            GREAT_MEDIUM,
            KNIGHT,
            TRAPPER,
            NYUROU,
            BAKER,
            MAASAI,
            CHAIRMAN,
            MARBLE_BREAKER,
            PARTY_PERSON,
            MUSICIAN,
            WEREWOLF,
            BIG_WOLF,
            MADMAN,
            FANATIC,
            HAGE,
            BAT_MUNI,
            MENHERA,
            CANNON,
            WANKORO,
            MOKUMOKU,
            YANDERE,
            NETIZEN,
            AHO,
        ] {
            assert!(seen.contains(r), "role never dealt in 300 seeds: {r}");
        }
    }

    #[test]
    fn assign_basic_mode_never_promotes() {
        // オラクル: Python のベーシック 100 試合で発展職は 0 件。
        let promoted: HashSet<&'static str> = [
            BIG_WOLF,
            TRAPPER,
            TOUGH_MUNI,
            FANATIC,
            WANKORO,
            BAT_MUNI,
            GREAT_MEDIUM,
            MUSICIAN,
            MOKUMOKU,
            YANDERE,
        ]
        .into_iter()
        .collect();
        for seed in 0..100u64 {
            let mut g = game_with_n(8, MODE_BASIC);
            let mut rng = StdRng::seed_from_u64(seed + 10_000);
            assign_roles(&mut g, &mut rng);
            for r in g.roles.values() {
                assert!(
                    !promoted.contains(r),
                    "seed {seed}: promoted {r} in basic mode"
                );
            }
            // ベーシックでは2人役職も発生しない
            assert_eq!(g.roles.values().filter(|&&r| r == LOVERS).count(), 0);
            assert_eq!(g.roles.values().filter(|&&r| r == NOBLE).count(), 0);
        }
    }

    #[test]
    fn assign_respects_required_and_excluded() {
        // オラクル: required=[占い師, 人狼], excluded=[狂人, ハゲ], 6人 →
        // 占い師と人狼が必ず含まれ、狂人・ハゲは含まれない。
        for seed in 0..50u64 {
            let mut g = game_with_n(6, MODE_PRO);
            g.required_roles = vec![SEER, WEREWOLF];
            g.excluded_roles = vec![MADMAN, HAGE];
            let mut rng = StdRng::seed_from_u64(seed + 20_000);
            assign_roles(&mut g, &mut rng);
            let roles: Vec<_> = g.roles.values().copied().collect();
            assert!(roles.contains(&SEER), "seed {seed}");
            assert!(roles.contains(&WEREWOLF), "seed {seed}");
            assert!(!roles.contains(&MADMAN) && !roles.contains(&HAGE));
            // 人狼は必須の1人で充当され追加されない（6人→狼1）
            assert_eq!(
                roles
                    .iter()
                    .filter(|&&r| r == WEREWOLF || r == BIG_WOLF)
                    .count(),
                1
            );
        }
    }
}
