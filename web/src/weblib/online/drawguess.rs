//! お絵かき当てのルールモジュール。2〜6人、全員が1回ずつ描き手になる。
//!
//! 原本: deshihito/BOT web/lib/online/games/drawguess.ts
//! 流れ: choosing（描き手が3択からお題を選ぶ・20秒）→ drawing（90秒・描画と回答）
//! → reveal（6秒）→ 次の描き手へ。お題は描き手にだけ開示し、回答側には
//! 文字数だけを見せる。正解した回答の本文はフィードに残さない。
//! 得点: 正解者は正解順に 100/80/60/40/30… 点、描き手は正解者1人につき25点。
//! 状態: { players, leftSeats, rounds, roundIndex, phase, word, strokes,
//!         correctSeats, scores, feed, phaseEndsAt }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct DrawGuess;
pub static DRAWGUESS: DrawGuess = DrawGuess;

pub const DG_WORDS: &[&str] = &[
    "りんご",
    "バナナ",
    "みかん",
    "すいか",
    "ぶどう",
    "もも",
    "ねこ",
    "いぬ",
    "うさぎ",
    "ぞう",
    "きりん",
    "ライオン",
    "パンダ",
    "ペンギン",
    "たこ",
    "かに",
    "かえる",
    "へび",
    "さかな",
    "とり",
    "ちょうちょ",
    "かめ",
    "くま",
    "さる",
    "くるま",
    "でんしゃ",
    "ひこうき",
    "ふね",
    "じてんしゃ",
    "バス",
    "いえ",
    "き",
    "はな",
    "たいよう",
    "つき",
    "ほし",
    "やま",
    "うみ",
    "ゆき",
    "かさ",
    "めがね",
    "とけい",
    "ぼうし",
    "くつ",
    "かばん",
    "ほん",
    "えんぴつ",
    "はさみ",
    "ギター",
    "ピアノ",
    "ケーキ",
    "アイスクリーム",
    "サッカー",
    "ロボット",
    "ふくろう",
    "きつね",
    "たぬき",
    "ひつじ",
    "うま",
    "ぶた",
    "にわとり",
    "いるか",
    "くじら",
    "えび",
    "いか",
    "くらげ",
    "おにぎり",
    "サンドイッチ",
    "ハンバーガー",
    "ピザ",
    "カレーライス",
    "ドーナツ",
    "たいやき",
    "かきごおり",
    "ゆきだるま",
    "すべりだい",
    "ブランコ",
    "シーソー",
    "ランドセル",
    "クレヨン",
    "ぬいぐるみ",
    "ボール",
    "ラケット",
    "トラック",
    "とら",
    "こあら",
    "らくだ",
    "かば",
    "わに",
    "せみ",
    "とんぼ",
    "てんとうむし",
    "かたつむり",
    "すし",
    "ラーメン",
    "うどん",
    "そば",
    "たこやき",
    "プリン",
    "ゼリー",
    "チョコレート",
    "わたあめ",
    "さくらんぼ",
    "レモン",
    "メロン",
    "でんきゅう",
    "せんぷうき",
    "テレビ",
    "れいぞうこ",
    "かぎ",
    "さくら",
    "ひまわり",
    "たんぽぽ",
    "チューリップ",
    "ながぐつ",
    "てぶくろ",
    "マフラー",
    "サングラス",
    "いす",
    "ベッド",
    "ソファー",
    "かがみ",
    "はぶらし",
    "テント",
    "リュック",
    "ふうせん",
    "けんだま",
    "あひる",
    "かぼちゃ",
    "たまねぎ",
    "カメラ",
    "きんぎょ",
    "ハト",
    "カラス",
    "パン",
    "コーヒー",
    "かんらんしゃ",
    "ヘリコプター",
    "ロケット",
    "つくえ",
    "ドア",
    "しんごう",
    "ポスト",
    "スマホ",
    "ろうそく",
    "タオル",
    "めだまやき",
    "にじ",
    "マイク",
    "カブトムシ",
];

pub const DG_CHOICE_MS: i64 = 20000;
pub const DG_ROUND_MS: i64 = 90000;
pub const DG_REVEAL_MS: i64 = 6000;
pub const DG_OPTIONS_PER_ROUND: usize = 3;
pub const DG_MAX_STROKES: usize = 300;
pub const DG_MAX_POINTS_PER_STROKE: usize = 200;
pub const DG_MAX_TOTAL_POINTS: usize = 20000;
pub const DG_DRAWER_POINTS_PER_CORRECT: i64 = 25;
pub const DG_COLORS: &[&str] = &[
    "#111827", "#ef4444", "#f97316", "#eab308", "#22c55e", "#3b82f6", "#a855f7", "#ffffff",
];
pub const DG_WIDTHS: &[i64] = &[6, 14, 28];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 回答の正規化: 空白除去・全角空白除去・カタカナ→ひらがな・英字小文字化。
pub fn normalize_guess(text: &str) -> String {
    let no_ws: String = text
        .trim()
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '　')
        .collect();
    let kana: String = no_ws
        .chars()
        .map(|ch| {
            if ('ァ'..='ヶ').contains(&ch) {
                char::from_u32(ch as u32 - 0x60).unwrap_or(ch)
            } else {
                ch
            }
        })
        .collect();
    kana.to_lowercase()
}

/// 正解順（0始まり）に対する正解者の得点。
pub fn dg_guesser_points(order_index: i64) -> i64 {
    (100 - 20 * order_index.max(0)).max(30)
}

fn player_exists(state: &Value, seat: i64) -> bool {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().any(|p| p["seat"].as_i64() == Some(seat)))
        .unwrap_or(false)
}

fn player_seats(state: &Value) -> Vec<i64> {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().filter_map(|p| p["seat"].as_i64()).collect())
        .unwrap_or_default()
}

fn left_seats(state: &Value) -> Vec<i64> {
    state["leftSeats"]
        .as_array()
        .map(|ss| ss.iter().filter_map(|s| s.as_i64()).collect())
        .unwrap_or_default()
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left = left_seats(state);
    player_seats(state)
        .into_iter()
        .filter(|s| !left.contains(s))
        .collect()
}

fn current_round(state: &Value) -> Option<Value> {
    let idx = state["roundIndex"].as_i64().unwrap_or(0);
    state["rounds"]
        .as_array()
        .and_then(|rs| rs.get(idx as usize).cloned())
}

fn score_of(state: &Value, seat: i64) -> i64 {
    state["scores"][seat.to_string()].as_i64().unwrap_or(0)
}

fn add_score(draft: &mut Value, seat: i64, delta: i64) {
    let cur = score_of(draft, seat);
    if let Some(obj) = draft["scores"].as_object_mut() {
        obj.insert(seat.to_string(), json!(cur + delta));
    }
}

fn total_points(state: &Value) -> usize {
    state["strokes"]
        .as_array()
        .map(|ss| {
            ss.iter()
                .map(|s| s["points"].as_array().map(|p| p.len()).unwrap_or(0))
                .sum()
        })
        .unwrap_or(0)
}

fn start_round(draft: &mut Value, now: i64) {
    if active_seats(draft).len() < 2 {
        draft["phase"] = json!("finished");
        draft["phaseEndsAt"] = Value::Null;
        return;
    }
    let mut round = current_round(draft);
    while let Some(r) = &round {
        if left_seats(draft).contains(&r["drawer"].as_i64().unwrap_or(-1)) {
            let idx = draft["roundIndex"].as_i64().unwrap_or(0) + 1;
            draft["roundIndex"] = json!(idx);
            round = current_round(draft);
        } else {
            break;
        }
    }
    if round.is_none() {
        draft["phase"] = json!("finished");
        draft["phaseEndsAt"] = Value::Null;
        return;
    }
    draft["word"] = Value::Null;
    draft["strokes"] = json!([]);
    draft["correctSeats"] = json!([]);
    draft["feed"] = json!([]);
    draft["phase"] = json!("choosing");
    draft["phaseEndsAt"] = json!(now + DG_CHOICE_MS);
}

fn begin_drawing(draft: &mut Value, word: &str, now: i64) {
    draft["word"] = json!(word);
    draft["phase"] = json!("drawing");
    draft["phaseEndsAt"] = json!(now + DG_ROUND_MS);
}

fn end_round(draft: &mut Value, now: i64) {
    draft["phase"] = json!("reveal");
    draft["phaseEndsAt"] = json!(now + DG_REVEAL_MS);
}

fn advance_round(draft: &mut Value, now: i64) {
    let idx = draft["roundIndex"].as_i64().unwrap_or(0) + 1;
    draft["roundIndex"] = json!(idx);
    let total = draft["rounds"]
        .as_array()
        .map(|r| r.len() as i64)
        .unwrap_or(0);
    if idx >= total {
        draft["phase"] = json!("finished");
        draft["phaseEndsAt"] = Value::Null;
        return;
    }
    start_round(draft, now);
}

fn close_if_all_correct(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("drawing") {
        return;
    }
    let round = match current_round(draft) {
        Some(r) => r,
        None => return,
    };
    let drawer = round["drawer"].as_i64().unwrap_or(-1);
    let guessers: Vec<i64> = active_seats(draft)
        .into_iter()
        .filter(|s| *s != drawer)
        .collect();
    if guessers.is_empty() {
        return;
    }
    let correct = draft["correctSeats"]
        .as_array()
        .map(|cs| cs.iter().filter_map(|c| c.as_i64()).collect::<Vec<_>>())
        .unwrap_or_default();
    if guessers.iter().all(|s| correct.contains(s)) {
        end_round(draft, now);
    }
}

fn apply_stroke(state: &Value, seat: i64, action: &Value) -> Result<Value, String> {
    let round = current_round(state);
    match &round {
        Some(r) if r["drawer"].as_i64() == Some(seat) => {}
        _ => return Err("描けるのは描き手だけです".to_string()),
    }
    if state["phase"].as_str() != Some("drawing") {
        return Err("今は描けません".to_string());
    }
    let color = action["color"].as_str().unwrap_or("");
    if !DG_COLORS.contains(&color) {
        return Err("使えない色です".to_string());
    }
    let width = action["width"].as_f64().unwrap_or(f64::NAN);
    if !DG_WIDTHS.iter().any(|w| *w as f64 == width) {
        return Err("使えない太さです".to_string());
    }
    let points = action["points"].as_array().cloned().unwrap_or_default();
    if points.is_empty() {
        return Err("ストロークが空です".to_string());
    }
    if points.len() > DG_MAX_POINTS_PER_STROKE {
        return Err("ストロークが長すぎます".to_string());
    }
    let stroke_count = state["strokes"].as_array().map(|s| s.len()).unwrap_or(0);
    if stroke_count >= DG_MAX_STROKES {
        return Err("これ以上描けません（上限に達しました）".to_string());
    }
    if total_points(state) + points.len() > DG_MAX_TOTAL_POINTS {
        return Err("これ以上描けません（上限に達しました）".to_string());
    }
    let mut norm_points: Vec<Value> = Vec::new();
    for pt in &points {
        let arr = match pt.as_array() {
            Some(a) if a.len() == 2 => a,
            _ => return Err("座標が不正です".to_string()),
        };
        let x = arr[0].as_f64();
        let y = arr[1].as_f64();
        let (x, y) = match (x, y) {
            (Some(x), Some(y)) if x.is_finite() && y.is_finite() => (x, y),
            _ => return Err("座標が不正です".to_string()),
        };
        norm_points.push(json!([
            (x.round() as i64).clamp(0, 1000),
            (y.round() as i64).clamp(0, 1000)
        ]));
    }
    let mut draft = state.clone();
    if let Some(strokes) = draft["strokes"].as_array_mut() {
        strokes.push(json!({
            "color": color,
            "width": action["width"],
            "points": norm_points,
        }));
    }
    Ok(draft)
}

impl OnlineGame for DrawGuess {
    fn id(&self) -> &'static str {
        "drawguess"
    }
    fn title(&self) -> &'static str {
        "お絵かき当て"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        6
    }
    fn cpu_supported(&self) -> bool {
        false
    }
    fn chat_enabled(&self) -> bool {
        true
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        _options: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 2 || players.len() > 6 {
            return Err("お絵かき当ては2〜6人で遊ぶゲームです".to_string());
        }
        let mut sorted = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut scores = Map::new();
        for p in &sorted {
            scores.insert(p.seat.to_string(), json!(0));
        }
        let mut words: Vec<&str> = DG_WORDS.to_vec();
        for i in (1..words.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            words.swap(i, j);
        }
        let rounds: Vec<Value> = sorted
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let opts: Vec<&str> = words
                    .iter()
                    .skip(i * DG_OPTIONS_PER_ROUND)
                    .take(DG_OPTIONS_PER_ROUND)
                    .copied()
                    .collect();
                json!({ "drawer": p.seat, "options": opts })
            })
            .collect();
        Ok(json!({
            "players": sorted.iter().map(|p| json!({ "seat": p.seat, "name": p.name })).collect::<Vec<_>>(),
            "leftSeats": [],
            "rounds": rounds,
            "roundIndex": 0,
            "phase": "choosing",
            "word": null,
            "strokes": [],
            "correctSeats": [],
            "scores": scores,
            "feed": [],
            "phaseEndsAt": now_ms() + DG_CHOICE_MS,
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if !action.is_object() || action["type"].as_str().is_none() {
            return Err("不明なアクションです".to_string());
        }
        if !player_exists(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは操作できません".to_string());
        }
        let round = match current_round(state) {
            Some(r) => r,
            None => return Err("ラウンドが存在しません".to_string()),
        };
        let now = now_ms();
        match action["type"].as_str().unwrap() {
            "choose" => {
                if state["phase"].as_str() != Some("choosing") {
                    return Err("今はお題を選べません".to_string());
                }
                if round["drawer"].as_i64() != Some(seat) {
                    return Err("お題を選べるのは描き手だけです".to_string());
                }
                let options = round["options"].as_array().cloned().unwrap_or_default();
                let index = action["index"].as_i64();
                let index = match index {
                    Some(i) if i >= 0 && (i as usize) < options.len() => i,
                    _ => return Err("お題の選択が不正です".to_string()),
                };
                if let Some(ends) = state["phaseEndsAt"].as_i64() {
                    if now > ends {
                        return Err("選択の制限時間を過ぎています".to_string());
                    }
                }
                let word = options[index as usize].as_str().unwrap_or("").to_string();
                let mut draft = state.clone();
                begin_drawing(&mut draft, &word, now);
                Ok(draft)
            }
            "stroke" => apply_stroke(state, seat, action),
            "clear" => {
                if state["phase"].as_str() != Some("drawing") {
                    return Err("今は消せません".to_string());
                }
                if round["drawer"].as_i64() != Some(seat) {
                    return Err("消せるのは描き手だけです".to_string());
                }
                let mut draft = state.clone();
                draft["strokes"] = json!([]);
                Ok(draft)
            }
            "guess" => {
                if state["phase"].as_str() != Some("drawing") {
                    return Err("今は回答できません".to_string());
                }
                if round["drawer"].as_i64() == Some(seat) {
                    return Err("描き手は回答できません".to_string());
                }
                let correct_seats = state["correctSeats"]
                    .as_array()
                    .map(|cs| cs.iter().filter_map(|c| c.as_i64()).collect::<Vec<_>>())
                    .unwrap_or_default();
                if correct_seats.contains(&seat) {
                    return Err("すでに正解しています".to_string());
                }
                let text_raw = match action["text"].as_str() {
                    Some(t) => t,
                    None => return Err("回答が不正です".to_string()),
                };
                let text = text_raw.trim().to_string();
                if text.is_empty() {
                    return Err("回答が空です".to_string());
                }
                // 原本は JS の .length（UTF-16 単位）で判定する。
                if text.encode_utf16().count() > 50 {
                    return Err("回答が長すぎます".to_string());
                }
                if let Some(ends) = state["phaseEndsAt"].as_i64() {
                    if now > ends {
                        return Err("制限時間を過ぎています".to_string());
                    }
                }
                let word = match state["word"].as_str() {
                    Some(w) => w.to_string(),
                    None => return Err("お題が決まっていません".to_string()),
                };
                let correct = normalize_guess(&text) == normalize_guess(&word);
                let mut draft = state.clone();
                if correct {
                    let order = draft["correctSeats"]
                        .as_array()
                        .map(|cs| cs.len() as i64)
                        .unwrap_or(0);
                    if let Some(cs) = draft["correctSeats"].as_array_mut() {
                        cs.push(json!(seat));
                    }
                    add_score(&mut draft, seat, dg_guesser_points(order));
                    let drawer = round["drawer"].as_i64().unwrap_or(0);
                    add_score(&mut draft, drawer, DG_DRAWER_POINTS_PER_CORRECT);
                    if let Some(feed) = draft["feed"].as_array_mut() {
                        feed.push(json!({ "seat": seat, "text": null, "correct": true }));
                    }
                    close_if_all_correct(&mut draft, now);
                } else {
                    if let Some(feed) = draft["feed"].as_array_mut() {
                        feed.push(json!({ "seat": seat, "text": text, "correct": false }));
                    }
                }
                let feed_len = draft["feed"].as_array().map(|f| f.len()).unwrap_or(0);
                if feed_len > 100 {
                    if let Some(feed) = draft["feed"].as_array_mut() {
                        let keep: Vec<Value> = feed.iter().skip(feed_len - 100).cloned().collect();
                        *feed = keep;
                    }
                }
                Ok(draft)
            }
            _ => Err("不明なアクションです".to_string()),
        }
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        // 原本は存在しない seat で throw するが、trait は Value を返すため
        // その場合でも形だけのビューを返す（呼び出し側は正規 seat のみ渡す）。
        let round = current_round(state);
        let phase = state["phase"].as_str().unwrap_or("");
        let drawer_seat: Option<i64> = if phase == "finished" {
            None
        } else {
            round.as_ref().and_then(|r| r["drawer"].as_i64())
        };
        let is_drawer = drawer_seat == Some(seat);
        let revealing = phase == "reveal";
        let word: Value = match state["word"].as_str() {
            Some(w) if revealing || phase == "finished" || (phase == "drawing" && is_drawer) => {
                json!(w)
            }
            _ => Value::Null,
        };
        let correct_seats = state["correctSeats"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let standings: Value = if phase == "finished" {
            let mut sorted = player_seats(state);
            // 安定ソート（同点は players 順）。
            sorted.sort_by_key(|a| std::cmp::Reverse(score_of(state, *a)));
            let all = player_seats(state);
            Value::Array(
                sorted
                    .iter()
                    .map(|s| {
                        let sc = score_of(state, *s);
                        let rank =
                            1 + all.iter().filter(|o| score_of(state, **o) > sc).count() as i64;
                        json!({ "seat": s, "score": sc, "rank": rank })
                    })
                    .collect(),
            )
        } else {
            Value::Null
        };
        let total_rounds = state["rounds"]
            .as_array()
            .map(|r| r.len() as i64)
            .unwrap_or(0);
        let round_index = state["roundIndex"].as_i64().unwrap_or(0);
        let word_length: Value = if phase == "drawing" && !is_drawer {
            match state["word"].as_str() {
                Some(w) => json!(normalize_guess(w).chars().count() as i64),
                None => Value::Null,
            }
        } else {
            Value::Null
        };
        json!({
            "phase": phase,
            "roundIndex": round_index.min((total_rounds - 1).max(0)),
            "totalRounds": total_rounds,
            "drawerSeat": drawer_seat,
            "phaseEndsAt": state["phaseEndsAt"],
            "strokes": state["strokes"],
            "feed": state["feed"],
            "players": player_seats(state).iter().map(|s| {
                let name = state["players"]
                    .as_array()
                    .and_then(|ps| ps.iter().find(|p| p["seat"].as_i64() == Some(*s)))
                    .map(|p| p["name"].clone())
                    .unwrap_or(Value::Null);
                json!({
                    "seat": s,
                    "name": name,
                    "score": score_of(state, *s),
                    "left": left_seats(state).contains(s),
                    "isDrawer": drawer_seat == Some(*s),
                    "correct": correct_seats.iter().any(|c| c.as_i64() == Some(*s)),
                })
            }).collect::<Vec<_>>(),
            "you": {
                "seat": seat,
                "isDrawer": is_drawer,
                "left": left_seats(state).contains(&seat),
                "correct": correct_seats.iter().any(|c| c.as_i64() == Some(seat)),
            },
            "wordOptions": if phase == "choosing" && is_drawer {
                round.as_ref().map(|r| r["options"].clone()).unwrap_or(Value::Null)
            } else {
                Value::Null
            },
            "word": word,
            "wordLength": word_length,
            "correctSeats": correct_seats,
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "choose" => {
                let index = obj.get("index")?.as_i64()?;
                if !(0..=2).contains(&index) {
                    return None;
                }
                Some(json!({ "type": "choose", "index": index }))
            }
            "clear" => Some(json!({ "type": "clear" })),
            "guess" => {
                let text = obj.get("text")?.as_str()?;
                if text.trim().is_empty() || text.encode_utf16().count() > 50 {
                    return None;
                }
                Some(json!({ "type": "guess", "text": text }))
            }
            "stroke" => {
                let color = obj.get("color")?.as_str()?;
                let width = obj.get("width")?;
                if !width.is_number() {
                    return None;
                }
                let points = obj.get("points")?.as_array()?;
                if points.is_empty() || points.len() > DG_MAX_POINTS_PER_STROKE {
                    return None;
                }
                for pt in points {
                    let arr = pt.as_array()?;
                    if arr.len() != 2 {
                        return None;
                    }
                    let x = arr[0].as_f64()?;
                    let y = arr[1].as_f64()?;
                    if !x.is_finite() || !y.is_finite() {
                        return None;
                    }
                }
                Some(json!({
                    "type": "stroke",
                    "color": color,
                    "width": width,
                    "points": points,
                }))
            }
            _ => None,
        }
    }

    fn phase_of(&self, state: &Value) -> String {
        state["phase"].as_str().unwrap_or("").to_string()
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["phase"].as_str() == Some("finished")
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        if !player_exists(state, seat) {
            return Some(Err("プレイヤーが存在しません".to_string()));
        }
        if state["phase"].as_str() == Some("finished") || left_seats(state).contains(&seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        if let Some(left) = draft["leftSeats"].as_array_mut() {
            left.push(json!(seat));
        }
        let now = now_ms();
        if active_seats(&draft).len() < 2 {
            draft["phase"] = json!("finished");
            draft["phaseEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        let round = current_round(&draft);
        if let Some(r) = &round {
            if r["drawer"].as_i64() == Some(seat) && draft["phase"].as_str() != Some("reveal") {
                advance_round(&mut draft, now);
                return Some(Ok(draft));
            }
        }
        if draft["phase"].as_str() == Some("reveal") {
            if let Some(r) = &round {
                if r["drawer"].as_i64() == Some(seat) {
                    advance_round(&mut draft, now);
                    return Some(Ok(draft));
                }
            }
        }
        close_if_all_correct(&mut draft, now);
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("finished") {
            return None;
        }
        let ends = state["phaseEndsAt"].as_i64()?;
        if now < ends {
            return None;
        }
        let round = current_round(state)?;
        let mut draft = state.clone();
        match state["phase"].as_str().unwrap_or("") {
            "choosing" => {
                let first = round["options"]
                    .as_array()
                    .and_then(|o| o.first())
                    .and_then(|o| o.as_str())
                    .unwrap_or("")
                    .to_string();
                begin_drawing(&mut draft, &first, now);
                Some(draft)
            }
            "drawing" => {
                end_round(&mut draft, now);
                Some(draft)
            }
            "reveal" => {
                advance_round(&mut draft, now);
                Some(draft)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(n: usize) -> Vec<SeatInfo> {
        (0..n)
            .map(|i| SeatInfo {
                seat: i as i64,
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn words_count() {
        assert_eq!(DG_WORDS.len(), 150);
    }

    #[test]
    fn initial_choosing_and_secrecy() {
        let mut rng = zero_rng();
        let state = DRAWGUESS
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("choosing"));
        assert_eq!(state["rounds"].as_array().unwrap().len(), 3);
        for r in state["rounds"].as_array().unwrap() {
            assert_eq!(r["options"].as_array().unwrap().len(), 3);
        }
        // 描き手（seat0）にだけ選択肢が見える。
        let drawer_view = DRAWGUESS.view_for(&state, 0);
        assert_eq!(drawer_view["wordOptions"].as_array().unwrap().len(), 3);
        let other_view = DRAWGUESS.view_for(&state, 1);
        assert_eq!(other_view["wordOptions"], Value::Null);
        assert_eq!(other_view["word"], Value::Null);
    }

    #[test]
    fn player_count_error() {
        let mut rng = zero_rng();
        assert_eq!(
            DRAWGUESS
                .create_state(&players(7), &Value::Null, &mut rng)
                .unwrap_err(),
            "お絵かき当ては2〜6人で遊ぶゲームです"
        );
    }

    #[test]
    fn choose_stroke_and_guess_scoring() {
        let mut rng = zero_rng();
        let mut state = DRAWGUESS
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        // 回答者はお題を選べない。
        assert_eq!(
            DRAWGUESS
                .apply_action(&state, 1, &json!({"type": "choose", "index": 0}), &mut rng)
                .unwrap_err(),
            "お題を選べるのは描き手だけです"
        );
        state = DRAWGUESS
            .apply_action(&state, 0, &json!({"type": "choose", "index": 0}), &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("drawing"));
        let word = state["word"].as_str().unwrap().to_string();
        // 回答側には文字数だけ、描き手にはお題が見える。
        let guesser_view = DRAWGUESS.view_for(&state, 1);
        assert_eq!(guesser_view["word"], Value::Null);
        assert_eq!(
            guesser_view["wordLength"],
            json!(normalize_guess(&word).chars().count() as i64)
        );
        let drawer_view = DRAWGUESS.view_for(&state, 0);
        assert_eq!(drawer_view["word"], json!(word));
        // ストローク（座標は丸め＋クランプ）。
        state = DRAWGUESS
            .apply_action(
                &state,
                0,
                &json!({"type": "stroke", "color": "#111827", "width": 6, "points": [[10.4, 20.6], [2000, -5]]}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["strokes"][0]["points"], json!([[10, 21], [1000, 0]]));
        // 使えない色。
        assert_eq!(
            DRAWGUESS
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "stroke", "color": "#000000", "width": 6, "points": [[1, 1]]}),
                    &mut rng,
                )
                .unwrap_err(),
            "使えない色です"
        );
        // 誤答はフィードに本文が残る。
        state = DRAWGUESS
            .apply_action(
                &state,
                1,
                &json!({"type": "guess", "text": "はずれ"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(state["feed"][0]["text"], json!("はずれ"));
        assert_eq!(state["feed"][0]["correct"], json!(false));
        // 正解: 回答者100点、描き手25点。本文は残らない。全員正解で reveal へ。
        state = DRAWGUESS
            .apply_action(
                &state,
                1,
                &json!({"type": "guess", "text": word.clone()}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(score_of(&state, 1), 100);
        assert_eq!(score_of(&state, 0), 25);
        assert_eq!(state["feed"][1]["text"], Value::Null);
        assert_eq!(state["feed"][1]["correct"], json!(true));
        assert_eq!(state["phase"], json!("reveal"));
        // reveal ではお題が全員に開示される。
        let view = DRAWGUESS.view_for(&state, 1);
        assert_eq!(view["word"], json!(word));
    }

    #[test]
    fn tick_choosing_auto_starts_and_reveal_advances() {
        let mut rng = zero_rng();
        let state = DRAWGUESS
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let ends = state["phaseEndsAt"].as_i64().unwrap();
        assert!(DRAWGUESS.tick(&state, ends - 1).is_none());
        let drawing = DRAWGUESS.tick(&state, ends).unwrap();
        assert_eq!(drawing["phase"], json!("drawing"));
        assert_eq!(drawing["word"], state["rounds"][0]["options"][0].clone());
        let ends2 = drawing["phaseEndsAt"].as_i64().unwrap();
        let reveal = DRAWGUESS.tick(&drawing, ends2).unwrap();
        assert_eq!(reveal["phase"], json!("reveal"));
        let ends3 = reveal["phaseEndsAt"].as_i64().unwrap();
        let next = DRAWGUESS.tick(&reveal, ends3).unwrap();
        assert_eq!(next["phase"], json!("choosing"));
        assert_eq!(next["roundIndex"], json!(1));
    }

    #[test]
    fn normalize_and_points() {
        assert_eq!(normalize_guess(" カタカナ　"), "かたかな");
        assert_eq!(normalize_guess("Apple"), "apple");
        assert_eq!(dg_guesser_points(0), 100);
        assert_eq!(dg_guesser_points(1), 80);
        assert_eq!(dg_guesser_points(4), 30);
        assert_eq!(dg_guesser_points(9), 30);
    }

    #[test]
    fn parse_action_validation() {
        assert_eq!(
            DRAWGUESS.parse_action(&json!({"type": "choose", "index": 2})),
            Some(json!({"type": "choose", "index": 2}))
        );
        assert_eq!(
            DRAWGUESS.parse_action(&json!({"type": "choose", "index": 3})),
            None
        );
        assert_eq!(
            DRAWGUESS.parse_action(&json!({"type": "guess", "text": "  "})),
            None
        );
        assert_eq!(
            DRAWGUESS.parse_action(
                &json!({"type": "stroke", "color": "#111827", "width": 6, "points": [[1, 2]]})
            ),
            Some(json!({"type": "stroke", "color": "#111827", "width": 6, "points": [[1, 2]]}))
        );
    }
}
