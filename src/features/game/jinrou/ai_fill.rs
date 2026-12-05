//! 人狼の AI 補完（AI 席）の配線。
//! 元: core/game/jinrou/ai_fill.py
//!
//! 募集オプションとして AI 席を有効化すると、対局は7人固定（人間
//! 最低2人）になり、不足分を仮想プレイヤー（AI 席）が埋める。AI 席は
//! 実在ユーザーの ID を使わない内部 ID（Python 版の負数 ID を u64 に
//! ラップした値）を持ち、メンションは「🤖名前」のプレーンテキストで
//! 表す。生成は DeepAI Code ルートへ AI ごとに個別コールして並列実行
//! し、文脈は「公開情報＋その AI の私的情報だけ」に隔離する。LLM の
//! 失敗・不正応答は定型フォールバックで処理し、試合は止めない。
//!
//! 既知の差分:
//! - Python 版の ai_discussion_round は game オブジェクトを直接
//!   書き換えるが、こちらは開始時に状態のスナップショットを取り、
//!   生成結果の適用時にだけロックして書き戻す（文脈自体は同一）。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use poise::futures_util::future::join_all;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use rand::Rng;
use serenity::CreateMessage;

use crate::features::general::ai_client::AiClients;
use crate::logic::game::jinrou::{self as logic, JinrouGame};
use crate::logic::general::ai::{self as gai, Json};

use super::JinrouSession;

/// AI 補完戦の目標人数（仕様 §10）。
pub const TARGET_PLAYERS: usize = 7;
/// AI 補完戦の人間の最低人数。
pub const MIN_HUMANS: usize = 2;
/// AI 補完戦の固定役職プリセット。
pub const ROLE_PRESET: [&str; TARGET_PLAYERS] = [
    logic::WEREWOLF,
    logic::WEREWOLF,
    logic::SEER,
    logic::MEDIUM,
    logic::KNIGHT,
    logic::VILLAGER,
    logic::VILLAGER,
];
const SPEECH_MAX_CHARS: usize = 120;
const MEMO_MAX_CHARS: usize = 80;
const GLOBAL_CALL_LIMIT: usize = 8;
const PREFERRED_MODEL_HINT: &str = "claude-haiku";
/// AI 席の内部 ID の基点（Python 版 AI_ID_BASE = -(10**18)）。
const AI_ID_BASE: i64 = -1_000_000_000_000_000_000;
const NIGHT_ROLES: [&str; 3] = [logic::WEREWOLF, logic::SEER, logic::KNIGHT];

/// ペルソナ（名前・推理スタイル・口調）。
const PERSONAS: [(&str, &str, &str); 9] = [
    ("ルル", "論理派", "冷静で簡潔。根拠を挙げて話す"),
    ("ゴン", "大胆", "強気で短文。早めに疑いを口にする"),
    ("ミミ", "感情派", "やわらかく、相手の反応をよく見る"),
    ("タロ", "慎重", "断定を避け、様子を見ながら話す"),
    ("ハナ", "論理派", "投票の流れを重視して整理する"),
    ("ジロ", "便乗しがち", "場の空気に乗りやすく、同意が多い"),
    ("キキ", "感情派", "明るく率直。思ったことをすぐ言う"),
    ("ポポ", "慎重", "おっとり。確認しながら進める"),
    ("サブ", "大胆", "自信家。リードを取りたがる"),
];
/// AI 席の強さ配分（先頭から人数分使い、シャッフルして割り当てる）。
const STRENGTH_PATTERN: [&str; 7] = ["強", "中", "弱", "中", "弱", "強", "中"];

const SPEECH_TEMPLATES: [&str; 4] = [
    "{suspect}さんの動きが少し気になっています。投票の流れを見ても引っかかりました。",
    "私は{suspect}さんが怪しいと思っています。昨日の発言と票の入り方が合っていません。",
    "{suspect}さん、もう少し自分の考えを聞かせてください。今のままだと疑います。",
    "決めきれていませんが、現時点では{suspect}さんが一番怪しく見えます。",
];

const SCENE_INSTRUCTIONS: [(&str, &str); 3] = [
    (
        "discussion",
        "昼の議論です。発言を1つ返してください。speech は120字以内、誰を怪しんでいるか・どう動くつもりかを含めてください。役職を名乗る（CO）場合は claim にその内容を書いてください。",
    ),
    (
        "vote",
        "投票フェーズです。追放したい相手を target_name で1人選んでください（自分以外）。",
    ),
    (
        "night",
        "夜フェーズです。自分の役職の夜行動の対象を target_name で1人選んでください（自分以外）。",
    ),
];

// ---------------------------------------------------------------------
// 状態（JinrouSession が保持する）
// ---------------------------------------------------------------------

/// AI 席のペルソナ情報（Python 版 game.ai_players の値）。
#[derive(Debug, Clone, Default)]
pub struct AiPlayerInfo {
    pub name: String,
    pub style: String,
    pub tone: String,
    pub strength: String,
}

/// 占い履歴1件（ai_private.divine の要素）。
#[derive(Debug, Clone)]
pub struct DivineEntry {
    pub day: u32,
    pub target: String,
    pub result: String,
}

/// 護衛履歴1件（ai_private.guard の要素）。
#[derive(Debug, Clone)]
pub struct GuardEntry {
    pub day: u32,
    pub target: String,
}

/// 霊媒履歴1件（ai_private.reibai の要素）。
#[derive(Debug, Clone)]
pub struct ReibaiEntry {
    pub day: u32,
    pub target: String,
    pub result: String,
    pub role: Option<String>,
}

/// AI 席の私的情報（Python 版 game.ai_private の値）。
#[derive(Debug, Clone, Default)]
pub struct AiPrivate {
    pub divine: Vec<DivineEntry>,
    pub guard: Vec<GuardEntry>,
    pub reibai: Vec<ReibaiEntry>,
    pub memo: String,
}

/// 役職 CO の記録（Python 版 game.ai_claims の要素）。
#[derive(Debug, Clone)]
pub struct AiClaim {
    pub name: String,
    pub claim: String,
}

/// 公開発言ログ（Python 版 game.ai_public_log の要素）。
#[derive(Debug, Clone)]
pub struct AiLogEntry {
    pub name: String,
    pub text: String,
}

/// AI 補完まわりの状態一式（Python 版 game.ai_fill / ai_players /
/// ai_private / ai_claims / ai_public_log / ai_fallbacks）。
#[derive(Debug, Clone, Default)]
pub struct AiFillState {
    /// 募集パネルの AI 補完トグル（Python 版 game.ai_fill）。
    pub enabled: bool,
    pub players: HashMap<u64, AiPlayerInfo>,
    pub private: HashMap<u64, AiPrivate>,
    pub claims: Vec<AiClaim>,
    pub public_log: Vec<AiLogEntry>,
    pub fallbacks: Vec<String>,
}

impl AiFillState {
    pub fn is_ai(&self, player_id: u64) -> bool {
        self.players.contains_key(&player_id)
    }

    pub fn has_seats(&self) -> bool {
        !self.players.is_empty()
    }

    /// 再戦用に全部リセットする（Python 版は新しい game で作り直す）。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

// ---------------------------------------------------------------------
// 基本ヘルパー（純関数。game / ai / names の参照だけで決まる）
// ---------------------------------------------------------------------

/// 表示名（参加者でなければ ID の文字列。Python 版 player_name）。
fn player_name(names: &HashMap<u64, String>, player_id: u64) -> String {
    names
        .get(&player_id)
        .cloned()
        .unwrap_or_else(|| player_id.to_string())
}

/// 表示名 → プレイヤー ID（生存者、同名は先勝ち。Python 版 _name_map）。
fn name_map(game: &JinrouGame, names: &HashMap<u64, String>) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for &pid in &game.alive_players {
        let name = player_name(names, pid);
        if !out.iter().any(|(n, _)| *n == name) {
            out.push((name, pid));
        }
    }
    out
}

fn name_to_id(map: &[(String, u64)], name: &str) -> Option<u64> {
    map.iter().find(|(n, _)| n == name).map(|(_, id)| *id)
}

/// その場面で選んでよい対象の名前（Python 版 build_context の legal）。
fn legal_targets(
    game: &JinrouGame,
    names: &HashMap<u64, String>,
    player_id: u64,
    scene: &str,
) -> Vec<String> {
    let role = game.role_of(player_id);
    game.alive_players
        .iter()
        .copied()
        .filter(|&pid| {
            if pid == player_id {
                return false;
            }
            if scene == "night" && role == Some(logic::WEREWOLF) {
                return game.role_of(pid) != Some(logic::WEREWOLF);
            }
            true
        })
        .map(|pid| player_name(names, pid))
        .collect()
}

/// 文脈構築（情報隔離の核。Python 版 build_context）。
fn build_context(
    game: &JinrouGame,
    ai: &AiFillState,
    names: &HashMap<u64, String>,
    player_id: u64,
    scene: &str,
) -> Json {
    let alive_ids: HashSet<u64> = game.alive_players.iter().copied().collect();
    let dead_names: Vec<Json> = game
        .players
        .iter()
        .copied()
        .filter(|pid| !alive_ids.contains(pid))
        .map(|pid| Json::Str(player_name(names, pid)))
        .collect();
    // 役職構成（Counter: 初出順に数える）。
    let mut composition: Vec<(String, Json)> = Vec::new();
    for &pid in &game.players {
        let role = game.role_of(pid).unwrap_or("");
        match composition.iter_mut().find(|(k, _)| k == role) {
            Some((_, Json::Int(count))) => *count += 1,
            _ => composition.push((role.to_string(), Json::Int(1))),
        }
    }
    let private = ai.private.get(&player_id);
    let persona = ai.players.get(&player_id);
    let role = game.role_of(player_id);

    let wolf_partners: Vec<Json> = if role == Some(logic::WEREWOLF) {
        game.alive_players
            .iter()
            .copied()
            .filter(|&pid| pid != player_id && game.role_of(pid) == Some(logic::WEREWOLF))
            .map(|pid| Json::Str(player_name(names, pid)))
            .collect()
    } else {
        Vec::new()
    };

    let divine_results: Vec<Json> = private
        .map(|p| {
            p.divine
                .iter()
                .map(|entry| {
                    gai::obj(vec![
                        ("day", Json::Int(entry.day as i64)),
                        ("target", Json::Str(entry.target.clone())),
                        ("result", Json::Str(entry.result.clone())),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let guard_history: Vec<Json> = private
        .map(|p| {
            p.guard
                .iter()
                .map(|entry| {
                    gai::obj(vec![
                        ("day", Json::Int(entry.day as i64)),
                        ("target", Json::Str(entry.target.clone())),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let reibai_results: Vec<Json> = private
        .map(|p| {
            p.reibai
                .iter()
                .map(|entry| {
                    let mut pairs = vec![
                        ("day".to_string(), Json::Int(entry.day as i64)),
                        ("target".to_string(), Json::Str(entry.target.clone())),
                        ("result".to_string(), Json::Str(entry.result.clone())),
                    ];
                    if let Some(role) = &entry.role {
                        pairs.push(("role".to_string(), Json::Str(role.clone())));
                    }
                    Json::Obj(pairs)
                })
                .collect()
        })
        .unwrap_or_default();
    let persona_json = match persona {
        Some(persona) => gai::obj(vec![
            ("name", Json::Str(persona.name.clone())),
            ("style", Json::Str(persona.style.clone())),
            ("tone", Json::Str(persona.tone.clone())),
            ("strength", Json::Str(persona.strength.clone())),
        ]),
        None => gai::obj(vec![]),
    };
    let public_log: Vec<Json> = ai
        .public_log
        .iter()
        .rev()
        .take(30)
        .rev()
        .map(|entry| {
            gai::obj(vec![
                ("name", Json::Str(entry.name.clone())),
                ("text", Json::Str(entry.text.clone())),
            ])
        })
        .collect();
    let claims: Vec<Json> = ai
        .claims
        .iter()
        .map(|claim| {
            gai::obj(vec![
                ("name", Json::Str(claim.name.clone())),
                ("claim", Json::Str(claim.claim.clone())),
            ])
        })
        .collect();

    gai::obj(vec![
        ("scene", Json::Str(scene.to_string())),
        ("day", Json::Int(game.day_count as i64)),
        (
            "public",
            gai::obj(vec![
                ("role_composition", Json::Obj(composition)),
                (
                    "alive",
                    Json::Arr(
                        game.alive_players
                            .iter()
                            .map(|&pid| Json::Str(player_name(names, pid)))
                            .collect(),
                    ),
                ),
                ("dead", Json::Arr(dead_names)),
                ("claims", Json::Arr(claims)),
                ("public_log", Json::Arr(public_log)),
            ]),
        ),
        (
            "self",
            gai::obj(vec![
                ("name", Json::Str(player_name(names, player_id))),
                (
                    "role",
                    role.map(|r| Json::Str(r.to_string())).unwrap_or(Json::Null),
                ),
                ("persona", persona_json),
                (
                    "memo",
                    Json::Str(private.map(|p| p.memo.clone()).unwrap_or_default()),
                ),
                ("divine_results", Json::Arr(divine_results)),
                ("guard_history", Json::Arr(guard_history)),
                ("reibai_results", Json::Arr(reibai_results)),
                ("wolf_partners", Json::Arr(wolf_partners)),
            ]),
        ),
        (
            "legal_targets",
            Json::Arr(
                legal_targets(game, names, player_id, scene)
                    .into_iter()
                    .map(Json::Str)
                    .collect(),
            ),
        ),
    ])
}

/// LLM へ渡すメッセージ（Python 版 build_messages）。
fn build_messages(
    game: &JinrouGame,
    ai: &AiFillState,
    names: &HashMap<u64, String>,
    player_id: u64,
    scene: &str,
) -> Vec<Json> {
    let ctx = build_context(game, ai, names, player_id, scene);
    let persona = ai.players.get(&player_id);
    let (tone, style) = persona
        .map(|p| (p.tone.as_str(), p.style.as_str()))
        .unwrap_or(("", ""));
    let name = player_name(names, player_id);
    let role = game.role_of(player_id).unwrap_or("");
    let system = format!(
        "あなたは Discord の人狼ゲームに参加しているプレイヤーです。あなたの名前は「{name}」、役職は「{role}」です。性格・話し方: {tone}（{style}）。自分が知り得ない他人の役職や、他人の占い結果などの非公開情報は知らない前提で話してください。知っているのは、下に渡される公開情報と自分の私的情報だけです。答えは JSON オブジェクトだけにしてください。キーは speech（発言、議論のときだけ）, target_name（対象の名前、夜と投票のときだけ。legal_targets の中から正確に1つ）, claim（役職COの内容、任意）, memo（次回に持ち越す自分の主観メモ、80字以内）です。"
    );
    let instruction = SCENE_INSTRUCTIONS
        .iter()
        .find(|(key, _)| *key == scene)
        .map(|(_, text)| *text)
        .unwrap_or("");
    let mut user_pairs = vec![(
        "instruction".to_string(),
        Json::Str(instruction.to_string()),
    )];
    if let Json::Obj(pairs) = ctx {
        user_pairs.extend(pairs);
    }
    vec![
        gai::obj(vec![
            ("role", Json::Str("system".to_string())),
            ("content", Json::Str(system)),
        ]),
        gai::obj(vec![
            ("role", Json::Str("user".to_string())),
            ("content", Json::Str(gai::dump_json(&Json::Obj(user_pairs)))),
        ]),
    ]
}

// ---------------------------------------------------------------------
// 応答のパースとフォールバック（Python 版 parse_response / §6.4）
// ---------------------------------------------------------------------

/// 検証済みの LLM 応答。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedResponse {
    pub speech: Option<String>,
    pub target_name: Option<String>,
    pub claim: Option<String>,
    pub memo: Option<String>,
}

fn trunc_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn cleaned_field(data: &Json, key: &str, max: usize) -> Option<String> {
    let Json::Str(value) = data.get(key)? else {
        return None;
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trunc_chars(trimmed, max))
}

/// LLM 応答を検証して正規化する（Python 版 parse_response）。
pub fn parse_response(
    text: Option<&str>,
    scene: &str,
    legal_names: &[String],
) -> Option<ParsedResponse> {
    let text = text?;
    let stripped = text.replace("```json", "").replace("```", "");
    let start = stripped.find('{')?;
    let end = stripped.rfind('}')?;
    if end <= start {
        return None;
    }
    let data = gai::parse_json_str(&stripped[start..=end])?;
    if !matches!(data, Json::Obj(_)) {
        return None;
    }
    let mut out = ParsedResponse {
        speech: cleaned_field(&data, "speech", SPEECH_MAX_CHARS),
        claim: cleaned_field(&data, "claim", SPEECH_MAX_CHARS),
        memo: cleaned_field(&data, "memo", MEMO_MAX_CHARS),
        target_name: None,
    };
    if scene == "night" || scene == "vote" {
        let target = match data.get("target_name") {
            Some(Json::Str(value)) => value.clone(),
            _ => return None,
        };
        if !legal_names.contains(&target) {
            return None;
        }
        out.target_name = Some(target);
    }
    if scene == "discussion" && out.speech.is_none() {
        return None;
    }
    Some(out)
}

/// 公開発言で名前が挙がった回数（Python 版 suspicion_counts。
/// 名前→ID の対応は Python の dict 内包表記どおり同名は後勝ち）。
fn suspicion_counts(
    game: &JinrouGame,
    ai: &AiFillState,
    names: &HashMap<u64, String>,
    exclude_id: Option<u64>,
) -> HashMap<u64, usize> {
    let mut by_name: HashMap<String, u64> = HashMap::new();
    for &pid in &game.alive_players {
        by_name.insert(player_name(names, pid), pid);
    }
    let mut counts: HashMap<u64, usize> = HashMap::new();
    for entry in &ai.public_log {
        for (name, pid) in &by_name {
            if Some(*pid) == exclude_id {
                continue;
            }
            if !name.is_empty() && entry.text.contains(name.as_str()) {
                *counts.entry(*pid).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// 占い師 CO をしたプレイヤー（Python 版 _claimed_seer_ids）。
fn claimed_seer_ids(game: &JinrouGame, ai: &AiFillState, names: &HashMap<u64, String>) -> Vec<u64> {
    let map = name_map(game, names);
    let mut out = Vec::new();
    for claim in &ai.claims {
        if claim.claim.contains(logic::SEER) {
            if let Some(pid) = name_to_id(&map, &claim.name) {
                out.push(pid);
            }
        }
    }
    out
}

/// 場面ごとの合法な対象を公開情報だけで決める（Python 版 fallback_target）。
pub fn fallback_target(
    game: &JinrouGame,
    ai: &AiFillState,
    names: &HashMap<u64, String>,
    player_id: u64,
    scene: &str,
) -> Option<u64> {
    let others: Vec<u64> = game
        .alive_players
        .iter()
        .copied()
        .filter(|&pid| pid != player_id)
        .collect();
    if others.is_empty() {
        return None;
    }
    let counts = suspicion_counts(game, ai, names, Some(player_id));
    let most_suspected = |candidates: &[u64]| -> Option<u64> {
        let mut best: Option<(u64, usize)> = None;
        for &pid in candidates {
            let count = counts.get(&pid).copied().unwrap_or(0);
            if best
                .map(|(_, best_count)| count > best_count)
                .unwrap_or(true)
            {
                best = Some((pid, count));
            }
        }
        best.map(|(pid, _)| pid)
    };
    let role = game.role_of(player_id);
    if scene == "night" && role == Some(logic::WEREWOLF) {
        let non_wolves: Vec<u64> = others
            .iter()
            .copied()
            .filter(|&pid| game.role_of(pid) != Some(logic::WEREWOLF))
            .collect();
        if non_wolves.is_empty() {
            return None;
        }
        let seers: Vec<u64> = claimed_seer_ids(game, ai, names)
            .into_iter()
            .filter(|pid| non_wolves.contains(pid))
            .collect();
        return seers
            .first()
            .copied()
            .or_else(|| most_suspected(&non_wolves));
    }
    if scene == "night" && role == Some(logic::SEER) {
        let divined: HashSet<String> = ai
            .private
            .get(&player_id)
            .map(|p| p.divine.iter().map(|entry| entry.target.clone()).collect())
            .unwrap_or_default();
        let fresh: Vec<u64> = others
            .iter()
            .copied()
            .filter(|&pid| !divined.contains(&player_name(names, pid)))
            .collect();
        return fresh.first().copied().or(others.first().copied());
    }
    if scene == "night" && role == Some(logic::KNIGHT) {
        let seers: Vec<u64> = claimed_seer_ids(game, ai, names)
            .into_iter()
            .filter(|pid| others.contains(pid))
            .collect();
        return seers.first().copied().or(others.first().copied());
    }
    most_suspected(&others)
}

/// 疑い先を必ず含む定型発言（Python 版 fallback_speech）。
pub fn fallback_speech(
    game: &JinrouGame,
    ai: &AiFillState,
    names: &HashMap<u64, String>,
    player_id: u64,
    rng: &mut impl Rng,
) -> String {
    let target = fallback_target(game, ai, names, player_id, "vote");
    let suspect = target
        .map(|pid| player_name(names, pid))
        .unwrap_or_else(|| "誰か".to_string());
    let template = SPEECH_TEMPLATES
        .choose(rng)
        .copied()
        .unwrap_or(SPEECH_TEMPLATES[0]);
    trunc_chars(&template.replace("{suspect}", &suspect), SPEECH_MAX_CHARS)
}

/// 定型処理で進めた記録（Python 版 _record_fallback）。
fn record_fallback(
    ai: &mut AiFillState,
    day: u32,
    player_id: u64,
    scene: &str,
    names: &HashMap<u64, String>,
) {
    ai.fallbacks.push(format!(
        "第{day}日 {scene} {}",
        player_name(names, player_id)
    ));
}

fn save_memo(ai: &mut AiFillState, player_id: u64, memo: Option<String>) {
    if let Some(memo) = memo {
        if let Some(private) = ai.private.get_mut(&player_id) {
            private.memo = memo;
        }
    }
}

// ---------------------------------------------------------------------
// 席の補充と役職プリセット（Python 版 fill_seats / assign_preset_roles）
// ---------------------------------------------------------------------

/// 目標人数まで AI 席を補充する。補充した AI 席 ID のリストを返す。
pub fn fill_seats(session: &JinrouSession, rng: &mut impl Rng) -> Vec<u64> {
    let humans = session.with_game(|game| game.players.clone());
    if humans.len() >= TARGET_PLAYERS {
        return Vec::new();
    }
    let need = TARGET_PLAYERS - humans.len();
    let names_snapshot = session.names.lock().unwrap().clone();
    let mut personas: Vec<(&str, &str, &str)> = PERSONAS.to_vec();
    personas.shuffle(rng);
    let mut strengths: Vec<&str> = STRENGTH_PATTERN[..need].to_vec();
    strengths.shuffle(rng);
    let mut used_names: HashSet<String> = humans
        .iter()
        .map(|&pid| player_name(&names_snapshot, pid))
        .collect();
    let mut created = Vec::new();
    for i in 0..need {
        let persona = personas
            .iter()
            .find(|(name, _, _)| !used_names.contains(*name))
            .copied()
            .unwrap_or(personas[i % personas.len()]);
        used_names.insert(persona.0.to_string());
        let mut pid_i64 = AI_ID_BASE - (i as i64 + 1);
        let taken = session.with_game(|game| game.players.clone());
        let ai_players = session.ai.lock().unwrap();
        let mut pid = pid_i64 as u64;
        while ai_players.players.contains_key(&pid) || taken.contains(&pid) {
            pid_i64 -= 1;
            pid = pid_i64 as u64;
        }
        drop(ai_players);
        session.with_game(|game| game.players.push(pid));
        {
            let mut ai = session.ai.lock().unwrap();
            ai.players.insert(
                pid,
                AiPlayerInfo {
                    name: persona.0.to_string(),
                    style: persona.1.to_string(),
                    tone: persona.2.to_string(),
                    strength: strengths[i].to_string(),
                },
            );
            ai.private.insert(pid, AiPrivate::default());
        }
        session.set_name(pid, persona.0.to_string());
        created.push(pid);
    }
    created
}

/// AI 補完戦専用の固定役職配布（Python 版 assign_preset_roles）。
pub fn assign_preset_roles(game: &mut JinrouGame, rng: &mut impl Rng) {
    let mut pool: Vec<&'static str> = ROLE_PRESET.to_vec();
    pool.shuffle(rng);
    for (index, &pid) in game.players.iter().enumerate() {
        if let Some(&role) = pool.get(index) {
            game.roles.insert(pid, role);
            game.display_roles.insert(pid, role);
            game.ura_reveal_triggers.insert(pid, false);
        }
    }
}

// ---------------------------------------------------------------------
// DeepAI Code 呼び出し（Python 版 _pick_model / _chat / call_ai）
// ---------------------------------------------------------------------

fn call_semaphore() -> &'static tokio::sync::Semaphore {
    static SEMAPHORE: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    SEMAPHORE.get_or_init(|| tokio::sync::Semaphore::new(GLOBAL_CALL_LIMIT))
}

async fn pick_model(clients: &AiClients) -> Option<String> {
    let models = clients.deepai_fetch_models().await.ok()?;
    let ids: Vec<&str> = models
        .iter()
        .map(|model| model.id.as_str())
        .filter(|id| !id.is_empty())
        .collect();
    for id in &ids {
        if id.contains(PREFERRED_MODEL_HINT) {
            return Some(id.to_string());
        }
    }
    ids.first().map(|id| id.to_string())
}

async fn chat(clients: &AiClients, messages: &[Json]) -> Option<String> {
    let model = pick_model(clients).await?;
    let _permit = call_semaphore().acquire().await.ok()?;
    let data = clients
        .deepai_chat_completion(&model, messages, 500, None, None, None)
        .await
        .ok()?;
    let content = data
        .get("choices")?
        .as_arr()?
        .first()?
        .get("message")?
        .get("content")?;
    match content {
        Json::Str(text) => Some(text.clone()),
        Json::Arr(parts) => {
            let text: String = parts
                .iter()
                .filter_map(|part| match part.get("text") {
                    Some(Json::Str(text)) => Some(text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("");
            Some(text)
        }
        _ => None,
    }
}

/// 状態のスナップショット（生成中はロックを持たないための複製）。
struct Snapshot {
    game: JinrouGame,
    ai: AiFillState,
    names: HashMap<u64, String>,
}

fn snapshot(session: &JinrouSession) -> Snapshot {
    Snapshot {
        game: session.with_game(|game| game.clone()),
        ai: session.ai.lock().unwrap().clone(),
        names: session.names.lock().unwrap().clone(),
    }
}

/// 1人の AI への個別コール（Python 版 call_ai）。
async fn call_ai(
    clients: &AiClients,
    snap: &Snapshot,
    player_id: u64,
    scene: &str,
) -> Option<ParsedResponse> {
    let legal = legal_targets(&snap.game, &snap.names, player_id, scene);
    let messages = build_messages(&snap.game, &snap.ai, &snap.names, player_id, scene);
    let text = chat(clients, &messages).await;
    parse_response(text.as_deref(), scene, &legal)
}

// ---------------------------------------------------------------------
// 夜行動（Python 版 _set_seer_action / _set_knight_action /
// ai_night_actions / apply_night_fallbacks）
// ---------------------------------------------------------------------

/// 占い師の夜行動を確定する（ロック済みの状態を受け取る版）。
fn set_seer_action_locked(
    session: &JinrouSession,
    game: &mut JinrouGame,
    ai: &mut AiFillState,
    names: &HashMap<u64, String>,
    seer_id: u64,
    target_id: u64,
) {
    game.night_actions.insert(seer_id, target_id);
    let target_role = game.role_of(target_id);
    let result = if target_role == Some(logic::BIG_WOLF) {
        "白"
    } else {
        target_role.map(logic::uranai_color).unwrap_or("白")
    };
    session
        .review
        .lock()
        .unwrap()
        .divines
        .insert(seer_id, (target_id, result));
    if let Some(private) = ai.private.get_mut(&seer_id) {
        private.divine.push(DivineEntry {
            day: game.day_count,
            target: player_name(names, target_id),
            result: result.to_string(),
        });
    }
}

/// 騎士の夜行動を確定する（ロック済みの状態を受け取る版）。
fn set_knight_action_locked(
    game: &mut JinrouGame,
    ai: &mut AiFillState,
    names: &HashMap<u64, String>,
    knight_id: u64,
    target_id: u64,
) {
    game.night_actions.insert(knight_id, target_id);
    if let Some(private) = ai.private.get_mut(&knight_id) {
        private.guard.push(GuardEntry {
            day: game.day_count,
            target: player_name(names, target_id),
        });
    }
}

/// 多数決の最頻値（同数は先に現れた方。Counter.most_common 相当）。
fn most_common(values: &[u64]) -> Option<u64> {
    let mut best: Option<(u64, usize)> = None;
    for &value in values {
        let count = values.iter().filter(|&&v| v == value).count();
        if best
            .map(|(_, best_count)| count > best_count)
            .unwrap_or(true)
        {
            best = Some((value, count));
        }
    }
    best.map(|(value, _)| value)
}

/// AI 席の夜行動を並列に決める（Python 版 ai_night_actions）。
pub async fn ai_night_actions(session: Arc<JinrouSession>, clients: Arc<AiClients>) {
    let snap = snapshot(&session);
    let actors: Vec<u64> = snap
        .game
        .alive_players
        .iter()
        .copied()
        .filter(|&pid| {
            snap.ai.is_ai(pid)
                && matches!(snap.game.role_of(pid), Some(role) if NIGHT_ROLES.contains(&role))
        })
        .collect();
    if actors.is_empty() {
        return;
    }
    let results = join_all(
        actors
            .iter()
            .map(|&pid| call_ai(&clients, &snap, pid, "night")),
    )
    .await;
    let names = session.names.lock().unwrap().clone();
    let mut game = session.game.lock().unwrap();
    let mut ai = session.ai.lock().unwrap();
    let map = name_map(&game, &names);
    let mut wolf_votes: Vec<u64> = Vec::new();
    let mut wolf_actor_ids: Vec<u64> = Vec::new();
    for (&pid, res) in actors.iter().zip(results) {
        let role = game.role_of(pid);
        if let Some(res) = &res {
            save_memo(&mut ai, pid, res.memo.clone());
        }
        let mut target_id = res
            .as_ref()
            .and_then(|res| res.target_name.as_ref())
            .and_then(|name| name_to_id(&map, name));
        match role {
            Some(logic::WEREWOLF) => {
                wolf_actor_ids.push(pid);
                if target_id.is_none() {
                    let day = game.day_count;
                    record_fallback(&mut ai, day, pid, "night", &names);
                    target_id = fallback_target(&game, &ai, &names, pid, "night");
                }
                if let Some(target) = target_id {
                    wolf_votes.push(target);
                }
            }
            Some(logic::SEER) => {
                if target_id.is_none() {
                    let day = game.day_count;
                    record_fallback(&mut ai, day, pid, "night", &names);
                    target_id = fallback_target(&game, &ai, &names, pid, "night");
                }
                if let Some(target) = target_id {
                    set_seer_action_locked(&session, &mut game, &mut ai, &names, pid, target);
                }
            }
            Some(logic::KNIGHT) => {
                if target_id.is_none() {
                    let day = game.day_count;
                    record_fallback(&mut ai, day, pid, "night", &names);
                    target_id = fallback_target(&game, &ai, &names, pid, "night");
                }
                if let Some(target) = target_id {
                    set_knight_action_locked(&mut game, &mut ai, &names, pid, target);
                }
            }
            _ => {}
        }
    }
    if !wolf_votes.is_empty() && !wolf_actor_ids.is_empty() {
        if let Some(consensus) = most_common(&wolf_votes) {
            game.night_actions.insert(wolf_actor_ids[0], consensus);
        }
    }
}

/// 夜行動が未確定の AI 席を定型処理で埋める（Python 版 apply_night_fallbacks）。
pub fn apply_night_fallbacks(session: &JinrouSession) {
    let names = session.names.lock().unwrap().clone();
    let mut game = session.game.lock().unwrap();
    let mut ai = session.ai.lock().unwrap();
    let alive = game.alive_players.clone();
    let mut wolf_proposals: Vec<u64> = Vec::new();
    for &pid in &alive {
        if !ai.is_ai(pid) || game.night_actions.contains_key(&pid) {
            continue;
        }
        match game.role_of(pid) {
            Some(logic::WEREWOLF) => {
                if let Some(target) = fallback_target(&game, &ai, &names, pid, "night") {
                    wolf_proposals.push(target);
                }
            }
            Some(logic::SEER) => {
                if let Some(target) = fallback_target(&game, &ai, &names, pid, "night") {
                    set_seer_action_locked(session, &mut game, &mut ai, &names, pid, target);
                    let day = game.day_count;
                    record_fallback(&mut ai, day, pid, "night", &names);
                }
            }
            Some(logic::KNIGHT) => {
                if let Some(target) = fallback_target(&game, &ai, &names, pid, "night") {
                    set_knight_action_locked(&mut game, &mut ai, &names, pid, target);
                    let day = game.day_count;
                    record_fallback(&mut ai, day, pid, "night", &names);
                }
            }
            _ => {}
        }
    }
    if !wolf_proposals.is_empty() {
        let first_wolf = alive.iter().copied().find(|&pid| {
            ai.is_ai(pid)
                && game.role_of(pid) == Some(logic::WEREWOLF)
                && !game.night_actions.contains_key(&pid)
        });
        if let (Some(wolf), Some(target)) = (first_wolf, most_common(&wolf_proposals)) {
            game.night_actions.insert(wolf, target);
            let day = game.day_count;
            record_fallback(&mut ai, day, wolf, "night", &names);
        }
    }
}

// ---------------------------------------------------------------------
// 昼議論（Python 版 ai_discussion_round）
// ---------------------------------------------------------------------

/// AI 席の発言を並列生成し、ずらして順に投稿する（Python 版
/// ai_discussion_round）。投稿は議論中だけ行う。
pub async fn ai_discussion_round(
    session: Arc<JinrouSession>,
    clients: Arc<AiClients>,
    http: serenity::Context,
    channel_id: u64,
) {
    let snap = snapshot(&session);
    let actors: Vec<u64> = snap
        .game
        .alive_players
        .iter()
        .copied()
        .filter(|&pid| snap.ai.is_ai(pid))
        .collect();
    if actors.is_empty() {
        return;
    }
    let results = join_all(
        actors
            .iter()
            .map(|&pid| call_ai(&clients, &snap, pid, "discussion")),
    )
    .await;
    let channel = serenity::ChannelId::new(channel_id);
    for (&pid, res) in actors.iter().zip(results) {
        if !session.with_game(|game| game.is_running) {
            return;
        }
        let name = snap
            .ai
            .players
            .get(&pid)
            .map(|info| info.name.clone())
            .unwrap_or_else(|| player_name(&snap.names, pid));
        let speech = match &res {
            Some(res) => {
                {
                    let mut ai = session.ai.lock().unwrap();
                    save_memo(&mut ai, pid, res.memo.clone());
                }
                let mut speech = res.speech.clone().unwrap_or_else(|| {
                    let mut rng = rand::thread_rng();
                    fallback_speech(&snap.game, &snap.ai, &snap.names, pid, &mut rng)
                });
                if let Some(claim) = &res.claim {
                    if !speech.contains(claim.as_str()) {
                        speech = trunc_chars(&format!("{speech} {claim}"), SPEECH_MAX_CHARS + 40);
                    }
                    let mut ai = session.ai.lock().unwrap();
                    ai.claims.push(AiClaim {
                        name: name.clone(),
                        claim: claim.clone(),
                    });
                }
                speech
            }
            None => {
                let day = session.with_game(|game| game.day_count);
                {
                    let names = session.names.lock().unwrap().clone();
                    let mut ai = session.ai.lock().unwrap();
                    record_fallback(&mut ai, day, pid, "discussion", &names);
                }
                let mut rng = rand::thread_rng();
                fallback_speech(&snap.game, &snap.ai, &snap.names, pid, &mut rng)
            }
        };
        {
            let mut ai = session.ai.lock().unwrap();
            ai.public_log.push(AiLogEntry {
                name: name.clone(),
                text: speech.clone(),
            });
        }
        let in_discussion = session.with_game(|game| game.in_discussion);
        if in_discussion {
            let _ = channel
                .send_message(
                    &http,
                    CreateMessage::new().content(format!("🤖{name}：{speech}")),
                )
                .await;
            tokio::time::sleep(Duration::from_millis(2500)).await;
        }
    }
}

// ---------------------------------------------------------------------
// 投票（Python 版 ai_votes / apply_vote_fallbacks）
// ---------------------------------------------------------------------

/// AI 席の投票先を並列に決める（Python 版 ai_votes）。
pub async fn ai_votes(session: Arc<JinrouSession>, clients: Arc<AiClients>) {
    let snap = snapshot(&session);
    let actors: Vec<u64> = snap
        .game
        .alive_players
        .iter()
        .copied()
        .filter(|&pid| snap.ai.is_ai(pid))
        .collect();
    if actors.is_empty() {
        return;
    }
    let results = join_all(
        actors
            .iter()
            .map(|&pid| call_ai(&clients, &snap, pid, "vote")),
    )
    .await;
    let names = session.names.lock().unwrap().clone();
    let mut game = session.game.lock().unwrap();
    let mut ai = session.ai.lock().unwrap();
    let map = name_map(&game, &names);
    for (&pid, res) in actors.iter().zip(results) {
        if let Some(res) = &res {
            save_memo(&mut ai, pid, res.memo.clone());
        }
        let mut target_id = res
            .as_ref()
            .and_then(|res| res.target_name.as_ref())
            .and_then(|name| name_to_id(&map, name));
        if target_id.is_none() {
            let day = game.day_count;
            record_fallback(&mut ai, day, pid, "vote", &names);
            target_id = fallback_target(&game, &ai, &names, pid, "vote");
        }
        if let Some(target) = target_id {
            game.voted_count.insert(pid, target.to_string());
        }
    }
}

/// 投票が未確定の AI 席を定型処理で埋める（Python 版 apply_vote_fallbacks）。
pub fn apply_vote_fallbacks(session: &JinrouSession) {
    let names = session.names.lock().unwrap().clone();
    let mut game = session.game.lock().unwrap();
    let mut ai = session.ai.lock().unwrap();
    let alive = game.alive_players.clone();
    for &pid in &alive {
        if !ai.is_ai(pid) || game.voted_count.contains_key(&pid) {
            continue;
        }
        if let Some(target) = fallback_target(&game, &ai, &names, pid, "vote") {
            game.voted_count.insert(pid, target.to_string());
            let day = game.day_count;
            record_fallback(&mut ai, day, pid, "vote", &names);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng as _;

    fn test_snapshot() -> (JinrouGame, AiFillState, HashMap<u64, String>) {
        let mut game = JinrouGame::new();
        game.players = vec![11, 12, 13];
        game.alive_players = vec![11, 12, 13];
        game.roles.insert(11, logic::WEREWOLF);
        game.roles.insert(12, logic::SEER);
        game.roles.insert(13, logic::VILLAGER);
        game.day_count = 1;
        let mut ai = AiFillState::default();
        ai.players.insert(
            11,
            AiPlayerInfo {
                name: "ルル".to_string(),
                style: "論理派".to_string(),
                tone: "冷静".to_string(),
                strength: "強".to_string(),
            },
        );
        ai.private.insert(11, AiPrivate::default());
        let names: HashMap<u64, String> = [
            (11, "ルル".to_string()),
            (12, "花子".to_string()),
            (13, "太郎".to_string()),
        ]
        .into_iter()
        .collect();
        (game, ai, names)
    }

    #[test]
    fn context_isolates_private_info() {
        let (game, ai, names) = test_snapshot();
        let ctx = build_context(&game, &ai, &names, 11, "night");
        // 自分の役職は self に入る。占い師の私的結果（divine）は他人の
        // 文脈には入らない（ここでは自分の divine も空）。
        let self_part = ctx.get("self").expect("self");
        assert_eq!(self_part.get("role"), Some(&Json::Str("人狼".to_string())));
        assert_eq!(
            self_part.get("divine_results"),
            Some(&Json::Arr(Vec::new()))
        );
        // 人狼の legal_targets は人狼以外（自分以外）だけ。
        let legal = legal_targets(&game, &names, 11, "night");
        assert_eq!(legal, vec!["花子".to_string(), "太郎".to_string()]);
        // 相方がいなければ wolf_partners は空。
        assert_eq!(self_part.get("wolf_partners"), Some(&Json::Arr(Vec::new())));
    }

    #[test]
    fn parse_response_validates_target() {
        let legal = vec!["花子".to_string(), "太郎".to_string()];
        let ok = parse_response(
            Some("```json\n{\"target_name\": \"花子\", \"memo\": \"x\"}\n```"),
            "vote",
            &legal,
        );
        assert_eq!(ok.and_then(|res| res.target_name), Some("花子".to_string()));
        // 候補に無い名前は応答全体を不正にする。
        assert!(parse_response(Some("{\"target_name\": \"幽霊\"}"), "vote", &legal).is_none());
        // 議論では speech が必須。
        assert!(parse_response(Some("{\"memo\": \"x\"}"), "discussion", &legal).is_none());
        let speech = parse_response(
            Some("{\"speech\": \"花子さんが怪しい\"}"),
            "discussion",
            &legal,
        );
        assert_eq!(
            speech.and_then(|res| res.speech),
            Some("花子さんが怪しい".to_string())
        );
    }

    #[test]
    fn fallback_target_rules() {
        let (game, mut ai, names) = test_snapshot();
        // 占い師の定型: 占い履歴が無ければ生存順の最初の他人。
        assert_eq!(fallback_target(&game, &ai, &names, 12, "night"), Some(11));
        // 人狼の定型: CO が無ければ疑われ度合い（全員0）で候補順の最初。
        assert_eq!(fallback_target(&game, &ai, &names, 11, "night"), Some(12));
        // 占い師 CO があれば人狼はそちらを狙う。
        ai.claims.push(AiClaim {
            name: "太郎".to_string(),
            claim: "占い師CO".to_string(),
        });
        assert_eq!(fallback_target(&game, &ai, &names, 11, "night"), Some(13));
    }

    #[test]
    fn preset_roles_cover_all_players() {
        let (mut game, _ai, _names) = test_snapshot();
        game.players = vec![1, 2, 3, 4, 5, 6, 7];
        // スナップショットの旧プレイヤー分の役職を引き継がない
        // （原本でも配布は新規ゲームの空の roles に対して行われる）。
        game.roles.clear();
        game.display_roles.clear();
        game.ura_reveal_triggers.clear();
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        assign_preset_roles(&mut game, &mut rng);
        assert_eq!(game.roles.len(), 7);
        let wolves = game
            .roles
            .values()
            .filter(|&&r| r == logic::WEREWOLF)
            .count();
        assert_eq!(wolves, 2);
    }
}
