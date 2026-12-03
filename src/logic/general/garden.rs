//! 植物栽培の中核（種類定義・成長計算）。
//! 元: core/general/garden/garden.py
//!
//! 成長計算はすべて時刻（UNIX秒）を引数に取る純粋関数。保存
//! （GardenStore の JSON 入出力）と描画（render）は対象外。
//! 放置しても植物は枯れない（成長が止まるだけ）。

use rand::Rng;

/// 鉢（区画）の数。
pub const POT_COUNT: usize = 3;

/// 水やり1回で進む成長（2時間分）。
pub const WATER_BOOST_SECONDS: i64 = 2 * 3600;
/// 水やりのクールダウン（鉢ごと、4時間）。
pub const WATER_COOLDOWN_SECONDS: i64 = 4 * 3600;

/// 盆栽の剪定クールダウン（24時間）。
pub const PRUNE_COOLDOWN_SECONDS: i64 = 24 * 3600;
/// 剪定1回で得る樹形値。
pub const PRUNE_FORM_POINTS: f64 = 10.0;
/// 成木後の水やりで得る樹形値。
pub const WATER_FORM_POINTS: f64 = 2.0;
/// 成木後に成長が進んだ分から得る樹形値（1日あたり）。
pub const FORM_PASSIVE_PER_DAY: f64 = 1.0;

/// 植物の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species {
    Grass,
    Tree,
    Bonsai,
}

impl Species {
    pub fn from_id(id: &str) -> Option<Species> {
        match id {
            "grass" => Some(Species::Grass),
            "tree" => Some(Species::Tree),
            "bonsai" => Some(Species::Bonsai),
            _ => None,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Species::Grass => "grass",
            Species::Tree => "tree",
            Species::Bonsai => "bonsai",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Species::Grass => "草",
            Species::Tree => "木",
            Species::Bonsai => "盆栽",
        }
    }

    /// 成熟（木・盆栽は成木）までにかかる成長秒数。
    pub fn mature_seconds(&self) -> f64 {
        match self {
            Species::Grass => (12 * 3600) as f64,
            Species::Tree => (4 * 24 * 3600) as f64,
            Species::Bonsai => (7 * 24 * 3600) as f64,
        }
    }

    /// 実がなる周期（木のみ）。
    pub fn fruit_cycle_seconds(&self) -> Option<i64> {
        match self {
            Species::Tree => Some(24 * 3600),
            _ => None,
        }
    }
}

/// 全種類（宣言順）。
pub const ALL_SPECIES: [Species; 3] = [Species::Grass, Species::Tree, Species::Bonsai];

/// 成長段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Seed,
    Sprout,
    Growing,
    Mature,
}

impl Stage {
    pub fn key(&self) -> &'static str {
        match self {
            Stage::Seed => "seed",
            Stage::Sprout => "sprout",
            Stage::Growing => "growing",
            Stage::Mature => "mature",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Stage::Seed => "種",
            Stage::Sprout => "芽",
            Stage::Growing => "成長中",
            Stage::Mature => "成熟",
        }
    }
}

/// 盆栽の樹形（植えたときに決まる個性）。
pub const BONSAI_TRAITS: [&str; 4] = ["直幹", "斜幹", "曲幹", "懸崖"];

/// 盆栽の樹形値の帯（下限ポイント, ラベル）。到達した帯のうち最大のものが現在の格。
pub const BONSAI_FORM_BANDS: [(f64, &str); 5] = [
    (100.0, "国宝級"),
    (60.0, "逸品"),
    (30.0, "名品"),
    (10.0, "佳作"),
    (0.0, "若木"),
];

/// 植物レコード（Python 版の dict に対応）。
#[derive(Debug, Clone, PartialEq)]
pub struct Plant {
    pub species: Species,
    pub planted_at: i64,
    /// 確定済み成長秒。
    pub growth: f64,
    /// growth を確定した時刻。
    pub updated_at: i64,
    pub last_watered_at: Option<i64>,
    pub matured_at: Option<i64>,
    pub fruit_ready_at: Option<i64>,
    /// 盆栽の樹形（盆栽以外は None）。
    pub trait_: Option<&'static str>,
    /// 盆栽の樹形値（確定分）。
    pub form: f64,
    pub last_prune_at: Option<i64>,
}

/// 植えた直後の植物レコードを作る。盆栽は樹形を1つ抽選する。
pub fn new_plant<R: Rng>(species: Species, now: i64, rng: &mut R) -> Plant {
    Plant {
        species,
        planted_at: now,
        growth: 0.0,
        updated_at: now,
        last_watered_at: None,
        matured_at: None,
        fruit_ready_at: None,
        trait_: if species == Species::Bonsai {
            Some(BONSAI_TRAITS[rng.gen_range(0..BONSAI_TRAITS.len())])
        } else {
            None
        },
        form: 0.0,
        last_prune_at: None,
    }
}

/// 現時点の実効成長秒（確定分＋前回確定からの経過）。
pub fn effective_growth(plant: &Plant, now: i64) -> f64 {
    let elapsed = (now - plant.updated_at).max(0);
    plant.growth + elapsed as f64
}

/// 現在の成長段階。
pub fn stage_of(plant: &Plant, now: i64) -> Stage {
    let growth = effective_growth(plant, now);
    let cap = plant.species.mature_seconds();
    if growth >= cap {
        return Stage::Mature;
    }
    let ratio = if cap > 0.0 { growth / cap } else { 1.0 };
    for (threshold, stage) in [
        (0.45, Stage::Growing),
        (0.12, Stage::Sprout),
        (0.0, Stage::Seed),
    ] {
        if ratio >= threshold {
            return stage;
        }
    }
    Stage::Seed
}

/// 成長段階の表示ラベル（成熟した盆栽は「成木」）。
pub fn stage_label(plant: &Plant, now: i64) -> &'static str {
    let stage = stage_of(plant, now);
    if stage == Stage::Mature && plant.species == Species::Bonsai {
        return "成木";
    }
    stage.label()
}

/// 成長を now 時点で確定させ、成熟・結実の時刻を materialize する。
/// 戻り値は「レコードが変化したか」。
pub fn settle_plant(plant: &mut Plant, now: i64) -> bool {
    let mut changed = false;
    let old_growth = plant.growth;
    let old_updated = plant.updated_at;
    let growth = old_growth + (now - old_updated).max(0) as f64;
    let cap = plant.species.mature_seconds();
    if plant.matured_at.is_none() && growth >= cap {
        // 成熟した正確な時刻を逆算する。
        if old_growth >= cap {
            plant.matured_at = Some(old_updated);
        } else {
            plant.matured_at = Some(old_updated + (cap - old_growth) as i64);
        }
        changed = true;
        if plant.species == Species::Tree && plant.fruit_ready_at.is_none() {
            plant.fruit_ready_at = plant.matured_at;
        }
    }
    if growth != old_growth || old_updated != now {
        plant.growth = growth;
        plant.updated_at = now;
        changed = true;
    }
    changed
}

/// 次の段階まであと何秒か。成熟済みは None。
pub fn seconds_to_next_stage(plant: &Plant, now: i64) -> Option<i64> {
    let growth = effective_growth(plant, now);
    let cap = plant.species.mature_seconds();
    if growth >= cap {
        return None;
    }
    let ratio = if cap > 0.0 { growth / cap } else { 1.0 };
    for threshold in [0.12, 0.45, 1.0] {
        if ratio < threshold {
            return Some(((threshold * cap - growth) as i64).max(0));
        }
    }
    None
}

/// 水やり可能か（クールダウン明け、かつ水やりに意味がある状態）。
pub fn can_water(plant: &Plant, now: i64) -> bool {
    if let Some(last) = plant.last_watered_at {
        if now - last < WATER_COOLDOWN_SECONDS {
            return false;
        }
    }
    // 成熟した草・木への水やりは効果がないので不可。盆栽は常時可。
    !(stage_of(plant, now) == Stage::Mature && plant.species != Species::Bonsai)
}

/// 水やりクールダウンの残り秒数。
pub fn water_cooldown_left(plant: &Plant, now: i64) -> i64 {
    match plant.last_watered_at {
        None => 0,
        Some(last) => (WATER_COOLDOWN_SECONDS - (now - last)).max(0),
    }
}

/// 水やりを適用する（成長ブースト＋盆栽は樹形値）。不可なら False。
pub fn apply_water(plant: &mut Plant, now: i64) -> bool {
    if !can_water(plant, now) {
        return false;
    }
    let was_mature = stage_of(plant, now) == Stage::Mature;
    settle_plant(plant, now);
    plant.growth += WATER_BOOST_SECONDS as f64;
    plant.last_watered_at = Some(now);
    if plant.species == Species::Bonsai && was_mature {
        plant.form += WATER_FORM_POINTS;
    }
    settle_plant(plant, now);
    true
}

/// 盆栽の樹形値（確定分＋成木後の経過成長ぶん）。盆栽以外は 0。
pub fn form_points(plant: &Plant, now: i64) -> f64 {
    if plant.species != Species::Bonsai {
        return 0.0;
    }
    let mut points = plant.form;
    let beyond = effective_growth(plant, now) - plant.species.mature_seconds();
    if beyond > 0.0 {
        points += beyond / 86400.0 * FORM_PASSIVE_PER_DAY;
    }
    points
}

/// 樹形値の帯ラベルと、次の帯までの残りポイント（最上位は None）。
pub fn form_band(points: f64) -> (&'static str, Option<f64>) {
    for (index, &(threshold, label)) in BONSAI_FORM_BANDS.iter().enumerate() {
        if points >= threshold {
            if index == 0 {
                return (label, None);
            }
            return (label, Some(BONSAI_FORM_BANDS[index - 1].0 - points));
        }
    }
    (
        BONSAI_FORM_BANDS[BONSAI_FORM_BANDS.len() - 1].1,
        Some(BONSAI_FORM_BANDS[BONSAI_FORM_BANDS.len() - 2].0 - points),
    )
}

/// 剪定可能か（盆栽が成木後、クールダウン明け）。
pub fn can_prune(plant: &Plant, now: i64) -> bool {
    if plant.species != Species::Bonsai {
        return false;
    }
    if stage_of(plant, now) != Stage::Mature {
        return false;
    }
    match plant.last_prune_at {
        None => true,
        Some(last) => now - last >= PRUNE_COOLDOWN_SECONDS,
    }
}

/// 剪定クールダウンの残り秒数。
pub fn prune_cooldown_left(plant: &Plant, now: i64) -> i64 {
    match plant.last_prune_at {
        None => 0,
        Some(last) => (PRUNE_COOLDOWN_SECONDS - (now - last)).max(0),
    }
}

/// 剪定を適用する。不可なら False。
pub fn apply_prune(plant: &mut Plant, now: i64) -> bool {
    if !can_prune(plant, now) {
        return false;
    }
    settle_plant(plant, now);
    plant.form += PRUNE_FORM_POINTS;
    plant.last_prune_at = Some(now);
    true
}

/// 成熟時刻（確定値が無ければ成長の経過から逆算した推定値）。
fn implied_matured_at(plant: &Plant, now: i64) -> Option<i64> {
    if let Some(matured) = plant.matured_at {
        return Some(matured);
    }
    let cap = plant.species.mature_seconds();
    if effective_growth(plant, now) < cap {
        return None;
    }
    if plant.growth >= cap {
        return Some(plant.updated_at);
    }
    Some(plant.updated_at + (cap - plant.growth) as i64)
}

/// 実がなる時刻。確定値が無ければ成熟時刻（最初の実は成熟と同時）。
fn fruit_ready_at(plant: &Plant, now: i64) -> Option<i64> {
    plant
        .fruit_ready_at
        .or_else(|| implied_matured_at(plant, now))
}

/// 木に実がなっているか。
pub fn fruit_ready(plant: &Plant, now: i64) -> bool {
    if plant.species != Species::Tree {
        return false;
    }
    match fruit_ready_at(plant, now) {
        Some(ready_at) => now >= ready_at,
        None => false,
    }
}

/// 次の実まであと何秒か。未成熟・実がなっている場合は None。
pub fn fruit_in_seconds(plant: &Plant, now: i64) -> Option<i64> {
    if plant.species != Species::Tree || fruit_ready(plant, now) {
        return None;
    }
    fruit_ready_at(plant, now).map(|ready_at| (ready_at - now).max(0))
}

/// 実を取る。次の実は周期後。取れなければ False。
pub fn apply_pick_fruit(plant: &mut Plant, now: i64) -> bool {
    settle_plant(plant, now);
    if !fruit_ready(plant, now) {
        return false;
    }
    let cycle = Species::Tree.fruit_cycle_seconds().unwrap();
    plant.fruit_ready_at = Some(now + cycle);
    true
}

/// 表示用の植物スナップショット（Python 版 PlantStatus）。
#[derive(Debug, Clone, PartialEq)]
pub struct PlantStatus {
    pub species: Species,
    pub species_name: &'static str,
    pub stage: Stage,
    pub stage_label: &'static str,
    pub seconds_to_next_stage: Option<i64>,
    pub can_water: bool,
    pub water_cooldown_left: i64,
    pub fruit_ready: bool,
    pub fruit_in_seconds: Option<i64>,
    pub form_points: f64,
    pub form_band: Option<&'static str>,
    pub points_to_next_band: Option<f64>,
    pub can_prune: bool,
    pub prune_cooldown_left: i64,
    pub trait_: Option<&'static str>,
}

/// 植物レコードから表示用ステータスを組み立てる（純粋・無副作用）。
pub fn plant_status(plant: &Plant, now: i64) -> PlantStatus {
    let points = form_points(plant, now);
    let (band, to_next) = if plant.species == Species::Bonsai {
        let (label, rest) = form_band(points);
        (Some(label), rest)
    } else {
        (None, None)
    };
    PlantStatus {
        species: plant.species,
        species_name: plant.species.name(),
        stage: stage_of(plant, now),
        stage_label: stage_label(plant, now),
        seconds_to_next_stage: seconds_to_next_stage(plant, now),
        can_water: can_water(plant, now),
        water_cooldown_left: water_cooldown_left(plant, now),
        fruit_ready: fruit_ready(plant, now),
        fruit_in_seconds: fruit_in_seconds(plant, now),
        form_points: points,
        form_band: band,
        points_to_next_band: to_next,
        can_prune: can_prune(plant, now),
        prune_cooldown_left: prune_cooldown_left(plant, now),
        trait_: plant.trait_,
    }
}

/// 「あと約◯◯」表示用のざっくりした時間表記。
/// 分の丸めは Python の round（銀行丸め）に合わせる。
pub fn format_duration(seconds: f64) -> String {
    let seconds = seconds as i64;
    if seconds < 60 {
        return "まもなく".to_string();
    }
    if seconds < 3600 {
        let minutes = (seconds as f64 / 60.0).round_ties_even() as i64;
        return format!("約{}分", minutes.max(1));
    }
    if seconds < 86400 {
        let hours = seconds as f64 / 3600.0;
        if hours >= 2.0 {
            return format!("約{hours:.0}時間");
        }
        return format!("約{hours:.1}時間");
    }
    let days = seconds as f64 / 86400.0;
    if days >= 2.0 {
        format!("約{days:.0}日")
    } else {
        format!("約{days:.1}日")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    const T0: i64 = 1_700_000_000;

    fn plant(species: Species) -> Plant {
        let mut rng = StdRng::seed_from_u64(5);
        new_plant(species, T0, &mut rng)
    }

    #[test]
    fn species_table() {
        assert_eq!(Species::Grass.mature_seconds(), 43200.0);
        assert_eq!(Species::Tree.mature_seconds(), 345600.0);
        assert_eq!(Species::Bonsai.mature_seconds(), 604800.0);
        assert_eq!(Species::Tree.fruit_cycle_seconds(), Some(86400));
        assert_eq!(Species::from_id("bonsai"), Some(Species::Bonsai));
        assert_eq!(Species::from_id("nope"), None);
        // 盆栽だけ樹形が付く。
        assert!(plant(Species::Bonsai).trait_.is_some());
        assert!(plant(Species::Grass).trait_.is_none());
    }

    #[test]
    fn growth_and_stages() {
        let mut p = plant(Species::Grass);
        assert_eq!(stage_of(&p, T0), Stage::Seed);
        // 12% で芽、45% で成長中、100% で成熟（草は12時間）。
        assert_eq!(stage_of(&p, T0 + 5184), Stage::Sprout);
        assert_eq!(stage_of(&p, T0 + 19440), Stage::Growing);
        assert_eq!(stage_of(&p, T0 + 43200), Stage::Mature);
        assert_eq!(stage_label(&p, T0 + 43200), "成熟");
        // 次の段階まで: 植えた直後は芽まで 0.12*43200 = 5184 秒。
        assert_eq!(seconds_to_next_stage(&p, T0), Some(5184));
        assert_eq!(seconds_to_next_stage(&p, T0 + 43200), None);
        // settle で成熟時刻が逆算される（植えた時刻 + 43200）。
        assert!(settle_plant(&mut p, T0 + 50000));
        assert_eq!(p.matured_at, Some(T0 + 43200));
        assert_eq!(p.growth, 50000.0);
    }

    #[test]
    fn watering_boost_and_cooldown() {
        let mut p = plant(Species::Grass);
        assert!(can_water(&p, T0));
        assert!(apply_water(&mut p, T0));
        // ブースト2時間分が確定する。
        assert_eq!(p.growth, 7200.0);
        // クールダウン4時間は再水やり不可。
        assert!(!can_water(&p, T0 + 3600));
        assert_eq!(water_cooldown_left(&p, T0 + 3600), 3 * 3600);
        assert!(!apply_water(&mut p, T0 + 3600));
        assert!(can_water(&p, T0 + 4 * 3600));
        // 成熟した草には水やりできない。
        let mut mature = plant(Species::Grass);
        settle_plant(&mut mature, T0 + 43200);
        assert!(!can_water(&mature, T0 + 43200 + 4 * 3600));
    }

    #[test]
    fn tree_fruit_cycle() {
        let mut p = plant(Species::Tree);
        assert!(!fruit_ready(&p, T0));
        // 未成熟のうちは「次の実まで」は返らない（Python 版も None）。
        assert_eq!(fruit_in_seconds(&p, T0), None);
        // 成熟と同時に最初の実がなる。
        assert!(fruit_ready(&p, T0 + 345600));
        assert_eq!(fruit_in_seconds(&p, T0 + 345600), None);
        // 取ると次の実は24時間後。
        assert!(apply_pick_fruit(&mut p, T0 + 345600));
        assert!(!fruit_ready(&p, T0 + 345600));
        assert_eq!(fruit_in_seconds(&p, T0 + 345600), Some(86400));
        assert!(fruit_ready(&p, T0 + 345600 + 86400));
        // 草には実の概念がない。
        let g = plant(Species::Grass);
        assert!(!fruit_ready(&g, T0 + 999999));
        assert_eq!(fruit_in_seconds(&g, T0), None);
    }

    #[test]
    fn bonsai_form_and_prune() {
        let mut p = plant(Species::Bonsai);
        // 未成木は剪定不可。
        assert!(!can_prune(&p, T0));
        settle_plant(&mut p, T0 + 604800);
        assert_eq!(stage_label(&p, T0 + 604800), "成木");
        // 剪定で +10、クールダウン24時間。
        assert!(apply_prune(&mut p, T0 + 604800));
        assert_eq!(p.form, 10.0);
        assert!(!can_prune(&p, T0 + 604800 + 3600));
        assert_eq!(prune_cooldown_left(&p, T0 + 604800 + 3600), 23 * 3600);
        // 成木後の水やりでも +2。
        assert!(apply_water(&mut p, T0 + 604800));
        assert_eq!(p.form, 12.0);
        // 経過分: 成木後の経過成長（水やりブースト分も含む）から
        // 1日あたり+1。Python 実測: 12 + (172800+7200)/86400 = 14.0833…。
        let points = form_points(&p, T0 + 604800 + 2 * 86400);
        assert!((points - 14.083333333333334).abs() < 1e-9);
    }

    #[test]
    fn form_band_matches_python() {
        // Python 実測の帯と残りポイント。
        assert_eq!(form_band(0.0), ("若木", Some(10.0)));
        assert_eq!(form_band(10.0), ("佳作", Some(20.0)));
        assert_eq!(form_band(45.0), ("名品", Some(15.0)));
        assert_eq!(form_band(60.0), ("逸品", Some(40.0)));
        assert_eq!(form_band(100.0), ("国宝級", None));
        assert_eq!(form_band(150.0), ("国宝級", None));
    }

    #[test]
    fn format_duration_matches_python() {
        // Python 実測（round は銀行丸め: 2.5分→2分）。
        assert_eq!(format_duration(30.0), "まもなく");
        assert_eq!(format_duration(90.0), "約2分");
        assert_eq!(format_duration(150.0), "約2分");
        assert_eq!(format_duration(3599.0), "約60分");
        assert_eq!(format_duration(3600.0), "約1.0時間");
        assert_eq!(format_duration(5400.0), "約1.5時間");
        assert_eq!(format_duration(7200.0), "約2時間");
        assert_eq!(format_duration(86400.0), "約1.0日");
        assert_eq!(format_duration(129600.0), "約1.5日");
        assert_eq!(format_duration(172800.0), "約2日");
    }

    #[test]
    fn status_snapshot() {
        let p = plant(Species::Tree);
        let status = plant_status(&p, T0 + 100000);
        assert_eq!(status.species_name, "木");
        assert_eq!(status.stage, Stage::Sprout); // 100000/345600 = 28.9%
        assert!(status.can_water);
        assert_eq!(status.form_band, None); // 盆栽以外は帯なし
        assert_eq!(status.trait_, None);
    }
}
