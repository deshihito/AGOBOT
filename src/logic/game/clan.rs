//! チーム／クラン基盤の状態ロジック。元: core/game/clan/clan.py
//!
//! 範囲（Python版の ClanStore から保存 IO を除いたもの）:
//! - クランの作成（名前の重複チェック）、参加・脱退・解散（解散はリーダーのみ）
//! - 招待コード参加、改名、追放／脱退の再参加クールダウン
//! - 貢献ポイント（換金不可）と、累計貢献から導出するクランレベル
//! - クランボーナス（JST日次）
//!
//! コインの支払い（作成・改名コスト）は呼び出し側が wallet で行う前提。
//! 時刻は epoch 秒、招待コードの接尾辞は引数の RNG から作る
//! （Python版は secrets.token_hex(3)）。

use rand::Rng;
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

/// クラン作成コスト（AGO、暫定）。
pub const CREATE_COST: i64 = 10_000;
/// 改名コスト（AGO、暫定）。
pub const RENAME_COST: i64 = 1_000;
/// クラン名の最大長（文字数）。
pub const MAX_NAME_LENGTH: usize = 20;
pub const HISTORY_REASON: &str = "clan_create";
pub const HISTORY_REASON_RENAME: &str = "clan_rename";
/// 貢献ポイント（活動別）。
pub const POINTS_MINING: i64 = 5;
pub const POINTS_CRAFT: i64 = 5;
pub const POINTS_GACHA_PER_PULL: i64 = 1;
/// 貢献の活動種別（実績表示用カウンタのキー）。
pub const ACTIVITIES: [&str; 3] = ["mining", "craft", "gacha"];
/// 実績表示が解放されるレベル。
pub const STATS_LEVEL: i64 = 3;
/// 追放された相手の再参加クールダウン（日）。
pub const KICK_COOLDOWN_DAYS: i64 = 3;
/// 脱退した本人の再参加クールダウン（日）。
pub const LEAVE_COOLDOWN_DAYS: i64 = 5;
pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

/// クランレベル表: (レベル, 必要累計貢献, 定員)。
/// レベルは保存せず、累計貢献ポイントから導出する。
pub const LEVEL_TABLE: [(i64, i64, usize); 5] = [
    (1, 0, 10),
    (2, 500, 15),
    (3, 2000, 20),
    (4, 5000, 30),
    (5, 12000, 50),
];

/// 累計貢献ポイントからクランレベルを導出する。
pub fn level_for(points: i64) -> i64 {
    let mut level = LEVEL_TABLE[0].0;
    for (lv, required, _cap) in LEVEL_TABLE {
        if points >= required {
            level = lv;
        }
    }
    level
}

/// 累計貢献ポイントからそのレベルの定員を返す。
pub fn member_cap_for(points: i64) -> usize {
    let level = level_for(points);
    for (lv, _required, cap) in LEVEL_TABLE {
        if lv == level {
            return cap;
        }
    }
    LEVEL_TABLE[0].2
}

/// 次のレベルに必要な累計貢献。最大レベルなら None。
pub fn next_level_requirement(points: i64) -> Option<i64> {
    let level = level_for(points);
    for (lv, required, _cap) in LEVEL_TABLE {
        if lv == level + 1 {
            return Some(required);
        }
    }
    None
}

/// 重複チェック用の正規化（NFKC＋小文字化＋空白圧縮）。
/// Python版は casefold のため、ß→ss の対応だけ補っている。
pub fn normalize_name(name: &str) -> String {
    let nfkc: String = name.nfkc().collect();
    let folded = nfkc.trim().to_lowercase().replace('ß', "ss");
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn new_invite_code(clan_id: &str, rng: &mut impl Rng) -> String {
    let suffix = rng.gen_range(0..0x100_0000u32);
    format!("{clan_id}-{suffix:06X}")
}

/// JST の日付（YYYY-MM-DD）。epoch 秒からの変換。
fn jst_date_string(epoch: i64) -> String {
    let jst = epoch + 9 * 3600;
    let days = jst.div_euclid(86_400);
    // civil from days (Howard Hinnant のアルゴリズム)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClanMember {
    pub joined_at: i64,
    pub points: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clan {
    pub id: String,
    pub name: String,
    pub leader: String,
    pub created_at: i64,
    pub members: HashMap<String, ClanMember>,
    /// 累計貢献（単調増加。脱退・追放で減らない）。
    pub total_points: i64,
    /// 活動種別ごとの実績カウンタ。
    pub stats: HashMap<String, i64>,
    pub invite_code: String,
    pub level_announced: i64,
}

impl Clan {
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    pub fn level(&self) -> i64 {
        level_for(self.total_points)
    }

    pub fn member_cap(&self) -> usize {
        member_cap_for(self.total_points)
    }

    pub fn next_level_requirement(&self) -> Option<i64> {
        next_level_requirement(self.total_points)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cooldown {
    pub until: i64,
    pub kind: String,
}

#[derive(Debug, Clone)]
pub struct ClanState {
    pub clans: HashMap<String, Clan>,
    pub user_clan: HashMap<String, String>,
    pub next_id: i64,
    pub cooldowns: HashMap<String, Cooldown>,
    /// ユーザーID → 最後にボーナスを受け取った JST 日付。
    pub bonus_claims: HashMap<String, String>,
}

impl Default for ClanState {
    fn default() -> Self {
        Self {
            clans: HashMap::new(),
            user_clan: HashMap::new(),
            next_id: 1,
            cooldowns: HashMap::new(),
            bonus_claims: HashMap::new(),
        }
    }
}

impl ClanState {
    /// 所属クランの写し。未所属なら None。
    pub fn clan_of(&self, user_id: &str) -> Option<Clan> {
        let clan_id = self.user_clan.get(user_id)?;
        self.get(clan_id)
    }

    pub fn get(&self, clan_id: &str) -> Option<Clan> {
        self.clans.get(clan_id).cloned()
    }

    /// 一覧（累計貢献の降順、同点は名前順）。
    pub fn list_clans(&self) -> Vec<Clan> {
        let mut clans: Vec<Clan> = self.clans.values().cloned().collect();
        clans.sort_by(|a, b| {
            b.total_points
                .cmp(&a.total_points)
                .then_with(|| a.name.cmp(&b.name))
        });
        clans
    }

    /// メンバー一覧（貢献ポイント降順、同点はユーザーID順）。
    pub fn members(&self, clan_id: &str) -> Vec<(String, ClanMember)> {
        let Some(clan) = self.clans.get(clan_id) else {
            return Vec::new();
        };
        let mut result: Vec<(String, ClanMember)> = clan
            .members
            .iter()
            .map(|(uid, m)| (uid.clone(), m.clone()))
            .collect();
        result.sort_by(|a, b| b.1.points.cmp(&a.1.points).then_with(|| a.0.cmp(&b.0)));
        result
    }

    pub fn name_taken(&self, name: &str, exclude_clan_id: Option<&str>) -> bool {
        let normalized = normalize_name(name);
        self.clans.values().any(|clan| {
            Some(clan.id.as_str()) != exclude_clan_id && normalize_name(&clan.name) == normalized
        })
    }

    // ------------------------------------------------------------------ 作成
    /// クランを作る。検証エラーは Err（状態は不変）。
    pub fn create(
        &mut self,
        user_id: &str,
        name: &str,
        now: i64,
        rng: &mut impl Rng,
    ) -> Result<Clan, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("クラン名を入力してください。".to_string());
        }
        if name.chars().count() > MAX_NAME_LENGTH {
            return Err(format!("クラン名は{MAX_NAME_LENGTH}文字までです。"));
        }
        if self.user_clan.contains_key(user_id) {
            return Err("すでにクランに所属しています。".to_string());
        }
        if self.name_taken(name, None) {
            return Err("その名前のクランはすでにあります。".to_string());
        }
        let clan_id = self.next_id.to_string();
        self.next_id += 1;
        let mut members = HashMap::new();
        members.insert(
            user_id.to_string(),
            ClanMember {
                joined_at: now,
                points: 0,
            },
        );
        let clan = Clan {
            id: clan_id.clone(),
            name: name.to_string(),
            leader: user_id.to_string(),
            created_at: now,
            members,
            total_points: 0,
            stats: ACTIVITIES.iter().map(|a| (a.to_string(), 0)).collect(),
            invite_code: new_invite_code(&clan_id, rng),
            level_announced: 1,
        };
        self.clans.insert(clan_id.clone(), clan);
        self.user_clan.insert(user_id.to_string(), clan_id.clone());
        Ok(self.get(&clan_id).unwrap())
    }

    // ------------------------------------------------------------------ クールダウン
    fn cooldown_remaining(&self, user_id: &str, now: i64) -> i64 {
        match self.cooldowns.get(user_id) {
            Some(entry) => (entry.until - now).max(0),
            None => 0,
        }
    }

    fn set_cooldown(&mut self, user_id: &str, days: i64, kind: &str, now: i64) {
        self.cooldowns.insert(
            user_id.to_string(),
            Cooldown {
                until: now + days * 86_400,
                kind: kind.to_string(),
            },
        );
    }

    fn check_joinable(&self, user_id: &str, now: i64) -> Result<(), String> {
        if self.user_clan.contains_key(user_id) {
            return Err("すでにクランに所属しています。".to_string());
        }
        let remaining = self.cooldown_remaining(user_id, now);
        if remaining > 0 {
            let days = remaining / 86_400 + i64::from(remaining % 86_400 != 0);
            return Err(format!("再参加できるまであと約{days}日かかります。"));
        }
        Ok(())
    }

    // ------------------------------------------------------------------ 参加
    pub fn join(&mut self, user_id: &str, clan_id: &str, now: i64) -> Result<Clan, String> {
        self.check_joinable(user_id, now)?;
        let clan = self
            .clans
            .get_mut(clan_id)
            .ok_or_else(|| "そのクランはありません。".to_string())?;
        if clan.members.len() >= clan.member_cap() {
            return Err("このクランは満員です。".to_string());
        }
        clan.members.insert(
            user_id.to_string(),
            ClanMember {
                joined_at: now,
                points: 0,
            },
        );
        self.user_clan
            .insert(user_id.to_string(), clan_id.to_string());
        self.cooldowns.remove(user_id);
        Ok(self.get(clan_id).unwrap())
    }

    /// 招待コードで参加する。コードが一致するクランが無ければエラー。
    pub fn join_by_code(&mut self, user_id: &str, code: &str, now: i64) -> Result<Clan, String> {
        let code = code.trim();
        let clan_id = self
            .clans
            .values()
            .find(|clan| !clan.invite_code.is_empty() && clan.invite_code == code)
            .map(|clan| clan.id.clone());
        match clan_id {
            Some(clan_id) => self.join(user_id, &clan_id, now),
            None => Err("招待コードが正しくありません。".to_string()),
        }
    }

    /// 招待コードを返す（旧データで未発行なら発行する）。
    pub fn ensure_invite_code(
        &mut self,
        clan_id: &str,
        rng: &mut impl Rng,
    ) -> Result<String, String> {
        let clan = self
            .clans
            .get_mut(clan_id)
            .ok_or_else(|| "そのクランはありません。".to_string())?;
        if clan.invite_code.is_empty() {
            clan.invite_code = new_invite_code(clan_id, rng);
        }
        Ok(clan.invite_code.clone())
    }

    /// 招待コードを再発行する（リーダーのみ。旧コードは無効になる）。
    pub fn regenerate_invite_code(
        &mut self,
        user_id: &str,
        rng: &mut impl Rng,
    ) -> Result<String, String> {
        let clan = self
            .clan_of(user_id)
            .ok_or_else(|| "クランに所属していません。".to_string())?;
        if clan.leader != user_id {
            return Err("コードを発行できるのはリーダーだけです。".to_string());
        }
        let entry = self.clans.get_mut(&clan.id).unwrap();
        entry.invite_code = new_invite_code(&clan.id, rng);
        Ok(entry.invite_code.clone())
    }

    // ------------------------------------------------------------------ 改名・脱退・追放・解散
    /// 改名する（リーダーのみ）。支払いは呼び出し側が済ませる前提。
    pub fn rename(&mut self, user_id: &str, new_name: &str) -> Result<Clan, String> {
        let new_name = new_name.trim();
        if new_name.is_empty() {
            return Err("クラン名を入力してください。".to_string());
        }
        if new_name.chars().count() > MAX_NAME_LENGTH {
            return Err(format!("クラン名は{MAX_NAME_LENGTH}文字までです。"));
        }
        let clan = self
            .clan_of(user_id)
            .ok_or_else(|| "クランに所属していません。".to_string())?;
        if clan.leader != user_id {
            return Err("改名できるのはリーダーだけです。".to_string());
        }
        if self.name_taken(new_name, Some(&clan.id)) {
            return Err("その名前のクランはすでにあります。".to_string());
        }
        self.clans.get_mut(&clan.id).unwrap().name = new_name.to_string();
        Ok(self.get(&clan.id).unwrap())
    }

    /// 脱退する。リーダーは解散しないと脱退できない。
    /// 脱退した本人には再参加クールダウンが付く。戻り値は脱退前の所属クラン。
    pub fn leave(&mut self, user_id: &str, now: i64) -> Result<Clan, String> {
        let clan = self
            .clan_of(user_id)
            .ok_or_else(|| "クランに所属していません。".to_string())?;
        if clan.leader == user_id {
            return Err("リーダーは脱退できません。解散してください。".to_string());
        }
        self.clans
            .get_mut(&clan.id)
            .unwrap()
            .members
            .remove(user_id);
        self.user_clan.remove(user_id);
        self.set_cooldown(user_id, LEAVE_COOLDOWN_DAYS, "left", now);
        Ok(clan)
    }

    /// メンバーを追放する（リーダーのみ）。
    /// 追放された相手には再参加クールダウンが付く。戻り値は追放前の所属クラン。
    pub fn kick(&mut self, leader_id: &str, target_id: &str, now: i64) -> Result<Clan, String> {
        let clan = self
            .clan_of(leader_id)
            .ok_or_else(|| "クランに所属していません。".to_string())?;
        if clan.leader != leader_id {
            return Err("追放できるのはリーダーだけです。".to_string());
        }
        if target_id == leader_id {
            return Err("リーダーは追放できません。".to_string());
        }
        if !clan.members.contains_key(target_id) {
            return Err("そのメンバーはいません。".to_string());
        }
        self.clans
            .get_mut(&clan.id)
            .unwrap()
            .members
            .remove(target_id);
        self.user_clan.remove(target_id);
        self.set_cooldown(target_id, KICK_COOLDOWN_DAYS, "kicked", now);
        Ok(clan)
    }

    /// 解散する（リーダーのみ）。全員の所属が外れる。
    pub fn disband(&mut self, user_id: &str) -> Result<Clan, String> {
        let clan = self
            .clan_of(user_id)
            .ok_or_else(|| "クランに所属していません。".to_string())?;
        if clan.leader != user_id {
            return Err("解散できるのはリーダーだけです。".to_string());
        }
        for member_id in clan.members.keys() {
            self.user_clan.remove(member_id);
        }
        self.clans.remove(&clan.id);
        Ok(clan)
    }

    // ------------------------------------------------------------------ 貢献
    /// 所属中なら貢献ポイントを加え、加算後の個人値を返す。未所属は0。
    ///
    /// 個人ポイント（ランキング用）とクランの累計貢献（レベル用・
    /// 単調増加）の両方へ加える。activity があれば実績カウンタも進める。
    pub fn add_points(&mut self, user_id: &str, points: i64, activity: Option<&str>) -> i64 {
        let Some(clan_id) = self.user_clan.get(user_id).cloned() else {
            return 0;
        };
        let Some(clan) = self.clans.get_mut(&clan_id) else {
            return 0;
        };
        let Some(member) = clan.members.get_mut(user_id) else {
            return 0;
        };
        member.points += points;
        let member_points = member.points;
        clan.total_points += points;
        if let Some(activity) = activity {
            if ACTIVITIES.contains(&activity) {
                *clan.stats.entry(activity.to_string()).or_insert(0) += 1;
            }
        }
        member_points
    }

    // ------------------------------------------------------------------ レベル表示
    /// 未告知のレベルアップがあればそのレベルを返す（状態は変えない）。
    pub fn pending_level_up(&self, clan_id: &str) -> Option<i64> {
        let clan = self.clans.get(clan_id)?;
        let level = clan.level();
        if level > clan.level_announced.max(1) {
            Some(level)
        } else {
            None
        }
    }

    pub fn mark_level_announced(&mut self, clan_id: &str) {
        if let Some(clan) = self.clans.get_mut(clan_id) {
            let level = clan.level();
            if level != clan.level_announced.max(1) {
                clan.level_announced = level;
            }
        }
    }

    // ------------------------------------------------------------------ クランボーナス
    /// 今日分を未受取なら受け取り済みにして true（JST日次）。
    pub fn try_claim_bonus(&mut self, user_id: &str, now: i64) -> bool {
        let day = jst_date_string(now);
        if self.bonus_claims.get(user_id) == Some(&day) {
            return false;
        }
        self.bonus_claims.insert(user_id.to_string(), day);
        true
    }

    /// 付与が失敗したときの巻き戻し用。
    pub fn unclaim_bonus(&mut self, user_id: &str) {
        self.bonus_claims.remove(user_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    const T0: i64 = 1796353200; // 2026-12-04 12:00 JST (03:00 UTC)

    #[test]
    fn level_table_oracle() {
        // Python原本の実測値
        for (points, level, cap, next) in [
            (0, 1, 10, Some(500)),
            (499, 1, 10, Some(500)),
            (500, 2, 15, Some(2000)),
            (1999, 2, 15, Some(2000)),
            (2000, 3, 20, Some(5000)),
            (4999, 3, 20, Some(5000)),
            (5000, 4, 30, Some(12000)),
            (11999, 4, 30, Some(12000)),
            (12000, 5, 50, None),
            (99999, 5, 50, None),
        ] {
            assert_eq!(level_for(points), level, "points={points}");
            assert_eq!(member_cap_for(points), cap, "points={points}");
            assert_eq!(next_level_requirement(points), next, "points={points}");
        }
    }

    #[test]
    fn normalize_name_oracle() {
        // Python原本の実測: 全角英字・全角空白・連続空白が正規化される
        assert_eq!(normalize_name("  ＡＢＣ　Clan  X "), "abc clan x");
        assert_eq!(normalize_name("ＴＥＡＭ"), "team");
        assert_eq!(normalize_name("a\t b"), "a b");
    }

    #[test]
    fn create_validations() {
        let mut state = ClanState::default();
        let mut r = rng();
        assert_eq!(
            state.create("u1", "  ", T0, &mut r).unwrap_err(),
            "クラン名を入力してください。"
        );
        assert_eq!(
            state
                .create("u1", &"あ".repeat(21), T0, &mut r)
                .unwrap_err(),
            "クラン名は20文字までです。"
        );
        let clan = state.create("u1", "Alpha", T0, &mut r).unwrap();
        assert_eq!(clan.id, "1");
        assert_eq!(clan.leader, "u1");
        assert_eq!(clan.member_count(), 1);
        assert_eq!(clan.level(), 1);
        assert!(clan.invite_code.starts_with("1-"));
        assert_eq!(clan.invite_code.len(), 2 + 6);
        // 二重所属・名前重複（正規化込み）
        assert_eq!(
            state.create("u1", "Beta", T0, &mut r).unwrap_err(),
            "すでにクランに所属しています。"
        );
        assert_eq!(
            state.create("u2", "ＡLPHA", T0, &mut r).unwrap_err(),
            "その名前のクランはすでにあります。"
        );
        // 2つ目は連番
        let clan2 = state.create("u2", "Beta", T0, &mut r).unwrap();
        assert_eq!(clan2.id, "2");
    }

    #[test]
    fn join_cap_and_code() {
        let mut state = ClanState::default();
        let mut r = rng();
        let clan = state.create("leader", "Tiny", T0, &mut r).unwrap();
        // 定員を直接作るため total_points を 0 のまま（cap=10）9人まで入れる
        for i in 0..9 {
            state
                .join(&format!("m{i}"), &clan.id, T0)
                .unwrap_or_else(|e| panic!("join m{i}: {e}"));
        }
        assert_eq!(
            state.join("overflow", &clan.id, T0).unwrap_err(),
            "このクランは満員です。"
        );
        assert_eq!(
            state.join("overflow", "999", T0).unwrap_err(),
            "そのクランはありません。"
        );
        // 招待コード
        let code = clan.invite_code.clone();
        state.disband("leader").unwrap();
        let clan = state.create("leader", "Tiny2", T0, &mut r).unwrap();
        let joined = state.join_by_code("newbie", &clan.invite_code, T0).unwrap();
        assert_eq!(joined.id, clan.id);
        assert_eq!(
            state.join_by_code("other", "no-such-code", T0).unwrap_err(),
            "招待コードが正しくありません。"
        );
        let _ = code;
    }

    #[test]
    fn leave_kick_cooldowns() {
        let mut state = ClanState::default();
        let mut r = rng();
        let clan = state.create("leader", "Team", T0, &mut r).unwrap();
        state.join("member", &clan.id, T0).unwrap();
        state.join("victim", &clan.id, T0).unwrap();
        // リーダーは脱退不可
        assert_eq!(
            state.leave("leader", T0).unwrap_err(),
            "リーダーは脱退できません。解散してください。"
        );
        // 脱退 → 5日クールダウン
        state.leave("member", T0).unwrap();
        let err = state.join("member", &clan.id, T0 + 86_400).unwrap_err();
        assert_eq!(err, "再参加できるまであと約4日かかります。");
        // クールダウン経過後は入れる
        assert!(state
            .join("member", &clan.id, T0 + LEAVE_COOLDOWN_DAYS * 86_400)
            .is_ok());
        // 追放 → 3日クールダウン
        state.kick("leader", "victim", T0).unwrap();
        let err = state.join("victim", &clan.id, T0 + 86_400).unwrap_err();
        assert_eq!(err, "再参加できるまであと約2日かかります。");
        assert!(state
            .join("victim", &clan.id, T0 + KICK_COOLDOWN_DAYS * 86_400)
            .is_ok());
        // 追放の検証
        assert_eq!(
            state.kick("member", "victim", T0).unwrap_err(),
            "追放できるのはリーダーだけです。"
        );
        assert_eq!(
            state.kick("leader", "leader", T0).unwrap_err(),
            "リーダーは追放できません。"
        );
        assert_eq!(
            state.kick("leader", "ghost", T0).unwrap_err(),
            "そのメンバーはいません。"
        );
    }

    #[test]
    fn rename_and_disband() {
        let mut state = ClanState::default();
        let mut r = rng();
        let clan = state.create("leader", "Old", T0, &mut r).unwrap();
        state.join("member", &clan.id, T0).unwrap();
        assert_eq!(
            state.rename("member", "New").unwrap_err(),
            "改名できるのはリーダーだけです。"
        );
        let renamed = state.rename("leader", "New").unwrap();
        assert_eq!(renamed.name, "New");
        // 自分自身の名前への改名は重複にならない
        assert!(state.rename("leader", "ＮＥＷ").is_ok());
        // 解散はリーダーのみ、全員の所属が外れる
        assert_eq!(
            state.disband("member").unwrap_err(),
            "解散できるのはリーダーだけです。"
        );
        state.disband("leader").unwrap();
        assert!(state.clan_of("leader").is_none());
        assert!(state.clan_of("member").is_none());
        assert!(state.list_clans().is_empty());
    }

    #[test]
    fn points_levels_and_stats() {
        let mut state = ClanState::default();
        let mut r = rng();
        // 未所属は 0
        assert_eq!(state.add_points("ghost", 100, Some("mining")), 0);
        let clan = state.create("leader", "Grind", T0, &mut r).unwrap();
        assert_eq!(state.add_points("leader", 400, Some("mining")), 400);
        assert_eq!(state.add_points("leader", 100, Some("gacha")), 500);
        let clan = state.get(&clan.id).unwrap();
        assert_eq!(clan.total_points, 500);
        assert_eq!(clan.level(), 2);
        assert_eq!(clan.member_cap(), 15);
        assert_eq!(clan.next_level_requirement(), Some(2000));
        assert_eq!(clan.stats["mining"], 1);
        assert_eq!(clan.stats["gacha"], 1);
        assert_eq!(clan.stats["craft"], 0);
        // 不明な活動はカウンタを進めない（ポイントは加わる）
        state.add_points("leader", 10, Some("unknown"));
        let clan = state.get(&clan.id).unwrap();
        assert_eq!(clan.total_points, 510);
        // レベルアップ告知
        assert_eq!(state.pending_level_up(&clan.id), Some(2));
        state.mark_level_announced(&clan.id);
        assert_eq!(state.pending_level_up(&clan.id), None);
        // メンバー一覧はポイント降順
        state.join("second", &clan.id, T0).unwrap();
        state.add_points("second", 9999, None);
        let members = state.members(&clan.id);
        assert_eq!(members[0].0, "second");
        assert_eq!(members[1].0, "leader");
    }

    #[test]
    fn total_points_survive_leave() {
        let mut state = ClanState::default();
        let mut r = rng();
        let clan = state.create("leader", "Keep", T0, &mut r).unwrap();
        state.join("member", &clan.id, T0).unwrap();
        state.add_points("member", 700, None);
        state.leave("member", T0).unwrap();
        // 累計は単調増加のまま減らない
        assert_eq!(state.get(&clan.id).unwrap().total_points, 700);
    }

    #[test]
    fn invite_code_regeneration() {
        let mut state = ClanState::default();
        let mut r = rng();
        let clan = state.create("leader", "Codes", T0, &mut r).unwrap();
        state.join("member", &clan.id, T0).unwrap();
        assert_eq!(
            state.regenerate_invite_code("member", &mut r).unwrap_err(),
            "コードを発行できるのはリーダーだけです。"
        );
        let old = clan.invite_code.clone();
        let new = state.regenerate_invite_code("leader", &mut r).unwrap();
        assert_ne!(old, new);
        // 旧コードでは入れない
        assert_eq!(
            state.join_by_code("outsider", &old, T0).unwrap_err(),
            "招待コードが正しくありません。"
        );
        assert!(state.join_by_code("outsider", &new, T0).is_ok());
    }

    #[test]
    fn bonus_claim_is_daily_jst() {
        let mut state = ClanState::default();
        assert!(state.try_claim_bonus("u", T0));
        assert!(!state.try_claim_bonus("u", T0 + 3600));
        // T0 は 12:00 JST なので +12h で翌日（JST 0:00）
        assert!(state.try_claim_bonus("u", T0 + 12 * 3600));
        // 巻き戻し
        state.unclaim_bonus("u");
        assert!(state.try_claim_bonus("u", T0 + 12 * 3600));
    }

    #[test]
    fn jst_date_boundaries() {
        // 2026-12-04 12:00 JST
        assert_eq!(jst_date_string(T0), "2026-12-04");
        // T0 (12:00 JST) + 12h = JST 2026-12-05 00:00
        assert_eq!(jst_date_string(T0 + 12 * 3600), "2026-12-05");
        // epoch 0 = 1970-01-01 09:00 JST
        assert_eq!(jst_date_string(0), "1970-01-01");
    }
}
