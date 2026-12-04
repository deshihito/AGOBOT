//! 原本 web/lib/worldbox/racing.ts の純粋ロジック移植。
//!
//! レースは発走時刻 postMs から決定的に生成する。乱数は原本 rng.ts の
//! makeRng（mulberry32）＋ FNV-1a 文字列シード。
//! 既知の差分: 原本の月判定はサーバーローカル時刻（getMonth）。ここでは
//! UTC の月で判定する（日付境界付近のレースで天候・季節補正がずれる）。

use std::collections::{HashMap, HashSet};

use super::super::g1::rng::{make_rng, Rng};
use super::horses_data::{horse_by_id, Horse, HORSES};

pub const RACE_INTERVAL_MS: i64 = 30 * 60 * 1000;
pub const RACE_DURATION_MS: i64 = 90 * 1000;
pub const BET_CLOSE_BEFORE_MS: i64 = 5 * 60 * 1000;
pub const ODDS_K: f64 = 0.85;
pub const ODDS_MIN: f64 = 1.1;
pub const ODDS_MAX: f64 = 999.9;
pub const ODDS_SIMULATIONS: usize = 2000;
pub const NORMAL_CLASS_CENTER: i64 = 68;
pub const NORMAL_CLASS_BAND: i64 = 8;
pub const BET_PRESETS: &[i64] = &[100, 500, 1000, 5000];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaceTrack {
    pub id: &'static str,
    pub name: &'static str,
    pub direction: &'static str,
    pub small: bool,
}

pub const RACE_TRACKS: &[RaceTrack] = &[
    RaceTrack {
        id: "hiroba",
        name: "広場",
        direction: "左",
        small: false,
    },
    RaceTrack {
        id: "ago",
        name: "あご",
        direction: "右",
        small: true,
    },
    RaceTrack {
        id: "same",
        name: "サメ",
        direction: "右",
        small: true,
    },
    RaceTrack {
        id: "moja",
        name: "もじゃ",
        direction: "右",
        small: false,
    },
    RaceTrack {
        id: "ryungu",
        name: "リュング",
        direction: "右",
        small: true,
    },
];

pub const DISTANCE_BANDS: &[&str] = &["スプリント", "マイル", "中距離", "中長距離", "ステイヤー"];

pub fn band_center_m(band: &str) -> i64 {
    match band {
        "スプリント" => 1200,
        "マイル" => 1600,
        "中距離" => 2000,
        "中長距離" => 2400,
        _ => 3000,
    }
}

fn band_index(band: &str) -> i64 {
    DISTANCE_BANDS.iter().position(|b| *b == band).unwrap_or(0) as i64
}

/// 原本 hashSeed（FNV-1a 32bit、UTF-16 コード単位）。
pub fn hash_seed(text: &str) -> i64 {
    let mut h: u32 = 0x811c9dc5;
    for unit in text.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h as i64
}

/// ms → UTC の月（1〜12）。原本はローカル時刻の getMonth（既知の差分）。
pub fn month_of_ms(ms: i64) -> i64 {
    let days = ms.div_euclid(86_400_000);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let _ = y;
    m
}

pub struct RaceSchedule {
    pub running_post_ms: Option<i64>,
    pub last_post_ms: i64,
    pub next_post_ms: i64,
}

pub fn schedule_at(now_ms: i64) -> RaceSchedule {
    let slot_start = (now_ms as f64 / RACE_INTERVAL_MS as f64).floor() as i64 * RACE_INTERVAL_MS;
    let running_post_ms = if now_ms - slot_start < RACE_DURATION_MS {
        Some(slot_start)
    } else {
        None
    };
    let mut next_post_ms = slot_start;
    while now_ms >= next_post_ms - BET_CLOSE_BEFORE_MS {
        next_post_ms += RACE_INTERVAL_MS;
    }
    RaceSchedule {
        running_post_ms,
        last_post_ms: slot_start,
        next_post_ms,
    }
}

pub fn is_betting_open(post_ms: i64, now_ms: i64) -> bool {
    now_ms < post_ms - BET_CLOSE_BEFORE_MS && now_ms >= post_ms - RACE_INTERVAL_MS
}

#[derive(Clone, Debug)]
pub struct RaceEntry {
    pub horse: &'static Horse,
    pub gate: i64,
    pub rested: bool,
}

#[derive(Clone, Debug)]
pub struct RaceCore {
    pub post_ms: i64,
    pub track: RaceTrack,
    pub surface: &'static str,
    pub distance_m: i64,
    pub band: &'static str,
    pub going: &'static str,
    pub pace: &'static str,
    pub entries: Vec<RaceEntry>,
    pub placings: Vec<i64>,
    pub scores: HashMap<i64, i64>,
    pub margins: HashMap<i64, String>,
}

pub fn going_for_roll(roll: i64, month: i64) -> &'static str {
    let mut adj = roll;
    if [6, 10, 11].contains(&month) {
        adj += 2;
    }
    if [1, 2].contains(&month) {
        adj -= 2;
    }
    if adj <= 14 {
        "良"
    } else if adj <= 17 {
        "稍重"
    } else if adj <= 19 {
        "重"
    } else {
        "不良"
    }
}

pub fn distance_correction(horse: &Horse, distance_m: i64) -> i64 {
    let diff = (band_center_m(horse.distance) - distance_m).abs();
    if diff <= 100 {
        2
    } else if diff <= 300 {
        0
    } else if diff <= 500 {
        -2
    } else {
        -6
    }
}

pub fn surface_correction(horse: &Horse, surface: &str) -> i64 {
    if horse.surface == "兼用" || horse.surface == surface {
        0
    } else {
        -6
    }
}

pub fn going_correction(horse: &Horse, going: &str) -> i64 {
    let muddy = horse.trait_ == "道悪巧者";
    match going {
        "良" => 0,
        "稍重" => {
            if muddy {
                2
            } else {
                0
            }
        }
        "重" => {
            if muddy {
                5
            } else {
                -1
            }
        }
        _ => {
            if muddy {
                6
            } else {
                -2
            }
        }
    }
}

pub fn trait_correction(horse: &Horse, track: &RaceTrack, rested: bool, month: i64) -> i64 {
    let mut c = 0;
    if horse.trait_ == "左回り巧者" && track.direction == "左" {
        c += 4;
    }
    if horse.trait_ == "右回り・小回り巧者" && (track.direction == "右" || track.small) {
        c += 4;
    }
    if horse.trait_ == "鉄砲巧者" && rested {
        c += 4;
    }
    if horse.trait_ == "夏馬・冬馬" {
        let summer = (6..=8).contains(&month);
        let winter = month == 12 || month <= 2;
        if (horse.id % 2 == 0 && summer) || (horse.id % 2 == 1 && winter) {
            c += 4;
        }
    }
    c
}

pub fn pace_for_roll(roll: i64) -> &'static str {
    if roll <= 2 {
        "スロー"
    } else if roll <= 4 {
        "平均"
    } else {
        "ハイ"
    }
}

pub fn pace_correction(style: &str, pace: &str) -> i64 {
    if pace == "平均" {
        return 0;
    }
    match (pace, style) {
        ("スロー", "大逃げ") => 3,
        ("スロー", "逃げ") => 3,
        ("スロー", "先行") => 2,
        ("スロー", "差し") => -1,
        ("スロー", "追込") => -3,
        ("スロー", "マクリ") => 1,
        ("ハイ", "大逃げ") => -3,
        ("ハイ", "逃げ") => -3,
        ("ハイ", "先行") => -1,
        ("ハイ", "差し") => 2,
        ("ハイ", "追込") => 3,
        ("ハイ", "マクリ") => 1,
        _ => 0,
    }
}

pub fn field_correction(horse: &Horse, field_size: usize, has_veteran: bool) -> i64 {
    let mut c = 0;
    if field_size <= 8 && ["逃げ", "大逃げ", "先行"].contains(&horse.style) {
        c += 1;
    }
    if field_size >= 14 && ["差し", "追込"].contains(&horse.style) {
        c += 1;
    }
    if horse.age == 2 && has_veteran {
        c += 2;
    }
    c
}

pub fn margin_label(score_diff: i64, rng: &mut Rng) -> String {
    if score_diff <= 0 {
        let r = (rng.next_f64() * 200.0).floor() as i64 + 1;
        if r == 1 {
            return "同着".to_string();
        }
        if r <= 86 {
            return "ハナ".to_string();
        }
        if r <= 178 {
            return "アタマ".to_string();
        }
        return "クビ".to_string();
    }
    if score_diff <= 2 {
        return if rng.next_f64() < 0.5 {
            "アタマ"
        } else {
            "1/2馬身"
        }
        .to_string();
    }
    if score_diff <= 5 {
        return "1-2 1/2馬身".to_string();
    }
    if score_diff <= 8 {
        return "3-4馬身".to_string();
    }
    "大差".to_string()
}

pub struct RaceShape {
    pub track: RaceTrack,
    pub surface: &'static str,
    pub distance_m: i64,
    pub band: &'static str,
    pub field_size: usize,
}

pub fn race_shape(post_ms: i64) -> RaceShape {
    let mut rng = make_rng(hash_seed(&format!("shape:{post_ms}")));
    let track = RACE_TRACKS[(rng.next_f64() * RACE_TRACKS.len() as f64).floor() as usize];
    let surface = if rng.next_f64() < 0.65 {
        "芝"
    } else {
        "ダート"
    };
    let band_roll = rng.next_f64();
    let band = if band_roll < 0.2 {
        "スプリント"
    } else if band_roll < 0.5 {
        "マイル"
    } else if band_roll < 0.8 {
        "中距離"
    } else if band_roll < 0.92 {
        "中長距離"
    } else {
        "ステイヤー"
    };
    let distance_m = band_center_m(band) + ((rng.next_f64() * 5.0 - 2.0).floor() as i64) * 100;
    let sizes = [8usize, 10, 12];
    let field_size = sizes[(rng.next_f64() * sizes.len() as f64).floor() as usize];
    RaceShape {
        track,
        surface,
        distance_m,
        band,
        field_size,
    }
}

pub fn select_entries(
    post_ms: i64,
    surface: &str,
    band: &str,
    field_size: usize,
    prev_horse_ids: &HashSet<i64>,
) -> Vec<RaceEntry> {
    let mut rng = make_rng(hash_seed(&format!("select:{post_ms}")));
    let mut tie: HashMap<i64, f64> = HashMap::new();
    for h in HORSES {
        tie.insert(h.id, rng.next_f64());
    }
    let widen_steps: [(i64, i64); 4] = [
        (1, NORMAL_CLASS_BAND),
        (2, NORMAL_CLASS_BAND),
        (2, NORMAL_CLASS_BAND + 4),
        (4, 99),
    ];
    let mut candidates: Vec<&Horse> = Vec::new();
    for (band_tol, class_tol) in widen_steps {
        candidates = HORSES
            .iter()
            .filter(|h| {
                if h.surface != "兼用" && h.surface != surface {
                    return false;
                }
                if (band_index(h.distance) - band_index(band)).abs() > band_tol {
                    return false;
                }
                if (h.ability - NORMAL_CLASS_CENTER).abs() > class_tol {
                    return false;
                }
                true
            })
            .collect();
        if candidates.len() >= field_size {
            break;
        }
    }
    candidates.sort_by(|a, b| {
        let pa = prev_horse_ids.contains(&a.id) as i64;
        let pb = prev_horse_ids.contains(&b.id) as i64;
        pa.cmp(&pb).then_with(|| {
            tie.get(&a.id)
                .copied()
                .unwrap_or(0.0)
                .partial_cmp(&tie.get(&b.id).copied().unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    let mut picked: Vec<&Horse> = candidates.into_iter().take(field_size).collect();
    let mut gate_rng = make_rng(hash_seed(&format!("gate:{post_ms}")));
    let mut gate_tie: HashMap<i64, f64> = HashMap::new();
    for h in &picked {
        gate_tie.insert(h.id, gate_rng.next_f64());
    }
    picked.sort_by(|a, b| {
        gate_tie
            .get(&a.id)
            .copied()
            .unwrap_or(0.0)
            .partial_cmp(&gate_tie.get(&b.id).copied().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    picked
        .into_iter()
        .enumerate()
        .map(|(i, horse)| RaceEntry {
            horse,
            gate: i as i64 + 1,
            rested: !prev_horse_ids.contains(&horse.id),
        })
        .collect()
}

pub fn prev_race_horse_ids(post_ms: i64) -> HashSet<i64> {
    let prev = race_shape(post_ms - RACE_INTERVAL_MS);
    let entries = select_entries(
        post_ms - RACE_INTERVAL_MS,
        prev.surface,
        prev.band,
        prev.field_size,
        &HashSet::new(),
    );
    entries.iter().map(|e| e.horse.id).collect()
}

pub fn roll_score(ability: i64, correction: i64, rng: &mut Rng) -> i64 {
    let d1 = (rng.next_f64() * 10.0).floor() as i64 + 1;
    let d2 = (rng.next_f64() * 10.0).floor() as i64 + 1;
    let condition = (rng.next_f64() * 13.0).floor() as i64 - 6;
    ability + d1 + d2 + correction + condition
}

fn entry_correction(
    core_shape: &RaceShapeLike,
    e: &RaceEntry,
    month: i64,
    going: &str,
    pace: &str,
    field_len: usize,
    has_veteran: bool,
) -> i64 {
    distance_correction(e.horse, core_shape.distance_m)
        + surface_correction(e.horse, core_shape.surface)
        + going_correction(e.horse, going)
        + trait_correction(e.horse, &core_shape.track, e.rested, month)
        + pace_correction(e.horse.style, pace)
        + field_correction(e.horse, field_len, has_veteran)
}

struct RaceShapeLike {
    track: RaceTrack,
    surface: &'static str,
    distance_m: i64,
}

pub fn generate_race_core(post_ms: i64) -> RaceCore {
    let shape = race_shape(post_ms);
    let prev_ids = prev_race_horse_ids(post_ms);
    let entries = select_entries(
        post_ms,
        shape.surface,
        shape.band,
        shape.field_size,
        &prev_ids,
    );
    let month = month_of_ms(post_ms);
    let mut weather_rng = make_rng(hash_seed(&format!("weather:{post_ms}")));
    let going = going_for_roll((weather_rng.next_f64() * 20.0).floor() as i64 + 1, month);
    let pace = pace_for_roll((weather_rng.next_f64() * 6.0).floor() as i64 + 1);
    let has_veteran = entries.iter().any(|e| e.horse.age >= 4);
    let shape_like = RaceShapeLike {
        track: shape.track,
        surface: shape.surface,
        distance_m: shape.distance_m,
    };
    let mut rng = make_rng(hash_seed(&format!("race:{post_ms}")));
    let mut scores: HashMap<i64, i64> = HashMap::new();
    for e in &entries {
        let correction = entry_correction(
            &shape_like,
            e,
            month,
            going,
            pace,
            entries.len(),
            has_veteran,
        );
        let score = roll_score(e.horse.ability, correction, &mut rng);
        scores.insert(e.horse.id, score);
    }
    let mut tie_rolls: HashMap<i64, i64> = HashMap::new();
    for e in &entries {
        tie_rolls.insert(e.horse.id, (rng.next_f64() * 100.0).floor() as i64 + 1);
    }
    let mut order: Vec<&RaceEntry> = entries.iter().collect();
    order.sort_by(|a, b| {
        let diff = scores[&b.horse.id] - scores[&a.horse.id];
        if diff != 0 {
            return diff.cmp(&0);
        }
        let tb = tie_rolls.get(&b.horse.id).copied().unwrap_or(0);
        let ta = tie_rolls.get(&a.horse.id).copied().unwrap_or(0);
        tb.cmp(&ta)
    });
    let placings: Vec<i64> = order.iter().map(|e| e.horse.id).collect();
    let mut margin_rng = make_rng(hash_seed(&format!("margin:{post_ms}")));
    let mut margins: HashMap<i64, String> = HashMap::new();
    for i in 1..order.len() {
        let diff = scores[&order[i - 1].horse.id] - scores[&order[i].horse.id];
        let label = margin_label(diff.max(0), &mut margin_rng);
        margins.insert(order[i].horse.id, label);
    }
    RaceCore {
        post_ms,
        track: shape.track,
        surface: shape.surface,
        distance_m: shape.distance_m,
        band: shape.band,
        going,
        pace,
        entries,
        placings,
        scores,
        margins,
    }
}

pub fn place_cut(field_size: usize) -> usize {
    if field_size >= 8 {
        3
    } else {
        2
    }
}

fn odds_from_prob(p: f64) -> f64 {
    if p <= 0.0 {
        return ODDS_MAX;
    }
    let raw = ((ODDS_K / p) * 10.0).floor() / 10.0;
    raw.clamp(ODDS_MIN, ODDS_MAX)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorseOdds {
    pub win: f64,
    pub place: f64,
}

/// 原本 estimateOdds（モンテカルロ2000回）。
pub fn estimate_odds(core: &RaceCore) -> HashMap<i64, HorseOdds> {
    let month = month_of_ms(core.post_ms);
    let has_veteran = core.entries.iter().any(|e| e.horse.age >= 4);
    let shape_like = RaceShapeLike {
        track: core.track,
        surface: core.surface,
        distance_m: core.distance_m,
    };
    let mut corrections: HashMap<i64, i64> = HashMap::new();
    for e in &core.entries {
        corrections.insert(
            e.horse.id,
            entry_correction(
                &shape_like,
                e,
                month,
                core.going,
                core.pace,
                core.entries.len(),
                has_veteran,
            ),
        );
    }
    let mut wins: HashMap<i64, i64> = HashMap::new();
    let mut places: HashMap<i64, i64> = HashMap::new();
    let cut = place_cut(core.entries.len());
    let mut rng = make_rng(hash_seed(&format!("odds:{}", core.post_ms)));
    for _ in 0..ODDS_SIMULATIONS {
        let mut scored: Vec<(i64, i64)> = core
            .entries
            .iter()
            .map(|e| {
                (
                    e.horse.id,
                    roll_score(
                        e.horse.ability,
                        corrections.get(&e.horse.id).copied().unwrap_or(0),
                        &mut rng,
                    ),
                )
            })
            .collect();
        scored.sort_by_key(|e| std::cmp::Reverse(e.1));
        if let Some(first) = scored.first() {
            *wins.entry(first.0).or_insert(0) += 1;
        }
        for (id, _) in scored.iter().take(cut.min(scored.len())) {
            *places.entry(*id).or_insert(0) += 1;
        }
    }
    let mut out = HashMap::new();
    for e in &core.entries {
        out.insert(
            e.horse.id,
            HorseOdds {
                win: odds_from_prob(
                    wins.get(&e.horse.id).copied().unwrap_or(0) as f64 / ODDS_SIMULATIONS as f64,
                ),
                place: odds_from_prob(
                    places.get(&e.horse.id).copied().unwrap_or(0) as f64 / ODDS_SIMULATIONS as f64,
                ),
            },
        );
    }
    out
}

pub struct FormEntry {
    pub post_ms: i64,
    pub placing: i64,
    pub field_size: i64,
}

/// 原本 recentForm（最大24レース遡る）。
pub fn recent_form(horse_id: i64, before_post_ms: i64, count: usize) -> Vec<FormEntry> {
    let mut out = Vec::new();
    let mut cursor = before_post_ms - RACE_INTERVAL_MS;
    let mut i = 0;
    while i < 24 && out.len() < count {
        let core = generate_race_core(cursor);
        if let Some(idx) = core.placings.iter().position(|id| *id == horse_id) {
            out.push(FormEntry {
                post_ms: cursor,
                placing: idx as i64 + 1,
                field_size: core.entries.len() as i64,
            });
        }
        cursor -= RACE_INTERVAL_MS;
        i += 1;
    }
    out
}

pub fn validate_bet_amount(value: &serde_json::Value) -> Option<i64> {
    let n = value.as_f64()?;
    if !n.is_finite() || n.fract() != 0.0 {
        return None;
    }
    let n = n as i64;
    if BET_PRESETS.contains(&n) {
        Some(n)
    } else {
        None
    }
}

/// 原本 payoutFor。
pub fn payout_for(
    bet_type: &str,
    horse_id: i64,
    amount: i64,
    odds: HorseOdds,
    core: &RaceCore,
) -> i64 {
    let Some(rank_idx) = core.placings.iter().position(|id| *id == horse_id) else {
        return 0;
    };
    if bet_type == "win" {
        return if rank_idx == 0 {
            (amount as f64 * odds.win).floor() as i64
        } else {
            0
        };
    }
    if rank_idx < place_cut(core.entries.len()) {
        (amount as f64 * odds.place).floor() as i64
    } else {
        0
    }
}

pub fn horse_name(id: i64) -> Option<&'static str> {
    horse_by_id(id).map(|h| h.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_seed_fnv1a() {
        // FNV-1a("a") = 0xe40c292c
        assert_eq!(hash_seed("a"), 0xe40c292c);
        assert_eq!(hash_seed(""), 0x811c9dc5);
    }

    #[test]
    fn month_conversion() {
        assert_eq!(month_of_ms(0), 1); // 1970-01-01 UTC
        assert_eq!(month_of_ms(1_767_225_600_000), 1); // 2026-01-01 UTC
        assert_eq!(month_of_ms(1_783_468_800_000), 7); // 2026-07-01 UTC
    }

    #[test]
    fn schedule_slots() {
        let s = schedule_at(0);
        assert_eq!(s.last_post_ms, 0);
        assert_eq!(s.running_post_ms, Some(0));
        // 締切（発走5分前）を過ぎたスロットは次が対象
        assert_eq!(s.next_post_ms, RACE_INTERVAL_MS);
        assert!(is_betting_open(RACE_INTERVAL_MS, 0));
        assert!(!is_betting_open(0, 0));
    }

    #[test]
    fn race_core_deterministic() {
        let post = 1_800_000_000_000i64;
        let a = generate_race_core(post);
        let b = generate_race_core(post);
        assert_eq!(a.placings, b.placings);
        assert_eq!(a.entries.len(), b.entries.len());
        assert!((8..=12).contains(&a.entries.len()));
        // 着順は出走馬の順列
        let mut ids: Vec<i64> = a.entries.iter().map(|e| e.horse.id).collect();
        let mut placed = a.placings.clone();
        ids.sort();
        placed.sort();
        assert_eq!(ids, placed);
        // ゲートは 1..=頭数
        let mut gates: Vec<i64> = a.entries.iter().map(|e| e.gate).collect();
        gates.sort();
        assert_eq!(gates, (1..=a.entries.len() as i64).collect::<Vec<_>>());
    }

    #[test]
    fn odds_in_range() {
        let core = generate_race_core(1_800_000_000_000);
        let odds = estimate_odds(&core);
        assert_eq!(odds.len(), core.entries.len());
        for o in odds.values() {
            assert!((ODDS_MIN..=ODDS_MAX).contains(&o.win));
            assert!((ODDS_MIN..=ODDS_MAX).contains(&o.place));
        }
    }

    #[test]
    fn payout_win_and_place() {
        let core = generate_race_core(1_800_000_000_000);
        let winner = core.placings[0];
        let odds = HorseOdds {
            win: 2.5,
            place: 1.4,
        };
        assert_eq!(payout_for("win", winner, 100, odds, &core), 250);
        assert_eq!(payout_for("place", winner, 100, odds, &core), 140);
        let last = *core.placings.last().unwrap();
        assert_eq!(payout_for("win", last, 100, odds, &core), 0);
        assert_eq!(validate_bet_amount(&serde_json::json!(500)), Some(500));
        assert_eq!(validate_bet_amount(&serde_json::json!(300)), None);
    }
}
