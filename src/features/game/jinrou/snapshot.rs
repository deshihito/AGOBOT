//! 人狼のスナップショット保存／復旧（バッチ BY）。
//! 元: core/game/jinrou/jinrou_snapshot.py、core/game/hub/game_restore.py。
//!
//! - 保存はフェーズ境界でのみ行う（roles_assigned / night_start /
//!   day_start / vote_done）。グローバル対局は対象外。
//! - 保存先は game_restore ストア（data/game_restore.json の "jinrou"
//!   セクション、チャンネル ID キー）。書式は他ゲームと同じ
//!   {game, channel_id, guild_id, saved_at, state}。
//! - 復旧は apply_state で状態を戻し、flow::resume_loop が境界から
//!   対局を回し直す（フェーズ途中経過は失われるのが原本仕様）。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::logic::game::jinrou::{self as logic, JinrouGame};
use crate::logic::support::common::Json;
use crate::shared::json_store::JsonStore;

use super::ai_fill::{
    AiClaim, AiLogEntry, AiPlayerInfo, AiPrivate, DivineEntry, GuardEntry, ReibaiEntry,
};
use super::JinrouSession;

/// game_restore 上のゲーム ID（元: GAME_ID = "jinrou"）。
pub const GAME_ID: &str = "jinrou";

/// 保存してよいフェーズ境界（元: BOUNDARIES）。
pub const BOUNDARIES: [&str; 4] = ["roles_assigned", "night_start", "day_start", "vote_done"];

/// 境界の日本語ラベル（元: _BOUNDARY_LABELS）。
pub fn boundary_label(boundary: &str) -> &'static str {
    match boundary {
        "roles_assigned" => "役職を配った直後",
        "night_start" => "夜の開始時点",
        "day_start" => "夜が明けて昼に入る時点",
        "vote_done" => "投票が確定した直後",
        _ => "フェーズ境界",
    }
}

// ---------------------------------------------------------------------
// Json 読み取りヘルパー
// ---------------------------------------------------------------------

fn jstr(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(text)) => Some(text.clone()),
        _ => None,
    }
}

fn ji64(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

fn jbool(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Bool(true)))
}

fn jarr(value: Option<&Json>) -> Vec<Json> {
    match value {
        Some(Json::Arr(items)) => items.clone(),
        _ => Vec::new(),
    }
}

/// ID キー辞書（Python 版は int キーを str 化して保存する）。
fn id_map<T>(value: Option<&Json>, mut convert: impl FnMut(&Json) -> Option<T>) -> HashMap<u64, T> {
    let mut out = HashMap::new();
    if let Some(Json::Obj(pairs)) = value {
        for (key, item) in pairs {
            if let (Ok(id), Some(converted)) = (key.parse::<u64>(), convert(item)) {
                out.insert(id, converted);
            }
        }
    }
    out
}

fn canonical_role(name: &str) -> Option<&'static str> {
    logic::help_role(name).map(|row| row.0)
}

// ---------------------------------------------------------------------
// 保存（元: build_state / save_snapshot）
// ---------------------------------------------------------------------

fn role_map_json(map: &HashMap<u64, &'static str>) -> Json {
    let mut pairs: Vec<(String, Json)> = map
        .iter()
        .map(|(id, role)| (id.to_string(), Json::Str((*role).to_string())))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Obj(pairs)
}

fn id_map_json(map: &HashMap<u64, u64>) -> Json {
    let mut pairs: Vec<(String, Json)> = map
        .iter()
        .map(|(id, target)| (id.to_string(), Json::Int(*target as i64)))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Obj(pairs)
}

fn bool_map_json(map: &HashMap<u64, bool>) -> Json {
    let mut pairs: Vec<(String, Json)> = map
        .iter()
        .map(|(id, flag)| (id.to_string(), Json::Bool(*flag)))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Obj(pairs)
}

fn id_list_json(ids: &[u64]) -> Json {
    Json::Arr(ids.iter().map(|id| Json::Int(*id as i64)).collect())
}

fn str_list_json(items: &[&'static str]) -> Json {
    Json::Arr(items.iter().map(|s| Json::Str(s.to_string())).collect())
}

/// スナップショット state を組み立てる（元: build_state）。
/// グローバル対局・不正な境界では None。
pub fn build_state(session: &JinrouSession, boundary: &str) -> Option<Json> {
    if !BOUNDARIES.contains(&boundary) {
        return None;
    }
    // ロック順序を他所（game → names）に合わせるため、先に複製して
    // ロックを離してから game を取る。
    let names = session.names.lock().unwrap().clone();
    let ai = session.ai.lock().unwrap().clone();
    session.with_game(|game| {
        if game.is_global {
            return None;
        }
        let players = Json::Arr(
            game.players
                .iter()
                .map(|&pid| {
                    let mut pairs = vec![
                        ("id".to_string(), Json::Int(pid as i64)),
                        (
                            "name".to_string(),
                            Json::Str(names.get(&pid).cloned().unwrap_or_else(|| pid.to_string())),
                        ),
                    ];
                    if ai.is_ai(pid) {
                        pairs.push(("ai".to_string(), Json::Bool(true)));
                    }
                    Json::Obj(pairs)
                })
                .collect(),
        );
        let mut silenced: Vec<u64> = game.silenced_players.iter().copied().collect();
        silenced.sort_unstable();
        let ai_players = Json::Obj(
            ai.players
                .iter()
                .map(|(id, info)| {
                    (
                        id.to_string(),
                        Json::Obj(vec![
                            ("name".to_string(), Json::Str(info.name.clone())),
                            ("style".to_string(), Json::Str(info.style.clone())),
                            ("tone".to_string(), Json::Str(info.tone.clone())),
                            ("strength".to_string(), Json::Str(info.strength.clone())),
                        ]),
                    )
                })
                .collect(),
        );
        let ai_private = Json::Obj(
            ai.private
                .iter()
                .map(|(id, privated)| {
                    (
                        id.to_string(),
                        Json::Obj(vec![
                            (
                                "divine".to_string(),
                                Json::Arr(
                                    privated
                                        .divine
                                        .iter()
                                        .map(|e| {
                                            Json::Obj(vec![
                                                ("day".to_string(), Json::Int(e.day as i64)),
                                                ("target".to_string(), Json::Str(e.target.clone())),
                                                ("result".to_string(), Json::Str(e.result.clone())),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                            (
                                "guard".to_string(),
                                Json::Arr(
                                    privated
                                        .guard
                                        .iter()
                                        .map(|e| {
                                            Json::Obj(vec![
                                                ("day".to_string(), Json::Int(e.day as i64)),
                                                ("target".to_string(), Json::Str(e.target.clone())),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                            (
                                "reibai".to_string(),
                                Json::Arr(
                                    privated
                                        .reibai
                                        .iter()
                                        .map(|e| {
                                            let mut pairs = vec![
                                                ("day".to_string(), Json::Int(e.day as i64)),
                                                ("target".to_string(), Json::Str(e.target.clone())),
                                                ("result".to_string(), Json::Str(e.result.clone())),
                                            ];
                                            if let Some(role) = &e.role {
                                                pairs.push((
                                                    "role".to_string(),
                                                    Json::Str(role.clone()),
                                                ));
                                            }
                                            Json::Obj(pairs)
                                        })
                                        .collect(),
                                ),
                            ),
                            ("memo".to_string(), Json::Str(privated.memo.clone())),
                        ]),
                    )
                })
                .collect(),
        );
        let log_tail: Vec<&AiLogEntry> = ai.public_log.iter().rev().take(100).collect();
        Some(Json::Obj(vec![
            ("boundary".to_string(), Json::Str(boundary.to_string())),
            (
                "channel_id".to_string(),
                Json::Int(session.channel_id as i64),
            ),
            ("guild_id".to_string(), Json::Int(session.guild_id as i64)),
            (
                "host_id".to_string(),
                match game.host_id {
                    Some(id) => Json::Int(id as i64),
                    None => Json::Null,
                },
            ),
            (
                "game_mode".to_string(),
                Json::Str(game.game_mode.to_string()),
            ),
            ("day_count".to_string(), Json::Int(game.day_count as i64)),
            ("players".to_string(), players),
            ("alive_ids".to_string(), id_list_json(&game.alive_players)),
            (
                "last_executed".to_string(),
                match game.last_executed {
                    Some(id) => Json::Int(id as i64),
                    None => Json::Null,
                },
            ),
            ("silenced_ids".to_string(), id_list_json(&silenced)),
            (
                "chairman_ketsugu_used".to_string(),
                Json::Bool(game.chairman_ketsugu_used),
            ),
            ("used_hadouhou".to_string(), Json::Bool(game.used_hadouhou)),
            (
                "musician_party_used".to_string(),
                Json::Bool(game.musician_party_used),
            ),
            (
                "mokumoku_turns".to_string(),
                Json::Int(game.mokumoku_turns as i64),
            ),
            ("roles".to_string(), role_map_json(&game.roles)),
            (
                "display_roles".to_string(),
                role_map_json(&game.display_roles),
            ),
            (
                "ura_reveal_triggers".to_string(),
                bool_map_json(&game.ura_reveal_triggers),
            ),
            (
                "aho_fake_role".to_string(),
                role_map_json(&game.aho_fake_role),
            ),
            ("wan_owner".to_string(), id_map_json(&game.wan_owner)),
            (
                "masai_evasion".to_string(),
                bool_map_json(&game.masai_evasion),
            ),
            ("kizoku_slave".to_string(), id_map_json(&game.kizoku_slave)),
            (
                "yandere_targets".to_string(),
                id_map_json(&game.yandere_targets),
            ),
            (
                "required_roles".to_string(),
                str_list_json(&game.required_roles),
            ),
            (
                "excluded_roles".to_string(),
                str_list_json(&game.excluded_roles),
            ),
            (
                "riacchu_pairs".to_string(),
                Json::Arr(
                    game.riacchu_pairs
                        .iter()
                        .map(|(a, b)| Json::Arr(vec![Json::Int(*a as i64), Json::Int(*b as i64)]))
                        .collect(),
                ),
            ),
            ("ai_fill".to_string(), Json::Bool(ai.enabled)),
            ("ai_players".to_string(), ai_players),
            ("ai_private".to_string(), ai_private),
            (
                "ai_claims".to_string(),
                Json::Arr(
                    ai.claims
                        .iter()
                        .map(|c| {
                            Json::Obj(vec![
                                ("name".to_string(), Json::Str(c.name.clone())),
                                ("claim".to_string(), Json::Str(c.claim.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "ai_public_log".to_string(),
                Json::Arr(
                    log_tail
                        .iter()
                        .rev()
                        .map(|e| {
                            Json::Obj(vec![
                                ("name".to_string(), Json::Str(e.name.clone())),
                                ("text".to_string(), Json::Str(e.text.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "ai_fallbacks".to_string(),
                Json::Arr(ai.fallbacks.iter().map(|s| Json::Str(s.clone())).collect()),
            ),
        ]))
    })
}

/// セクション（{チャンネルID文字列: エントリ} の Obj）を返す。
fn section_mut<'a>(root: &'a mut Json, game_id: &str) -> &'a mut Vec<(String, Json)> {
    if !matches!(root, Json::Obj(_)) {
        *root = Json::Obj(Vec::new());
    }
    let Json::Obj(sections) = root else {
        unreachable!()
    };
    let pos = match sections.iter().position(|(k, _)| k == game_id) {
        Some(i) => i,
        None => {
            sections.push((game_id.to_string(), Json::Obj(Vec::new())));
            sections.len() - 1
        }
    };
    if !matches!(sections[pos].1, Json::Obj(_)) {
        sections[pos].1 = Json::Obj(Vec::new());
    }
    match &mut sections[pos].1 {
        Json::Obj(entries) => entries,
        _ => unreachable!(),
    }
}

/// 境界スナップショットを保存する（元: save_snapshot。best-effort）。
pub fn save_boundary(store: &Arc<Mutex<JsonStore>>, session: &JinrouSession, boundary: &str) {
    let Some(state) = build_state(session, boundary) else {
        return;
    };
    let entry = Json::Obj(vec![
        ("game".to_string(), Json::Str(GAME_ID.to_string())),
        (
            "channel_id".to_string(),
            Json::Int(session.channel_id as i64),
        ),
        ("guild_id".to_string(), Json::Int(session.guild_id as i64)),
        (
            "saved_at".to_string(),
            Json::Num(crate::features::game::now_epoch()),
        ),
        ("state".to_string(), state),
    ]);
    let key = session.channel_id.to_string();
    store.lock().unwrap().update(|root| {
        let entries = section_mut(root, GAME_ID);
        if let Some((_, value)) = entries.iter_mut().find(|(k, _)| *k == key) {
            *value = entry;
        } else {
            entries.push((key, entry));
        }
    });
}

/// スナップショットを消す（元: clear_snapshot）。
pub fn clear_snapshot(store: &Arc<Mutex<JsonStore>>, session: &JinrouSession) {
    let key = session.channel_id.to_string();
    store.lock().unwrap().update(|root| {
        let entries = section_mut(root, GAME_ID);
        entries.retain(|(k, _)| *k != key);
    });
}

// ---------------------------------------------------------------------
// 復旧（元: apply_state）
// ---------------------------------------------------------------------

fn role_map(value: Option<&Json>) -> Option<HashMap<u64, &'static str>> {
    let mut out = HashMap::new();
    if let Some(Json::Obj(pairs)) = value {
        for (key, item) in pairs {
            let id = key.parse::<u64>().ok()?;
            let name = jstr(Some(item))?;
            out.insert(id, canonical_role(&name)?);
        }
    }
    Some(out)
}

fn str_roles(value: Option<&Json>) -> Vec<&'static str> {
    jarr(value)
        .iter()
        .filter_map(|item| jstr(Some(item)))
        .filter_map(|name| canonical_role(&name))
        .collect()
}

/// 保存済み state をセッションへ適用する（元: apply_state）。
/// 参加者を1人でも復元できない・5人未満なら false（呼び出し側が
/// エントリを破棄する）。成功時は対局中の状態にして true。
pub fn apply_state(session: &JinrouSession, state: &Json) -> bool {
    let refs = jarr(state.get("players"));
    if refs.len() < logic::MIN_PLAYERS {
        return false;
    }
    let mut player_ids: Vec<u64> = Vec::new();
    let mut names: HashMap<u64, String> = HashMap::new();
    for entry in &refs {
        let Some(id) = ji64(entry.get("id")) else {
            return false;
        };
        if id <= 0 {
            return false;
        }
        let id = id as u64;
        player_ids.push(id);
        names.insert(
            id,
            jstr(entry.get("name")).unwrap_or_else(|| id.to_string()),
        );
    }
    let Some(roles) = role_map(state.get("roles")) else {
        return false;
    };
    let Some(display_roles) = role_map(state.get("display_roles")) else {
        return false;
    };
    let Some(aho_fake_role) = role_map(state.get("aho_fake_role")) else {
        return false;
    };
    let alive_ids: Vec<u64> = jarr(state.get("alive_ids"))
        .iter()
        .filter_map(|item| ji64(Some(item)))
        .filter(|id| *id > 0)
        .map(|id| id as u64)
        .collect();
    let silenced: HashSet<u64> = jarr(state.get("silenced_ids"))
        .iter()
        .filter_map(|item| ji64(Some(item)))
        .filter(|id| *id > 0)
        .map(|id| id as u64)
        .collect();
    let riacchu_pairs: Vec<(u64, u64)> = jarr(state.get("riacchu_pairs"))
        .iter()
        .filter_map(|pair| {
            let items = jarr(Some(pair));
            match (ji64(items.first()), ji64(items.get(1))) {
                (Some(a), Some(b)) if a > 0 && b > 0 => Some((a as u64, b as u64)),
                _ => None,
            }
        })
        .collect();
    let game_mode = match jstr(state.get("game_mode")).as_deref() {
        Some("ベーシック") => logic::state::MODE_BASIC,
        _ => logic::state::MODE_PRO,
    };

    // AI 状態（元: ai_players / ai_private / ai_claims / ai_public_log /
    // ai_fallbacks の復元）。
    let mut ai = super::ai_fill::AiFillState {
        enabled: jbool(state.get("ai_fill")),
        ..Default::default()
    };
    if let Some(Json::Obj(pairs)) = state.get("ai_players") {
        for (key, info) in pairs {
            if let Ok(id) = key.parse::<u64>() {
                ai.players.insert(
                    id,
                    AiPlayerInfo {
                        name: jstr(info.get("name")).unwrap_or_default(),
                        style: jstr(info.get("style")).unwrap_or_default(),
                        tone: jstr(info.get("tone")).unwrap_or_default(),
                        strength: jstr(info.get("strength")).unwrap_or_default(),
                    },
                );
            }
        }
    }
    if let Some(Json::Obj(pairs)) = state.get("ai_private") {
        for (key, info) in pairs {
            if let Ok(id) = key.parse::<u64>() {
                ai.private.insert(
                    id,
                    AiPrivate {
                        divine: jarr(info.get("divine"))
                            .iter()
                            .map(|e| DivineEntry {
                                day: ji64(e.get("day")).unwrap_or(0) as u32,
                                target: jstr(e.get("target")).unwrap_or_default(),
                                result: jstr(e.get("result")).unwrap_or_default(),
                            })
                            .collect(),
                        guard: jarr(info.get("guard"))
                            .iter()
                            .map(|e| GuardEntry {
                                day: ji64(e.get("day")).unwrap_or(0) as u32,
                                target: jstr(e.get("target")).unwrap_or_default(),
                            })
                            .collect(),
                        reibai: jarr(info.get("reibai"))
                            .iter()
                            .map(|e| ReibaiEntry {
                                day: ji64(e.get("day")).unwrap_or(0) as u32,
                                target: jstr(e.get("target")).unwrap_or_default(),
                                result: jstr(e.get("result")).unwrap_or_default(),
                                role: jstr(e.get("role")),
                            })
                            .collect(),
                        memo: jstr(info.get("memo")).unwrap_or_default(),
                    },
                );
            }
        }
    }
    ai.claims = jarr(state.get("ai_claims"))
        .iter()
        .map(|c| AiClaim {
            name: jstr(c.get("name")).unwrap_or_default(),
            claim: jstr(c.get("claim")).unwrap_or_default(),
        })
        .collect();
    ai.public_log = jarr(state.get("ai_public_log"))
        .iter()
        .map(|e| AiLogEntry {
            name: jstr(e.get("name")).unwrap_or_default(),
            text: jstr(e.get("text")).unwrap_or_default(),
        })
        .collect();
    ai.fallbacks = jarr(state.get("ai_fallbacks"))
        .iter()
        .filter_map(|item| jstr(Some(item)))
        .collect();

    let host_id = ji64(state.get("host_id"))
        .filter(|id| *id > 0)
        .map(|id| id as u64);
    session.with_game(|game| {
        *game = JinrouGame {
            is_running: true,
            players: player_ids,
            roles,
            display_roles,
            ura_reveal_triggers: id_map(state.get("ura_reveal_triggers"), |v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
            aho_fake_role,
            alive_players: alive_ids,
            last_speak_time: HashMap::new(),
            night_actions: Default::default(),
            voted_count: HashMap::new(),
            last_executed: ji64(state.get("last_executed"))
                .filter(|id| *id > 0)
                .map(|id| id as u64),
            used_hadouhou: jbool(state.get("used_hadouhou")),
            day_count: ji64(state.get("day_count")).unwrap_or(1) as u32,
            wan_owner: id_map(state.get("wan_owner"), |v| ji64(Some(v)).map(|n| n as u64)),
            masai_evasion: id_map(state.get("masai_evasion"), |v| match v {
                Json::Bool(b) => Some(*b),
                _ => None,
            }),
            silenced_players: silenced,
            chairman_ketsugu_used: jbool(state.get("chairman_ketsugu_used")),
            chairman_ketsugu_target: None,
            chairman_forced_vote: false,
            in_discussion: false,
            in_night_phase: false,
            riacchu_pairs,
            kizoku_slave: id_map(state.get("kizoku_slave"), |v| {
                ji64(Some(v)).map(|n| n as u64)
            }),
            musician_party_used: jbool(state.get("musician_party_used")),
            required_roles: str_roles(state.get("required_roles")),
            excluded_roles: str_roles(state.get("excluded_roles")),
            host_id,
            game_mode,
            mokumoku_turns: ji64(state.get("mokumoku_turns")).unwrap_or(0) as u32,
            yandere_targets: id_map(state.get("yandere_targets"), |v| {
                ji64(Some(v)).map(|n| n as u64)
            }),
            is_global: false,
            started: true,
        };
    });
    *session.names.lock().unwrap() = names;
    *session.ai.lock().unwrap() = ai;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_session() -> JinrouSession {
        JinrouSession::new(42, 100, 1)
    }

    fn fill_game(session: &JinrouSession) {
        let ids = [1u64, 2, 3, 4, 5, 6];
        let roles = [
            logic::VILLAGER,
            logic::WEREWOLF,
            logic::SEER,
            logic::MEDIUM,
            logic::KNIGHT,
            logic::MADMAN,
        ];
        session.with_game(|game| {
            game.is_running = true;
            game.started = true;
            game.players = ids.to_vec();
            game.alive_players = vec![1, 2, 3, 5, 6];
            for (id, role) in ids.iter().zip(roles.iter()) {
                game.roles.insert(*id, role);
                game.display_roles.insert(*id, role);
            }
            game.day_count = 2;
            game.last_executed = Some(4);
            game.silenced_players.insert(3);
            game.required_roles = vec![logic::WEREWOLF];
            game.wan_owner.insert(6, 1);
        });
        {
            let mut names = session.names.lock().unwrap();
            for id in ids {
                names.insert(id, format!("P{id}"));
            }
        }
    }

    #[test]
    fn build_and_apply_roundtrip() {
        let session = test_session();
        fill_game(&session);
        let state = build_state(&session, "day_start").expect("state");
        assert_eq!(jstr(state.get("boundary")).as_deref(), Some("day_start"));
        assert_eq!(ji64(state.get("day_count")), Some(2));

        let restored = test_session();
        assert!(apply_state(&restored, &state));
        restored.with_game(|game| {
            assert!(game.is_running && game.started);
            assert_eq!(game.players.len(), 6);
            assert_eq!(game.alive_players, vec![1, 2, 3, 5, 6]);
            assert_eq!(game.role_of(2), Some(logic::WEREWOLF));
            assert_eq!(game.last_executed, Some(4));
            assert!(game.silenced_players.contains(&3));
            assert_eq!(game.wan_owner.get(&6), Some(&1));
            assert!(!game.in_discussion);
        });
        assert_eq!(
            restored.names.lock().unwrap().get(&5).map(String::as_str),
            Some("P5")
        );
    }

    #[test]
    fn global_games_are_not_snapshotted() {
        let session = test_session();
        fill_game(&session);
        session.with_game(|game| game.is_global = true);
        assert!(build_state(&session, "day_start").is_none());
        assert!(build_state(&session, "bogus").is_none());
    }

    #[test]
    fn apply_rejects_too_few_players() {
        let session = test_session();
        fill_game(&session);
        session.with_game(|game| {
            game.players.truncate(4);
        });
        let state = build_state(&session, "night_start").expect("state");
        let restored = test_session();
        assert!(!apply_state(&restored, &state));
    }

    #[test]
    fn boundary_labels_match_python() {
        assert_eq!(boundary_label("roles_assigned"), "役職を配った直後");
        assert_eq!(boundary_label("night_start"), "夜の開始時点");
        assert_eq!(boundary_label("day_start"), "夜が明けて昼に入る時点");
        assert_eq!(boundary_label("vote_done"), "投票が確定した直後");
    }
}
