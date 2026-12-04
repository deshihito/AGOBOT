//! ワードウルフ（オンライン）のルールモジュール。
//! 多数派と少数派（ウルフ1人）に似たお題ペアを配り、議論と投票でウルフを当てる。
//! プレイヤー本人にも自分がウルフかどうかは知らされない（お題だけが渡る）。
//!
//! 原本: deshihito/BOT web/lib/online/games/wordwolf.ts
//! 状態: { players, pair, wolfSeat, words, left, phase, discussionSec,
//!         discussionEndsAt, voteEndsAt, readySeats, votes, revoteUsed,
//!         tiedCandidates, winner, caughtSeat, tally }

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Wordwolf;
pub static WORDWOLF: Wordwolf = Wordwolf;

/// お題ペア（多数派 / 少数派）（原本 WORDWOLF_PAIRS）。
pub const WORDWOLF_PAIRS: &[(&str, &str)] = &[
    ("りんご", "なし"),
    ("犬", "猫"),
    ("コーヒー", "紅茶"),
    ("電車", "バス"),
    ("サッカー", "野球"),
    ("映画", "ドラマ"),
    ("ラーメン", "うどん"),
    ("山", "海"),
    ("本", "漫画"),
    ("ケーキ", "プリン"),
    ("ピアノ", "ギター"),
    ("夏休み", "冬休み"),
    ("温泉", "銭湯"),
    ("飛行機", "新幹線"),
    ("鉛筆", "シャープペンシル"),
    ("冷蔵庫", "冷凍庫"),
    ("美容院", "理容院"),
    ("図書館", "書店"),
    ("公園", "遊園地"),
    ("誕生日", "クリスマス"),
    ("自転車", "バイク"),
    ("枕", "布団"),
    ("テニス", "バドミントン"),
    ("スキー", "スノーボード"),
    ("寿司", "刺身"),
    ("カレー", "シチュー"),
    ("雪", "雨"),
    ("学校", "塾"),
    ("病院", "薬局"),
    ("傘", "レインコート"),
    ("財布", "小銭入れ"),
    ("洗濯機", "乾燥機"),
    ("船", "ヨット"),
    ("結婚式", "成人式"),
    ("消防車", "救急車"),
    ("眼鏡", "コンタクトレンズ"),
    ("味噌汁", "スープ"),
    ("バナナ", "メロン"),
    ("いちご", "さくらんぼ"),
    ("ハンバーガー", "ピザ"),
    ("そば", "そうめん"),
    ("タクシー", "レンタカー"),
    ("プール", "海水浴場"),
    ("将棋", "囲碁"),
    ("かき氷", "アイスクリーム"),
    ("花火大会", "お祭り"),
    ("金魚", "メダカ"),
    ("エレベーター", "エスカレーター"),
    ("パスポート", "運転免許証"),
    ("扇風機", "エアコン"),
    ("チャーハン", "オムライス"),
    ("窓", "ドア"),
    ("朝ごはん", "夜ごはん"),
    ("サンダル", "スニーカー"),
    ("歯ブラシ", "歯磨き粉"),
    ("正月", "お盆"),
    ("カラオケ", "ボウリング"),
    ("ホテル", "旅館"),
    ("おにぎり", "サンドイッチ"),
    ("牛乳", "ジュース"),
    ("みかん", "ぶどう"),
    ("パン", "トースト"),
    ("テレビ", "ラジオ"),
    ("ノート", "手帳"),
    ("帽子", "マフラー"),
    ("腕時計", "指輪"),
    ("バラ", "チューリップ"),
    ("ペンギン", "あざらし"),
    ("ヨーグルト", "チーズ"),
    ("ベッド", "ソファー"),
    ("神社", "お寺"),
    ("ドーナツ", "ベーグル"),
    ("ネックレス", "ブレスレット"),
    ("クッキー", "クラッカー"),
    ("扇子", "うちわ"),
    ("地下鉄", "モノレール"),
    ("黒板", "ホワイトボード"),
    ("そろばん", "電卓"),
    ("朝日", "夕日"),
    ("クジラ", "イルカ"),
];

const DISCUSSION_CHOICES: [i64; 3] = [120, 180, 240];
const DEFAULT_DISCUSSION_SEC: i64 = 180;
/// 投票・決選投票の制限時間（ms）（原本 WW_VOTE_TIME_MS）。
pub const WW_VOTE_TIME_MS: i64 = 60000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// value が未指定（None）なら既定値、それ以外は 120/180/240 のいずれか必須。
fn normalize_discussion_sec(value: Option<&Value>) -> Result<i64, String> {
    match value {
        None => Ok(DEFAULT_DISCUSSION_SEC),
        Some(v) => match v.as_i64() {
            Some(n) if DISCUSSION_CHOICES.contains(&n) => Ok(n),
            _ => Err("議論時間は120・180・240秒のいずれかで指定してください".to_string()),
        },
    }
}

fn player_exists(state: &Value, seat: i64) -> bool {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().any(|p| p["seat"].as_i64() == Some(seat)))
        .unwrap_or(false)
}

fn left_of(state: &Value, seat: i64) -> bool {
    state["left"]
        .get(seat as usize)
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn active_seats(state: &Value) -> Vec<i64> {
    state["players"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .filter_map(|p| p["seat"].as_i64())
                .filter(|s| !left_of(state, *s))
                .collect()
        })
        .unwrap_or_default()
}

fn votes_of(state: &Value) -> Vec<Value> {
    state["votes"].as_array().cloned().unwrap_or_default()
}

fn finish(draft: &mut Value, winner: &str, caught_seat: Option<i64>) {
    draft["winner"] = json!(winner);
    draft["caughtSeat"] = match caught_seat {
        Some(s) => json!(s),
        None => Value::Null,
    };
    draft["phase"] = json!("finished");
    draft["discussionEndsAt"] = Value::Null;
    draft["voteEndsAt"] = Value::Null;
    let mut tally = Map::new();
    for v in votes_of(draft) {
        if let Some(t) = v["target"].as_i64() {
            let key = t.to_string();
            let cur = tally.get(&key).and_then(|x| x.as_i64()).unwrap_or(0);
            tally.insert(key, json!(cur + 1));
        }
    }
    draft["tally"] = Value::Object(tally);
}

fn enter_vote(draft: &mut Value, now: i64) {
    draft["phase"] = json!("vote");
    draft["votes"] = json!([]);
    draft["revoteUsed"] = json!(false);
    draft["tiedCandidates"] = json!([]);
    draft["discussionEndsAt"] = Value::Null;
    draft["voteEndsAt"] = json!(now + WW_VOTE_TIME_MS);
    draft["readySeats"] = json!([]);
}

/// 投票を集計する。
fn resolve_votes(draft: &mut Value, now: i64) {
    let mut counts: BTreeMap<i64, i64> = BTreeMap::new();
    for v in votes_of(draft) {
        if let Some(t) = v["target"].as_i64() {
            *counts.entry(t).or_insert(0) += 1;
        }
    }
    let max = counts.values().copied().max().unwrap_or(0);
    let tops: Vec<i64> = counts
        .iter()
        .filter(|(_, c)| **c == max)
        .map(|(t, _)| *t)
        .collect();
    if tops.len() == 1 {
        let target = tops[0];
        let wolf = draft["wolfSeat"].as_i64().unwrap_or(-1);
        let winner = if target == wolf { "majority" } else { "wolf" };
        finish(draft, winner, Some(target));
        return;
    }
    if draft["phase"].as_str() == Some("vote") && !draft["revoteUsed"].as_bool().unwrap_or(false) {
        draft["revoteUsed"] = json!(true);
        draft["tiedCandidates"] = json!(tops);
        draft["votes"] = json!([]);
        draft["phase"] = json!("revote");
        draft["voteEndsAt"] = json!(now + WW_VOTE_TIME_MS);
        return;
    }
    finish(draft, "wolf", None);
}

/// 残り人数の異常終了チェック。true なら終了済み。
fn finish_if_broken(draft: &mut Value) -> bool {
    if draft["phase"].as_str() == Some("finished") {
        return true;
    }
    let active = active_seats(draft);
    let wolf = draft["wolfSeat"].as_i64().unwrap_or(-1);
    if left_of(draft, wolf) {
        finish(draft, "majority", None);
        return true;
    }
    if active.len() < 3 {
        finish(draft, "wolf", None);
        return true;
    }
    false
}

impl OnlineGame for Wordwolf {
    fn id(&self) -> &'static str {
        "wordwolf"
    }
    fn title(&self) -> &'static str {
        "ワードウルフ"
    }
    fn min_players(&self) -> usize {
        3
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
        options: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 3 || players.len() > 6 {
            return Err("ワードウルフは3〜6人で遊ぶゲームです".to_string());
        }
        let discussion_sec = normalize_discussion_sec(options.get("discussionSec"))?;
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let pair_idx =
            ((rng() * WORDWOLF_PAIRS.len() as f64).floor() as usize) % WORDWOLF_PAIRS.len();
        let (majority, minority) = WORDWOLF_PAIRS[pair_idx];
        let wolf_idx = ((rng() * sorted.len() as f64).floor() as usize) % sorted.len();
        let wolf_seat = sorted[wolf_idx].seat;
        let max_seat = sorted.iter().map(|p| p.seat).max().unwrap_or(0);
        let mut words = Map::new();
        let mut left = vec![false; (max_seat + 1).max(0) as usize];
        for p in &sorted {
            words.insert(
                p.seat.to_string(),
                json!(if p.seat == wolf_seat {
                    minority
                } else {
                    majority
                }),
            );
            if p.seat >= 0 {
                left[p.seat as usize] = false;
            }
        }
        Ok(json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "pair": { "majority": majority, "minority": minority },
            "wolfSeat": wolf_seat,
            "words": words,
            "left": left,
            "phase": "discuss",
            "discussionSec": discussion_sec,
            "discussionEndsAt": now_ms() + discussion_sec * 1000,
            "voteEndsAt": null,
            "readySeats": [],
            "votes": [],
            "revoteUsed": false,
            "tiedCandidates": [],
            "winner": null,
            "caughtSeat": null,
            "tally": {},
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
        if left_of(state, seat) {
            return Err("退出したプレイヤーは行動できません".to_string());
        }
        let mut draft = state.clone();
        match action["type"].as_str() {
            Some("ready") => {
                if draft["phase"].as_str() != Some("discuss") {
                    return Err("今は議論フェーズではありません".to_string());
                }
                let ready: Vec<i64> = draft["readySeats"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
                    .unwrap_or_default();
                if ready.contains(&seat) {
                    return Err("すでに準備完了しています".to_string());
                }
                draft["readySeats"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(seat));
                let ready: Vec<i64> = draft["readySeats"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
                    .unwrap_or_default();
                let active = active_seats(&draft);
                if active.iter().all(|s| ready.contains(s)) {
                    enter_vote(&mut draft, now_ms());
                }
                Ok(draft)
            }
            Some("vote") => {
                let phase = draft["phase"].as_str().unwrap_or("").to_string();
                if phase != "vote" && phase != "revote" {
                    return Err("今は投票フェーズではありません".to_string());
                }
                let Some(target) = action["target"].as_i64() else {
                    return Err("投票先が不正です".to_string());
                };
                if !player_exists(&draft, target) {
                    return Err("投票先が不正です".to_string());
                }
                if target == seat {
                    return Err("自分には投票できません".to_string());
                }
                if left_of(&draft, target) {
                    return Err("退出したプレイヤーには投票できません".to_string());
                }
                if phase == "revote" {
                    let tied: Vec<i64> = draft["tiedCandidates"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
                        .unwrap_or_default();
                    if !tied.contains(&target) {
                        return Err("決選投票では同票だった候補にだけ投票できます".to_string());
                    }
                }
                if votes_of(&draft)
                    .iter()
                    .any(|v| v["seat"].as_i64() == Some(seat))
                {
                    return Err("すでに投票しています".to_string());
                }
                draft["votes"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({ "seat": seat, "target": target }));
                let votes = votes_of(&draft);
                let active = active_seats(&draft);
                if active
                    .iter()
                    .all(|s| votes.iter().any(|v| v["seat"].as_i64() == Some(*s)))
                {
                    resolve_votes(&mut draft, now_ms());
                }
                Ok(draft)
            }
            _ => Err("不明なアクションです".to_string()),
        }
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let finished = state["phase"].as_str() == Some("finished");
        let ready: Vec<i64> = state["readySeats"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        let votes = votes_of(state);
        let view_players: Vec<Value> = state["players"]
            .as_array()
            .map(|ps| {
                ps.iter()
                    .map(|p| {
                        let pseat = p["seat"].as_i64().unwrap_or(0);
                        json!({
                            "seat": pseat,
                            "name": p["name"],
                            "left": left_of(state, pseat),
                            "voted": votes.iter().any(|v| v["seat"].as_i64() == Some(pseat)),
                            "ready": ready.contains(&pseat),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let result: Value = if finished {
            json!({
                "winner": state["winner"].as_str().unwrap_or("wolf"),
                "wolfSeat": state["wolfSeat"],
                "majorityWord": state["pair"]["majority"],
                "minorityWord": state["pair"]["minority"],
                "caughtSeat": state["caughtSeat"],
                "tally": state["tally"],
            })
        } else {
            Value::Null
        };
        json!({
            "phase": state["phase"],
            "discussionSec": state["discussionSec"],
            "discussionEndsAt": state["discussionEndsAt"],
            "voteEndsAt": state["voteEndsAt"],
            "you": {
                "word": state["words"].get(seat.to_string()).cloned().unwrap_or(Value::Null),
                "left": left_of(state, seat),
                "voted": votes.iter().any(|v| v["seat"].as_i64() == Some(seat)),
                "ready": ready.contains(&seat),
            },
            "players": view_players,
            "revote": state["revoteUsed"],
            "tiedCandidates": if state["phase"].as_str() == Some("revote") { state["tiedCandidates"].clone() } else { json!([]) },
            "result": result,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        match obj.get("type")?.as_str()? {
            "ready" => Some(json!({ "type": "ready" })),
            "vote" => {
                let target = obj.get("target")?.as_i64()?;
                if target < 0 {
                    return None;
                }
                Some(json!({ "type": "vote", "target": target }))
            }
            _ => None,
        }
    }

    fn parse_options(&self, raw: &Value) -> Option<Result<Value, String>> {
        if !raw.is_object() {
            return Some(Err("オプションが不正です".to_string()));
        }
        Some(
            normalize_discussion_sec(raw.get("discussionSec"))
                .map(|sec| json!({ "discussionSec": sec })),
        )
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
        if state["phase"].as_str() == Some("finished") || left_of(state, seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        if seat >= 0 {
            // left 配列の長さが足りない場合は延ばす。
            if let Some(arr) = draft["left"].as_array_mut() {
                while (arr.len() as i64) <= seat {
                    arr.push(json!(false));
                }
                arr[seat as usize] = json!(true);
            }
        }
        draft["readySeats"] = json!(draft["readySeats"]
            .as_array()
            .map(|a| a
                .iter()
                .filter(|v| v.as_i64() != Some(seat))
                .cloned()
                .collect::<Vec<Value>>())
            .unwrap_or_default());
        draft["votes"] = json!(votes_of(&draft)
            .into_iter()
            .filter(|v| v["seat"].as_i64() != Some(seat) && v["target"].as_i64() != Some(seat))
            .collect::<Vec<Value>>());
        if draft["phase"].as_str() == Some("revote") {
            let tied: Vec<i64> = draft["tiedCandidates"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_i64())
                        .filter(|s| *s != seat)
                        .collect()
                })
                .unwrap_or_default();
            draft["tiedCandidates"] = json!(tied);
            if tied.len() == 1 {
                let target = tied[0];
                draft["votes"] = json!([]);
                let wolf = draft["wolfSeat"].as_i64().unwrap_or(-1);
                finish(
                    &mut draft,
                    if target == wolf { "majority" } else { "wolf" },
                    Some(target),
                );
                return Some(Ok(draft));
            }
            if tied.is_empty() {
                finish(&mut draft, "wolf", None);
                return Some(Ok(draft));
            }
        }
        if finish_if_broken(&mut draft) {
            return Some(Ok(draft));
        }
        let phase = draft["phase"].as_str().unwrap_or("").to_string();
        if phase == "discuss" {
            let active = active_seats(&draft);
            let ready: Vec<i64> = draft["readySeats"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
                .unwrap_or_default();
            if !active.is_empty() && active.iter().all(|s| ready.contains(s)) {
                enter_vote(&mut draft, now_ms());
            }
        } else if phase == "vote" || phase == "revote" {
            let active = active_seats(&draft);
            let votes = votes_of(&draft);
            if !active.is_empty()
                && active
                    .iter()
                    .all(|s| votes.iter().any(|v| v["seat"].as_i64() == Some(*s)))
            {
                resolve_votes(&mut draft, now_ms());
            }
        }
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "discuss" {
            if let Some(ends) = state["discussionEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    enter_vote(&mut draft, now);
                    return Some(draft);
                }
            }
        }
        if phase == "vote" || phase == "revote" {
            if let Some(ends) = state["voteEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    if votes_of(&draft).is_empty() {
                        finish(&mut draft, "wolf", None);
                    } else {
                        resolve_votes(&mut draft, now);
                    }
                    return Some(draft);
                }
            }
        }
        None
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
    fn initial_state_assigns_words() {
        let mut rng = zero_rng();
        let state = WORDWOLF
            .create_state(&players(4), &Value::Null, &mut rng)
            .unwrap();
        // rng=0 → 先頭ペア（りんご/なし）、ウルフは seat0。
        assert_eq!(
            state["pair"],
            json!({"majority": "りんご", "minority": "なし"})
        );
        assert_eq!(state["wolfSeat"], json!(0));
        assert_eq!(state["phase"], json!("discuss"));
        assert_eq!(state["discussionSec"], json!(180));
        let view0 = WORDWOLF.view_for(&state, 0);
        assert_eq!(view0["you"]["word"], json!("なし"));
        let view1 = WORDWOLF.view_for(&state, 1);
        assert_eq!(view1["you"]["word"], json!("りんご"));
        assert_eq!(view1["result"], Value::Null);
    }

    #[test]
    fn player_count_and_option_errors() {
        let mut rng = zero_rng();
        assert_eq!(
            WORDWOLF
                .create_state(&players(2), &Value::Null, &mut rng)
                .unwrap_err(),
            "ワードウルフは3〜6人で遊ぶゲームです"
        );
        assert_eq!(
            WORDWOLF
                .create_state(&players(3), &json!({"discussionSec": 100}), &mut rng)
                .unwrap_err(),
            "議論時間は120・180・240秒のいずれかで指定してください"
        );
        assert_eq!(
            WORDWOLF.parse_options(&json!({"discussionSec": 120})),
            Some(Ok(json!({"discussionSec": 120})))
        );
        assert_eq!(
            WORDWOLF.parse_options(&json!({})),
            Some(Ok(json!({"discussionSec": 180})))
        );
    }

    #[test]
    fn ready_all_enters_vote_and_catch_wolf() {
        let mut rng = zero_rng();
        let mut state = WORDWOLF
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        for seat in 0..3 {
            state = WORDWOLF
                .apply_action(&state, seat, &json!({"type": "ready"}), &mut rng)
                .unwrap();
        }
        assert_eq!(state["phase"], json!("vote"));
        // 全員がウルフ（seat0）を指す。
        state = WORDWOLF
            .apply_action(&state, 1, &json!({"type": "vote", "target": 0}), &mut rng)
            .unwrap();
        state = WORDWOLF
            .apply_action(&state, 2, &json!({"type": "vote", "target": 0}), &mut rng)
            .unwrap();
        state = WORDWOLF
            .apply_action(&state, 0, &json!({"type": "vote", "target": 1}), &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("finished"));
        assert_eq!(state["winner"], json!("majority"));
        assert_eq!(state["caughtSeat"], json!(0));
        let view = WORDWOLF.view_for(&state, 1);
        assert_eq!(view["result"]["wolfSeat"], json!(0));
        assert_eq!(view["result"]["tally"], json!({"0": 2, "1": 1}));
    }

    #[test]
    fn vote_errors_match_original() {
        let mut rng = zero_rng();
        let mut state = WORDWOLF
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            WORDWOLF
                .apply_action(&state, 0, &json!({"type": "vote", "target": 1}), &mut rng)
                .unwrap_err(),
            "今は投票フェーズではありません"
        );
        for seat in 0..3 {
            state = WORDWOLF
                .apply_action(&state, seat, &json!({"type": "ready"}), &mut rng)
                .unwrap();
        }
        assert_eq!(
            WORDWOLF
                .apply_action(&state, 0, &json!({"type": "vote", "target": 0}), &mut rng)
                .unwrap_err(),
            "自分には投票できません"
        );
    }

    #[test]
    fn tick_discussion_timeout_enters_vote() {
        let mut rng = zero_rng();
        let state = WORDWOLF
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        let ends = state["discussionEndsAt"].as_i64().unwrap();
        assert!(WORDWOLF.tick(&state, ends - 1).is_none());
        let next = WORDWOLF.tick(&state, ends).unwrap();
        assert_eq!(next["phase"], json!("vote"));
    }
}
