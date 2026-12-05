//! 人狼のゲーム状態（JinrouGame）と、状態だけに依存する純粋な判定。
//!
//! 元: core/game/jinrou/game.py（JinrouGame / reset_for_new_game / is_dead_player）
//!     core/game/jinrou/common.py（_is_wolf_side）
//!     core/game/jinrou/helpers.py（_get_display_role / _check_and_reveal_ura_yakushoku）
//!     core/game/jinrou/lifecycle.py（_check_mokumoku_reveal の構成リスト生成）
//!
//! Discord オブジェクト（game_channel / channels / chairman_*_event）と
//! AI 補完・振り返りの状態は配線側の責務として持たない。

use super::roles::*;
use std::collections::{HashMap, HashSet};

pub type PlayerId = u64;

/// 裏役職の判明イベント（helpers の trigger_type 引数）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevealEvent {
    /// 死亡時（"death"）。
    Death,
    /// 勝敗決着時（"end"）。
    End,
}

/// 夜アクションの「対象なし」番兵値（Python 版は 0。ミュージシャンのパーティ開催）。
pub const NO_TARGET: PlayerId = 0;

/// ゲームモード。
pub const MODE_PRO: &str = "プロ";
pub const MODE_BASIC: &str = "ベーシック";

#[derive(Debug, Clone, Default)]
pub struct JinrouGame {
    pub is_running: bool,
    /// 参加者（参加順）。
    pub players: Vec<PlayerId>,
    /// 本当の役職 {player_id: 役職名}。
    pub roles: HashMap<PlayerId, &'static str>,
    /// 表示用役職（裏役職を考慮した偽装役職）。
    pub display_roles: HashMap<PlayerId, &'static str>,
    /// 裏役職の判明状態 {player_id: 判明したか}。
    pub ura_reveal_triggers: HashMap<PlayerId, bool>,
    /// アホの偽装役職 {player_id: 偽装役職名}。
    pub aho_fake_role: HashMap<PlayerId, &'static str>,
    /// 生存者（順序は参加順を保つ）。
    pub alive_players: Vec<PlayerId>,
    /// グローバル対戦の発言間隔制限用 {player_id: 最終発言時刻}。
    pub last_speak_time: HashMap<PlayerId, f64>,
    /// その夜のアクション {実行者: 対象}。対象なしは NO_TARGET(0)。
    /// Python 版の dict と同じく挿入順（=クリック順）を保つ IndexMap。
    /// 夜の実況ログはこの順で出すため、順序が仕様の一部。
    pub night_actions: indexmap::IndexMap<PlayerId, PlayerId>,
    /// 投票 {投票者: 対象IDの文字列 または "skip"}（Python 版の表現そのまま）。
    pub voted_count: HashMap<PlayerId, String>,
    pub last_executed: Option<PlayerId>,
    pub used_hadouhou: bool,
    pub day_count: u32,
    /// ワンころの飼い主 {ワンころ: 飼い主}。
    pub wan_owner: HashMap<PlayerId, PlayerId>,
    /// マサイ族の回避準備 {マサイ族: 準備済みか}。
    pub masai_evasion: HashMap<PlayerId, bool>,
    pub silenced_players: HashSet<PlayerId>,
    pub chairman_ketsugu_used: bool,
    pub chairman_ketsugu_target: Option<PlayerId>,
    pub chairman_forced_vote: bool,
    pub in_discussion: bool,
    /// 夜フェーズ（夜アクション収集中）の間だけ true。
    pub in_night_phase: bool,
    /// リア充のペア。
    pub riacchu_pairs: Vec<(PlayerId, PlayerId)>,
    /// 貴族 → 奴隷。
    pub kizoku_slave: HashMap<PlayerId, PlayerId>,
    pub musician_party_used: bool,
    pub required_roles: Vec<&'static str>,
    pub excluded_roles: Vec<&'static str>,
    pub host_id: Option<PlayerId>,
    pub game_mode: &'static str,
    pub mokumoku_turns: u32,
    /// ヤンデレ → 紐づく人狼。
    pub yandere_targets: HashMap<PlayerId, PlayerId>,
    pub is_global: bool,
    /// 役職を配ってゲームループが動いている間 true（募集中は false）。
    pub started: bool,
}

impl JinrouGame {
    pub fn new() -> Self {
        Self {
            game_mode: MODE_PRO,
            ..Self::default()
        }
    }

    /// 前のゲームの状態を残さないよう全項目を初期化する。
    /// Python 版が引き継ぐのはチャンネル紐付け（is_global / channels /
    /// _original_channel / game_channel）で、ここでは is_global のみ引き継ぐ
    /// （チャンネルは配線側の状態）。
    pub fn reset_for_new_game(&mut self) {
        let is_global = self.is_global;
        *self = Self::new();
        self.is_global = is_global;
    }

    /// ゲームに参加していて、既に死亡・追放された人か。
    pub fn is_dead_player(&self, user_id: PlayerId) -> bool {
        if !self.started {
            return false;
        }
        self.players.contains(&user_id) && !self.alive_players.contains(&user_id)
    }

    pub fn role_of(&self, player_id: PlayerId) -> Option<&'static str> {
        self.roles.get(&player_id).copied()
    }

    pub fn is_alive(&self, player_id: PlayerId) -> bool {
        self.alive_players.contains(&player_id)
    }

    /// 勝敗・人数比べで人狼側として数えるか（common._is_wolf_side）。
    /// ワンころは、飼い主がいないか死んでいれば人狼側。
    pub fn is_wolf_side(&self, player_id: PlayerId) -> bool {
        match self.role_of(player_id) {
            Some(role) if is_wolf_side_role(role) => true,
            Some(WANKORO) => match self.wan_owner.get(&player_id) {
                None => true,
                Some(owner) => !self.alive_players.contains(owner),
            },
            _ => false,
        }
    }

    /// 生存中の人狼側 / 非人狼側の人数。
    pub fn side_counts(&self) -> (usize, usize) {
        let wolves = self
            .alive_players
            .iter()
            .filter(|&&p| self.is_wolf_side(p))
            .count();
        (wolves, self.alive_players.len() - wolves)
    }

    /// プレイヤーの表示用役職（helpers._get_display_role）。
    /// 裏役職で判明トリガーが満たされていなければ偽装役職を返す。
    /// reveal_hidden=true なら本当の役職を返す（最終開示用）。
    /// 役職が無いプレイヤーは "不明"。
    pub fn display_role(&self, player_id: PlayerId, reveal_hidden: bool) -> &'static str {
        let real_role = match self.role_of(player_id) {
            Some(r) => r,
            None => return "不明",
        };
        if reveal_hidden {
            return real_role;
        }
        if let Some((_, fake)) = ura_yakushoku(real_role) {
            let revealed = self
                .ura_reveal_triggers
                .get(&player_id)
                .copied()
                .unwrap_or(false);
            if !revealed {
                if real_role == AHO {
                    return self
                        .aho_fake_role
                        .get(&player_id)
                        .copied()
                        .unwrap_or(VILLAGER);
                }
                return fake.unwrap_or(VILLAGER);
            }
        }
        real_role
    }

    /// 裏役職の判明チェック（helpers._check_and_reveal_ura_yakushoku）。
    /// 判明状態が新たに true になったら true を返す。
    pub fn check_and_reveal_ura(&mut self, player_id: PlayerId, event: RevealEvent) -> bool {
        let real_role = match self.role_of(player_id) {
            Some(r) => r,
            None => return false,
        };
        let (ura_trigger, _) = match ura_yakushoku(real_role) {
            Some(t) => t,
            None => return false,
        };
        // Python 版: "death" のときは death_or_end の役職だけ、
        // "end" のときは裏役職すべてが判明する。
        let should_reveal = match event {
            RevealEvent::End => true,
            RevealEvent::Death => ura_trigger == UraTrigger::DeathOrEnd,
        };
        if should_reveal {
            let entry = self.ura_reveal_triggers.entry(player_id).or_insert(false);
            let was = *entry;
            *entry = true;
            return !was;
        }
        false
    }

    /// もくもくが（最後の1人が）死んだときに公開される役職構成リスト。
    /// lifecycle._check_mokumoku_reveal の表示変換部:
    /// 発展職は基礎職の姿で数え、アホは偽装役職で数える。重複は除く。
    /// もくもくがまだ生存している場合と、死者がもくもくでない場合は None。
    pub fn mokumoku_reveal_roles(&self, dead_id: PlayerId) -> Option<Vec<&'static str>> {
        if self.role_of(dead_id) != Some(MOKUMOKU) {
            return None;
        }
        if self
            .alive_players
            .iter()
            .any(|&p| self.role_of(p) == Some(MOKUMOKU))
        {
            return None;
        }
        // アホの偽装役職は「最初のアホのプレイヤー」のものを使う（Python 版の癖）。
        let first_aho_fake = self
            .players
            .iter()
            .find(|&&p| self.role_of(p) == Some(AHO))
            .and_then(|p| self.aho_fake_role.get(p).copied())
            .unwrap_or(VILLAGER);
        let mut out: Vec<&'static str> = Vec::new();
        for &p in &self.players {
            let r = match self.role_of(p) {
                Some(r) => r,
                None => continue,
            };
            let shown = match r {
                TOUGH_MUNI | NYUROU | MOKUMOKU | MARBLE_BREAKER => VILLAGER,
                GREAT_MEDIUM => MEDIUM,
                MUSICIAN => PARTY_PERSON,
                YANDERE => MENHERA,
                AHO => first_aho_fake,
                other => other,
            };
            if !out.contains(&shown) {
                out.push(shown);
            }
        }
        Some(out)
    }

    /// 生存中の役職持ちプレイヤー数（汎用ヘルパー）。
    pub fn alive_with_role(&self, role: &str) -> usize {
        self.alive_players
            .iter()
            .filter(|&&p| self.role_of(p) == Some(role))
            .count()
    }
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
    fn default_state() {
        let g = JinrouGame::new();
        assert!(!g.is_running && !g.started);
        assert_eq!(g.game_mode, "プロ");
        assert_eq!(g.day_count, 0);
        assert!(g.players.is_empty() && g.roles.is_empty());
    }

    #[test]
    fn reset_keeps_only_is_global() {
        let mut g = game_with(&[(1, WEREWOLF), (2, SEER)], &[1, 2]);
        g.is_global = true;
        g.mokumoku_turns = 2;
        g.day_count = 3;
        g.reset_for_new_game();
        assert!(g.is_global);
        assert_eq!(g.mokumoku_turns, 0);
        assert_eq!(g.day_count, 0);
        assert!(g.roles.is_empty() && g.players.is_empty());
        assert_eq!(g.game_mode, "プロ");
    }

    #[test]
    fn is_dead_player_cases() {
        let mut g = game_with(&[(1, WEREWOLF), (2, SEER), (3, KNIGHT)], &[1, 2]);
        assert!(g.is_dead_player(3));
        assert!(!g.is_dead_player(1));
        assert!(!g.is_dead_player(99)); // 非参加者
        g.started = false;
        assert!(!g.is_dead_player(3)); // 未開始なら誰も死者扱いしない
    }

    // オラクル: Python common._is_wolf_side の実測と照合。
    #[test]
    fn is_wolf_side_matches_python_oracle() {
        let g = game_with(&[(1, WEREWOLF), (2, VILLAGER)], &[1, 2]);
        assert!(g.is_wolf_side(1));
        assert!(!g.is_wolf_side(2));

        let g = game_with(&[(1, MADMAN), (2, SEER)], &[1, 2]);
        assert!(g.is_wolf_side(1)); // 狂人は人狼側

        let g = game_with(&[(1, YANDERE), (2, SEER)], &[1, 2]);
        assert!(g.is_wolf_side(1)); // ヤンデレは人狼側

        // ワンころ: 飼い主が生存 → 村人側
        let mut g = game_with(&[(1, WANKORO), (2, SEER)], &[1, 2]);
        g.wan_owner.insert(1, 2);
        assert!(!g.is_wolf_side(1));
        // ワンころ: 飼い主が死亡 → 人狼側
        let mut g = game_with(&[(1, WANKORO), (2, SEER), (3, KNIGHT)], &[1, 3]);
        g.wan_owner.insert(1, 2);
        assert!(g.is_wolf_side(1));
        // ワンころ: 飼い主なし → 人狼側
        let g = game_with(&[(1, WANKORO), (2, SEER)], &[1, 2]);
        assert!(g.is_wolf_side(1));
    }

    // オラクル: Python helpers._get_display_role の実測と照合。
    #[test]
    fn display_role_matches_python_oracle() {
        let mut g = game_with(
            &[
                (1, NYUROU),
                (2, MOKUMOKU),
                (3, AHO),
                (4, TOUGH_MUNI),
                (5, SEER),
            ],
            &[1, 2, 3, 4, 5],
        );
        g.aho_fake_role.insert(3, MADMAN);
        // 未判明: 入狼/もくもく/タフむに は 一般通過あごむに、アホは偽装役職（狂人）
        assert_eq!(g.display_role(1, false), VILLAGER);
        assert_eq!(g.display_role(2, false), VILLAGER);
        assert_eq!(g.display_role(3, false), MADMAN);
        assert_eq!(g.display_role(4, false), VILLAGER);
        assert_eq!(g.display_role(5, false), SEER);
        // 強制開示は本当の役職
        assert_eq!(g.display_role(1, true), NYUROU);
        assert_eq!(g.display_role(2, true), MOKUMOKU);
        assert_eq!(g.display_role(3, true), AHO);
        // 判明フラグが立てば本当の役職
        g.ura_reveal_triggers.insert(1, true);
        g.ura_reveal_triggers.insert(2, true);
        assert_eq!(g.display_role(1, false), NYUROU);
        assert_eq!(g.display_role(2, false), MOKUMOKU);
        // 役職なしは 不明、アホの偽装未設定なら 一般通過あごむに
        assert_eq!(g.display_role(99, false), "不明");
        let g2 = game_with(&[(1, AHO)], &[1]);
        assert_eq!(g2.display_role(1, false), VILLAGER);
    }

    // オラクル: Python helpers._check_and_reveal_ura_yakushoku の実測と照合。
    // Python 実測: 入狼 death→不判明 / もくもく death→判明 / ビー玉ブレイカー death→不判明
    //             アホ end→判明 / タフむに end→判明
    #[test]
    fn ura_reveal_trigger_rules() {
        let mut g = game_with(
            &[
                (1, NYUROU),
                (2, MOKUMOKU),
                (3, MARBLE_BREAKER),
                (4, TOUGH_MUNI),
                (5, AHO),
            ],
            &[1, 2, 3, 4, 5],
        );
        assert!(!g.check_and_reveal_ura(1, RevealEvent::Death)); // 入狼は end のみ
        assert!(g.check_and_reveal_ura(2, RevealEvent::Death)); // もくもくは death_or_end
        assert!(!g.check_and_reveal_ura(3, RevealEvent::Death)); // ビー玉ブレイカーは end のみ
        assert!(g.check_and_reveal_ura(5, RevealEvent::End)); // アホは end で判明
        assert!(g.check_and_reveal_ura(4, RevealEvent::End)); // タフむには end でも判明
                                                              // 既に判明済みなら false、裏役職でない役職・不在プレイヤーは false
        assert!(!g.check_and_reveal_ura(2, RevealEvent::End));
        let mut g2 = game_with(&[(1, SEER)], &[1]);
        assert!(!g2.check_and_reveal_ura(1, RevealEvent::End));
        assert!(!g2.check_and_reveal_ura(99, RevealEvent::End));
        // 判明フラグの最終状態が Python の ura_reveal_triggers と一致
        assert_eq!(g.ura_reveal_triggers.get(&2), Some(&true));
        assert_eq!(g.ura_reveal_triggers.get(&5), Some(&true));
        assert_eq!(g.ura_reveal_triggers.get(&4), Some(&true));
        assert!(!g.ura_reveal_triggers.get(&1).copied().unwrap_or(false));
        assert!(!g.ura_reveal_triggers.get(&3).copied().unwrap_or(false));
    }

    #[test]
    fn mokumoku_reveal_roles_rules() {
        // もくもく生存中は None
        let g = game_with(
            &[
                (1, MOKUMOKU),
                (2, TOUGH_MUNI),
                (3, GREAT_MEDIUM),
                (4, MUSICIAN),
                (5, YANDERE),
                (6, AHO),
                (7, SEER),
            ],
            &[1, 2, 3, 4, 5, 6, 7],
        );
        assert_eq!(g.mokumoku_reveal_roles(2), None); // 死者がもくもくでない
        assert_eq!(g.mokumoku_reveal_roles(1), None); // まだ生存扱い（alive に含まれる）
                                                      // もくもくが alive から外れたら公開リストを返す（発展職は基礎職表示）
        let mut g = game_with(
            &[
                (1, MOKUMOKU),
                (2, TOUGH_MUNI),
                (3, GREAT_MEDIUM),
                (4, MUSICIAN),
                (5, YANDERE),
                (6, AHO),
                (7, SEER),
            ],
            &[2, 3, 4, 5, 6, 7],
        );
        g.aho_fake_role.insert(6, HAGE);
        let list = g.mokumoku_reveal_roles(1).unwrap();
        assert_eq!(
            list,
            vec![VILLAGER, MEDIUM, PARTY_PERSON, MENHERA, HAGE, SEER]
        );
    }
}
