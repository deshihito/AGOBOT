//! 編成ガチャ＋キャラ収集の抽選・コレクション状態ロジック。元: core/game/gacha/gacha.py
//!
//! 仕組み（Python版の設計）:
//! - レアリティ4段階（N/R/SR/SSR）。抽選は段階の重み → 段階内一様
//! - 10連は R 以上が1体確定
//! - かぶりはレアリティ別のコインへ自動変換する（額は呼び出し側が使う）
//! - 編成は所持キャラから最大3体
//! - 天井: SSR が出ていない累計回数が PITY_LIMIT に届く抽選は SSR 確定
//!
//! キャストは人狼の全30役職。名前・陣営・説明は Python版 _CAST と一致。
//! JSON 保存（GachaStore のファイル IO）は対象外で、ここは状態の型と
//! 遷移（所持・編成・天井カウンタ）までを持つ。

use rand::Rng;
use std::collections::HashMap;

/// 単発の価格（AGO）。
pub const SINGLE_PRICE: i64 = 500;
/// 10連の価格（AGO）。
pub const TEN_PRICE: i64 = 4500;
pub const TEN_COUNT: i64 = 10;
/// 編成できる最大数。
pub const PARTY_MAX: usize = 3;
/// 編成ボーナス: 編成中の合計 P に対して P × この率で追加抽選が付く。
pub const PARTY_BONUS_RATE_PER_POINT: f64 = 0.02;
/// 天井: SSR が出ていない累計回数がこの回数に届いた抽選は SSR が確定する。
pub const PITY_LIMIT: i64 = 90;
pub const HISTORY_REASON: &str = "gacha";
pub const HISTORY_REASON_DUP: &str = "gacha_dup";
pub const FLUSH_EVERY_EVENTS: i64 = 20;
pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rarity {
    N,
    R,
    Sr,
    Ssr,
}

impl Rarity {
    pub const ORDER: [Rarity; 4] = [Rarity::N, Rarity::R, Rarity::Sr, Rarity::Ssr];

    pub fn label(self) -> &'static str {
        match self {
            Rarity::N => "N",
            Rarity::R => "R",
            Rarity::Sr => "SR",
            Rarity::Ssr => "SSR",
        }
    }

    /// レアリティ段階の抽選重み（段階内は一様）。
    pub fn weight(self) -> u32 {
        match self {
            Rarity::N => 50,
            Rarity::R => 35,
            Rarity::Sr => 12,
            Rarity::Ssr => 3,
        }
    }

    /// かぶりの自動変換額（AGO）。
    pub fn duplicate_coins(self) -> i64 {
        match self {
            Rarity::N => 50,
            Rarity::R => 150,
            Rarity::Sr => 500,
            Rarity::Ssr => 2000,
        }
    }

    /// 編成ボーナスのレアリティ点。
    pub fn points(self) -> i64 {
        match self {
            Rarity::N => 1,
            Rarity::R => 2,
            Rarity::Sr => 3,
            Rarity::Ssr => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Character {
    pub id: &'static str,
    pub name: &'static str,
    pub faction: &'static str,
    pub desc: &'static str,
    pub rarity: Rarity,
    pub emoji: &'static str,
}

/// キャスト全30役職（Python版 _CAST と同順・同内容）。
pub const CHARACTERS: &[Character] = &[
    Character { id: "villager", name: "一般通過あごむに", faction: "村人陣営", desc: "空気。", rarity: Rarity::N, emoji: "<:AGOMUNI:1490254579336613898>" },
    Character { id: "tough-muni", name: "タフむに", faction: "村人陣営", desc: "殺された時に最後の一撃で相手を道連れにする根性の一般通過。", rarity: Rarity::N, emoji: "" },
    Character { id: "nyurou", name: "入狼", faction: "村人陣営", desc: "人狼のような名前の村人。占われると黒判定が出る不幸なやつ。", rarity: Rarity::N, emoji: "<:NYUROU:1490254582977134672>" },
    Character { id: "baker", name: "パン屋", faction: "村人陣営", desc: "生きていれば朝にパンを配る。飯を食え。", rarity: Rarity::N, emoji: "<:PANYA:1490254577558093944>" },
    Character { id: "marble-breaker", name: "ビー玉ブレイカー", faction: "村人陣営", desc: "占い師の判定が30%の確率でひっくり返る。", rarity: Rarity::N, emoji: "" },
    Character { id: "netizen", name: "ネット民", faction: "村人陣営", desc: "一般の役職と違い夜に発言でき昼に発言できない。", rarity: Rarity::N, emoji: "" },
    Character { id: "aho", name: "アホ", faction: "村人陣営", desc: "役職効果はなく村人陣営。占うと白判定となる。表示上はメンヘラ、ハゲ、狂人のいずれかに偽装されている。", rarity: Rarity::N, emoji: "" },
    Character { id: "slave", name: "奴隷", faction: "村人陣営", desc: "貴族とセットで発生。貴族が死ぬと代わりに死ぬ。貴族が誰か分かる。", rarity: Rarity::N, emoji: "" },
    Character { id: "seer", name: "占い師", faction: "村人陣営", desc: "毎晩1人を占える。安物のビー玉を使って白か黒かを見抜く。", rarity: Rarity::R, emoji: "<:URANAI:1490255412837093568>" },
    Character { id: "medium", name: "霊媒師", faction: "村人陣営", desc: "昨日追放された者が白か黒か分かる。占い師とは商売敵なので中が悪い。", rarity: Rarity::R, emoji: "<:REIBAI:1490254594809266297>" },
    Character { id: "knight", name: "騎士", faction: "村人陣営", desc: "毎晩1人をつまようじで守る。自分は守れない不器用なやつ。", rarity: Rarity::R, emoji: "<:KISHI:1490254592800456794>" },
    Character { id: "maasai", name: "マサイ族", faction: "村人陣営", desc: "夜に1人を観察する。もし対象が人狼なら襲撃を50%で回避する準備を整える。真偽は誰にもわからない。", rarity: Rarity::R, emoji: "<:MASAI:1490254590757572758>" },
    Character { id: "madman", name: "狂人", faction: "人狼陣営", desc: "人狼の味方をする人間。人狼が誰かは知らないが、とにかく場を乱す。", rarity: Rarity::R, emoji: "<:KYOJIN:1490254596642439259>" },
    Character { id: "hage", name: "ハゲ", faction: "第三者陣営", desc: "追放されたら勝利。髪の毛が観測できないバグのせいで目立ちすぎる。", rarity: Rarity::R, emoji: "<:hage:1491033609929490492>" },
    Character { id: "noble", name: "貴族", faction: "村人陣営", desc: "奴隷とセットで発生。死亡判定を自動的に奴隷に肩代わりさせることができる（奴隷が存在する場合）。奴隷が誰か分かる。", rarity: Rarity::R, emoji: "" },
    Character { id: "lovers", name: "リア充", faction: "村人陣営", desc: "2人1組で存在し、お互いが誰かを知っている。片方が死ぬともう片方も道連れになる。実は片方が不倫しているが見た目が同じにしか見えないのでどちらかかは分からない", rarity: Rarity::R, emoji: "" },
    Character { id: "chairman", name: "議長", faction: "村人陣営", desc: "会議中に『スキップ』で議論を即終了→通常投票へ。ゲーム中一回だけ『強制投票』と発言すると議長専用の投票箱が設置され、議長が直接追放対象を選べる。", rarity: Rarity::R, emoji: "" },
    Character { id: "party-person", name: "陽キャ", faction: "村人陣営", desc: "毎晩1人をℳ𝓎𝒽ℴ𝓂ℯに連れ込む。相手が人狼/デカ狼なら陽キャが死ぬ。相手がメンヘラなら2人ともリア充に変化。それ以外は酔い潰してそのプレイヤーの夜のアクションをキャンセルする。", rarity: Rarity::R, emoji: "" },
    Character { id: "great-medium", name: "大霊媒師", faction: "村人陣営", desc: "霊媒師の上位職。追放者の白黒を自動通知に加え、夜に死者ならば誰でも調べられ役職まで判明する。", rarity: Rarity::Sr, emoji: "<:REIBAI:1490254594809266297>" },
    Character { id: "trapper", name: "罠師", faction: "村人陣営", desc: "騎士の上位職。対象を守るだけでなく、狼が守った対象を襲撃した場合にその狼を返り討ちにする。", rarity: Rarity::Sr, emoji: "" },
    Character { id: "big-wolf", name: "デカ狼", faction: "人狼陣営", desc: "占い師を賄賂で黙らせる人狼。占い師に白判定を出させる。霊媒師には黒と出る。", rarity: Rarity::Sr, emoji: "<:JINROU:1490254581358264382>" },
    Character { id: "fanatic", name: "狂信者", faction: "人狼陣営", desc: "人狼とデカ狼が誰かを知っている熱狂的なファン。人狼陣営の参謀。", rarity: Rarity::Sr, emoji: "<:KYOJIN:1490254596642439259>" },
    Character { id: "musician", name: "ミュージシャン", faction: "村人陣営", desc: "陽キャの発展職。ゲーム中1度だけ夜にパーティを開催してランダムに4人を招待できる。招待者は殺されなくなり夜のアクションもキャンセル。ただし人狼/デカ狼が混じっていた場合30%で招待者の中の非狼陣営が1人死亡。", rarity: Rarity::Sr, emoji: "" },
    Character { id: "wankoro", name: "ワンころ", faction: "第三者陣営", desc: "最初に飼い主を決める。飼い主が死ぬかいない場合は野良化して人狼になる。占うと黒判定が出る。", rarity: Rarity::Sr, emoji: "" },
    Character { id: "bat-muni", name: "コウモリむに", faction: "第三者陣営", desc: "ハゲの上位職。ただし最後まで生き残れば追加勝利できる。", rarity: Rarity::Sr, emoji: "" },
    Character { id: "mokumoku", name: "もくもく", faction: "第三者陣営", desc: "ビー玉ブレイカーの発展職。3フェーズ全員の役職構成が非公開になる。死ぬと即時に役職構成が公開される。夜の行動ログももくもくになる", rarity: Rarity::Sr, emoji: "" },
    Character { id: "werewolf", name: "人狼", faction: "人狼陣営", desc: "村人を食べる。仲間同士は誰が人狼か知っている。", rarity: Rarity::Ssr, emoji: "<:JINROU:1490254581358264382>" },
    Character { id: "menhera", name: "メンヘラ", faction: "第三者陣営", desc: "自分に関与した（占う、守る、食べる）者を物理的に消去する。占うと黒判定が出る。", rarity: Rarity::Ssr, emoji: "<:MENHERA:1490254584739008522>" },
    Character { id: "yandere", name: "ヤンデレ", faction: "人狼陣営", desc: "メンヘラの発展職、人狼1人をランダムに選びその人狼に夜干渉した人間を殺す。", rarity: Rarity::Ssr, emoji: "<:MENHERA:1490254584739008522>" },
    Character { id: "agomuni-cannon", name: "あごむに破道砲", faction: "第三者陣営", desc: "自爆して対象を道連れにする。さらにもう1人も誤発で巻き込む。（※3日目の夜以降に使用可能）", rarity: Rarity::Ssr, emoji: "<a:AGOMUNIMUNI:1490255555632037909>" },
];

pub fn character_by_id(id: &str) -> Option<&'static Character> {
    CHARACTERS.iter().find(|c| c.id == id)
}

pub fn characters_by_rarity(rarity: Rarity) -> Vec<&'static Character> {
    CHARACTERS.iter().filter(|c| c.rarity == rarity).collect()
}

fn roll_one(rng: &mut impl Rng) -> &'static Character {
    let total: u32 = Rarity::ORDER.iter().map(|r| r.weight()).sum();
    let mut pick = rng.gen_range(0..total);
    let mut rarity = Rarity::Ssr;
    for candidate in Rarity::ORDER {
        if pick < candidate.weight() {
            rarity = candidate;
            break;
        }
        pick -= candidate.weight();
    }
    let pool = characters_by_rarity(rarity);
    pool[rng.gen_range(0..pool.len())]
}

/// R 以上保証の差し替え先プール（R＋SR＋SSR の順）。
fn guaranteed_pool() -> Vec<&'static Character> {
    let mut pool = characters_by_rarity(Rarity::R);
    pool.extend(characters_by_rarity(Rarity::Sr));
    pool.extend(characters_by_rarity(Rarity::Ssr));
    pool
}

/// count 体を抽選する。10連（TEN_COUNT）のときは R 以上を1体保証する。
pub fn roll_characters(rng: &mut impl Rng, count: i64) -> Vec<&'static Character> {
    let n = count.max(0);
    let mut results: Vec<&'static Character> = (0..n).map(|_| roll_one(rng)).collect();
    if count == TEN_COUNT && !results.is_empty() && results.iter().all(|c| c.rarity == Rarity::N) {
        let pool = guaranteed_pool();
        let last = results.len() - 1;
        results[last] = pool[rng.gen_range(0..pool.len())];
    }
    results
}

/// 天井つきで count 体を抽選し、(結果, 新しい天井カウンタ) を返す。
///
/// カウンタは「SSR が出ていない累計回数」。次の抽選でカウンタが
/// PITY_LIMIT に届く場合はその抽選が SSR 確定になり、カウンタは
/// 0 に戻る。通常抽選で SSR が出た場合も 0 に戻る。10連の R 以上
/// 保証が SSR になった場合も同様にリセットする。
pub fn roll_pulls(rng: &mut impl Rng, count: i64, pity: i64) -> (Vec<&'static Character>, i64) {
    let mut pity = pity.max(0);
    let mut results: Vec<&'static Character> = Vec::new();
    for _ in 0..count.max(0) {
        if pity + 1 >= PITY_LIMIT {
            let pool = characters_by_rarity(Rarity::Ssr);
            results.push(pool[rng.gen_range(0..pool.len())]);
            pity = 0;
            continue;
        }
        let character = roll_one(rng);
        results.push(character);
        pity = if character.rarity == Rarity::Ssr {
            0
        } else {
            pity + 1
        };
    }
    if count == TEN_COUNT && !results.is_empty() && results.iter().all(|c| c.rarity == Rarity::N) {
        let pool = guaranteed_pool();
        let last = results.len() - 1;
        results[last] = pool[rng.gen_range(0..pool.len())];
        if results[last].rarity == Rarity::Ssr {
            pity = 0;
        }
    }
    (results, pity)
}

/// 編成中キャラのレアリティ点合計（編成ボーナス S3 の P）。
pub fn party_power_of(party_ids: &[&str]) -> i64 {
    party_ids
        .iter()
        .filter_map(|id| character_by_id(id))
        .map(|c| c.rarity.points())
        .sum()
}

/// 結果・コレクション表示用の1行。
pub fn character_line(character: &Character) -> String {
    let emoji = if character.emoji.is_empty() {
        String::new()
    } else {
        format!("{} ", character.emoji)
    };
    format!(
        "{}**{}**（{}／{}）",
        emoji,
        character.name,
        character.rarity.label(),
        character.faction
    )
}

// ---------------------------------------------------------------------------
// コレクション状態（保存 IO は持たない）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GachaUser {
    pub owned: HashMap<String, i64>,
    pub party: Vec<String>,
    pub total_pulls: i64,
    /// SSR が出ていない累計回数。
    pub pity: i64,
}

impl GachaUser {
    /// Python版 _clean_state のユーザー単位の正規化。
    /// 所持は既知キャラ・正の数のみ、編成は所持中のみ（重複は除かない）、
    /// 累計・天井は正でなければ 0。
    pub fn sanitized(
        owned_raw: HashMap<String, i64>,
        party_raw: Vec<String>,
        total_pulls: i64,
        pity: i64,
    ) -> Self {
        let owned: HashMap<String, i64> = owned_raw
            .into_iter()
            .filter(|(id, count)| character_by_id(id).is_some() && *count > 0)
            .collect();
        let party: Vec<String> = party_raw
            .into_iter()
            .filter(|id| owned.contains_key(id))
            .take(PARTY_MAX)
            .collect();
        Self {
            owned,
            party,
            total_pulls: if total_pulls > 0 { total_pulls } else { 0 },
            pity: if pity > 0 { pity } else { 0 },
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct GachaCollection {
    pub users: HashMap<String, GachaUser>,
}

impl GachaCollection {
    pub fn owned(&self, user_id: &str) -> HashMap<String, i64> {
        self.users
            .get(user_id)
            .map(|e| e.owned.clone())
            .unwrap_or_default()
    }

    pub fn count_of(&self, user_id: &str, character_id: &str) -> i64 {
        self.users
            .get(user_id)
            .and_then(|e| e.owned.get(character_id).copied())
            .unwrap_or(0)
    }

    /// 1体追加し、追加後の所持数を返す。
    pub fn add(&mut self, user_id: &str, character_id: &str) -> i64 {
        let entry = self.users.entry(user_id.to_string()).or_default();
        let count = entry.owned.entry(character_id.to_string()).or_insert(0);
        *count += 1;
        *count
    }

    pub fn record_pulls(&mut self, user_id: &str, count: i64) {
        let entry = self.users.entry(user_id.to_string()).or_default();
        entry.total_pulls += count;
    }

    pub fn total_pulls(&self, user_id: &str) -> i64 {
        self.users.get(user_id).map(|e| e.total_pulls).unwrap_or(0)
    }

    /// SSR が出ていない累計回数。
    pub fn pity(&self, user_id: &str) -> i64 {
        self.users.get(user_id).map(|e| e.pity).unwrap_or(0)
    }

    pub fn set_pity(&mut self, user_id: &str, value: i64) {
        let entry = self.users.entry(user_id.to_string()).or_default();
        entry.pity = value.max(0);
    }

    pub fn party(&self, user_id: &str) -> Vec<String> {
        self.users
            .get(user_id)
            .map(|e| e.party.clone())
            .unwrap_or_default()
    }

    /// 編成中キャラのレアリティ点合計 P（編成ボーナス用）。
    pub fn party_power(&self, user_id: &str) -> i64 {
        let party = self.party(user_id);
        let ids: Vec<&str> = party.iter().map(|s| s.as_str()).collect();
        party_power_of(&ids)
    }

    /// 編成を設定する。所持していないキャラ・重複・上限超過はエラー（状態は不変）。
    pub fn set_party(
        &mut self,
        user_id: &str,
        character_ids: &[&str],
    ) -> Result<Vec<String>, String> {
        let ids: Vec<String> = character_ids.iter().map(|s| s.to_string()).collect();
        if ids.len() > PARTY_MAX {
            return Err(format!("編成は{PARTY_MAX}体までです。"));
        }
        let unique: std::collections::HashSet<&String> = ids.iter().collect();
        if ids.len() != unique.len() {
            return Err("編成に重複があります。".to_string());
        }
        let entry = self.users.entry(user_id.to_string()).or_default();
        for id in &ids {
            if entry.owned.get(id).copied().unwrap_or(0) <= 0 {
                return Err("所持していないキャラは編成できません。".to_string());
            }
        }
        entry.party = ids.clone();
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn cast_table_counts_match_python_oracle() {
        // Python原本の実測: 全30体、N8/R10/SR8/SSR4
        assert_eq!(CHARACTERS.len(), 30);
        for (rarity, expected) in [
            (Rarity::N, 8),
            (Rarity::R, 10),
            (Rarity::Sr, 8),
            (Rarity::Ssr, 4),
        ] {
            assert_eq!(characters_by_rarity(rarity).len(), expected);
        }
        let mut ids: Vec<&str> = CHARACTERS.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 30);
    }

    #[test]
    fn constants_match() {
        assert_eq!(SINGLE_PRICE, 500);
        assert_eq!(TEN_PRICE, 4500);
        assert_eq!(PITY_LIMIT, 90);
        assert_eq!(Rarity::N.duplicate_coins(), 50);
        assert_eq!(Rarity::Ssr.duplicate_coins(), 2000);
        let total_weight: u32 = Rarity::ORDER.iter().map(|r| r.weight()).sum();
        assert_eq!(total_weight, 100);
    }

    #[test]
    fn party_power_oracle() {
        // Python原本の実測: 1(N) + 4(SSR) + 0(未知) + 2(R) = 7
        assert_eq!(
            party_power_of(&["villager", "werewolf", "unknown", "seer"]),
            7
        );
        assert_eq!(party_power_of(&[]), 0);
    }

    #[test]
    fn character_line_oracle() {
        // Python原本の実測文字列
        assert_eq!(
            character_line(character_by_id("werewolf").unwrap()),
            "<:JINROU:1490254581358264382> **人狼**（SSR／人狼陣営）"
        );
        assert_eq!(
            character_line(character_by_id("tough-muni").unwrap()),
            "**タフむに**（N／村人陣営）"
        );
    }

    #[test]
    fn ten_pull_guarantees_r_or_above() {
        let mut rng = StdRng::seed_from_u64(42);
        for _ in 0..200 {
            let results = roll_characters(&mut rng, TEN_COUNT);
            assert_eq!(results.len(), 10);
            assert!(
                results.iter().any(|c| c.rarity != Rarity::N),
                "10連は R 以上が1体確定"
            );
        }
    }

    #[test]
    fn roll_counts_and_empty() {
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(roll_characters(&mut rng, 3).len(), 3);
        assert!(roll_characters(&mut rng, 0).is_empty());
        assert!(roll_characters(&mut rng, -5).is_empty());
        let (results, pity) = roll_pulls(&mut rng, 0, 12);
        assert!(results.is_empty());
        assert_eq!(pity, 12);
    }

    #[test]
    fn pity_forces_ssr_at_limit() {
        let mut rng = StdRng::seed_from_u64(7);
        // カウンタ89 → 次の1体は SSR 確定でカウンタは 0 に戻る
        let (results, pity) = roll_pulls(&mut rng, 1, PITY_LIMIT - 1);
        assert_eq!(results[0].rarity, Rarity::Ssr);
        assert_eq!(pity, 0);
        // カウンタ88から3連: 2体目が天井。3体目は通常抽選で pity は 0 か 1
        let (results, pity) = roll_pulls(&mut rng, 3, PITY_LIMIT - 2);
        assert_eq!(results[1].rarity, Rarity::Ssr);
        assert!(pity <= 1);
    }

    #[test]
    fn pity_resets_when_ssr_drawn_naturally() {
        // 大量に回せば SSR が出るたびにカウンタが 0 に戻り、
        // PITY_LIMIT を超えて伸び続けることはない
        let mut rng = StdRng::seed_from_u64(99);
        let mut pity = 0;
        for _ in 0..100 {
            let (_, new_pity) = roll_pulls(&mut rng, 10, pity);
            assert!(new_pity < PITY_LIMIT);
            pity = new_pity;
        }
    }

    #[test]
    fn collection_add_and_party() {
        let mut store = GachaCollection::default();
        assert_eq!(store.add("u1", "seer"), 1);
        assert_eq!(store.add("u1", "seer"), 2);
        assert_eq!(store.add("u1", "werewolf"), 1);
        assert_eq!(store.count_of("u1", "seer"), 2);
        assert_eq!(store.count_of("nobody", "seer"), 0);
        store.record_pulls("u1", 10);
        store.record_pulls("u1", 1);
        assert_eq!(store.total_pulls("u1"), 11);
        store.set_pity("u1", -3);
        assert_eq!(store.pity("u1"), 0);
        store.set_pity("u1", 45);
        assert_eq!(store.pity("u1"), 45);

        assert_eq!(
            store.set_party("u1", &["seer", "werewolf"]).unwrap(),
            vec!["seer".to_string(), "werewolf".to_string()]
        );
        assert_eq!(store.party_power("u1"), 2 + 4);
        // 未所持・重複・上限超過はエラーで状態不変
        assert_eq!(
            store.set_party("u1", &["knight"]),
            Err("所持していないキャラは編成できません。".to_string())
        );
        assert_eq!(
            store.set_party("u1", &["seer", "seer"]),
            Err("編成に重複があります。".to_string())
        );
        assert_eq!(
            store.set_party("u1", &["seer", "werewolf", "seer", "seer"]),
            Err("編成は3体までです。".to_string())
        );
        assert_eq!(store.party("u1"), vec!["seer", "werewolf"]);
    }

    #[test]
    fn sanitized_user_drops_unknown_and_nonpositive() {
        let mut owned = HashMap::new();
        owned.insert("seer".to_string(), 2);
        owned.insert("ghost".to_string(), 5);
        owned.insert("knight".to_string(), 0);
        let user = GachaUser::sanitized(
            owned,
            vec![
                "seer".to_string(),
                "ghost".to_string(),
                "seer".to_string(),
                "seer".to_string(),
                "seer".to_string(),
            ],
            -1,
            30,
        );
        assert_eq!(user.owned.len(), 1);
        // 編成は所持中のみ・上限3（Python版は重複を除かない）
        assert_eq!(user.party, vec!["seer", "seer", "seer"]);
        assert_eq!(user.total_pulls, 0);
        assert_eq!(user.pity, 30);
    }
}
