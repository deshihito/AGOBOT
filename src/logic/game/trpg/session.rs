//! AI TRPG のセッション状態（コードが正を持つ、Discord 非依存）。
//!
//! 元: core/game/trpg/session.py
//!
//! 状態は全て JSON 化でき、game_restore にそのまま載る。
//! LLM はここにある事実（HP・判定結果・開示済み情報）を覆せない。
//!
//! Python 版との表現の差分:
//! - characters の dict（文字列キー）は挿入順を保つ `Vec<(i64, Character)>`。
//! - 宣言・判定要求・判定結果・フラグは型付き構造体にしたが、GM から
//!   届く生の dict（判定要求・状態変更デルタ）は検証ロジック自体が仕様
//!   なので `Json` のまま受けて Python 版どおりに検証する。
//! - Python 版は modifier の変換不能値で例外になるが、こちらは 0 に倒す
//!   （防御的差分。GM の壊れた出力でセッションを落とさないため）。

use rand::Rng;

use super::json::{obj, py_int, py_str, py_truthy, trunc_chars, Json};
use super::packs::{Pack, Scenario};
use super::system::{is_success, roll_d100, success_level, Character, Level};

/// セッションの最大人数。
pub const MAX_PLAYERS: usize = 4;

/// セッションの段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Playing,
    Ended,
}

impl Phase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Phase::Playing => "playing",
            Phase::Ended => "ended",
        }
    }

    pub fn from_key(s: &str) -> Phase {
        match s {
            "ended" => Phase::Ended,
            _ => Phase::Playing,
        }
    }
}

/// プレイヤーの宣言（行動・発言）。
#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub user_id: i64,
    pub name: String,
    pub text: String,
}

impl Declaration {
    pub fn to_json(&self) -> Json {
        obj(vec![
            ("user_id", Json::Int(self.user_id)),
            ("name", Json::Str(self.name.clone())),
            ("text", Json::Str(self.text.clone())),
        ])
    }
}

/// GM が要求した判定（検証済み）。
#[derive(Debug, Clone, PartialEq)]
pub struct CheckRequest {
    pub user_id: i64,
    pub skill: String,
    /// -50〜50 に丸めた修正値。
    pub modifier: i64,
    pub require_hard: bool,
    pub reason: String,
}

impl CheckRequest {
    pub fn to_json(&self) -> Json {
        obj(vec![
            ("user_id", Json::Int(self.user_id)),
            ("skill", Json::Str(self.skill.clone())),
            ("modifier", Json::Int(self.modifier)),
            ("require_hard", Json::Bool(self.require_hard)),
            ("reason", Json::Str(self.reason.clone())),
        ])
    }

    pub fn from_json(value: &Json) -> Option<CheckRequest> {
        Some(CheckRequest {
            user_id: value.get("user_id").and_then(py_int)?,
            skill: value
                .get("skill")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            modifier: value.get("modifier").and_then(py_int).unwrap_or(0),
            require_hard: py_truthy(value.get("require_hard")),
            reason: value
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        })
    }
}

/// コードが確定した判定結果。
#[derive(Debug, Clone, PartialEq)]
pub struct CheckResult {
    pub user_id: i64,
    pub skill: String,
    pub modifier: i64,
    pub require_hard: bool,
    pub reason: String,
    pub name: String,
    /// 技能・能力値そのものの値。
    pub base: i64,
    /// 修正を入れて 1〜99 に丸めた実効値。
    pub effective: i64,
    pub roll: i64,
    pub level: Level,
    pub success: bool,
}

impl CheckResult {
    pub fn level_label(&self) -> &'static str {
        self.level.label()
    }

    pub fn to_json(&self) -> Json {
        obj(vec![
            ("user_id", Json::Int(self.user_id)),
            ("skill", Json::Str(self.skill.clone())),
            ("modifier", Json::Int(self.modifier)),
            ("require_hard", Json::Bool(self.require_hard)),
            ("reason", Json::Str(self.reason.clone())),
            ("name", Json::Str(self.name.clone())),
            ("base", Json::Int(self.base)),
            ("effective", Json::Int(self.effective)),
            ("roll", Json::Int(self.roll)),
            ("level", Json::Str(self.level.as_str().to_string())),
            ("level_label", Json::Str(self.level.label().to_string())),
            ("success", Json::Bool(self.success)),
        ])
    }

    pub fn from_json(value: &Json) -> Option<CheckResult> {
        let level = value
            .get("level")
            .and_then(|v| v.as_str())
            .and_then(Level::from_key)?;
        Some(CheckResult {
            user_id: value.get("user_id").and_then(py_int)?,
            skill: value
                .get("skill")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            modifier: value.get("modifier").and_then(py_int).unwrap_or(0),
            require_hard: py_truthy(value.get("require_hard")),
            reason: value
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            name: value
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            base: value.get("base").and_then(py_int).unwrap_or(0),
            effective: value.get("effective").and_then(py_int).unwrap_or(0),
            roll: value.get("roll").and_then(py_int).unwrap_or(0),
            level,
            success: py_truthy(value.get("success")),
        })
    }
}

/// セッション状態。
#[derive(Debug, Clone, PartialEq)]
pub struct TrpgSession {
    pub channel_id: i64,
    pub thread_id: Option<i64>,
    pub host_id: i64,
    pub pack_id: String,
    pub pack: Pack,
    pub scenario: Scenario,
    /// 参加者（user_id → キャラシート、挿入順）。
    pub characters: Vec<(i64, Character)>,
    pub phase: Phase,
    pub scene: String,
    pub round: i64,
    pub declarations: Vec<Declaration>,
    pub pending_checks: Vec<CheckRequest>,
    pub check_results: Vec<CheckResult>,
    /// 開示済み手がかり id。
    pub revealed: Vec<String>,
    pub flags: Vec<(String, bool)>,
    /// 直近の出来事の要約行。
    pub log: Vec<String>,
    pub resolving: bool,
}

impl TrpgSession {
    pub fn new(
        channel_id: i64,
        thread_id: Option<i64>,
        host_id: i64,
        pack: &Pack,
        scenario: Scenario,
        characters: Vec<(i64, Character)>,
    ) -> TrpgSession {
        // Python 版は locations が空リストだと IndexError になる。こちらは
        // 既定の「導入」に倒す（防御的差分）。
        let scene = scenario
            .locations
            .first()
            .cloned()
            .unwrap_or_else(|| "導入".to_string());
        TrpgSession {
            channel_id,
            thread_id,
            host_id,
            pack_id: pack.id.clone(),
            pack: pack.clone(),
            scenario,
            characters,
            phase: Phase::Playing,
            scene,
            round: 0,
            declarations: Vec::new(),
            pending_checks: Vec::new(),
            check_results: Vec::new(),
            revealed: Vec::new(),
            flags: Vec::new(),
            log: Vec::new(),
            resolving: false,
        }
    }

    pub fn player_ids(&self) -> Vec<i64> {
        self.characters.iter().map(|(uid, _)| *uid).collect()
    }

    pub fn character_of(&self, user_id: i64) -> Option<&Character> {
        self.characters
            .iter()
            .find(|(uid, _)| *uid == user_id)
            .map(|(_, c)| c)
    }

    pub fn character_of_mut(&mut self, user_id: i64) -> Option<&mut Character> {
        self.characters
            .iter_mut()
            .find(|(uid, _)| *uid == user_id)
            .map(|(_, c)| c)
    }

    // ------------------------------------------------------------------
    /// 宣言を受け付ける。進行中でない・参加者でない・空・`//` 始まり
    /// （キャラ外発言）は受け付けない。
    pub fn add_declaration(&mut self, user_id: i64, text: &str) -> bool {
        if self.phase != Phase::Playing {
            return false;
        }
        let Some(character) = self.character_of(user_id) else {
            return false;
        };
        let text = text.trim();
        if text.is_empty() || text.starts_with("//") {
            return false;
        }
        let name = character.name.clone();
        self.declarations.push(Declaration {
            user_id,
            name,
            text: trunc_chars(text, 1000),
        });
        true
    }

    // ------------------------------------------------------------------
    /// GM の判定要求を検証して pending に積む（存在しない技能・対象は落とす）。
    /// pending は丸ごと差し替える。受け付けた要求を返す。
    pub fn set_pending_checks(&mut self, requests: &[Json]) -> Vec<CheckRequest> {
        let mut accepted = Vec::new();
        for req in requests {
            if req.as_obj().is_none() {
                continue;
            }
            let Some(user_id) = req.get("user_id").and_then(py_int) else {
                continue;
            };
            let Some(character) = self.character_of(user_id) else {
                continue;
            };
            let skill = match req.get("skill") {
                Some(v) if py_truthy(Some(v)) => py_str(v),
                _ => String::new(),
            };
            if character.skill(&skill).is_none() && character.ability(&skill).is_none() {
                continue;
            }
            // Python 版は `int(req.get("modifier") or 0)`（変換不能なら例外）。
            // こちらは 0 に倒して取りこぼさない。
            let modifier = match req.get("modifier") {
                Some(v) if py_truthy(Some(v)) => py_int(v).unwrap_or(0),
                _ => 0,
            }
            .clamp(-50, 50);
            let reason = match req.get("reason") {
                Some(v) if py_truthy(Some(v)) => trunc_chars(&py_str(v), 100),
                _ => String::new(),
            };
            accepted.push(CheckRequest {
                user_id,
                skill,
                modifier,
                require_hard: py_truthy(req.get("require_hard")),
                reason,
            });
        }
        self.pending_checks = accepted.clone();
        accepted
    }

    /// 本人の pending 判定を1件振り、結果をコードが確定する。
    pub fn roll_pending_check(&mut self, user_id: i64, rng: &mut impl Rng) -> Option<CheckResult> {
        let index = self
            .pending_checks
            .iter()
            .position(|check| check.user_id == user_id)?;
        let check = self.pending_checks[index].clone();
        let character = self.character_of(user_id)?;
        // 技能に無ければ能力値、それも無ければ 0（検証で技能/能力値の
        // どちらかには存在することが保証されている）。
        let base = character
            .skill(&check.skill)
            .or_else(|| character.ability(&check.skill))
            .unwrap_or(0);
        let effective = (base + check.modifier).clamp(1, 99);
        let roll = roll_d100(rng);
        let level = success_level(roll, effective, check.require_hard);
        let result = CheckResult {
            user_id: check.user_id,
            skill: check.skill.clone(),
            modifier: check.modifier,
            require_hard: check.require_hard,
            reason: check.reason.clone(),
            name: character.name.clone(),
            base,
            effective,
            roll,
            level,
            success: is_success(level),
        };
        self.pending_checks.remove(index);
        self.log.push(format!(
            "判定: {} の{} {}→{}",
            result.name,
            check.skill,
            roll,
            level.label()
        ));
        self.check_results.push(result.clone());
        Some(result)
    }

    // ------------------------------------------------------------------
    /// GM の状態変更提案をホワイトリスト検証して適用する。適用行を返す。
    pub fn apply_deltas(&mut self, deltas: &[Json]) -> Vec<String> {
        let mut applied = Vec::new();
        for delta in deltas {
            if delta.as_obj().is_none() {
                continue;
            }
            let kind = delta.get("type").and_then(|v| v.as_str()).unwrap_or("");
            match kind {
                "hp" | "mental" => {
                    let (Some(user_id), Some(raw_amount)) = (
                        delta.get("user_id").and_then(py_int),
                        delta.get("amount").and_then(py_int),
                    ) else {
                        continue;
                    };
                    let amount = raw_amount.clamp(-20, 20);
                    let Some(character) = self.character_of_mut(user_id) else {
                        continue;
                    };
                    if kind == "hp" {
                        character.hp = (character.hp + amount).clamp(0, character.max_hp);
                        applied.push(format!(
                            "{} の HP {:+}（{}/{}）",
                            character.name, amount, character.hp, character.max_hp
                        ));
                    } else if let (Some(mental), Some(max_mental)) =
                        (character.mental, character.max_mental)
                    {
                        let new_mental = (mental + amount).clamp(0, max_mental);
                        character.mental = Some(new_mental);
                        applied.push(format!(
                            "{} の精神 {:+}（{}/{}）",
                            character.name, amount, new_mental, max_mental
                        ));
                    }
                }
                "item" => {
                    let Some(user_id) = delta.get("user_id").and_then(py_int) else {
                        continue;
                    };
                    let item = match delta.get("item") {
                        Some(v) if py_truthy(Some(v)) => trunc_chars(&py_str(v), 50),
                        _ => String::new(),
                    };
                    let Some(character) = self.character_of_mut(user_id) else {
                        continue;
                    };
                    if item.is_empty() {
                        continue;
                    }
                    if py_truthy(delta.get("remove")) {
                        if let Some(pos) = character.items.iter().position(|i| *i == item) {
                            character.items.remove(pos);
                            applied.push(format!("{} は {} を失った", character.name, item));
                        }
                    } else if !character.items.contains(&item) {
                        character.items.push(item.clone());
                        applied.push(format!("{} は {} を手に入れた", character.name, item));
                    }
                }
                "flag" => {
                    let name = match delta.get("name") {
                        Some(v) if py_truthy(Some(v)) => trunc_chars(&py_str(v), 50),
                        _ => String::new(),
                    };
                    if !name.is_empty() {
                        // Python 版は delta.get("value", True): キーが無ければ True。
                        let value = match delta.get("value") {
                            Some(v) => py_truthy(Some(v)),
                            None => true,
                        };
                        if let Some(slot) = self.flags.iter_mut().find(|(k, _)| *k == name) {
                            slot.1 = value;
                        } else {
                            self.flags.push((name, value));
                        }
                    }
                }
                "scene" => {
                    let name = match delta.get("name") {
                        Some(v) if py_truthy(Some(v)) => trunc_chars(&py_str(v), 50),
                        _ => String::new(),
                    };
                    if !name.is_empty() {
                        self.scene = name.clone();
                        applied.push(format!("場面は「{name}」へ移った"));
                    }
                }
                _ => {}
            }
        }
        applied
    }

    /// 開示条件を満たした手がかりを解禁する（本文を返す）。
    /// シナリオ側の定義順に解禁し、解禁済みは二度出さない。
    pub fn reveal(&mut self, clue_ids: &[String]) -> Vec<String> {
        let mut texts = Vec::new();
        for clue in &self.scenario.clues {
            if clue_ids.contains(&clue.id) && !self.revealed.contains(&clue.id) {
                self.revealed.push(clue.id.clone());
                texts.push(clue.text.clone());
            }
        }
        texts
    }

    // ------------------------------------------------------------------
    pub fn party_status_text(&self) -> String {
        let mut lines = vec![format!("場面: {}（{}ラウンド目）", self.scene, self.round)];
        for (_, character) in &self.characters {
            let mut line = format!(
                "{}（{}）HP {}/{}",
                character.name, character.occupation, character.hp, character.max_hp
            );
            if let (Some(mental), Some(max_mental)) = (character.mental, character.max_mental) {
                line += &format!(" 精神 {mental}/{max_mental}");
            }
            if !character.items.is_empty() {
                line += &format!(" 所持: {}", character.items.join("、"));
            }
            lines.push(line);
        }
        lines.join("\n")
    }

    // ------------------------------------------------------------------
    /// game_restore に載せる dict 形式（Python の to_dict と同じキー。
    /// log は末尾20件だけ、宣言と resolving は保存しない＝ Python 版どおり）。
    pub fn to_json(&self) -> Json {
        let log_tail = &self.log[self.log.len().saturating_sub(20)..];
        obj(vec![
            ("channel_id", Json::Int(self.channel_id)),
            (
                "thread_id",
                match self.thread_id {
                    Some(id) => Json::Int(id),
                    None => Json::Null,
                },
            ),
            ("host_id", Json::Int(self.host_id)),
            ("pack_id", Json::Str(self.pack_id.clone())),
            ("scenario", self.scenario.to_json()),
            (
                "characters",
                Json::Obj(
                    self.characters
                        .iter()
                        .map(|(uid, c)| (uid.to_string(), c.to_json()))
                        .collect(),
                ),
            ),
            ("phase", Json::Str(self.phase.as_str().to_string())),
            ("scene", Json::Str(self.scene.clone())),
            ("round", Json::Int(self.round)),
            (
                "pending_checks",
                Json::Arr(self.pending_checks.iter().map(|c| c.to_json()).collect()),
            ),
            (
                "check_results",
                Json::Arr(self.check_results.iter().map(|c| c.to_json()).collect()),
            ),
            (
                "revealed",
                Json::Arr(self.revealed.iter().cloned().map(Json::Str).collect()),
            ),
            (
                "flags",
                Json::Obj(
                    self.flags
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Bool(*v)))
                        .collect(),
                ),
            ),
            (
                "log",
                Json::Arr(log_tail.iter().cloned().map(Json::Str).collect()),
            ),
        ])
    }

    /// to_json の逆変換（Python の from_dict）。必須キーが無ければ None。
    pub fn from_json(data: &Json, pack: &Pack) -> Option<TrpgSession> {
        let channel_id = data.get("channel_id").and_then(py_int)?;
        let host_id = data.get("host_id").and_then(py_int)?;
        let scenario = match data.get("scenario") {
            Some(v) => Scenario::from_json(v),
            None => Scenario::from_json(&Json::Null),
        };
        let mut characters = Vec::new();
        if let Some(entries) = data.get("characters").and_then(|v| v.as_obj()) {
            for (key, value) in entries {
                // Python 版は int(uid) で変換できないキーで例外になる。
                // こちらはそのエントリを落とす（防御的差分）。
                let Ok(uid) = key.parse::<i64>() else {
                    continue;
                };
                if let Some(character) = Character::from_json(value) {
                    characters.push((uid, character));
                }
            }
        }
        let mut session = TrpgSession::new(
            channel_id,
            data.get("thread_id").and_then(py_int),
            host_id,
            pack,
            scenario,
            characters,
        );
        if let Some(phase) = data.get("phase").and_then(|v| v.as_str()) {
            session.phase = Phase::from_key(phase);
        }
        if let Some(scene) = data.get("scene").and_then(|v| v.as_str()) {
            session.scene = scene.to_string();
        }
        if let Some(round) = data.get("round").and_then(py_int) {
            session.round = round;
        }
        if let Some(items) = data.get("pending_checks").and_then(|v| v.as_arr()) {
            session.pending_checks = items.iter().filter_map(CheckRequest::from_json).collect();
        }
        if let Some(items) = data.get("check_results").and_then(|v| v.as_arr()) {
            session.check_results = items.iter().filter_map(CheckResult::from_json).collect();
        }
        if let Some(items) = data.get("revealed").and_then(|v| v.as_arr()) {
            session.revealed = items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
        }
        if let Some(entries) = data.get("flags").and_then(|v| v.as_obj()) {
            session.flags = entries
                .iter()
                .map(|(k, v)| (k.clone(), py_truthy(Some(v))))
                .collect();
        }
        if let Some(items) = data.get("log").and_then(|v| v.as_arr()) {
            session.log = items.iter().map(py_str).collect();
        }
        Some(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::game::trpg::json::parse_json_str;
    use crate::logic::game::trpg::packs::get_pack;
    use crate::logic::game::trpg::system::create_character;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn abilities(pairs: &[(&str, i64)]) -> Vec<(String, i64)> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    /// Python オラクルと同じセッション（horror パック、佐藤=111 / 鈴木=222）。
    fn oracle_session() -> TrpgSession {
        let mut rng = StdRng::seed_from_u64(1);
        let pack = get_pack("modern_horror");
        let sato = create_character(
            "佐藤",
            "看護師",
            "",
            pack,
            &["第六感"],
            Some(&abilities(&[
                ("筋力", 60),
                ("敏捷", 55),
                ("体力", 45),
                ("知力", 70),
                ("精神", 50),
                ("魅力", 40),
            ])),
            &mut rng,
        );
        let suzuki = create_character(
            "鈴木",
            "高校生",
            "",
            pack,
            &[],
            Some(&abilities(&[
                ("筋力", 30),
                ("敏捷", 80),
                ("体力", 60),
                ("知力", 40),
                ("精神", 65),
                ("魅力", 50),
            ])),
            &mut rng,
        );
        TrpgSession::new(
            999,
            Some(555),
            111,
            pack,
            pack.scenario.clone(),
            vec![(111, sato), (222, suzuki)],
        )
    }

    fn json(text: &str) -> Json {
        parse_json_str(text).unwrap()
    }

    #[test]
    fn declarations_oracle() {
        // Python オラクル: [true, false, false, false, true]
        let mut s = oracle_session();
        assert_eq!(s.scene, "旧校舎の昇降口");
        assert!(s.add_declaration(111, "  周りを見回す "));
        assert!(!s.add_declaration(111, "// メタ発言"));
        assert!(!s.add_declaration(111, "   "));
        assert!(!s.add_declaration(333, "部外者"));
        assert!(s.add_declaration(222, "ドアを開ける"));
        assert_eq!(s.declarations.len(), 2);
        assert_eq!(s.declarations[0].text, "周りを見回す");
        assert_eq!(s.declarations[0].name, "佐藤");
        // 終了後は受け付けない
        s.phase = Phase::Ended;
        assert!(!s.add_declaration(111, "遅い宣言"));
    }

    #[test]
    fn pending_checks_oracle() {
        // Python オラクル: 検証で落ちる要求（対象外ユーザー・存在しない技能・
        // 非 dict・変換不能 user_id）を除いた4件がこの形で残る。
        let mut s = oracle_session();
        let reqs = json(
            r#"[
            {"user_id": 111, "skill": "観察", "modifier": 80, "require_hard": true, "reason": "暗い"},
            {"user_id": "222", "skill": "運動", "modifier": -80},
            {"user_id": 999, "skill": "観察"},
            {"user_id": 111, "skill": "存在しない"},
            {"user_id": 111, "skill": "精神"},
            {"user_id": "abc", "skill": "観察"},
            "notdict",
            {"user_id": 222, "skill": "隠れる", "modifier": 3.9, "reason": "rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr"}
        ]"#,
        );
        let accepted = s.set_pending_checks(reqs.as_arr().unwrap());
        assert_eq!(accepted.len(), 4);
        assert_eq!(
            accepted[0],
            CheckRequest {
                user_id: 111,
                skill: "観察".into(),
                modifier: 50, // 80 → 上限50
                require_hard: true,
                reason: "暗い".into(),
            }
        );
        assert_eq!(accepted[1].modifier, -50); // -80 → 下限-50
        assert_eq!(accepted[1].user_id, 222); // 文字列 id も受理
        assert_eq!(accepted[2].skill, "精神"); // 能力値でも判定できる
        assert_eq!(accepted[3].modifier, 3); // 3.9 → int 化で 3
        assert_eq!(accepted[3].reason.chars().count(), 100); // 100字で切る
        assert_eq!(s.pending_checks, accepted);
    }

    #[test]
    fn roll_pending_check_flow() {
        let mut s = oracle_session();
        let reqs = json(r#"[{"user_id": 111, "skill": "観察", "modifier": 80}]"#);
        s.set_pending_checks(reqs.as_arr().unwrap());
        // 他人の判定は振れない
        let mut rng = StdRng::seed_from_u64(3);
        assert!(s.roll_pending_check(222, &mut rng).is_none());
        let result = s.roll_pending_check(111, &mut rng).unwrap();
        // 佐藤の観察は 55、modifier は 50 に丸められ実効値は上限 99。
        assert_eq!(result.base, 55);
        assert_eq!(result.effective, 99);
        assert!((1..=100).contains(&result.roll));
        assert_eq!(result.level, success_level(result.roll, 99, false),);
        assert_eq!(result.success, is_success(result.level));
        assert!(s.pending_checks.is_empty());
        assert_eq!(s.check_results.len(), 1);
        assert_eq!(
            s.log.last().unwrap(),
            &format!("判定: 佐藤 の観察 {}→{}", result.roll, result.level_label())
        );
        // 実効値の下限クランプ: base 5 + modifier -50 → 1
        let reqs = json(r#"[{"user_id": 111, "skill": "交渉", "modifier": -50}]"#);
        s.set_pending_checks(reqs.as_arr().unwrap());
        let result = s.roll_pending_check(111, &mut rng).unwrap();
        assert_eq!(result.effective, 1);
    }

    #[test]
    fn apply_deltas_oracle() {
        // Python オラクルの適用行列と完全一致。
        let mut s = oracle_session();
        let deltas = json(
            r#"[
            {"type": "hp", "user_id": 111, "amount": -7},
            {"type": "hp", "user_id": 111, "amount": -100},
            {"type": "hp", "user_id": 111, "amount": 100},
            {"type": "mental", "user_id": 111, "amount": -15},
            {"type": "mental", "user_id": 222, "amount": -5},
            {"type": "item", "user_id": 111, "item": "鍵"},
            {"type": "item", "user_id": 111, "item": "鍵"},
            {"type": "item", "user_id": 111, "item": "鍵", "remove": true},
            {"type": "item", "user_id": 111, "item": "鍵", "remove": true},
            {"type": "item", "user_id": 111, "item": ""},
            {"type": "flag", "name": "met_master", "value": false},
            {"type": "flag", "name": ""},
            {"type": "flag", "name": "door_open"},
            {"type": "scene", "name": "音楽室"},
            {"type": "scene", "name": ""},
            {"type": "hp", "user_id": "x", "amount": 5},
            {"type": "hp", "user_id": 999, "amount": 5},
            {"type": "unknown", "user_id": 111},
            42
        ]"#,
        );
        let applied = s.apply_deltas(deltas.as_arr().unwrap());
        assert_eq!(
            applied,
            vec![
                "佐藤 の HP -7（12/19）",
                "佐藤 の HP -20（0/19）",
                "佐藤 の HP +20（19/19）",
                "佐藤 の精神 -15（35/50）",
                "鈴木 の精神 -5（60/65）",
                "佐藤 は 鍵 を手に入れた",
                "佐藤 は 鍵 を失った",
                "場面は「音楽室」へ移った",
            ]
        );
        assert_eq!(
            s.flags,
            vec![
                ("met_master".to_string(), false),
                ("door_open".to_string(), true)
            ]
        );
        assert_eq!(s.scene, "音楽室");
    }

    #[test]
    fn reveal_and_status_oracle() {
        let mut s = oracle_session();
        // Python オラクル: 定義順に解禁、重複は出ない。
        assert_eq!(
            s.reveal(&["count".into(), "nope".into()]),
            vec!["数える声は、人数を数えている。数え終わると何かが起きる"]
        );
        assert_eq!(
            s.reveal(&["count".into(), "accident".into()]),
            vec!["事故の記録は理科準備室の古いファイルに残っている"]
        );
        assert_eq!(s.revealed, vec!["count", "accident"]);
        // party_status_text（デルタ適用後の Python オラクルと一致する形）。
        let deltas = json(
            r#"[
            {"type": "mental", "user_id": 111, "amount": -15},
            {"type": "mental", "user_id": 222, "amount": -5},
            {"type": "scene", "name": "音楽室"}
        ]"#,
        );
        s.apply_deltas(deltas.as_arr().unwrap());
        assert_eq!(
            s.party_status_text(),
            "場面: 音楽室（0ラウンド目）\n佐藤（看護師）HP 19/19 精神 35/50 所持: スマートフォン、懐中電灯\n鈴木（高校生）HP 22/22 精神 60/65 所持: スマートフォン、懐中電灯"
        );
    }

    #[test]
    fn json_roundtrip_oracle() {
        // Python オラクル: to_dict → from_dict で状態テキストと pending が一致。
        let mut s = oracle_session();
        s.add_declaration(111, "周りを見回す");
        let reqs = json(r#"[{"user_id": 222, "skill": "運動", "modifier": -5, "reason": "走る"}]"#);
        s.set_pending_checks(reqs.as_arr().unwrap());
        s.reveal(&["count".into()]);
        let data = s.to_json();
        let restored = TrpgSession::from_json(&data, get_pack("modern_horror")).unwrap();
        assert_eq!(restored.party_status_text(), s.party_status_text());
        assert_eq!(restored.pending_checks, s.pending_checks);
        assert_eq!(restored.revealed, s.revealed);
        // 宣言は保存対象外（Python の to_dict に含まれない）。
        assert!(restored.declarations.is_empty());
        // log は末尾20件だけ保存される。
        let mut s2 = oracle_session();
        for i in 0..25 {
            s2.log.push(format!("行{i}"));
        }
        let restored2 = TrpgSession::from_json(&s2.to_json(), get_pack("modern_horror")).unwrap();
        assert_eq!(restored2.log.len(), 20);
        assert_eq!(restored2.log[0], "行5");
        // 必須キー欠落は None。
        assert!(TrpgSession::from_json(&Json::Obj(vec![]), get_pack("fantasy")).is_none());
    }
}
