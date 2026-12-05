//! ロビー発見システム（純粋ロジック＋データ）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/lobby-discovery.ts と
//! lobby.ts の LOBBY_DISTRICTS / LOBBY_SECRET_ROOMS。
//! 状態は localStorage（キー taka-worldbox-lobby-discovery-v1）に保存する
//! 完全ローカルな進捗で、サーバー API は無い。

use serde_json::{json, Value};

pub const DISCOVERY_STORAGE_KEY: &str = "taka-worldbox-lobby-discovery-v1";

#[derive(Debug, Clone, PartialEq)]
pub struct FortuneRecord {
    pub rank: String,
    pub message: String,
    pub lucky_item: String,
    pub lucky_dir: String,
    pub secret_whisper: String,
    pub tied: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DiscoveryState {
    pub districts: Vec<String>,
    pub secret_rooms: Vec<String>,
    pub vault_clears: i64,
    pub best_shooting_score: i64,
    pub fortune_count: i64,
    pub last_fortune: Option<FortuneRecord>,
    pub quiz_cleared_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SecretRoomDef {
    pub id: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub riddle: &'static str,
    pub bounds: (i64, i64, i64, i64),
    pub cx: i64,
    pub cy: i64,
}

pub const LOBBY_SECRET_ROOMS: &[SecretRoomDef] = &[
    SecretRoomDef {
        id: "vault_smithy",
        name: "東回廊の秘宝金庫室",
        hint: "東回廊リゾートの大きな石壁中庭、展示ケース裏や東ソファ向かいの壁に隙間がある",
        riddle: "「白亜のリゾート中庭に隠された二重壁の奥、金庫の歯車が静かに回る小部屋」",
        bounds: (138, 19, 143, 33),
        cx: 140,
        cy: 26,
    },
    SecretRoomDef {
        id: "planetarium",
        name: "星読みの隠れプラネタリウム",
        hint: "グランドバザールの南壁、または鍛冶場西回廊の壁をすり抜けられる",
        riddle: "「道具屋台の裏手、暗い石壁の向こうに星々の記録が眠る」",
        bounds: (3, 33, 19, 44),
        cx: 11,
        cy: 39,
    },
    SecretRoomDef {
        id: "fairy_shrine",
        name: "妖精の森の隠れ祠",
        hint: "東のワンダーランド遊園地・生垣迷路の北東、行き止まりの壁を抜けた先",
        riddle: "「遊園地の迷路の果て、古き鳥居と小さな音楽が精霊を呼ぶ」",
        bounds: (206, 8, 220, 19),
        cx: 213,
        cy: 13,
    },
    SecretRoomDef {
        id: "curator_archive",
        name: "館長と王家の秘密書庫",
        hint: "アクアリウム迷宮館北側の偽の壁、または遊園地南東の通気口から侵入可能",
        riddle: "「大水槽の北裏、閉ざされた書庫に古の遺物と暗号金庫が隠されている」",
        bounds: (205, 49, 220, 62),
        cx: 212,
        cy: 55,
    },
    SecretRoomDef {
        id: "backstage_vault",
        name: "怪盗と支配人の隠し金庫室",
        hint: "地下商店街モールの南壁にある3つの偽装壁・タペストリーの先の裏通路の奥",
        riddle: "「賑やかな地下モールの一枚裏、バックヤード迷路の奥に怪盗の秘密基地がある」",
        bounds: (41, 120, 68, 132),
        cx: 54,
        cy: 126,
    },
    SecretRoomDef {
        id: "vip_club",
        name: "地下VIP秘密クラブ（星屑の隠れラウンジ）",
        hint: "スターライト展望モール南東隅の隠しタペストリー裏にある秘密階段からワープ",
        riddle: "「地上と切り離された漆黒の密室。真紅の幕をくぐった階段の先だけが辿り着く」",
        bounds: (196, 108, 221, 133),
        cx: 209,
        cy: 121,
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistrictDef {
    pub id: &'static str,
    pub name: &'static str,
    pub area_hint: &'static str,
    pub cx: i64,
    pub cy: i64,
}

pub const LOBBY_DISTRICTS: &[DistrictDef] = &[
    DistrictDef {
        id: "plaza",
        name: "中央噴水広場",
        area_hint: "中央 (28,24)",
        cx: 28,
        cy: 24,
    },
    DistrictDef {
        id: "colosseum",
        name: "コロッセオ闘技場",
        area_hint: "北 (28,8)",
        cx: 28,
        cy: 8,
    },
    DistrictDef {
        id: "gourmet",
        name: "北西・グルメ夜市通り",
        area_hint: "北西 (11,12)",
        cx: 11,
        cy: 12,
    },
    DistrictDef {
        id: "bazaar",
        name: "グランドバザール",
        area_hint: "西 (11,24)",
        cx: 11,
        cy: 24,
    },
    DistrictDef {
        id: "finance",
        name: "金融・取引街",
        area_hint: "北東 (48,10)",
        cx: 48,
        cy: 10,
    },
    DistrictDef {
        id: "casino",
        name: "モンテカルロ・カジノ",
        area_hint: "中央東 (45,24)",
        cx: 45,
        cy: 24,
    },
    DistrictDef {
        id: "smithy",
        name: "スチーム鍛冶街",
        area_hint: "中央南 (28,39)",
        cx: 28,
        cy: 39,
    },
    DistrictDef {
        id: "race",
        name: "グランド競馬場",
        area_hint: "北中東 (93,26)",
        cx: 93,
        cy: 26,
    },
    DistrictDef {
        id: "emerald",
        name: "エメラルド迷宮庭園",
        area_hint: "南中 (45,58)",
        cx: 45,
        cy: 58,
    },
    DistrictDef {
        id: "harbor",
        name: "ハーバー祭り小路",
        area_hint: "南西 (32,78)",
        cx: 32,
        cy: 78,
    },
    DistrictDef {
        id: "resort",
        name: "東回廊リゾート",
        area_hint: "東 (140,24)",
        cx: 140,
        cy: 24,
    },
    DistrictDef {
        id: "royal",
        name: "ロイヤル迷宮庭園",
        area_hint: "南中 (80,68)",
        cx: 80,
        cy: 68,
    },
    DistrictDef {
        id: "guild_town",
        name: "南東・商業ギルド街",
        area_hint: "南東 (108,68)",
        cx: 108,
        cy: 68,
    },
    DistrictDef {
        id: "sunset",
        name: "サンセット城・屋外劇場",
        area_hint: "南東 (138,70)",
        cx: 138,
        cy: 70,
    },
    DistrictDef {
        id: "guild_2f",
        name: "ギルドモール（疑似2F）",
        area_hint: "西階段上 (11,56)",
        cx: 11,
        cy: 56,
    },
    DistrictDef {
        id: "wonderland",
        name: "ワンダーランド遊園地＆縁日通り",
        area_hint: "極東・北 (176,26)",
        cx: 176,
        cy: 26,
    },
    DistrictDef {
        id: "atrium",
        name: "デパート中央アトリウム・総合案内",
        area_hint: "極東・中 (174,66)",
        cx: 174,
        cy: 66,
    },
    DistrictDef {
        id: "aquarium",
        name: "アクアリウム＆クリスタル迷宮館",
        area_hint: "極東・東 (206,84)",
        cx: 206,
        cy: 84,
    },
    DistrictDef {
        id: "basement_mall",
        name: "地下商店街・デパート大迷宮モール",
        area_hint: "最南西 (52,104)",
        cx: 52,
        cy: 104,
    },
    DistrictDef {
        id: "starlight",
        name: "スターライト展望モール＆シアターテラス",
        area_hint: "最南東 (146,114)",
        cx: 146,
        cy: 114,
    },
];

/// そのタイルを含む秘密部屋。
pub fn secret_room_at(x: i64, y: i64) -> Option<&'static SecretRoomDef> {
    LOBBY_SECRET_ROOMS.iter().find(|r| {
        let (x0, y0, x1, y1) = r.bounds;
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    })
}

/// 地区名（lobbyDistrictAt の返り値）から地区定義を引く。
/// 「競馬場インフィールド庭園」は race 地区に一致させる特例つき。
pub fn district_by_name(name: &str) -> Option<&'static DistrictDef> {
    if name == "競馬場インフィールド庭園" {
        return LOBBY_DISTRICTS.iter().find(|d| d.id == "race");
    }
    LOBBY_DISTRICTS.iter().find(|d| d.name == name)
}

fn sanitize_string_array(raw: Option<&Value>, allowed: Option<&[&str]>) -> Vec<String> {
    let Some(arr) = raw.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for item in arr {
        let Some(s) = item.as_str() else { continue };
        if s.is_empty() || s.chars().count() > 64 {
            continue;
        }
        if let Some(allowed) = allowed {
            if !allowed.contains(&s) {
                continue;
            }
        }
        if out.iter().any(|o| o == s) {
            continue;
        }
        out.push(s.to_string());
    }
    out
}

fn trunc(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn nonneg_floor(v: Option<&Value>) -> i64 {
    v.and_then(|x| x.as_f64())
        .filter(|n| n.is_finite())
        .map(|n| n.floor().max(0.0) as i64)
        .unwrap_or(0)
}

/// localStorage の文字列 → 状態（検証付き、原本 parseDiscoveryState）。
pub fn parse_discovery_state(raw: Option<&str>) -> DiscoveryState {
    let Some(raw) = raw else {
        return DiscoveryState::default();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return DiscoveryState::default();
    };
    if !parsed.is_object() {
        return DiscoveryState::default();
    }
    let district_ids: Vec<&str> = LOBBY_DISTRICTS.iter().map(|d| d.id).collect();
    let secret_ids: Vec<&str> = LOBBY_SECRET_ROOMS.iter().map(|r| r.id).collect();
    let last_fortune = parsed.get("lastFortune").and_then(|f| {
        let get = |k: &str| f.get(k).and_then(|v| v.as_str());
        Some(FortuneRecord {
            rank: trunc(get("rank")?, 16),
            message: trunc(get("message")?, 160),
            lucky_item: trunc(get("luckyItem")?, 48),
            lucky_dir: trunc(get("luckyDir")?, 24),
            secret_whisper: trunc(get("secretWhisper")?, 160),
            tied: f.get("tied").and_then(|v| v.as_bool()) == Some(true),
        })
    });
    DiscoveryState {
        districts: sanitize_string_array(parsed.get("districts"), Some(&district_ids)),
        secret_rooms: sanitize_string_array(parsed.get("secretRooms"), Some(&secret_ids)),
        vault_clears: nonneg_floor(parsed.get("vaultClears")),
        best_shooting_score: nonneg_floor(parsed.get("bestShootingScore")),
        fortune_count: nonneg_floor(parsed.get("fortuneCount")),
        last_fortune,
        quiz_cleared_ids: sanitize_string_array(parsed.get("quizClearedIds"), None),
    }
}

/// 状態 → localStorage の文字列。
pub fn serialize_discovery_state(state: &DiscoveryState) -> String {
    let fortune = match &state.last_fortune {
        Some(f) => json!({
            "rank": f.rank, "message": f.message, "luckyItem": f.lucky_item,
            "luckyDir": f.lucky_dir, "secretWhisper": f.secret_whisper, "tied": f.tied,
        }),
        None => Value::Null,
    };
    json!({
        "districts": state.districts,
        "secretRooms": state.secret_rooms,
        "vaultClears": state.vault_clears,
        "bestShootingScore": state.best_shooting_score,
        "fortuneCount": state.fortune_count,
        "lastFortune": fortune,
        "quizClearedIds": state.quiz_cleared_ids,
    })
    .to_string()
}

/// 地区の発見を記録する。新規なら true。
pub fn record_district_discovery(state: &mut DiscoveryState, district_id: &str) -> bool {
    if !LOBBY_DISTRICTS.iter().any(|d| d.id == district_id)
        || state.districts.iter().any(|d| d == district_id)
    {
        return false;
    }
    state.districts.push(district_id.to_string());
    true
}

/// 秘密部屋の発見を記録する。新規なら true。
pub fn record_secret_room_discovery(state: &mut DiscoveryState, room_id: &str) -> bool {
    if !LOBBY_SECRET_ROOMS.iter().any(|r| r.id == room_id)
        || state.secret_rooms.iter().any(|r| r == room_id)
    {
        return false;
    }
    state.secret_rooms.push(room_id.to_string());
    true
}

pub fn record_vault_clear(state: &mut DiscoveryState) {
    state.vault_clears += 1;
}

/// 射的スコアを記録する（最高記録のみ）。
pub fn record_shooting_score(state: &mut DiscoveryState, score: i64) {
    let clean = score.max(0);
    if clean > state.best_shooting_score {
        state.best_shooting_score = clean;
    }
}

pub fn record_fortune_draw(state: &mut DiscoveryState, fortune: FortuneRecord) {
    state.fortune_count += 1;
    state.last_fortune = Some(FortuneRecord {
        tied: false,
        ..fortune
    });
}

pub fn toggle_fortune_tie(state: &mut DiscoveryState) {
    if let Some(f) = &mut state.last_fortune {
        f.tied = true;
    }
}

pub fn record_quiz_clear(state: &mut DiscoveryState, question_id: &str) {
    if question_id.is_empty() || state.quiz_cleared_ids.iter().any(|q| q == question_id) {
        return;
    }
    state.quiz_cleared_ids.push(question_id.to_string());
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscoveryRank {
    pub title: &'static str,
    pub badge: &'static str,
    pub discovered_total: usize,
    pub total_targets: usize,
    pub progress_pct: i64,
}

pub fn discovery_rank(state: &DiscoveryState) -> DiscoveryRank {
    let total_targets = LOBBY_DISTRICTS.len() + LOBBY_SECRET_ROOMS.len();
    let discovered_total = state.districts.len() + state.secret_rooms.len();
    let progress_pct = if total_targets > 0 {
        (discovered_total as f64 / total_targets as f64 * 100.0).round() as i64
    } else {
        0
    };
    let base = DiscoveryRank {
        title: "",
        badge: "",
        discovered_total,
        total_targets,
        progress_pct,
    };
    if state.secret_rooms.len() >= LOBBY_SECRET_ROOMS.len()
        && state.districts.len() >= LOBBY_DISTRICTS.len()
    {
        return DiscoveryRank {
            title: "グランド・ファントム探検王",
            badge: "👑",
            ..base
        };
    }
    if discovered_total >= 20 || state.secret_rooms.len() >= 4 {
        return DiscoveryRank {
            title: "マスター・トレジャーハンター",
            badge: "💎",
            ..base
        };
    }
    if discovered_total >= 12 || state.secret_rooms.len() >= 2 {
        return DiscoveryRank {
            title: "裏通路の案内人",
            badge: "🗝️",
            ..base
        };
    }
    if discovered_total >= 5 {
        return DiscoveryRank {
            title: "デパート見習い探検家",
            badge: "🧭",
            ..base
        };
    }
    DiscoveryRank {
        title: "はじめての来館者",
        badge: "🎫",
        ..base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sanitizes() {
        let raw = r#"{"districts":["plaza","plaza","bogus","casino"],"secretRooms":["vip_club"],"vaultClears":2.7,"bestShootingScore":-5,"fortuneCount":3,"quizClearedIds":["q_rooms","q_rooms"],"lastFortune":{"rank":"大吉","message":"m","luckyItem":"i","luckyDir":"d","secretWhisper":"w","tied":true}}"#;
        let st = parse_discovery_state(Some(raw));
        assert_eq!(
            st.districts,
            vec!["plaza".to_string(), "casino".to_string()]
        );
        assert_eq!(st.secret_rooms, vec!["vip_club".to_string()]);
        assert_eq!(st.vault_clears, 2);
        assert_eq!(st.best_shooting_score, 0);
        assert_eq!(st.quiz_cleared_ids, vec!["q_rooms".to_string()]);
        assert!(st.last_fortune.as_ref().unwrap().tied);
        assert_eq!(
            parse_discovery_state(Some("garbage")),
            DiscoveryState::default()
        );
        assert_eq!(parse_discovery_state(None), DiscoveryState::default());
        // 往復で形が保たれる。
        let back = parse_discovery_state(Some(&serialize_discovery_state(&st)));
        assert_eq!(back, st);
    }

    #[test]
    fn records_and_rank() {
        let mut st = DiscoveryState::default();
        assert!(record_district_discovery(&mut st, "plaza"));
        assert!(!record_district_discovery(&mut st, "plaza"));
        assert!(!record_district_discovery(&mut st, "nope"));
        assert!(record_secret_room_discovery(&mut st, "vip_club"));
        record_shooting_score(&mut st, 500);
        record_shooting_score(&mut st, 300);
        assert_eq!(st.best_shooting_score, 500);
        let rank = discovery_rank(&st);
        assert_eq!(rank.discovered_total, 2);
        assert_eq!(rank.total_targets, 26);
        // 全踏破で最高ランク。
        let mut full = DiscoveryState::default();
        for d in LOBBY_DISTRICTS {
            full.districts.push(d.id.to_string());
        }
        for r in LOBBY_SECRET_ROOMS {
            full.secret_rooms.push(r.id.to_string());
        }
        assert_eq!(discovery_rank(&full).title, "グランド・ファントム探検王");
        assert_eq!(discovery_rank(&full).progress_pct, 100);
        assert_eq!(secret_room_at(140, 26).unwrap().id, "vault_smithy");
        assert_eq!(
            district_by_name("競馬場インフィールド庭園").unwrap().id,
            "race"
        );
        assert_eq!(district_by_name("中央噴水広場").unwrap().id, "plaza");
    }
}
