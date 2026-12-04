//! BALKU ルームのサーバー側ストア。
//!
//! 原本: deshihito/BOT web/lib/balku/balku-server.ts
//! 状態の正本は Bot API 経由の bot_kv（namespace "balku_rooms"、キーは
//! ルームコード）。読み込みは初回に kvList で一括して行い、以後の処理は
//! メモリ上の状態で完結させる。変更のたびに kvSet を await してから
//! 応答し、revision 上昇時に SSE 購読者へ閲覧者別ビューを publish する。
//! BOT API が未設定の環境ではメモリのみで動作する。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{mpsc, Mutex};

use crate::db::bot_api::BotApiClient;
use crate::weblib::balku_cpu::{apply_cpu_step_to_state, cpu_action_pending, next_cpu_name};
use crate::weblib::balku_game::{
    add_lobby_player, apply_action, create_lobby_state, expire_timed_out_turn,
    remove_player_from_state, reset_to_lobby, snapshot_for, start_game, GameAction, MaterialKind,
    Phase, RoomGameState,
};

use super::{new_player_token, new_rng, new_room_code, now_ms, random_hex, RoomError, RoomResult};

const NAMESPACE: &str = "balku_rooms";
const ROOM_TTL_MS: i64 = 24 * 60 * 60 * 1000;
const CHAT_KEEP: usize = 100;
const CHAT_VIEW: usize = 50;
const CHAT_MAX_LENGTH: usize = 200;
/// CPU が1手進める間隔（約1.2〜2.0秒）。人間に動きが見える速さにする。
const CPU_DELAY_MIN_MS: i64 = 1200;
const CPU_DELAY_SPREAD_MS: i64 = 800;

fn is_false(value: &bool) -> bool {
    !*value
}

/// ルームの着席プレイヤー（原本 BalkuPlayerRecord）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRecord {
    pub token: String,
    pub seat: i64,
    pub name: String,
    pub is_host: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_cpu: bool,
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

/// ルームレコード（原本 BalkuRoomRecord）。
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BalkuRoomRecord {
    pub code: String,
    pub max_players: i64,
    pub is_public: bool,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub players: Vec<PlayerRecord>,
    pub state: RoomGameState,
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
    rooms: Option<HashMap<String, BalkuRoomRecord>>,
    subscribers: HashMap<String, Vec<Subscriber>>,
    next_sub_id: u64,
}

pub struct BalkuStore {
    bot: Option<BotApiClient>,
    inner: Mutex<Inner>,
}

impl BalkuStore {
    pub fn new(bot: Option<BotApiClient>) -> BalkuStore {
        BalkuStore {
            bot,
            inner: Mutex::new(Inner::default()),
        }
    }

    async fn ensure_loaded(&self, inner: &mut Inner) {
        if inner.rooms.is_some() {
            return;
        }
        let mut map: HashMap<String, BalkuRoomRecord> = HashMap::new();
        if let Some(bot) = &self.bot {
            if let Ok(stored) = bot.kv_list(NAMESPACE).await {
                let now = now_ms();
                for (key, value) in stored {
                    // 原本 isRoomRecord 相当の形チェックをしてから取り込む。
                    let updated_at = value.get("updatedAt").and_then(|v| v.as_i64());
                    let valid = value.get("code").is_some_and(|v| v.is_string())
                        && value.get("revision").is_some_and(|v| v.is_number())
                        && updated_at.is_some()
                        && value.get("players").is_some_and(|v| v.is_array())
                        && value
                            .get("state")
                            .is_some_and(|v| v.get("players").is_some_and(|p| p.is_array()));
                    if !valid {
                        continue;
                    }
                    if now - updated_at.unwrap() > ROOM_TTL_MS {
                        continue;
                    }
                    if let Ok(record) = serde_json::from_value::<BalkuRoomRecord>(value) {
                        map.insert(key, record);
                    }
                }
            }
        }
        inner.rooms = Some(map);
    }

    /// 変更を即座に永続化する。失敗してもメモリ上の状態が正として続ける。
    async fn persist_record(&self, record: &BalkuRoomRecord) {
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

    /// ルームの存在と TTL を確認する（原本 requireRoom）。
    async fn require_room(&self, inner: &mut Inner, code: &str) -> RoomResult<()> {
        let expired = match inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) {
            None => return Err(RoomError::not_found("ルームが見つかりません。")),
            Some(record) => now_ms() - record.updated_at > ROOM_TTL_MS,
        };
        if expired {
            if let Some(rooms) = inner.rooms.as_mut() {
                rooms.remove(code);
            }
            self.persist_delete(code).await;
            return Err(RoomError::not_found("ルームが見つかりません。"));
        }
        Ok(())
    }

    /// 状態を差し替え、revision を上げ、永続化してから購読者へ publish する。
    async fn apply_change(&self, inner: &mut Inner, code: &str, next_state: RoomGameState) {
        let snapshot = {
            let Some(record) = inner.rooms.as_mut().and_then(|rooms| rooms.get_mut(code)) else {
                return;
            };
            record.state = next_state;
            record.revision += 1;
            record.updated_at = now_ms();
            record.clone()
        };
        self.persist_record(&snapshot).await;
        publish_room(inner, &snapshot);
    }

    /// 進行処理（期限切れ＋CPU）。ルーム読み取り/変更のたびに呼ばれる。
    async fn progress_room(
        &self,
        inner: &mut Inner,
        code: &str,
        force_cpu: bool,
    ) -> RoomResult<()> {
        let mut rng = new_rng();
        let now = now_ms();
        let expired = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return Ok(());
            };
            expire_timed_out_turn(&record.state, now, &mut rng).map_err(RoomError::Internal)?
        };
        if let Some(next) = expired {
            self.apply_change(inner, code, next).await;
        }
        self.progress_cpu(inner, code, force_cpu, &mut rng).await;
        Ok(())
    }

    async fn progress_cpu(
        &self,
        inner: &mut Inner,
        code: &str,
        force: bool,
        rng: &mut (dyn FnMut() -> f64 + Send + '_),
    ) {
        let now = now_ms();
        let (active, has_human, cpu_seats, due) = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            (
                record.state.phase == Phase::Active,
                record.players.iter().any(|p| !p.is_cpu),
                cpu_seats_of(record),
                record.cpu_due_at,
            )
        };
        if !active || !has_human {
            set_cpu_due(inner, code, None);
            return;
        }
        let pending = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            !cpu_seats.is_empty() && cpu_action_pending(&record.state, &cpu_seats)
        };
        if !pending {
            set_cpu_due(inner, code, None);
            return;
        }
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
        let next = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            apply_cpu_step_to_state(&record.state, &cpu_seats, now, rng)
        };
        let Some(next) = next else {
            return;
        };
        self.apply_change(inner, code, next).await;
        // 適用後にまだ CPU の手が残っていれば次の1手を予約する
        let reserve = {
            let Some(record) = inner.rooms.as_ref().and_then(|rooms| rooms.get(code)) else {
                return;
            };
            record.state.phase == Phase::Active
                && record.players.iter().any(|p| !p.is_cpu)
                && cpu_action_pending(&record.state, &cpu_seats_of(record))
        };
        if reserve {
            set_cpu_due(inner, code, Some(now_ms() + cpu_delay_ms(rng)));
        }
    }

    // --- ルーム操作（すべて Mutex で直列化される） ---

    pub async fn create_room(
        &self,
        display_name: String,
        max_players: i64,
        is_public: bool,
    ) -> RoomResult<(String, String)> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.sweep_expired(&mut inner).await;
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
        let record = BalkuRoomRecord {
            code: code.clone(),
            max_players,
            is_public,
            revision: 1,
            created_at: now,
            updated_at: now,
            players: vec![PlayerRecord {
                token: player_token.clone(),
                seat: 0,
                name: display_name.clone(),
                is_host: true,
                is_cpu: false,
            }],
            state: create_lobby_state(&display_name),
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
        code: &str,
        display_name: String,
    ) -> RoomResult<(String, String)> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let now = now_ms();
        let (next, seat) = {
            let record = room_mut(&mut inner, code)?;
            if record.state.phase != Phase::Lobby {
                return Err(RoomError::bad_request("この対戦はすでに開始されています。"));
            }
            if record.players.len() as i64 >= record.max_players {
                return Err(RoomError::bad_request("このルームは満席です。"));
            }
            let next = add_lobby_player(&record.state, &display_name, now)
                .map_err(RoomError::bad_request)?;
            let seat = next.players.len() as i64 - 1;
            (next, seat)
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
            });
        }
        self.apply_change(&mut inner, code, next).await;
        Ok((code.to_string(), player_token))
    }

    pub async fn list_public_rooms(&self) -> RoomResult<Vec<Value>> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.sweep_expired(&mut inner).await;
        let mut records: Vec<&BalkuRoomRecord> = inner
            .rooms
            .as_ref()
            .map(|rooms| {
                rooms
                    .values()
                    .filter(|record| record.is_public && record.state.phase == Phase::Lobby)
                    .collect()
            })
            .unwrap_or_default();
        records.sort_by_key(|record| std::cmp::Reverse(record.created_at));
        Ok(records
            .iter()
            .map(|record| {
                json!({
                    "code": record.code,
                    "maxPlayers": record.max_players,
                    "playerCount": record.state.players.len(),
                    "createdAt": record.created_at,
                })
            })
            .collect())
    }

    /// 取得時に進行処理を適用し、変わっていたら保存する。
    pub async fn get_room(&self, code: &str, player_token: &str) -> RoomResult<Value> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
        self.progress_room(&mut inner, code, false).await?;
        let record = room_ref(&inner, code)?;
        Ok(to_view(record, &player))
    }

    /// SSE ハートビート等からの軽い「触る」操作。進行処理だけを回す。
    pub async fn touch_room(&self, code: &str, player_token: &str) -> RoomResult<()> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        require_player(&inner, code, player_token)?;
        self.progress_room(&mut inner, code, false).await
    }

    /// SSE 用の購読登録。進行処理を適用したうえで現在のビューを返し、
    /// 以後の revision 上昇は sender へ publish される。
    pub async fn subscribe(
        &self,
        code: &str,
        player_token: &str,
        sender: mpsc::UnboundedSender<Value>,
    ) -> RoomResult<(Value, u64)> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
        self.progress_room(&mut inner, code, false).await?;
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
        code: &str,
        player_token: &str,
        expected_revision: i64,
    ) -> RoomResult<i64> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
        if !player.is_host {
            return Err(RoomError::forbidden(
                "対戦を開始できるのはルーム作成者だけです。",
            ));
        }
        let mut rng = new_rng();
        let now = now_ms();
        let next = {
            let record = room_ref(&inner, code)?;
            if record.revision != expected_revision {
                return Err(RoomError::conflict("最新の参加状況を確認してください。"));
            }
            start_game(&record.state, now, &mut rng).map_err(RoomError::bad_request)?
        };
        self.apply_change(&mut inner, code, next).await;
        self.progress_cpu(&mut inner, code, false, &mut rng).await;
        Ok(room_ref(&inner, code)?.revision)
    }

    pub async fn restart_game(
        &self,
        code: &str,
        player_token: &str,
        expected_revision: i64,
    ) -> RoomResult<i64> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
        if !player.is_host {
            return Err(RoomError::forbidden(
                "再戦を準備できるのはルーム作成者だけです。",
            ));
        }
        let now = now_ms();
        let next = {
            let record = room_ref(&inner, code)?;
            if record.revision != expected_revision {
                return Err(RoomError::conflict(
                    "盤面が更新されました。もう一度お試しください。",
                ));
            }
            if record.state.phase != Phase::Finished {
                return Err(RoomError::bad_request("対戦終了後に再戦を準備できます。"));
            }
            reset_to_lobby(&record.state, now)
        };
        self.apply_change(&mut inner, code, next).await;
        let mut rng = new_rng();
        self.progress_cpu(&mut inner, code, false, &mut rng).await;
        Ok(room_ref(&inner, code)?.revision)
    }

    pub async fn leave_room(
        &self,
        code: &str,
        player_token: &str,
        expected_revision: i64,
    ) -> RoomResult<()> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
        let mut rng = new_rng();
        let now = now_ms();
        let (next, was_lobby, was_host) = {
            let record = room_ref(&inner, code)?;
            if record.revision != expected_revision {
                return Err(RoomError::conflict(
                    "退出処理中に盤面が更新されました。もう一度お試しください。",
                ));
            }
            let next = remove_player_from_state(&record.state, player.seat, now, &mut rng)
                .map_err(RoomError::bad_request)?;
            (next, record.state.phase == Phase::Lobby, player.is_host)
        };
        let empty = {
            let record = room_mut(&mut inner, code)?;
            record.players.retain(|p| p.token != player_token);
            if record.players.is_empty() {
                true
            } else {
                if was_lobby {
                    // ロビー退出ではエンジン側の seat が振り直されるため、
                    // 残りのプレイヤーレコードも同じ順序で seat を振り直す
                    record.players.sort_by_key(|p| p.seat);
                    for (index, p) in record.players.iter_mut().enumerate() {
                        p.seat = index as i64;
                    }
                }
                if was_host && !record.players.iter().any(|p| p.is_host) {
                    // ホストが抜けたら人間の最若席をホストにする。
                    // 人間が居ない場合のみ CPU が引き継ぐ。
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
        self.apply_change(&mut inner, code, next).await;
        self.progress_cpu(&mut inner, code, false, &mut rng).await;
        Ok(())
    }

    pub async fn apply_move(
        &self,
        code: &str,
        player_token: &str,
        expected_revision: i64,
        action: GameAction,
    ) -> RoomResult<i64> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
        let mut rng = new_rng();
        let now = now_ms();
        let expired = {
            let record = room_ref(&inner, code)?;
            if record.revision != expected_revision {
                return Err(RoomError::conflict(
                    "誰かが先に操作しました。盤面を同期しました。",
                ));
            }
            expire_timed_out_turn(&record.state, now, &mut rng).map_err(RoomError::Internal)?
        };
        if let Some(expired_state) = expired {
            let auto_passed = {
                let record = room_ref(&inner, code)?;
                expired_state.active_seat != record.state.active_seat
                    || expired_state.turn != record.state.turn
            };
            self.apply_change(&mut inner, code, expired_state).await;
            return Err(RoomError::conflict(if auto_passed {
                "施工時間が終了したため、自動パスしました。"
            } else {
                "手番状態が更新されました。盤面を同期しました。"
            }));
        }
        let next = {
            let record = room_ref(&inner, code)?;
            apply_action(&record.state, player.seat, &action, now, &mut rng)
                .map_err(RoomError::bad_request)?
        };
        self.apply_change(&mut inner, code, next).await;
        self.progress_cpu(&mut inner, code, false, &mut rng).await;
        Ok(room_ref(&inner, code)?.revision)
    }

    /// ルーム内チャットへ投稿する。ゲーム状態は変えないが、revision を
    /// 上げて永続化＋SSE publish の経路に乗せる。保持は最新100件まで。
    pub async fn post_chat(
        &self,
        code: &str,
        player_token: &str,
        raw_text: &str,
    ) -> RoomResult<(i64, ChatMessage)> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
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
            record.state.clone()
        };
        self.apply_change(&mut inner, code, state).await;
        Ok((room_ref(&inner, code)?.revision, message))
    }

    /// CPU の追加/削除（ホストのみ・待機中のみ）。CPU は通常の着席
    /// プレイヤーとして扱う。CPU のトークンは内部専用で外部へ返さない。
    pub async fn set_cpu(
        &self,
        code: &str,
        player_token: &str,
        action: &str,
        seat: Option<i64>,
    ) -> RoomResult<i64> {
        let mut inner = self.inner.lock().await;
        self.ensure_loaded(&mut inner).await;
        self.require_room(&mut inner, code).await?;
        let player = require_player(&inner, code, player_token)?;
        if !player.is_host {
            return Err(RoomError::forbidden(
                "CPUを操作できるのはルーム作成者だけです。",
            ));
        }
        let now = now_ms();
        if action == "add" {
            let (next, name) = {
                let record = room_ref(&inner, code)?;
                if record.state.phase != Phase::Lobby {
                    return Err(RoomError::bad_request(
                        "CPUの追加・削除は待機中のみ可能です。",
                    ));
                }
                if record.players.len() as i64 >= record.max_players
                    || record.state.players.len() >= 4
                {
                    return Err(RoomError::bad_request("このルームは満席です。"));
                }
                let names: Vec<String> = record.players.iter().map(|p| p.name.clone()).collect();
                let name = next_cpu_name(&names);
                let next =
                    add_lobby_player(&record.state, &name, now).map_err(RoomError::bad_request)?;
                (next, name)
            };
            let seat = next.players.len() as i64 - 1;
            {
                let record = room_mut(&mut inner, code)?;
                record.players.push(PlayerRecord {
                    token: new_player_token(),
                    seat,
                    name,
                    is_host: false,
                    is_cpu: true,
                });
            }
            self.apply_change(&mut inner, code, next).await;
            return Ok(room_ref(&inner, code)?.revision);
        }
        // remove
        let mut rng = new_rng();
        let next = {
            let record = room_ref(&inner, code)?;
            if record.state.phase != Phase::Lobby {
                return Err(RoomError::bad_request(
                    "CPUの追加・削除は待機中のみ可能です。",
                ));
            }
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
            let next = remove_player_from_state(&record.state, seat, now, &mut rng)
                .map_err(RoomError::bad_request)?;
            let record = room_mut(&mut inner, code)?;
            record.players.retain(|p| p.token != target_token);
            record.players.sort_by_key(|p| p.seat);
            for (index, p) in record.players.iter_mut().enumerate() {
                p.seat = index as i64;
            }
            next
        };
        self.apply_change(&mut inner, code, next).await;
        Ok(room_ref(&inner, code)?.revision)
    }
}

fn room_ref<'a>(inner: &'a Inner, code: &str) -> RoomResult<&'a BalkuRoomRecord> {
    inner
        .rooms
        .as_ref()
        .and_then(|rooms| rooms.get(code))
        .ok_or_else(|| RoomError::not_found("ルームが見つかりません。"))
}

fn room_mut<'a>(inner: &'a mut Inner, code: &str) -> RoomResult<&'a mut BalkuRoomRecord> {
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

fn cpu_seats_of(record: &BalkuRoomRecord) -> Vec<i64> {
    let mut seats: Vec<i64> = record
        .players
        .iter()
        .filter(|p| p.is_cpu)
        .map(|p| p.seat)
        .collect();
    seats.sort_unstable();
    seats
}

fn set_cpu_due(inner: &mut Inner, code: &str, due: Option<i64>) {
    if let Some(record) = inner.rooms.as_mut().and_then(|rooms| rooms.get_mut(code)) {
        record.cpu_due_at = due;
    }
}

fn cpu_delay_ms(rng: &mut (dyn FnMut() -> f64 + Send + '_)) -> i64 {
    CPU_DELAY_MIN_MS + (rng() * CPU_DELAY_SPREAD_MS as f64).floor() as i64
}

/// revision 上昇時にそのルームの購読者へ閲覧者別のビューを送る。
fn publish_room(inner: &mut Inner, record: &BalkuRoomRecord) {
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

/// 閲覧者別ビュー（原本 toView / BalkuRoomView）。
pub fn to_view(record: &BalkuRoomRecord, player: &PlayerRecord) -> Value {
    let chat: Vec<Value> = record
        .chat
        .iter()
        .skip(record.chat.len().saturating_sub(CHAT_VIEW))
        .map(|message| serde_json::to_value(message).expect("chat serializes"))
        .collect();
    json!({
        "code": record.code,
        "status": match record.state.phase {
            Phase::Lobby => "lobby",
            Phase::Active => "active",
            Phase::Finished => "finished",
        },
        "revision": record.revision,
        "maxPlayers": record.max_players,
        "player": {
            "seat": player.seat,
            "displayName": player.name,
            "isHost": player.is_host,
        },
        "state": snapshot_for(&record.state, player.seat),
        "chat": chat,
        "cpuSeats": cpu_seats_of(record),
    })
}

// --- 入力検証（原本 balku-server.ts の手書き検証相当） ---

fn as_body(value: &Value) -> RoomResult<&serde_json::Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| RoomError::bad_request("リクエストの形式が正しくありません。"))
}

/// JSON 数値を整数として読む（Number.isInteger 相当: 1.0 も整数扱い）。
pub fn as_int(value: &Value) -> Option<i64> {
    if let Some(i) = value.as_i64() {
        return Some(i);
    }
    let f = value.as_f64()?;
    if f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
        Some(f as i64)
    } else {
        None
    }
}

pub fn parse_display_name(value: Option<&Value>) -> RoomResult<String> {
    let raw = value.and_then(|v| v.as_str()).unwrap_or("");
    if raw.trim().chars().count() < 2 {
        return Err(RoomError::bad_request(
            "ユーザー名は2文字以上で入力してください。",
        ));
    }
    let name = raw.trim().to_string();
    if name.chars().count() > 24 {
        return Err(RoomError::bad_request("ユーザー名は24文字以内です。"));
    }
    Ok(name)
}

pub fn parse_room_code(raw: &str) -> RoomResult<String> {
    let code = raw.trim().to_ascii_uppercase();
    let valid = code.len() == 6
        && code
            .chars()
            .all(|c| c.is_ascii_uppercase() || ('2'..='9').contains(&c));
    if !valid {
        return Err(RoomError::bad_request("ルームコードは6文字です。"));
    }
    Ok(code)
}

pub fn parse_player_token(value: Option<&Value>) -> RoomResult<String> {
    let token = value.and_then(|v| v.as_str()).unwrap_or("");
    if !(16..=64).contains(&token.chars().count()) {
        return Err(RoomError::bad_request("トークンが正しくありません。"));
    }
    Ok(token.to_string())
}

pub fn parse_expected_revision(value: Option<&Value>) -> RoomResult<i64> {
    let revision = value.and_then(as_int).unwrap_or(0);
    if revision < 1 {
        return Err(RoomError::bad_request("リビジョンが正しくありません。"));
    }
    Ok(revision)
}

pub fn parse_create_room_body(body: &Value) -> RoomResult<(String, i64, bool)> {
    let data = as_body(body)?;
    let display_name = parse_display_name(data.get("displayName"))?;
    let max_players = data.get("maxPlayers").and_then(as_int).unwrap_or(0);
    if !(2..=4).contains(&max_players) {
        return Err(RoomError::bad_request("人数は2〜4人です。"));
    }
    let is_public = match data.get("isPublic") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(RoomError::bad_request("公開設定が正しくありません。")),
    };
    Ok((display_name, max_players, is_public))
}

pub fn parse_join_room_body(body: &Value) -> RoomResult<(String, String)> {
    let data = as_body(body)?;
    let code_raw = data.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let code = if data.get("code").is_some_and(|v| v.is_string()) {
        parse_room_code(code_raw)?
    } else {
        return Err(RoomError::bad_request("ルームコードは6文字です。"));
    };
    let display_name = parse_display_name(data.get("displayName"))?;
    Ok((code, display_name))
}

pub fn parse_token_revision_body(body: &Value) -> RoomResult<(String, i64)> {
    let data = as_body(body)?;
    Ok((
        parse_player_token(data.get("playerToken"))?,
        parse_expected_revision(data.get("expectedRevision"))?,
    ))
}

fn is_plain_string(value: Option<&Value>) -> Option<String> {
    let s = value?.as_str()?;
    if s.chars().count() <= 256 {
        Some(s.to_string())
    } else {
        None
    }
}

fn is_string_array(value: Option<&Value>, min: usize, max: usize) -> Option<Vec<String>> {
    let array = value?.as_array()?;
    if array.len() < min || array.len() > max {
        return None;
    }
    array
        .iter()
        .map(|v| v.as_str().map(str::to_string))
        .collect()
}

fn is_int_in(value: Option<&Value>, min: i64, max: i64) -> Option<i64> {
    let n = as_int(value?)?;
    if (min..=max).contains(&n) {
        Some(n)
    } else {
        None
    }
}

/// 元の actionSchema（discriminatedUnion）相当の検証。不正なら None。
pub fn parse_game_action(value: Option<&Value>) -> Option<GameAction> {
    let data = value?.as_object()?;
    match data.get("type")?.as_str()? {
        "submit" => {
            let project_id = is_plain_string(data.get("projectId"))?;
            let material_ids = is_string_array(data.get("materialIds"), 0, 9)?;
            let face_up = data.get("faceUp")?.as_bool()?;
            let target_seat = match data.get("targetSeat") {
                None => None,
                Some(v) => Some(is_int_in(Some(v), 0, 3)?),
            };
            Some(GameAction::Submit {
                project_id,
                material_ids,
                face_up,
                target_seat,
            })
        }
        "buyMaterial" => {
            let material = MaterialKind::from_name(data.get("material")?.as_str()?)?;
            Some(GameAction::BuyMaterial { material })
        }
        "sellCards" => {
            let card_ids = is_string_array(data.get("cardIds"), 1, 72)?;
            Some(GameAction::SellCards { card_ids })
        }
        "bid" => {
            let amount = is_int_in(data.get("amount"), 1, 99)?;
            Some(GameAction::Bid { amount })
        }
        "bulkCall" => Some(GameAction::BulkCall {
            target_seat: is_int_in(data.get("targetSeat"), 0, 3)?,
            submission_id: is_plain_string(data.get("submissionId"))?,
        }),
        "forceBulk" => Some(GameAction::ForceBulk {
            charge_id: is_plain_string(data.get("chargeId"))?,
            target_seat: is_int_in(data.get("targetSeat"), 0, 3)?,
            submission_id: is_plain_string(data.get("submissionId"))?,
        }),
        "endTurn" => Some(GameAction::EndTurn),
        _ => None,
    }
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
        Some(v) => Some(
            is_int_in(Some(v), 0, 3)
                .ok_or_else(|| RoomError::bad_request("席の指定が正しくありません。"))?,
        ),
    };
    Ok((
        parse_player_token(data.get("playerToken"))?,
        action.to_string(),
        seat,
    ))
}

pub fn parse_move_body(body: &Value) -> RoomResult<(String, i64, GameAction)> {
    let data = as_body(body)?;
    let action = parse_game_action(data.get("action"))
        .ok_or_else(|| RoomError::bad_request("操作の形式が正しくありません。"))?;
    Ok((
        parse_player_token(data.get("playerToken"))?,
        parse_expected_revision(data.get("expectedRevision"))?,
        action,
    ))
}
