//! AI TRPG の GM 層のうち、純粋ロジック部分。
//!
//! 元: core/game/trpg/gm.py
//!
//! GM は構造化 JSON だけを返し、状態変更は提案に留まる（適用は
//! session.apply_deltas のホワイトリスト検証を通る）。秘密情報（NPC の
//! secret、未開示の手がかり）は、開示条件を満たすまで GM への文脈にも
//! 含めない。
//!
//! 対象外（配線側の責務）: モデル選択と LLM 呼び出しそのもの
//! （`_pick_model` / `_chat` / `generate_scenario` / `resolve_turn` の
//! 非同期実行部）。ここでは応答テキストを受け取った後の解釈
//! （parse_gm_json と正規化）と、文脈・定型解決の構築だけを移植する。

use super::json::{
    dump_json, int_map_to_json, obj, parse_json_str, py_str, py_truthy, trunc_chars, Json,
};
use super::packs::{get_pack, Pack};
use super::session::{CheckResult, Declaration, TrpgSession};

/// GM 既定モデルの優先ヒント（モデル選択は配線側。定数だけ写す）。
pub const PREFERRED_MODEL_HINT: &str = "claude-haiku";
/// narration の上限字数。
pub const MAX_NARRATION: usize = 1200;

/// GM の応答から JSON オブジェクトを取り出す（コードフェンス・前置きを許容）。
/// オブジェクトでない・壊れている場合は None。
pub fn parse_gm_json(text: Option<&str>) -> Option<Json> {
    let text = text?;
    if text.is_empty() {
        return None;
    }
    // Python 版は re.sub(r"```(?:json)?", "", text) でフェンスを除く。
    let stripped = text.replace("```json", "").replace("```", "");
    let start = stripped.find('{')?;
    let end = stripped.rfind('}')?;
    if end <= start {
        return None;
    }
    let data = parse_json_str(&stripped[start..=end])?;
    match data {
        Json::Obj(_) => Some(data),
        _ => None,
    }
}

/// 正規化済みの GM 解決（resolve_turn が返す dict の型付き表現）。
/// npc_lines / check_requests / reveals / deltas は生の JSON のまま持ち、
/// 検証は session 側（set_pending_checks / apply_deltas / reveal）が担う。
#[derive(Debug, Clone, PartialEq)]
pub struct GmResolution {
    pub narration: String,
    pub npc_lines: Vec<Json>,
    pub check_requests: Vec<Json>,
    pub reveals: Vec<Json>,
    pub deltas: Vec<Json>,
    pub ended: bool,
    pub epilogue: Option<Json>,
}

/// resolve_turn の後処理: パース済み JSON を検証・正規化する。
/// narration キーが無ければ None（呼び出し側が定型解決に落とす）。
pub fn normalize_resolution(data: &Json) -> Option<GmResolution> {
    if data.as_obj().is_none() || data.get("narration").is_none() {
        return None;
    }
    let narration = match data.get("narration") {
        Some(v) if py_truthy(Some(v)) => trunc_chars(&py_str(v), MAX_NARRATION),
        _ => String::new(),
    };
    let list = |key: &str| -> Vec<Json> {
        match data.get(key).and_then(|v| v.as_arr()) {
            Some(items) => items.clone(),
            None => Vec::new(),
        }
    };
    Some(GmResolution {
        narration,
        npc_lines: list("npc_lines"),
        check_requests: list("check_requests"),
        reveals: list("reveals"),
        deltas: list("deltas"),
        ended: py_truthy(data.get("ended")),
        epilogue: data.get("epilogue").cloned(),
    })
}

/// シナリオ生成プロンプト用の文脈（`_scenario_context`）。
/// include_secrets の時だけ NPC の secret を含める。
pub fn scenario_context(pack: &Pack, include_secrets: bool) -> Json {
    let scenario = &pack.scenario;
    let npcs = scenario
        .npcs
        .iter()
        .map(|npc| {
            let mut pairs = vec![
                ("name".to_string(), Json::Str(npc.name.clone())),
                (
                    "personality".to_string(),
                    Json::Str(npc.personality.clone()),
                ),
                ("knows".to_string(), Json::Str(npc.knows.clone())),
            ];
            if include_secrets {
                pairs.push(("secret".to_string(), Json::Str(npc.secret.clone())));
            }
            Json::Obj(pairs)
        })
        .collect();
    obj(vec![
        ("title", Json::Str(scenario.title.clone())),
        ("premise", Json::Str(scenario.premise.clone())),
        ("handout", Json::Str(scenario.handout.clone())),
        (
            "locations",
            Json::Arr(scenario.locations.iter().cloned().map(Json::Str).collect()),
        ),
        ("npcs", Json::Arr(npcs)),
        (
            "endings",
            Json::Arr(scenario.endings.iter().cloned().map(Json::Str).collect()),
        ),
    ])
}

/// チャットメッセージ（role / content）。
#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// シーン解決のメッセージ列を構築する（`build_resolve_messages`）。
/// 未開示の手がかりと NPC の秘密は、解禁済みの分だけ文脈に入れる
/// （locked 側は gate の説明だけを渡す）。
pub fn build_resolve_messages(
    session: &TrpgSession,
    declarations: &[Declaration],
    check_results: &[CheckResult],
) -> Vec<ChatMessage> {
    let pack = get_pack(&session.pack_id);
    let scenario = &session.scenario;
    let revealed_clues: Vec<Json> = scenario
        .clues
        .iter()
        .filter(|c| session.revealed.contains(&c.id))
        .map(|c| c.to_json())
        .collect();
    let locked_clue_gates: Vec<Json> = scenario
        .clues
        .iter()
        .filter(|c| !session.revealed.contains(&c.id))
        .map(|c| {
            obj(vec![
                ("id", Json::Str(c.id.clone())),
                ("gate", Json::Str(c.gate.clone())),
            ])
        })
        .collect();
    let npcs: Vec<Json> = scenario
        .npcs
        .iter()
        .map(|npc| {
            obj(vec![
                ("name", Json::Str(npc.name.clone())),
                ("personality", Json::Str(npc.personality.clone())),
                ("knows", Json::Str(npc.knows.clone())),
            ])
        })
        .collect();
    let party: Vec<Json> = session
        .characters
        .iter()
        .map(|(uid, character)| {
            let mut pairs = vec![
                ("user_id".to_string(), Json::Int(*uid)),
                ("name".to_string(), Json::Str(character.name.clone())),
                (
                    "occupation".to_string(),
                    Json::Str(character.occupation.clone()),
                ),
                ("hp".to_string(), Json::Int(character.hp)),
                ("max_hp".to_string(), Json::Int(character.max_hp)),
                ("skills".to_string(), int_map_to_json(&character.skills)),
                (
                    "abilities".to_string(),
                    int_map_to_json(&character.abilities),
                ),
                (
                    "items".to_string(),
                    Json::Arr(character.items.iter().cloned().map(Json::Str).collect()),
                ),
            ];
            if let Some(mental) = character.mental {
                pairs.push(("mental".to_string(), Json::Int(mental)));
            }
            Json::Obj(pairs)
        })
        .collect();
    let recent_log = &session.log[session.log.len().saturating_sub(8)..];
    let system_prompt = format!(
        "あなたは TRPG のゲームマスターです。{}プレイヤーの宣言と、コードが確定した判定結果（事実として覆せない）を受けて、場面の結果を語ってください。出力は JSON のみ。キーは narration（描写と結果、1200字以内）, npc_lines（[{{name, line}}]), check_requests（[{{user_id, skill, modifier, require_hard, reason}}]、必要な時だけ最大で人数分）, reveals（開示条件を満たした手がかりの id の配列）, deltas（[{{type: hp|mental|item|flag|scene, user_id, amount, item, remove, name, value}}]、必要な時だけ）, ended（bool）, epilogue（ended の時だけ）。判定の成否は自分で決めず、必ず check_requests でプレイヤーに振らせてください。秘密は、プレイヤーの行動が gate を満たした時だけ reveals に入れてください。",
        pack.tone
    );
    let context = obj(vec![
        (
            "scenario",
            obj(vec![
                ("title", Json::Str(scenario.title.clone())),
                ("premise", Json::Str(scenario.premise.clone())),
                (
                    "locations",
                    Json::Arr(scenario.locations.iter().cloned().map(Json::Str).collect()),
                ),
                ("npcs", Json::Arr(npcs)),
                ("revealed_clues", Json::Arr(revealed_clues)),
                ("locked_clue_gates", Json::Arr(locked_clue_gates)),
                (
                    "endings",
                    Json::Arr(scenario.endings.iter().cloned().map(Json::Str).collect()),
                ),
            ]),
        ),
        ("scene", Json::Str(session.scene.clone())),
        ("round", Json::Int(session.round)),
        ("party", Json::Arr(party)),
        (
            "flags",
            Json::Obj(
                session
                    .flags
                    .iter()
                    .map(|(k, v)| (k.clone(), Json::Bool(*v)))
                    .collect(),
            ),
        ),
        (
            "recent_log",
            Json::Arr(recent_log.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "declarations",
            Json::Arr(declarations.iter().map(|d| d.to_json()).collect()),
        ),
        (
            "check_results",
            Json::Arr(check_results.iter().map(|r| r.to_json()).collect()),
        ),
    ]);
    vec![
        ChatMessage {
            role: "system".to_string(),
            content: system_prompt,
        },
        ChatMessage {
            role: "user".to_string(),
            content: dump_json(&context),
        },
    ]
}

/// AI が使えない時の定型解決（進行は止めない）。
pub fn fallback_resolution(session: &TrpgSession, declarations: &[Declaration]) -> GmResolution {
    let names = if declarations.is_empty() {
        "一行".to_string()
    } else {
        declarations
            .iter()
            .map(|d| d.name.clone())
            .collect::<Vec<_>>()
            .join("、")
    };
    GmResolution {
        narration: format!(
            "{}の行動で、{}の状況は少しずつ動き始めた。手がかりはまだ奥にありそうだ。次の行動を宣言してほしい。",
            names, session.scene
        ),
        npc_lines: Vec::new(),
        check_requests: Vec::new(),
        reveals: Vec::new(),
        deltas: Vec::new(),
        ended: false,
        epilogue: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::trpg::json::parse_json_str;
    use crate::logic::game::trpg::packs::get_pack;
    use crate::logic::game::trpg::session::TrpgSession;
    use crate::logic::game::trpg::system::create_character;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn sample_session() -> TrpgSession {
        let mut rng = StdRng::seed_from_u64(1);
        let pack = get_pack("modern_horror");
        let abilities: Vec<(String, i64)> = [
            ("筋力", 60),
            ("敏捷", 55),
            ("体力", 45),
            ("知力", 70),
            ("精神", 50),
            ("魅力", 40),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
        let sato = create_character(
            "佐藤",
            "看護師",
            "",
            pack,
            &["第六感"],
            Some(&abilities),
            &mut rng,
        );
        let mut session = TrpgSession::new(
            999,
            Some(555),
            111,
            pack,
            pack.scenario.clone(),
            vec![(111, sato)],
        );
        session.add_declaration(111, "周りを見回す");
        session.scene = "音楽室".to_string();
        session
    }

    #[test]
    fn parse_gm_json_oracle() {
        // Python オラクル（gm.parse_gm_json の実測）。
        assert_eq!(
            parse_gm_json(Some(r#"{"a": 1}"#)),
            parse_json_str(r#"{"a": 1}"#)
        );
        assert_eq!(
            parse_gm_json(Some(
                "前置き\n```json\n{\"narration\": \"x\", \"ended\": true}\n```\n後書き"
            )),
            parse_json_str(r#"{"narration": "x", "ended": true}"#)
        );
        assert_eq!(
            parse_gm_json(Some("```\n{\"a\": [1, 2]}\n```")),
            parse_json_str(r#"{"a": [1, 2]}"#)
        );
        assert_eq!(parse_gm_json(Some("no json here")), None);
        assert_eq!(parse_gm_json(Some("")), None);
        assert_eq!(parse_gm_json(None), None);
        assert_eq!(parse_gm_json(Some("[1,2]")), None);
        assert_eq!(parse_gm_json(Some(r#"{"a": }"#)), None);
        assert_eq!(
            parse_gm_json(Some(r#"text {"b": 2} tail"#)),
            parse_json_str(r#"{"b": 2}"#)
        );
    }

    #[test]
    fn scenario_context_secrets() {
        // Python オラクル: secret は include_secrets の時だけ、かつ
        // キー順は title, premise, handout, locations, npcs, endings。
        let pack = get_pack("modern_horror");
        let public = scenario_context(pack, false);
        let npcs = public.get("npcs").unwrap().as_arr().unwrap();
        assert!(npcs[0].get("secret").is_none());
        assert_eq!(
            npcs[0].get("knows").unwrap().as_str(),
            Some("旧校舎では数を数える声が聞こえるという噂")
        );
        let secret = scenario_context(pack, true);
        let npcs = secret.get("npcs").unwrap().as_arr().unwrap();
        assert_eq!(
            npcs[0].get("secret").unwrap().as_str(),
            Some("昔、旧校舎で転落事故があったこと")
        );
        let keys: Vec<&str> = public
            .as_obj()
            .unwrap()
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(
            keys,
            [
                "title",
                "premise",
                "handout",
                "locations",
                "npcs",
                "endings"
            ]
        );
    }

    #[test]
    fn build_resolve_messages_oracle() {
        // Python オラクル: システムプロンプトは完全一致、文脈は JSON として一致。
        let session = sample_session();
        let messages = build_resolve_messages(&session, &session.declarations, &[]);
        assert_eq!(messages[0].role, "system");
        assert_eq!(
            messages[0].content,
            "あなたは TRPG のゲームマスターです。現代日本の日常に忍び寄る怪異。語りは静かに不穏に、説明しすぎない。プレイヤーの宣言と、コードが確定した判定結果（事実として覆せない）を受けて、場面の結果を語ってください。出力は JSON のみ。キーは narration（描写と結果、1200字以内）, npc_lines（[{name, line}]), check_requests（[{user_id, skill, modifier, require_hard, reason}]、必要な時だけ最大で人数分）, reveals（開示条件を満たした手がかりの id の配列）, deltas（[{type: hp|mental|item|flag|scene, user_id, amount, item, remove, name, value}]、必要な時だけ）, ended（bool）, epilogue（ended の時だけ）。判定の成否は自分で決めず、必ず check_requests でプレイヤーに振らせてください。秘密は、プレイヤーの行動が gate を満たした時だけ reveals に入れてください。"
        );
        assert_eq!(messages[1].role, "user");
        let context = parse_json_str(&messages[1].content).unwrap();
        let scenario = context.get("scenario").unwrap();
        // 未開示の手がかりは gate だけ、本文は入れない。
        let gates = scenario.get("locked_clue_gates").unwrap().as_arr().unwrap();
        assert_eq!(gates.len(), 2);
        assert!(gates[0].get("text").is_none());
        assert_eq!(
            scenario
                .get("revealed_clues")
                .unwrap()
                .as_arr()
                .unwrap()
                .len(),
            0
        );
        // NPC の secret は文脈に入れない。
        let npcs = scenario.get("npcs").unwrap().as_arr().unwrap();
        assert!(npcs[0].get("secret").is_none());
        let party = context.get("party").unwrap().as_arr().unwrap();
        assert_eq!(party[0].get("mental"), Some(&Json::Int(50)));
        assert_eq!(context.get("scene").unwrap().as_str(), Some("音楽室"));
        // 開示後は revealed_clues に本文が入り、locked から消える。
        let mut session2 = sample_session();
        session2.reveal(&["count".to_string()]);
        let messages2 = build_resolve_messages(&session2, &[], &[]);
        let context2 = parse_json_str(&messages2[1].content).unwrap();
        let scenario2 = context2.get("scenario").unwrap();
        let revealed = scenario2.get("revealed_clues").unwrap().as_arr().unwrap();
        assert_eq!(revealed.len(), 1);
        assert_eq!(
            revealed[0].get("text").unwrap().as_str(),
            Some("数える声は、人数を数えている。数え終わると何かが起きる")
        );
        assert_eq!(
            scenario2
                .get("locked_clue_gates")
                .unwrap()
                .as_arr()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn fallback_resolution_oracle() {
        // Python オラクル: 宣言者の名前を連ね、空なら「一行」。
        let session = sample_session();
        let res = fallback_resolution(&session, &session.declarations);
        assert_eq!(
            res.narration,
            "佐藤の行動で、音楽室の状況は少しずつ動き始めた。手がかりはまだ奥にありそうだ。次の行動を宣言してほしい。"
        );
        assert!(!res.ended);
        let res = fallback_resolution(&session, &[]);
        assert_eq!(
            res.narration,
            "一行の行動で、音楽室の状況は少しずつ動き始めた。手がかりはまだ奥にありそうだ。次の行動を宣言してほしい。"
        );
    }

    #[test]
    fn normalize_resolution_rules() {
        // narration が無ければ None（定型解決に落とす）。
        assert!(normalize_resolution(&parse_json_str(r#"{"ended": true}"#).unwrap()).is_none());
        assert!(normalize_resolution(&parse_json_str(r#"[1]"#).unwrap()).is_none());
        let data = parse_json_str(
            r#"{"narration": "語り", "npc_lines": "壊れている", "check_requests": [], "ended": 1, "epilogue": "終わり"}"#,
        )
        .unwrap();
        let res = normalize_resolution(&data).unwrap();
        assert_eq!(res.narration, "語り");
        assert!(res.npc_lines.is_empty()); // 配列でないものは既定値に落とす
        assert!(res.ended); // 1 は真
        assert_eq!(res.epilogue, Some(Json::Str("終わり".to_string())));
        // narration は1200字で切る。
        let long = format!("{{\"narration\": \"{}\"}}", "あ".repeat(1500));
        let res = normalize_resolution(&parse_json_str(&long).unwrap()).unwrap();
        assert_eq!(res.narration.chars().count(), 1200);
    }
}
