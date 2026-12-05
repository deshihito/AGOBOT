//! 放置したプレイヤーの番を d1（意思決定モデル）で代わりに進める配線。
//! 元: core/game/hub/autoplay.py（共通基盤）/
//! core/game/jinrou/autoplay.py（人狼側の AutoplayMixin）
//!
//! 約束ごと（Python 版どおり）:
//! - choose_action / take_idle_turn は例外を投げない。d1 が止まって
//!   いる・時間切れ・一覧にない答え、のどれでも fallback（なければ
//!   ランダム）を返す。
//! - 代打ちがオフのサーバーでは take_idle_turn は None を返し、
//!   ゲーム側の元の時間切れ処理に委ねる。
//! - AI 席の行動は ai_fill が担当し、代打ちは AI 席を実行者として
//!   スキップする（対象の候補には含める）。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::CreateMessage;

use crate::features::Data;
use crate::logic::game::jinrou as logic;
use crate::logic::support::guild_settings;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

use super::{send_dm, JinrouSession};

const DEFAULT_D1_ENDPOINT: &str = "http://127.0.0.1:8082/v1/systemone";
const DEFAULT_TIMEOUT_SECONDS: f64 = 5.0;
const QUESTION_KEY: &str = "action";

fn d1_endpoint() -> String {
    std::env::var("D1_ENDPOINT")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_D1_ENDPOINT.to_string())
}

fn question_type() -> String {
    std::env::var("D1_AUTOPLAY_QUESTION_TYPE")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "text".to_string())
}

/// このサーバーで代打ちが有効か（元: guild_settings.autoplay_enabled）。
pub fn autoplay_enabled_for(data: &Data, guild_id: u64) -> bool {
    autoplay_enabled_in(&data.guild_settings, guild_id)
}

/// 設定ストアから直接判定する版（復旧セッションなど Data を持たない
/// 呼び出し側用）。
pub fn autoplay_enabled_in(
    store: &crate::features::support::GuildSettingsStore,
    guild_id: u64,
) -> bool {
    let raw = store.get_raw_section(guild_id as i64, guild_settings::AUTOPLAY_SECTION);
    guild_settings::autoplay_enabled(&raw)
}

/// 代打ちの通知を送る。グローバル対局では参加全チャンネルへ
/// （元: game_channel = GlobalChannelProxy 経由の送信）。
async fn send_notice(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    session: &JinrouSession,
    notice: &str,
) {
    let channels: Vec<u64> = if session.with_game(|g| g.is_global) {
        session.channels.lock().unwrap().clone()
    } else {
        vec![channel_id.get()]
    };
    for target in channels {
        let _ = serenity::ChannelId::new(target)
            .send_message(http, CreateMessage::new().content(notice))
            .await;
    }
}

// ---------------------------------------------------------------------
// d1 への問い合わせ（元: hub/autoplay.py）
// ---------------------------------------------------------------------

fn build_payload(
    state: &serde_json::Value,
    legal_actions: &[String],
    instructions: &str,
) -> serde_json::Value {
    let options = legal_actions
        .iter()
        .enumerate()
        .map(|(index, action)| format!("{index}: {action}"))
        .collect::<Vec<_>>()
        .join("\n");
    let text = format!(
"{instructions}\n次の選択肢から 1 つだけ選び、選択肢の文字列そのもの（または番号）だけを答えてください。\n{options}"
);
    let mut state_obj = state.as_object().cloned().unwrap_or_default();
    state_obj.insert(
        "legal_actions".to_string(),
        serde_json::Value::Array(
            legal_actions
                .iter()
                .map(|action| serde_json::Value::String(action.clone()))
                .collect(),
        ),
    );
    serde_json::json!({
    "state": serde_json::Value::Object(state_obj).to_string(),
    "questions": {
    QUESTION_KEY: {"type": question_type(), "instructions": text}
    },
    })
}

/// d1 の返答から答えを取り出す（元: _extract_answer）。
fn extract_answer(data: &serde_json::Value) -> Option<serde_json::Value> {
    match data {
        serde_json::Value::Object(map) => {
            for key in [
                "answers", "results", "answer", "result", "output", "outputs",
            ] {
                if let Some(value) = map.get(key) {
                    return extract_answer(value);
                }
            }
            if let Some(value) = map.get(QUESTION_KEY) {
                return extract_answer(value);
            }
            for key in ["value", "choice", "text", "content"] {
                if let Some(value) = map.get(key) {
                    return extract_answer(value);
                }
            }
            if map.len() == 1 {
                return extract_answer(map.values().next()?);
            }
            None
        }
        serde_json::Value::Array(items) => items.first().and_then(extract_answer),
        other => Some(other.clone()),
    }
}

/// 答えが legal_actions のどれかなら、その位置を返す（元: _match）。
fn match_answer(answer: &serde_json::Value, legal_actions: &[String]) -> Option<usize> {
    match answer {
        serde_json::Value::Null | serde_json::Value::Bool(_) => None,
        serde_json::Value::Number(number) => {
            let index = number.as_i64()?;
            if index >= 0 && (index as usize) < legal_actions.len() {
                Some(index as usize)
            } else {
                None
            }
        }
        other => {
            let raw = match other {
                serde_json::Value::String(text) => text.clone(),
                value => value.to_string(),
            };
            let text = raw
                .trim()
                .trim_matches(|c| matches!(c, '"' | '「' | '」' | '\'' | '`' | ' '))
                .trim()
                .to_string();
            if let Some(index) = legal_actions.iter().position(|label| *label == text) {
                return Some(index);
            }
            let is_digits = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
            if is_digits {
                if let Ok(index) = text.parse::<usize>() {
                    if index < legal_actions.len() {
                        return Some(index);
                    }
                }
            }
            if text.contains(':') {
                let head = text.split(':').next().unwrap_or("");
                let head = head.trim();
                if !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(index) = head.parse::<usize>() {
                        if index < legal_actions.len() {
                            return Some(index);
                        }
                    }
                }
            }
            None
        }
    }
}

fn fallback_choice(legal_actions: &[String], fallback: Option<&str>) -> String {
    if let Some(fallback) = fallback {
        if legal_actions.iter().any(|label| label == fallback) {
            return fallback.to_string();
        }
    }
    let mut rng = rand::thread_rng();
    legal_actions
        .choose(&mut rng)
        .cloned()
        .unwrap_or_else(|| legal_actions[0].clone())
}

async fn ask_d1(payload: &serde_json::Value, timeout: Duration) -> Option<serde_json::Value> {
    let request = HttpRequest::post_json(d1_endpoint(), payload).timeout(timeout);
    let transport = ReqwestTransport;
    let response = transport.request(request).await.ok()?;
    if response.status != 200 {
        return None;
    }
    response.json()
}

/// d1 に手を選ばせる（元: choose_action_detailed の中核）。
/// どんな失敗でも fallback に切り替える。legal が空なら None。
pub async fn choose_action(
    state: &serde_json::Value,
    legal_actions: &[String],
    instructions: &str,
    fallback: Option<&str>,
) -> Option<String> {
    if legal_actions.is_empty() {
        return None;
    }
    if legal_actions.len() == 1 {
        return Some(legal_actions[0].clone());
    }
    let timeout = Duration::from_secs_f64(DEFAULT_TIMEOUT_SECONDS);
    let payload = build_payload(state, legal_actions, instructions);
    let asked =
        tokio::time::timeout(timeout + Duration::from_secs(1), ask_d1(&payload, timeout)).await;
    if let Ok(Some(data)) = asked {
        if let Some(answer) = extract_answer(&data) {
            if let Some(index) = match_answer(&answer, legal_actions) {
                return Some(legal_actions[index].clone());
            }
        }
    }
    Some(fallback_choice(legal_actions, fallback))
}

/// 代打ちのお知らせ文（元: idle_notice）。
pub fn idle_notice(player_name: &str, action_text: &str) -> String {
    format!("{player_name}さんが放置したため、代わりに{action_text}しました")
}

/// 手番の時間切れで呼ぶ（元: take_idle_turn）。代打ちがオフなら None。
/// オンなら (選んだ手, お知らせ文) を返す。お知らせの送信は呼び出し側
/// が行う（Python 版はこの関数の中で channel へ送る）。
#[allow(clippy::too_many_arguments)]
pub async fn take_idle_turn(
    data: &Data,
    guild_id: u64,
    player_name: &str,
    state: &serde_json::Value,
    legal_actions: &[String],
    instructions: &str,
    describe: &(dyn Fn(&str) -> String + Sync),
    fallback: Option<&str>,
) -> Option<(String, String)> {
    take_idle_turn_enabled(
        autoplay_enabled_for(data, guild_id),
        player_name,
        state,
        legal_actions,
        instructions,
        describe,
        fallback,
    )
    .await
}

/// 有効判定を呼び出し側で済ませた版（Data を持たない復旧セッション用）。
#[allow(clippy::too_many_arguments)]
pub async fn take_idle_turn_enabled(
    enabled: bool,
    player_name: &str,
    state: &serde_json::Value,
    legal_actions: &[String],
    instructions: &str,
    describe: &(dyn Fn(&str) -> String + Sync),
    fallback: Option<&str>,
) -> Option<(String, String)> {
    if !enabled {
        return None;
    }
    let action = choose_action(state, legal_actions, instructions, fallback).await?;
    let notice = idle_notice(player_name, &describe(&action));
    Some((action, notice))
}

// ---------------------------------------------------------------------
// 人狼側（元: jinrou/autoplay.py の AutoplayMixin）
// ---------------------------------------------------------------------

const AUTOPLAY_NIGHT_ROLES: [&str; 4] = [logic::SEER, logic::KNIGHT, logic::TRAPPER, logic::MAASAI];

fn member_name(session: &JinrouSession, player_id: u64) -> String {
    let names = session.names.lock().unwrap();
    names
        .get(&player_id)
        .cloned()
        .unwrap_or_else(|| player_id.to_string())
}

fn autoplay_state(session: &JinrouSession, player_id: u64, phase: &str) -> serde_json::Value {
    session.with_game(|game| {
        serde_json::json!({
        "game": "jinrou",
        "phase": phase,
        "day": game.day_count,
        "my_role": game.role_of(player_id),
        "alive": game
        .alive_players
        .iter()
        .map(|&pid| member_name(session, pid))
        .collect::<Vec<_>>(),
        })
    })
}

/// 代打ちの結果。
enum PickOutcome {
    /// 代打ちがオフ（呼び出し側は代打ち全体を打ち切る）。
    Disabled,
    /// 手が決まらなかった。
    NoAction,
    /// 対象 ID が決まった。
    Chosen(u64),
}

/// 対象を1人代わりに選ぶ（元: _autoplay_pick_target）。
#[allow(clippy::too_many_arguments)]
async fn autoplay_pick_target(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    settings: &crate::features::support::GuildSettingsStore,
    session: &JinrouSession,
    guild_id: u64,
    player_id: u64,
    phase: &str,
    legal_ids: &[u64],
    instructions: &str,
    describe: &(dyn Fn(&str) -> String + Sync),
    fallback_id: Option<u64>,
) -> PickOutcome {
    // 同名の人がいても選択肢が重ならないようにする。
    let mut names: Vec<(u64, String)> = Vec::new();
    for &target in legal_ids {
        let name = member_name(session, target);
        let label = if names.iter().any(|(_, used)| *used == name) {
            format!("{name} ({target})")
        } else {
            name
        };
        names.push((target, label));
    }
    let legal: Vec<String> = names.iter().map(|(_, label)| label.clone()).collect();
    let fallback_label = fallback_id.and_then(|id| {
        names
            .iter()
            .find(|(target, _)| *target == id)
            .map(|(_, label)| label.clone())
    });
    let state = autoplay_state(session, player_id, phase);
    let player_name = member_name(session, player_id);
    let Some((action, notice)) = take_idle_turn_enabled(
        autoplay_enabled_in(settings, guild_id),
        &player_name,
        &state,
        &legal,
        instructions,
        describe,
        fallback_label.as_deref(),
    )
    .await
    else {
        return PickOutcome::Disabled;
    };
    send_notice(http, channel_id, session, &notice).await;
    match names.iter().find(|(_, label)| *label == action) {
        Some((target, _)) => PickOutcome::Chosen(*target),
        None => PickOutcome::NoAction,
    }
}

/// 夜のアクションをしなかった人の分を代わりに選ぶ
/// （元: _autoplay_night）。AI 席は実行者としてスキップする。
pub async fn autoplay_night(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    settings: &crate::features::support::GuildSettingsStore,
    session: &JinrouSession,
    guild_id: u64,
) {
    let describe = |_: &str| "夜のアクションを".to_string();
    let (alive_ids, wolves) = session.with_game(|game| {
        let ai = session.ai.lock().unwrap();
        let alive = game.alive_players.clone();
        let wolves: Vec<u64> = alive
            .iter()
            .copied()
            .filter(|&pid| {
                matches!(
                    game.role_of(pid),
                    Some(logic::WEREWOLF) | Some(logic::BIG_WOLF)
                ) && !ai.is_ai(pid)
            })
            .collect();
        (alive, wolves)
    });
    if !wolves.is_empty() {
        let wolf_has_acted = session.with_game(|game| {
            wolves
                .iter()
                .any(|wolf| game.night_actions.contains_key(wolf))
        });
        if !wolf_has_acted {
            let targets = session.with_game(|game| {
                game.alive_players
                    .iter()
                    .copied()
                    .filter(|&pid| !game.is_wolf_side(pid))
                    .collect::<Vec<_>>()
            });
            if !targets.is_empty() {
                match autoplay_pick_target(
                    http,
                    channel_id,
                    settings,
                    session,
                    guild_id,
                    wolves[0],
                    "night",
                    &targets,
                    "人狼として今夜襲撃する相手を 1 人選んでください。",
                    &describe,
                    None,
                )
                .await
                {
                    PickOutcome::Disabled => return,
                    PickOutcome::Chosen(target) => {
                        session.with_game(|game| {
                            game.night_actions.entry(wolves[0]).or_insert(target);
                        });
                    }
                    PickOutcome::NoAction => {}
                }
            }
        }
    }
    for &pid in &alive_ids {
        let skip = session.with_game(|game| {
            let ai = session.ai.lock().unwrap();
            if ai.is_ai(pid) || game.night_actions.contains_key(&pid) {
                return true;
            }
            let role = game.role_of(pid);
            let is_wan = role == Some(logic::WANKORO) && game.day_count == 1;
            !(matches!(role, Some(r) if AUTOPLAY_NIGHT_ROLES.contains(&r)) || is_wan)
        });
        if skip {
            continue;
        }
        let role = session.with_game(|game| game.role_of(pid)).unwrap_or("");
        let targets: Vec<u64> = alive_ids.iter().copied().filter(|&t| t != pid).collect();
        if targets.is_empty() {
            continue;
        }
        let instructions = format!("{role}として今夜の対象を 1 人選んでください。");
        match autoplay_pick_target(
            http,
            channel_id,
            settings,
            session,
            guild_id,
            pid,
            "night",
            &targets,
            &instructions,
            &describe,
            None,
        )
        .await
        {
            PickOutcome::Disabled => return,
            PickOutcome::Chosen(target) => {
                let applied = session.with_game(|game| {
                    if let indexmap::map::Entry::Vacant(entry) = game.night_actions.entry(pid) {
                        entry.insert(target);
                        true
                    } else {
                        false
                    }
                });
                if applied {
                    notify_autoplay_night(http, session, pid, role, target).await;
                }
            }
            PickOutcome::NoAction => {}
        }
    }
}

/// 代わりに選んだ結果を本人へ DM で知らせる（元: _notify_autoplay_night）。
async fn notify_autoplay_night(
    http: &serenity::Context,
    session: &JinrouSession,
    player_id: u64,
    role: &str,
    target_id: u64,
) {
    let target_name = member_name(session, target_id);
    let text = if role == logic::SEER {
        let result = session.with_game(|game| {
            let target_role = game.role_of(target_id);
            let mut res = if target_role == Some(logic::BIG_WOLF) {
                "白"
            } else {
                target_role.map(logic::uranai_color).unwrap_or("白")
            };
            let breaker_alive = game
                .alive_players
                .iter()
                .any(|&pid| game.role_of(pid) == Some(logic::MARBLE_BREAKER));
            if breaker_alive && rand::random::<f64>() < 0.3 {
                res = if res == "黒" { "白" } else { "黒" };
            }
            session
                .review
                .lock()
                .unwrap()
                .divines
                .insert(player_id, (target_id, res));
            res
        });
        format!("放置したため、代わりに {target_name} を占いました。占い結果: {result}")
    } else if role == logic::MAASAI {
        session.with_game(|game| {
            if matches!(
                game.role_of(target_id),
                Some(logic::WEREWOLF) | Some(logic::BIG_WOLF)
            ) {
                game.masai_evasion.insert(player_id, true);
            }
        });
        format!("放置したため、代わりに {target_name} を観察しました。")
    } else {
        format!("放置したため、代わりに {target_name} を対象に選びました。")
    };
    send_dm(http, player_id, &text).await;
}

/// 投票しなかった生存者の分を代わりに選ぶ（元: _autoplay_votes）。
pub async fn autoplay_votes(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    settings: &crate::features::support::GuildSettingsStore,
    session: &JinrouSession,
    guild_id: u64,
) {
    let alive = session.with_game(|game| game.alive_players.clone());
    for &pid in &alive {
        let skip = session.with_game(|game| {
            let ai = session.ai.lock().unwrap();
            ai.is_ai(pid) || game.voted_count.contains_key(&pid)
        });
        if skip {
            continue;
        }
        let legal_ids: Vec<u64> = alive.iter().copied().filter(|&t| t != pid).collect();
        // 選択肢は対象の表示名（同名は ID 付き）＋最後にスキップ。
        let mut names: Vec<(String, String)> = Vec::new(); // (キー, ラベル)
        for &target in &legal_ids {
            let name = member_name(session, target);
            let label = if names.iter().any(|(_, used)| *used == name) {
                format!("{name} ({target})")
            } else {
                name
            };
            names.push((target.to_string(), label));
        }
        names.push(("skip".to_string(), "スキップ".to_string()));
        let legal: Vec<String> = names.iter().map(|(_, label)| label.clone()).collect();
        let describe = |action: &str| {
            if action == "スキップ" {
                "スキップに投票".to_string()
            } else {
                format!("{action} さんに投票")
            }
        };
        let state = autoplay_state(session, pid, "vote");
        let player_name = member_name(session, pid);
        let Some((action, notice)) = take_idle_turn_enabled(
            autoplay_enabled_in(settings, guild_id),
            &player_name,
            &state,
            &legal,
            "追放する人に投票してください。決められないときは「スキップ」を選んでください。",
            &describe,
            Some("スキップ"),
        )
        .await
        else {
            return;
        };
        send_notice(http, channel_id, session, &notice).await;
        if let Some((key, _)) = names.iter().find(|(_, label)| *label == action) {
            let key = key.clone();
            session.with_game(|game| {
                game.voted_count.entry(pid).or_insert(key);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_and_match_answers() {
        let labels = vec![
            "赤の1".to_string(),
            "DRAW".to_string(),
            "スキップ".to_string(),
        ];
        // ネストした answers から拾う。
        let data = serde_json::json!({"answers": {"action": {"value": "DRAW"}}});
        let answer = extract_answer(&data).expect("answer");
        assert_eq!(match_answer(&answer, &labels), Some(1));
        // 番号指定。
        let data = serde_json::json!({"action": 0});
        let answer = extract_answer(&data).expect("answer");
        assert_eq!(match_answer(&answer, &labels), Some(0));
        // 「1: DRAW」形式。
        let answer = serde_json::Value::String("1: DRAW".to_string());
        assert_eq!(match_answer(&answer, &labels), Some(1));
        // 引用符つきラベル。
        let answer = serde_json::Value::String("「スキップ」".to_string());
        assert_eq!(match_answer(&answer, &labels), Some(2));
        // 範囲外は不一致。
        let answer = serde_json::Value::Number(9.into());
        assert_eq!(match_answer(&answer, &labels), None);
    }

    #[test]
    fn payload_shape_matches_python() {
        let state = serde_json::json!({"game": "jinrou", "phase": "vote"});
        let payload = build_payload(
            &state,
            &["A".to_string(), "B".to_string()],
            "選んでください",
        );
        let state_text = payload["state"].as_str().expect("state string");
        assert!(state_text.contains("\"legal_actions\""), "{state_text}");
        let instructions = payload["questions"]["action"]["instructions"]
            .as_str()
            .expect("instructions");
        assert!(instructions.contains("0: A\n1: B"), "{instructions}");
    }

    #[test]
    fn notice_text() {
        assert_eq!(
            idle_notice("太郎", "スキップに投票"),
            "太郎さんが放置したため、代わりにスキップに投票しました"
        );
    }
}
