//! オンライン対戦ゲーム共通のサーバー側ルーム基盤。
//!
//! 原本: deshihito/BOT web/lib/online/server.ts
//! lib/balku/balku-server.ts の流儀をゲーム非依存に一般化したもの。
//! 状態の正本は Bot API 経由の bot_kv（namespace "online_rooms"、キーは
//! ルームコード、レコードに gameId を持つ）。読み込みは初回に kvList で
//! 一括し、以後の処理はメモリ上の状態で完結させる。変更のたびに kvSet
//! を await してから応答し、SSE 購読者へ閲覧者別のビュー
//! （module.viewFor 適用済み）を publish する。
//! BOT API が未設定の環境ではメモリのみで動作する。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{mpsc, Mutex};

use crate::db::bot_api::BotApiClient;
use crate::weblib::online::{get_online_game, OnlineGame, SeatInfo};

use super::balku::{as_int, parse_display_name, parse_expected_revision, parse_player_token};
use super::{new_player_token, new_rng, new_room_code, now_ms, random_hex, RoomError, RoomResult};

const NAMESPACE: &str = "online_rooms";
const ROOM_TTL_MS: i64 = 24 * 60 * 60 * 1000;
const CHAT_KEEP: usize = 100;
const CHAT_VIEW: usize = 50;
const CHAT_MAX_LENGTH: usize = 200;
/// CPU が1手進める間隔（約0.9〜1.5秒）。人間に動きが見える速さにする。
const CPU_DELAY_MIN_MS: i64 = 900;
const CPU_DELAY_SPREAD_MS: i64 = 600;

fn is_false(value: &bool) -> bool {
    !*value
}

/// ルームの着席プレイヤー（原本 OnlinePlayerRecord）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRecord {
    pub token: String,
    pub seat: i64,
    pub name: String,
    pub is_host: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_cpu: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
}

/// ルーム内チャットの1件。playerId は発言時点の seat。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub player_id: i64,
    pub name: String,
    pub text: String,
    pub at: i64,
}

/// ルームレコード（原本 OnlineRoomRecord）。
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineRoomRecord {
    pub code: String,
    pub game_id: String,
    pub max_players: i64,
    pub is_public: bool,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub players: Vec<PlayerRecord>,
    pub game_state: Option<Value>,
    #[serde(default)]
    pub options: Value,
    #[serde(default)]
    pub chat: Vec<ChatMessage>,
    #[serde(default)]
    pub cpu_due_at: Option<i64>,
}

struct Subscriber {
    id: u64,
    token: String,
    sender: mpsc::UnboundedSender<Value>,
}

#[derive(Default)]
struct Inner {
    rooms: Option<HashMap<String, OnlineRoomRecord>>,
    subscribers: HashMap<String, Vec<Subscriber>>,
    next_sub_id: u64,
}

pub struct OnlineStore {
    bot: Option<BotApiClient>,
    inner: Mutex<Inner>,
}

/// ゲームの存在確認（原本 requireGame）。
fn require_game(game_id: &str) -> RoomResult<&'static dyn OnlineGame> {
    get_online_game(game_id).ok_or_else(|| RoomError::not_found("ゲームが見つかりません。"))
}

impl OnlineStore {
    pub fn new(bot: Option<BotApiClient>) -> OnlineStore {
        OnlineStore {
            bot,
            inner: Mutex::new(Inner::default()),
        }
    }

    async fn ensure_loaded(&self, inner: &mut Inner) {
        if inner.rooms.is_some() {
            return;
        }
        let mut map: HashMap<String, OnlineRoomRecord> = HashMap::new();
        if let Some(bot) = &self.bot {
            if let Ok(stored) = bot.kv_list(NAMESPACE).await {
                let now = now_ms();
                for (key, value) in stored {
                    // 原本 isRoomRecord 相当の形チェック＋旧レコード正規化。
                    let updated_at = value.get("updatedAt").and_then(|v| v.as_i64());
                    let valid = value.get("code").is_some_and(|v| v.is_string())
                        && value.get("gameId").is_some_and(|v| v.is_string())
                        && value.get("revision").is_some_and(|v| v.is_number())
                        && updated_at.is_some()
                        && value.get("players").is_some_and(|v| v.is_array())
                        && (value.get("gameState").is_some_and(|v| v.is_null())
                            || value.get("gameState").is_some_and(|v| v.is_object()));
                    if !valid {
                        continue;
                    }
                    if now - updated_at.unwrap() > ROOM_TTL_MS {
                        continue;
                    }
                    let mut value = value;
                    if !value.get("options").is_some_and(|v| v.is_object()) {
                        value["options"] = json!({});
                    }
                    if !value.get("isPublic").is_some_and(|v| v.is_boolean()) {
                        value["isPublic"] = json!(false);
                    }
                    if !value.get("createdAt").is_some_and(|v| v.is_number()) {
                        value["createdAt"] = json!(updated_at.unwrap());
                    }
                    if !value.get("maxPlayers").is_some_and(|v| v.is_number()) {
                        let count = value
                            .get("players")
                            .and_then(|v| v.as_array())
                            .map(|a| a.len())
                            .unwrap_or(0);
                        value["maxPlayers"] = json!(count);
                    }
                    if let Ok(record) = serde_json::from_value::<OnlineRoomRecord>(value) {
                        map.insert(key, record);
                    }
                }
            }
        }
        inner.rooms = Some(map);
    }

    async fn persist_record(&self, record: &OnlineRoomRecord) {
        if let Some(bot) = &self.bot {
            if let Ok(value) = serde_json::to_value(record) {
                let _ = bot.kv_set(NAMESPACE, &record.code, value).await;
            }
        }
    }

    async fn persist_delete(&self, code: &str) {
        if let Some(bot) = &self.bot {
            let _ = bot.kv_delete(NAMESPACE, code).await;
        }
    }

    async fn sweep_expired(&self, inner: &mut Inner) {
        let now = now_ms();
        let expired: Vec<String> = inner
            .rooms
            .as_ref()
            .map(|rooms| {
                rooms
                    .iter()
                    .filter(|(_, record)| now - record.updated_at > ROOM_TTL_MS)
                    .map(|(code, _)| code.clone())
                    .collect()
            })
            .unwrap_or_default();
        for code in expired {
            if let Some(rooms) = inner.rooms.as_mut() {
                rooms.remove(&code);
            }
            self.persist_delete(&code).await;
        }
    }

    /// ルームの存在・gameId・TTL を確認する（原本 requireRoom）。
    async fn require_room(&self, inner: &mut Inner, game_id: &str, code: &str) -> RoomResult<()> {
        let (exists, expired) = match inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) {
            None => (false, false),
            Some(record) => (
                record.game_id == game_id,
                now_ms() - record.updated_at > ROOM_TTL_MS,
            ),
        };
        if expired {
            if let Some(rooms) = inner.rooms.as_mut() {
                rooms.remove(code);
            }
            self.persist_delete(code).await;
        }
        if !exists || expired {
            return Err(RoomError::not_found("ルームが見つかりません。"));
        }
        Ok(())
    }

    /// 状態を差し替え、revision を上げ、永続化してから購読者へ publish する。
    async fn apply_change(&self, inner: &mut Inner, code: &str, next_state: Option<Value>) {
        let snapshot = {
            let Some(record) = inner.rooms.as_mut().and_then(|rooms| rooms.get_mut(code)) else {
                return;
            };
            record.game_state = next_state;
            record.revision += 1;
            record.updated_at = now_ms();
            record.clone()
        };
        self.persist_record(&snapshot).await;
        publish_room(inner, &snapshot);
    }

    /// 進行処理（tick＋CPU）。ルーム読み取り/変更のたびに呼ばれる。
    async fn progress_room(&self, inner: &mut Inner, code: &str, force_cpu: bool) {
        let mut rng = new_rng();
        // tick（時間進行）。エラーは原本どおり握りつぶす。
        let ticked = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            match (get_online_game(&record.game_id), &record.game_state) {
                (Some(game), Some(state)) => game.tick(state, now_ms()),
                _ => None,
            }
        };
        if let Some(next) = ticked {
            self.apply_change(inner, code, Some(next)).await;
        }
        self.progress_cpu(inner, code, force_cpu, &mut rng).await;
    }

    async fn progress_cpu(
        &self,
        inner: &mut Inner,
        code: &str,
        force: bool,
        rng: &mut (dyn FnMut() -> f64 + Send + '_),
    ) {
        let now = now_ms();
        let (game_id, has_state, has_human, due) = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            (
                record.game_id.clone(),
                record.game_state.is_some(),
                record.players.iter().any(|p| !p.is_cpu),
                record.cpu_due_at,
            )
        };
        let Some(game) = get_online_game(&game_id) else {
            set_cpu_due(inner, code, None);
            return;
        };
        if !has_state || !has_human {
            set_cpu_due(inner, code, None);
            return;
        }
        let step = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            find_cpu_step(record, game, rng)
        };
        let Some(step) = step else {
            set_cpu_due(inner, code, None);
            return;
        };
        let mut due = due;
        if due.is_none() {
            due = Some(now + cpu_delay_ms(rng));
            set_cpu_due(inner, code, due);
            if !force {
                return;
            }
        }
        if !force && now < due.unwrap() {
            return;
        }
        set_cpu_due(inner, code, None);
        self.apply_change(inner, code, Some(step)).await;
        // 適用後にまだ CPU の手が残っていれば次の1手を予約する
        let reserve = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            record.game_state.is_some()
                && record.players.iter().any(|p| !p.is_cpu)
                && find_cpu_step(record, game, rng).is_some()
        };
        if reserve {
            set_cpu_due(inner, code, Some(now_ms() + cpu_delay_ms(rng)));
        }
    }

    // --- ルーム操作（すべて Mutex で直列化される） ---

    #[allow(clippy::too_many_arguments)]
    pub async fn create_room(
        &self,
        game_id: &str,
        display_name: String,
        max_players_input: Option<i64>,
        is_public: bool,
        options_input: Option<Value>,
        avatar_url: Option<String>,
    ) -> RoomResult<(String, String)> {
        let game = require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.sweep_expired(&mut inner).await;
        let max_players = max_players_input.unwrap_or(game.max_players() as i64);
        if max_players < game.min_players() as i64 || max_players > game.max_players() as i64 {
            return Err(RoomError::bad_request(format!(
                "人数は{}〜{}人です。",
                game.min_players(),
                game.max_players()
            )));
        }
        let mut options = json!({});
        if let Some(raw) = options_input {
            if raw.is_object() {
                match game.parse_options(&raw) {
                    Some(Ok(parsed)) => {
                        if parsed.is_object() {
                            options = parsed;
                        }
                    }
                    Some(Err(message)) => return Err(RoomError::bad_request(message)),
                    None => options = raw,
                }
            }
        }
        let mut code = new_room_code();
        let mut attempt = 0;
        while inner
            .rooms
            .as_ref()
            .is_some_and(|rooms| rooms.contains_key(&code))
            && attempt < 20
        {
            code = new_room_code();
            attempt += 1;
        }
        if inner
            .rooms
            .as_ref()
            .is_some_and(|rooms| rooms.contains_key(&code))
        {
            return Err(RoomError::known(
                503,
                "ルームを作成できませんでした。もう一度お試しください。",
            ));
        }
        let player_token = new_player_token();
        let now = now_ms();
        let record = OnlineRoomRecord {
            code: code.clone(),
            game_id: game_id.to_string(),
            max_players,
            is_public,
            revision: 1,
            created_at: now,
            updated_at: now,
            players: vec![PlayerRecord {
                token: player_token.clone(),
                seat: 0,
                name: display_name,
                is_host: true,
                is_cpu: false,
                avatar: avatar_url,
            }],
            game_state: None,
            options,
            chat: Vec::new(),
            cpu_due_at: None,
        };
        if let Some(rooms) = inner.rooms.as_mut() {
            rooms.insert(code.clone(), record.clone());
        }
        self.persist_record(&record).await;
        Ok((code, player_token))
    }

    pub async fn join_room(
        &self,
        game_id: &str,
        code: &str,
        display_name: String,
        avatar_url: Option<String>,
    ) -> RoomResult<(String, String)> {
        require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let (seat, state) = {
            let record = room_ref(&inner, code)?;
            if record.game_state.is_some() {
                return Err(RoomError::bad_request("すでに開始されています。"));
            }
            if record.players.len() as i64 >= record.max_players {
                return Err(RoomError::bad_request("満席です。"));
            }
            (record.players.len() as i64, record.game_state.clone())
        };
        let player_token = new_player_token();
        {
            let record = room_mut(&mut inner, code)?;
            record.players.push(PlayerRecord {
                token: player_token.clone(),
                seat,
                name: display_name,
                is_host: false,
                is_cpu: false,
                avatar: avatar_url,
            });
        }
        self.apply_change(&mut inner, code, state).await;
        Ok((code.to_string(), player_token))
    }

    pub async fn list_public_rooms(&self, game_id: &str) -> RoomResult<Vec<Value>> {
        require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.sweep_expired(&mut inner).await;
        let mut records: Vec<&OnlineRoomRecord> = inner
            .rooms
            .as_ref()
            .map(|rooms| {
                rooms
                    .values()
                    .filter(|record| {
                        record.game_id == game_id && record.is_public && record.game_state.is_none()
                    })
                    .collect()
            })
            .unwrap_or_default();
        records.sort_by_key(|record| std::cmp::Reverse(record.created_at));
        Ok(records
            .iter()
            .map(|record| {
                json!({
                    "code": record.code,
                    "gameId": record.game_id,
                    "maxPlayers": record.max_players,
                    "playerCount": record.players.len(),
                    "createdAt": record.created_at,
                })
            })
            .collect())
    }

    pub async fn get_room(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
    ) -> RoomResult<Value> {
        require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        self.progress_room(&mut inner, code, false).await;
        let record = room_ref(&inner, code)?;
        Ok(to_view(record, &player))
    }

    pub async fn touch_room(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
    ) -> RoomResult<()> {
        require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        require_player(&inner, code, player_token)?;
        self.progress_room(&mut inner, code, false).await;
        Ok(())
    }

    pub async fn subscribe(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
        sender: mpsc::UnboundedSender<Value>,
    ) -> RoomResult<(Value, u64)> {
        require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        self.progress_room(&mut inner, code, false).await;
        let view = {
            let record = room_ref(&inner, code)?;
            to_view(record, &player)
        };
        inner.next_sub_id += 1;
        let id = inner.next_sub_id;
        inner
            .subscribers
            .entry(code.to_string())
            .or_default()
            .push(Subscriber {
                id,
                token: player_token.to_string(),
                sender,
            });
        Ok((view, id))
    }

    pub async fn unsubscribe(&self, code: &str, sub_id: u64) {
        let mut inner = self.inner.lock().await;
        if let Some(subs) = inner.subscribers.get_mut(code) {
            subs.retain(|sub| sub.id != sub_id);
            if subs.is_empty() {
                inner.subscribers.remove(code);
            }
        }
    }

    pub async fn start_game(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
        expected_revision: i64,
    ) -> RoomResult<i64> {
        let game = require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        if !player.is_host {
            return Err(RoomError::forbidden(
                "対戦を開始できるのはルーム作成者だけです。",
            ));
        }
        let mut rng = new_rng();
        let next = {
            let record = room_ref(&inner, code)?;
            if record.revision != expected_revision {
                return Err(RoomError::conflict("最新の参加状況を確認してください。"));
            }
            if record.game_state.is_some() {
                return Err(RoomError::bad_request("すでに開始されています。"));
            }
            if (record.players.len() as i64) < game.min_players() as i64 {
                return Err(RoomError::bad_request(format!(
                    "対戦開始には{}人以上が必要です。",
                    game.min_players()
                )));
            }
            let mut sorted: Vec<&PlayerRecord> = record.players.iter().collect();
            sorted.sort_by_key(|p| p.seat);
            let seat_infos: Vec<SeatInfo> = sorted
                .iter()
                .map(|p| SeatInfo {
                    seat: p.seat,
                    name: p.name.clone(),
                })
                .collect();
            game.create_state(&seat_infos, &record.options, &mut rng)
                .map_err(RoomError::bad_request)?
        };
        self.apply_change(&mut inner, code, Some(next)).await;
        self.progress_cpu(&mut inner, code, false, &mut rng).await;
        Ok(room_ref(&inner, code)?.revision)
    }

    pub async fn restart_game(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
        expected_revision: i64,
    ) -> RoomResult<i64> {
        let game = require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        if !player.is_host {
            return Err(RoomError::forbidden(
                "再戦を準備できるのはルーム作成者だけです。",
            ));
        }
        {
            let record = room_ref(&inner, code)?;
            if record.revision != expected_revision {
                return Err(RoomError::conflict(
                    "盤面が更新されました。もう一度お試しください。",
                ));
            }
            match &record.game_state {
                None => return Err(RoomError::bad_request("対戦終了後に再戦を準備できます。")),
                Some(state) if !game.is_finished(state) => {
                    return Err(RoomError::bad_request("対戦終了後に再戦を準備できます。"))
                }
                _ => {}
            }
        }
        set_cpu_due(&mut inner, code, None);
        self.apply_change(&mut inner, code, None).await;
        Ok(room_ref(&inner, code)?.revision)
    }

    pub async fn leave_room(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
        expected_revision: i64,
    ) -> RoomResult<()> {
        let game = require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        let (next_state, was_lobby, was_host) = {
            let record = room_ref(&inner, code)?;
            if record.revision != expected_revision {
                return Err(RoomError::conflict(
                    "退出処理中に盤面が更新されました。もう一度お試しください。",
                ));
            }
            let was_lobby = record.game_state.is_none();
            let was_finished = match &record.game_state {
                None => false,
                Some(state) => game.is_finished(state),
            };
            let mut next_state = record.game_state.clone();
            if !was_lobby && !was_finished {
                let state = record.game_state.as_ref().unwrap();
                match game.on_player_left(state, player.seat) {
                    None => {
                        return Err(RoomError::bad_request(
                            "このゲームでは対戦中の退出はできません。",
                        ))
                    }
                    Some(Ok(next)) => next_state = Some(next),
                    Some(Err(message)) => return Err(RoomError::bad_request(message)),
                }
            }
            (next_state, was_lobby, player.is_host)
        };
        let empty = {
            let record = room_mut(&mut inner, code)?;
            record.players.retain(|p| p.token != player_token);
            if record.players.is_empty() {
                true
            } else {
                if was_lobby {
                    // ロビー退出では seat を振り直して残りのプレイヤーと
                    // 同期させる。対戦中・終了後は振り直さない。
                    record.players.sort_by_key(|p| p.seat);
                    for (index, p) in record.players.iter_mut().enumerate() {
                        p.seat = index as i64;
                    }
                }
                if was_host && !record.players.iter().any(|p| p.is_host) {
                    let mut order: Vec<usize> = (0..record.players.len()).collect();
                    order.sort_by_key(|&i| record.players[i].seat);
                    let promoted = order
                        .iter()
                        .copied()
                        .find(|&i| !record.players[i].is_cpu)
                        .or_else(|| order.first().copied());
                    if let Some(index) = promoted {
                        record.players[index].is_host = true;
                    }
                }
                false
            }
        };
        if empty {
            if let Some(rooms) = inner.rooms.as_mut() {
                rooms.remove(code);
            }
            inner.subscribers.remove(code);
            self.persist_delete(code).await;
            return Ok(());
        }
        self.apply_change(&mut inner, code, next_state).await;
        let mut rng = new_rng();
        self.progress_cpu(&mut inner, code, false, &mut rng).await;
        Ok(())
    }

    pub async fn apply_move(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
        expected_revision: i64,
        raw_action: Value,
    ) -> RoomResult<i64> {
        let game = require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        let mut rng = new_rng();
        let next = {
            let record = room_ref(&inner, code)?;
            let Some(state) = &record.game_state else {
                return Err(RoomError::bad_request("対戦が開始されていません。"));
            };
            if game.is_finished(state) {
                return Err(RoomError::bad_request("対戦は終了しています。"));
            }
            let Some(action) = game.parse_action(&raw_action) else {
                return Err(RoomError::bad_request("操作の形式が正しくありません。"));
            };
            if record.revision != expected_revision {
                return Err(RoomError::conflict(
                    "誰かが先に操作しました。盤面を同期しました。",
                ));
            }
            game.apply_action(state, player.seat, &action, &mut rng)
                .map_err(RoomError::bad_request)?
        };
        self.apply_change(&mut inner, code, Some(next)).await;
        self.progress_cpu(&mut inner, code, false, &mut rng).await;
        Ok(room_ref(&inner, code)?.revision)
    }

    pub async fn post_chat(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
        raw_text: &str,
    ) -> RoomResult<(i64, ChatMessage)> {
        let game = require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        if !game.chat_enabled() {
            return Err(RoomError::bad_request(
                "このゲームではチャットは使えません。",
            ));
        }
        let text = raw_text.trim().to_string();
        if text.is_empty() {
            return Err(RoomError::bad_request("メッセージを入力してください。"));
        }
        if text.chars().count() > CHAT_MAX_LENGTH {
            return Err(RoomError::bad_request(
                "メッセージは200文字以内で入力してください。",
            ));
        }
        let message = ChatMessage {
            id: format!("chat-{}", random_hex(6)),
            player_id: player.seat,
            name: player.name.clone(),
            text,
            at: now_ms(),
        };
        let state = {
            let record = room_mut(&mut inner, code)?;
            record.chat.push(message.clone());
            let overflow = record.chat.len().saturating_sub(CHAT_KEEP);
            if overflow > 0 {
                record.chat.drain(0..overflow);
            }
            record.game_state.clone()
        };
        self.apply_change(&mut inner, code, state).await;
        Ok((room_ref(&inner, code)?.revision, message))
    }

    pub async fn set_cpu(
        &self,
        game_id: &str,
        code: &str,
        player_token: &str,
        action: &str,
        seat: Option<i64>,
    ) -> RoomResult<i64> {
        let game = require_game(game_id)?;
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, game_id, code).await?;
        let player = require_player(&inner, code, player_token)?;
        if !player.is_host {
            return Err(RoomError::forbidden(
                "CPUを操作できるのはルーム作成者だけです。",
            ));
        }
        if !game.cpu_supported() {
            return Err(RoomError::bad_request("このゲームではCPUは使えません。"));
        }
        {
            let record = room_ref(&inner, code)?;
            if record.game_state.is_some() {
                return Err(RoomError::bad_request(
                    "CPUの追加・削除は待機中のみ可能です。",
                ));
            }
        }
        if action == "add" {
            let state = {
                let record = room_mut(&mut inner, code)?;
                if record.players.len() as i64 >= record.max_players {
                    return Err(RoomError::bad_request("満席です。"));
                }
                let name = next_cpu_name(&record.players);
                let cpu_seat = record.players.len() as i64;
                record.players.push(PlayerRecord {
                    token: new_player_token(),
                    seat: cpu_seat,
                    name,
                    is_host: false,
                    is_cpu: true,
                    avatar: None,
                });
                record.game_state.clone()
            };
            self.apply_change(&mut inner, code, state).await;
            return Ok(room_ref(&inner, code)?.revision);
        }
        // remove
        let state = {
            let record = room_mut(&mut inner, code)?;
            let Some(seat) = seat else {
                return Err(RoomError::bad_request("外すCPUの席を指定してください。"));
            };
            let target = record.players.iter().find(|p| p.seat == seat);
            match target {
                Some(target) if target.is_cpu => {}
                _ => {
                    return Err(RoomError::bad_request(
                        "指定された席のCPUが見つかりません。",
                    ))
                }
            }
            let target_token = target.unwrap().token.clone();
            record.players.retain(|p| p.token != target_token);
            record.players.sort_by_key(|p| p.seat);
            for (index, p) in record.players.iter_mut().enumerate() {
                p.seat = index as i64;
            }
            record.game_state.clone()
        };
        self.apply_change(&mut inner, code, state).await;
        Ok(room_ref(&inner, code)?.revision)
    }
}

/// CPU が今すぐ適用できる1手を探す（原本 findCpuStep）。cpuAction が
/// 返した手を applyAction で試行し、成功するものだけを本当の手とみなす。
fn find_cpu_step(
    record: &OnlineRoomRecord,
    game: &dyn OnlineGame,
    rng: &mut (dyn FnMut() -> f64 + Send + '_),
) -> Option<Value> {
    if !game.cpu_supported() {
        return None;
    }
    let state = record.game_state.as_ref()?;
    if game.is_finished(state) {
        return None;
    }
    let mut cpu_seats: Vec<i64> = record
        .players
        .iter()
        .filter(|p| p.is_cpu)
        .map(|p| p.seat)
        .collect();
    cpu_seats.sort_unstable();
    for seat in cpu_seats {
        let Some(action) = game.cpu_action(state, seat, rng) else {
            continue;
        };
        if let Ok(next) = game.apply_action(state, seat, &action, rng) {
            return Some(next);
        }
    }
    None
}

/// 次の CPU 名（原本 nextCpuName: `CPU ${n}` の最小の未使用番号）。
fn next_cpu_name(players: &[PlayerRecord]) -> String {
    let mut n = 1;
    while players.iter().any(|p| p.name == format!("CPU {}", n)) {
        n += 1;
    }
    format!("CPU {}", n)
}

fn room_ref<'a>(inner: &'a Inner, code: &str) -> RoomResult<&'a OnlineRoomRecord> {
    inner
        .rooms
        .as_ref()
        .and_then(|rooms| rooms.get(code))
        .ok_or_else(|| RoomError::not_found("ルームが見つかりません。"))
}

fn room_mut<'a>(inner: &'a mut Inner, code: &str) -> RoomResult<&'a mut OnlineRoomRecord> {
    inner
        .rooms
        .as_mut()
        .and_then(|rooms| rooms.get_mut(code))
        .ok_or_else(|| RoomError::not_found("ルームが見つかりません。"))
}

fn require_player(inner: &Inner, code: &str, token: &str) -> RoomResult<PlayerRecord> {
    let record = room_ref(inner, code)?;
    record
        .players
        .iter()
        .find(|p| p.token == token)
        .cloned()
        .ok_or_else(|| RoomError::forbidden("このルームの参加権限がありません。"))
}

fn set_cpu_due(inner: &mut Inner, code: &str, due: Option<i64>) {
    if let Some(record) = inner.rooms.as_mut().and_then(|rooms| rooms.get_mut(code)) {
        record.cpu_due_at = due;
    }
}

fn cpu_delay_ms(rng: &mut (dyn FnMut() -> f64 + Send + '_)) -> i64 {
    CPU_DELAY_MIN_MS + (rng() * CPU_DELAY_SPREAD_MS as f64).floor() as i64
}

fn publish_room(inner: &mut Inner, record: &OnlineRoomRecord) {
    let Some(subs) = inner.subscribers.get_mut(&record.code) else {
        return;
    };
    let code = record.code.clone();
    subs.retain(|sub| {
        let Some(player) = record.players.iter().find(|p| p.token == sub.token) else {
            return false;
        };
        sub.sender.send(to_view(record, player)).is_ok()
    });
    if subs.is_empty() {
        inner.subscribers.remove(&code);
    }
}

/// 閲覧者別ビュー（原本 toView / OnlineRoomView）。
pub fn to_view(record: &OnlineRoomRecord, player: &PlayerRecord) -> Value {
    let game = get_online_game(&record.game_id);
    let is_lobby = record.game_state.is_none();
    let status = if is_lobby {
        "lobby".to_string()
    } else {
        match (game, &record.game_state) {
            (Some(game), Some(state)) => game.phase_of(state),
            _ => "unknown".to_string(),
        }
    };
    let state_view = match (game, &record.game_state) {
        (Some(game), Some(state)) => game.view_for(state, player.seat),
        _ => Value::Null,
    };
    let mut sorted: Vec<&PlayerRecord> = record.players.iter().collect();
    sorted.sort_by_key(|p| p.seat);
    let players: Vec<Value> = sorted
        .iter()
        .map(|p| {
            let mut view = json!({
                "seat": p.seat,
                "name": p.name,
                "isHost": p.is_host,
                "isCpu": p.is_cpu,
            });
            if let Some(avatar) = &p.avatar {
                view["avatar"] = Value::String(avatar.clone());
            }
            view
        })
        .collect();
    let chat: Vec<Value> = record
        .chat
        .iter()
        .skip(record.chat.len().saturating_sub(CHAT_VIEW))
        .map(|message| serde_json::to_value(message).expect("chat serializes"))
        .collect();
    let mut cpu_seats: Vec<i64> = record
        .players
        .iter()
        .filter(|p| p.is_cpu)
        .map(|p| p.seat)
        .collect();
    cpu_seats.sort_unstable();
    json!({
        "code": record.code,
        "gameId": record.game_id,
        "status": status,
        "revision": record.revision,
        "maxPlayers": record.max_players,
        "minPlayers": game.map(|g| g.min_players()).unwrap_or(record.players.len()),
        "cpuSupported": game.is_some_and(|g| g.cpu_supported()),
        "chatEnabled": game.is_some_and(|g| g.chat_enabled()),
        "player": {
            "seat": player.seat,
            "displayName": player.name,
            "isHost": player.is_host,
        },
        "players": players,
        "state": state_view,
        "chat": chat,
        "cpuSeats": cpu_seats,
    })
}

// --- 入力検証（原本 online/server.ts の手書き検証相当） ---

fn as_body(value: &Value) -> RoomResult<&serde_json::Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| RoomError::bad_request("リクエストの形式が正しくありません。"))
}

pub fn parse_room_code_value(value: Option<&Value>) -> RoomResult<String> {
    let Some(raw) = value.and_then(|v| v.as_str()) else {
        return Err(RoomError::bad_request("ルームコードは6文字です。"));
    };
    super::balku::parse_room_code(raw)
}

/// アバター URL は Discord CDN のものだけ通す（原本 parseAvatarUrl）。
/// 不正な値はエラーにせず未設定に倒す。
pub fn parse_avatar_url(value: Option<&Value>) -> Option<String> {
    let url = value?.as_str()?;
    if url.chars().count() > 512 {
        return None;
    }
    let rest = url.strip_prefix("https://cdn.discordapp.com/")?;
    let path = rest
        .strip_prefix("avatars/")
        .or_else(|| rest.strip_prefix("embed/avatars/"))?;
    let (path_part, query) = match path.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (path, None),
    };
    if path_part.is_empty() || path_part.chars().any(|c| c.is_whitespace() || c == '#') {
        return None;
    }
    if let Some(query) = query {
        if query.chars().any(|c| c.is_whitespace() || c == '#') {
            return None;
        }
    }
    Some(url.to_string())
}

/// 作成ボディ: (displayName, maxPlayers, isPublic, options, avatarUrl)。
#[allow(clippy::type_complexity)]
pub fn parse_create_room_body(
    body: &Value,
) -> RoomResult<(String, Option<i64>, bool, Option<Value>, Option<String>)> {
    let data = as_body(body)?;
    let display_name = parse_display_name(data.get("displayName"))?;
    let max_players = match data.get("maxPlayers") {
        None => None,
        Some(v) => {
            let n = as_int(v).unwrap_or(0);
            if !(1..=32).contains(&n) {
                return Err(RoomError::bad_request("人数が正しくありません。"));
            }
            Some(n)
        }
    };
    let is_public = match data.get("isPublic") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(RoomError::bad_request("公開設定が正しくありません。")),
    };
    let options = match data.get("options") {
        Some(v) if v.is_object() => Some(v.clone()),
        _ => None,
    };
    let avatar_url = parse_avatar_url(data.get("avatarUrl"));
    Ok((display_name, max_players, is_public, options, avatar_url))
}

/// 参加ボディ: (code, displayName, avatarUrl)。
pub fn parse_join_room_body(body: &Value) -> RoomResult<(String, String, Option<String>)> {
    let data = as_body(body)?;
    let code = parse_room_code_value(data.get("code"))?;
    let display_name = parse_display_name(data.get("displayName"))?;
    let avatar_url = parse_avatar_url(data.get("avatarUrl"));
    Ok((code, display_name, avatar_url))
}

pub fn parse_token_revision_body(body: &Value) -> RoomResult<(String, i64)> {
    let data = as_body(body)?;
    Ok((
        parse_player_token(data.get("playerToken"))?,
        parse_expected_revision(data.get("expectedRevision"))?,
    ))
}

pub fn parse_chat_body(body: &Value) -> RoomResult<(String, String)> {
    let data = as_body(body)?;
    let Some(text) = data.get("text").and_then(|v| v.as_str()) else {
        return Err(RoomError::bad_request(
            "メッセージの形式が正しくありません。",
        ));
    };
    Ok((
        parse_player_token(data.get("playerToken"))?,
        text.to_string(),
    ))
}

pub fn parse_cpu_body(body: &Value) -> RoomResult<(String, String, Option<i64>)> {
    let data = as_body(body)?;
    let action = data.get("action").and_then(|v| v.as_str()).unwrap_or("");
    if action != "add" && action != "remove" {
        return Err(RoomError::bad_request("操作の形式が正しくありません。"));
    }
    let seat = match data.get("seat") {
        None => None,
        Some(v) => {
            let n = as_int(v).unwrap_or(-1);
            if !(0..=63).contains(&n) {
                return Err(RoomError::bad_request("席の指定が正しくありません。"));
            }
            Some(n)
        }
    };
    Ok((
        parse_player_token(data.get("playerToken"))?,
        action.to_string(),
        seat,
    ))
}

/// 移動ボディ: (playerToken, expectedRevision, action raw)。
pub fn parse_move_body(body: &Value) -> RoomResult<(String, i64, Value)> {
    let data = as_body(body)?;
    Ok((
        parse_player_token(data.get("playerToken"))?,
        parse_expected_revision(data.get("expectedRevision"))?,
        data.get("action").cloned().unwrap_or(Value::Null),
    ))
}
