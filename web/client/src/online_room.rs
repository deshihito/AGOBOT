//! オンライン対戦の共通クライアント基盤（原本: web/app/games/online/useOnlineRoom.ts）。
//!
//! ルーム作成・参加は REST、同期は SSE（GET /api/online/<game>/rooms/<code>/events）
//! が主経路で、接続できない環境では1秒間隔ポーリングに自動フォールバックする。
//! セッションは sessionStorage の `online:<gameId>`、表示名は localStorage の
//! "online-display-name" に保持する。ビューは revision が新しいものだけを採用する。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{EventSource, MessageEvent};

use crate::net::{encode_uri_component, error_text, get_json, post_json};
use crate::util::window;

const NAME_KEY: &str = "online-display-name";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub code: String,
    pub token: String,
}

/// sessionStorage の生値からセッションを読む（原本 loadSession）。
/// token キーは playerToken 表記も受け付ける。
pub fn parse_session(raw: Option<&str>) -> Option<Session> {
    let raw = raw?;
    let parsed: Value = serde_json::from_str(raw).ok()?;
    let code = parsed.get("code")?.as_str()?;
    let token = parsed
        .get("token")
        .and_then(|v| v.as_str())
        .or_else(|| parsed.get("playerToken").and_then(|v| v.as_str()))?;
    Some(Session {
        code: code.to_string(),
        token: token.to_string(),
    })
}

/// 表示名の検証（原本 validName）。2〜24文字（trim 後）。
pub fn valid_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if !(2..=24).contains(&len) {
        return None;
    }
    Some(trimmed.to_string())
}

/// ルームコードの検証（原本 joinRoom の正規化＋ ^[A-Z2-9]{6}$）。
pub fn normalize_code(raw: &str) -> Option<String> {
    let normalized: String = raw.trim().to_uppercase();
    let ok = normalized.len() == 6
        && normalized
            .chars()
            .all(|c| c.is_ascii_uppercase() || ('2'..='9').contains(&c));
    if ok {
        Some(normalized)
    } else {
        None
    }
}

/// revision が新しいビューだけを採用する（原本 adoptView）。
pub fn should_adopt(current: Option<&Value>, next: &Value) -> bool {
    if let Some(current) = current {
        if current.get("code") == next.get("code") {
            let cur_rev = current.get("revision").and_then(|v| v.as_i64());
            let next_rev = next.get("revision").and_then(|v| v.as_i64());
            if let (Some(cur), Some(nxt)) = (cur_rev, next_rev) {
                if nxt < cur {
                    return false;
                }
            }
        }
    }
    true
}

/// 作成リクエストの body 組み立て（原本 createRoom の送信形）。
pub fn create_body(
    name: &str,
    max_players: Option<u32>,
    is_public: bool,
    options: &Option<Value>,
    avatar_url: Option<&str>,
) -> Value {
    let mut body = json!({ "displayName": name, "isPublic": is_public });
    if let Some(max) = max_players {
        body["maxPlayers"] = json!(max);
    }
    if let Some(options) = options {
        body["options"] = options.clone();
    }
    if let Some(avatar) = avatar_url {
        body["avatarUrl"] = json!(avatar);
    }
    body
}

/// 作成/参加レスポンスからセッションを取り出す（token / playerToken 両対応）。
pub fn session_from_response(data: &Value) -> Option<Session> {
    let code = data.get("code")?.as_str()?;
    let token = data
        .get("playerToken")
        .and_then(|v| v.as_str())
        .or_else(|| data.get("token").and_then(|v| v.as_str()))?;
    if token.is_empty() {
        return None;
    }
    Some(Session {
        code: code.to_string(),
        token: token.to_string(),
    })
}

pub struct CreateInput {
    pub display_name: String,
    pub max_players: Option<u32>,
    pub is_public: bool,
    pub options: Option<Value>,
    pub avatar_url: Option<String>,
}

struct RoomInner {
    game_id: String,
    session: Option<Session>,
    view: Option<Value>,
    error: String,
    notice: String,
    busy: bool,
    sync_mode: &'static str,
    public_rooms: Vec<Value>,
    display_name: String,
    on_change: Option<Rc<dyn Fn()>>,
    es: Option<EventSource>,
    poll_timer: Option<i32>,
    public_timer: Option<i32>,
    beacon_key: Option<String>,
}

/// ルーム接続のハンドル。複製して各所（シェル・盤面）で共有する。
#[derive(Clone)]
pub struct RoomHandle {
    inner: Rc<RefCell<RoomInner>>,
}

impl RoomHandle {
    pub fn new(game_id: &str) -> RoomHandle {
        let handle = RoomHandle {
            inner: Rc::new(RefCell::new(RoomInner {
                game_id: game_id.to_string(),
                session: None,
                view: None,
                error: String::new(),
                notice: String::new(),
                busy: false,
                sync_mode: "sse",
                public_rooms: Vec::new(),
                display_name: String::new(),
                on_change: None,
                es: None,
                poll_timer: None,
                public_timer: None,
                beacon_key: None,
            })),
        };
        // セッション復元と表示名（原本の初期 useEffect）
        let restored = {
            let storage = window().session_storage().ok().flatten();
            let raw = storage.and_then(|s| s.get_item(&format!("online:{game_id}")).ok().flatten());
            parse_session(raw.as_deref())
        };
        let stored_name = window()
            .local_storage()
            .ok()
            .flatten()
            .and_then(|s| s.get_item(NAME_KEY).ok().flatten())
            .unwrap_or_default();
        handle.inner.borrow_mut().display_name = stored_name;
        if let Some(session) = restored {
            handle.save_session(Some(session));
        } else {
            handle.start_public_polling();
        }
        handle.bind_leave_beacon();
        handle
    }

    pub fn set_on_change(&self, f: Rc<dyn Fn()>) {
        self.inner.borrow_mut().on_change = Some(f);
    }

    fn notify(&self) {
        let cb = self.inner.borrow().on_change.clone();
        if let Some(cb) = cb {
            cb();
        }
    }

    fn base(&self) -> String {
        format!(
            "/api/online/{}",
            encode_uri_component(&self.inner.borrow().game_id)
        )
    }

    /* --- 読み取り --- */

    #[allow(dead_code)]
    pub fn game_id(&self) -> String {
        self.inner.borrow().game_id.clone()
    }

    pub fn session(&self) -> Option<Session> {
        self.inner.borrow().session.clone()
    }

    pub fn view(&self) -> Option<Value> {
        self.inner.borrow().view.clone()
    }

    pub fn error(&self) -> String {
        self.inner.borrow().error.clone()
    }

    pub fn notice(&self) -> String {
        self.inner.borrow().notice.clone()
    }

    pub fn busy(&self) -> bool {
        self.inner.borrow().busy
    }

    pub fn sync_mode(&self) -> &'static str {
        self.inner.borrow().sync_mode
    }

    pub fn public_rooms(&self) -> Vec<Value> {
        self.inner.borrow().public_rooms.clone()
    }

    pub fn display_name(&self) -> String {
        self.inner.borrow().display_name.clone()
    }

    pub fn set_display_name(&self, value: &str) {
        self.inner.borrow_mut().display_name = value.to_string();
        if let Ok(Some(storage)) = window().local_storage() {
            let _ = storage.set_item(NAME_KEY, value);
        }
    }

    #[allow(dead_code)]
    pub fn set_error(&self, value: &str) {
        self.inner.borrow_mut().error = value.to_string();
        self.notify();
    }

    pub fn set_notice(&self, value: &str) {
        self.inner.borrow_mut().notice = value.to_string();
        self.notify();
    }

    /* --- セッション管理 --- */

    fn save_session(&self, next: Option<Session>) {
        {
            let mut inner = self.inner.borrow_mut();
            if let Ok(Some(storage)) = window().session_storage() {
                let key = format!("online:{}", inner.game_id);
                match &next {
                    Some(session) => {
                        let raw =
                            json!({ "code": session.code, "token": session.token }).to_string();
                        let _ = storage.set_item(&key, &raw);
                    }
                    None => {
                        let _ = storage.remove_item(&key);
                    }
                }
            }
            inner.session = next.clone();
            if next.is_none() {
                inner.view = None;
            }
        }
        match next {
            Some(_) => {
                self.stop_public_polling();
                self.start_sync();
            }
            None => {
                self.stop_sync();
                self.start_public_polling();
            }
        }
        self.notify();
    }

    fn adopt_view(&self, next: Value) {
        {
            let mut inner = self.inner.borrow_mut();
            if !should_adopt(inner.view.as_ref(), &next) {
                return;
            }
            inner.view = Some(next);
        }
        self.notify();
    }

    /* --- 同期（SSE＋ポーリングフォールバック） --- */

    fn start_sync(&self) {
        let Some(session) = self.session() else {
            return;
        };
        self.stop_sync();
        let handle = self.clone();
        let target = session.clone();
        spawn_local(async move {
            handle.fetch_view(&target).await;
        });
        // EventSource
        let url = format!(
            "{}/rooms/{}/events?token={}",
            self.base(),
            session.code,
            encode_uri_component(&session.token)
        );
        if let Ok(es) = EventSource::new(&url) {
            let h = self.clone();
            let onmessage = Closure::wrap(Box::new(move |event: MessageEvent| {
                if let Some(text) = event.data().as_string() {
                    if let Ok(view) = serde_json::from_str::<Value>(&text) {
                        h.inner.borrow_mut().sync_mode = "sse";
                        h.adopt_view(view);
                    }
                }
            }) as Box<dyn FnMut(MessageEvent)>);
            es.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
            onmessage.forget();
            let h = self.clone();
            let on_room_error = Closure::wrap(Box::new(move || {
                if let Some(es) = h.inner.borrow_mut().es.take() {
                    es.close();
                }
                h.save_session(None);
            }) as Box<dyn FnMut()>);
            es.add_event_listener_with_callback(
                "room-error",
                on_room_error.as_ref().unchecked_ref(),
            )
            .ok();
            on_room_error.forget();
            let h = self.clone();
            let onerror = Closure::wrap(Box::new(move || {
                if let Some(es) = h.inner.borrow_mut().es.take() {
                    es.close();
                }
                h.start_polling();
            }) as Box<dyn FnMut()>);
            es.set_onerror(Some(onerror.as_ref().unchecked_ref()));
            onerror.forget();
            self.inner.borrow_mut().es = Some(es);
        } else {
            self.start_polling();
        }
    }

    fn start_polling(&self) {
        let already = self.inner.borrow().poll_timer.is_some();
        if already {
            return;
        }
        self.inner.borrow_mut().sync_mode = "polling";
        let handle = self.clone();
        let closure = Closure::wrap(Box::new(move || {
            if let Some(session) = handle.session() {
                let h = handle.clone();
                spawn_local(async move {
                    h.fetch_view(&session).await;
                });
            }
        }) as Box<dyn FnMut()>);
        if let Ok(id) = window().set_interval_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            1000,
        ) {
            self.inner.borrow_mut().poll_timer = Some(id);
        }
        closure.forget();
        self.notify();
    }

    fn stop_sync(&self) {
        let (es, timer) = {
            let mut inner = self.inner.borrow_mut();
            (inner.es.take(), inner.poll_timer.take())
        };
        if let Some(es) = es {
            es.close();
        }
        if let Some(id) = timer {
            window().clear_interval_with_handle(id);
        }
    }

    fn start_public_polling(&self) {
        if self.inner.borrow().public_timer.is_some() {
            return;
        }
        let load = {
            let handle = self.clone();
            move || {
                let h = handle.clone();
                spawn_local(async move {
                    h.fetch_public_rooms().await;
                });
            }
        };
        load();
        let handle = self.clone();
        let closure = Closure::wrap(Box::new(move || {
            if handle.session().is_none() {
                let h = handle.clone();
                spawn_local(async move {
                    h.fetch_public_rooms().await;
                });
            }
        }) as Box<dyn FnMut()>);
        if let Ok(id) = window().set_interval_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            4000,
        ) {
            self.inner.borrow_mut().public_timer = Some(id);
        }
        closure.forget();
    }

    fn stop_public_polling(&self) {
        if let Some(id) = self.inner.borrow_mut().public_timer.take() {
            window().clear_interval_with_handle(id);
        }
    }

    async fn fetch_public_rooms(&self) {
        let url = format!("{}/rooms/public", self.base());
        if let Ok((status, data)) = get_json(&url).await {
            if status == 200 {
                let rooms = data
                    .get("rooms")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                self.inner.borrow_mut().public_rooms = rooms;
                self.notify();
            }
        }
    }

    async fn fetch_view(&self, target: &Session) -> bool {
        let url = format!(
            "{}/rooms/{}?token={}",
            self.base(),
            target.code,
            encode_uri_component(&target.token)
        );
        match get_json(&url).await {
            Ok((status, data)) => {
                if status == 403 || status == 404 {
                    self.inner.borrow_mut().error = "ルームから切断されました。".to_string();
                    self.save_session(None);
                    return false;
                }
                if status != 200 {
                    return false;
                }
                self.adopt_view(data);
                true
            }
            Err(_) => false,
        }
    }

    #[allow(dead_code)]
    pub fn refresh(&self) {
        if let Some(session) = self.session() {
            let handle = self.clone();
            spawn_local(async move {
                handle.fetch_view(&session).await;
            });
        }
    }

    /* --- タブを閉じたら退出扱い（原本の pagehide/beforeunload ビーコン） --- */

    fn bind_leave_beacon(&self) {
        let handle = self.clone();
        let closure = Closure::wrap(Box::new(move || {
            handle.send_leave_beacon();
        }) as Box<dyn FnMut()>);
        let w = window();
        let _ = w.add_event_listener_with_callback("pagehide", closure.as_ref().unchecked_ref());
        let _ =
            w.add_event_listener_with_callback("beforeunload", closure.as_ref().unchecked_ref());
        closure.forget();
    }

    fn send_leave_beacon(&self) {
        let (session, view) = (self.session(), self.view());
        let (Some(session), Some(view)) = (session, view) else {
            return;
        };
        let key = format!("{}:{}", session.code, session.token);
        {
            let mut inner = self.inner.borrow_mut();
            if inner.beacon_key.as_deref() == Some(key.as_str()) {
                return;
            }
            inner.beacon_key = Some(key);
        }
        let url = format!("{}/rooms/{}/leave", self.base(), session.code);
        let payload = json!({
            "playerToken": session.token,
            "expectedRevision": view.get("revision").cloned().unwrap_or(Value::Null),
        })
        .to_string();
        let nav = window().navigator();
        let blob_parts = js_sys::Array::new();
        blob_parts.push(&wasm_bindgen::JsValue::from_str(&payload));
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type("application/json");
        if let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&blob_parts, &opts) {
            let _ = nav.send_beacon_with_opt_blob(&url, Some(&blob));
        }
    }

    /* --- 操作 --- */

    pub fn disconnect(&self) {
        {
            let mut inner = self.inner.borrow_mut();
            inner.error.clear();
            inner.notice.clear();
        }
        self.save_session(None);
    }

    fn set_busy(&self, busy: bool) {
        self.inner.borrow_mut().busy = busy;
        self.notify();
    }

    fn fail(&self, message: &str) {
        self.inner.borrow_mut().error = message.to_string();
        self.notify();
        crate::sound::play_se("error");
    }

    pub fn create_room(&self, input: CreateInput) {
        self.create_room_cb(input, Rc::new(|_| {}));
    }

    pub fn create_room_cb(&self, input: CreateInput, done: Rc<dyn Fn(bool)>) {
        let Some(name) = valid_name(&input.display_name) else {
            self.fail("名前は2〜24文字で入力してください。");
            done(false);
            return;
        };
        if self.busy() {
            done(false);
            return;
        }
        self.set_busy(true);
        self.inner.borrow_mut().error.clear();
        let body = create_body(
            &name,
            input.max_players,
            input.is_public,
            &input.options,
            input.avatar_url.as_deref(),
        );
        let url = format!("{}/rooms", self.base());
        let handle = self.clone();
        spawn_local(async move {
            let result = post_json(&url, &body).await;
            handle.set_busy(false);
            match result {
                Ok((status, data)) => {
                    if !(200..300).contains(&status) {
                        handle.fail(&error_text(&data, "ルームを作成できませんでした。"));
                        done(false);
                        return;
                    }
                    match session_from_response(&data) {
                        Some(session) => {
                            handle.set_display_name(&name);
                            handle.save_session(Some(session));
                            done(true);
                        }
                        None => {
                            handle.fail("ルームを作成できませんでした。");
                            done(false);
                        }
                    }
                }
                Err(_) => {
                    handle.fail("通信に失敗しました。");
                    done(false);
                }
            }
        });
    }

    pub fn join_room(&self, code: &str, raw_name: &str) {
        self.join_room_cb(code, raw_name, Rc::new(|_| {}));
    }

    pub fn join_room_cb(&self, code: &str, raw_name: &str, done: Rc<dyn Fn(bool)>) {
        let Some(name) = valid_name(raw_name) else {
            self.fail("名前は2〜24文字で入力してください。");
            done(false);
            return;
        };
        if self.busy() {
            done(false);
            return;
        }
        let Some(normalized) = normalize_code(code) else {
            self.fail("ルームコードは6文字で入力してください。");
            done(false);
            return;
        };
        self.set_busy(true);
        self.inner.borrow_mut().error.clear();
        let body = json!({ "code": normalized, "displayName": name });
        let url = format!("{}/rooms/join", self.base());
        let handle = self.clone();
        spawn_local(async move {
            let result = post_json(&url, &body).await;
            handle.set_busy(false);
            match result {
                Ok((status, data)) => {
                    if !(200..300).contains(&status) {
                        handle.fail(&error_text(&data, "参加できませんでした。"));
                        done(false);
                        return;
                    }
                    match session_from_response(&data) {
                        Some(session) => {
                            handle.set_display_name(&name);
                            handle.save_session(Some(session));
                            done(true);
                        }
                        None => {
                            handle.fail("参加できませんでした。");
                            done(false);
                        }
                    }
                }
                Err(_) => {
                    handle.fail("通信に失敗しました。");
                    done(false);
                }
            }
        });
    }

    /// playerToken + expectedRevision を付けて POST する共通経路（原本 postWithRevision）。
    fn post_with_revision(&self, kind: &str, extra: Value, fallback: &str) {
        self.post_with_revision_cb(kind, extra, fallback, Rc::new(|_| {}));
    }

    fn post_with_revision_cb(
        &self,
        kind: &str,
        extra: Value,
        fallback: &str,
        done: Rc<dyn Fn(bool)>,
    ) {
        let (Some(session), Some(view)) = (self.session(), self.view()) else {
            done(false);
            return;
        };
        if self.busy() {
            done(false);
            return;
        }
        self.set_busy(true);
        self.inner.borrow_mut().error.clear();
        let mut body = json!({
            "playerToken": session.token,
            "expectedRevision": view.get("revision").cloned().unwrap_or(Value::Null),
        });
        if let (Some(obj), Some(extra_obj)) = (body.as_object_mut(), extra.as_object()) {
            for (k, v) in extra_obj {
                obj.insert(k.clone(), v.clone());
            }
        }
        let url = format!("{}/rooms/{}/{}", self.base(), session.code, kind);
        let fallback = fallback.to_string();
        let handle = self.clone();
        let target = session.clone();
        spawn_local(async move {
            let result = post_json(&url, &body).await;
            handle.set_busy(false);
            match result {
                Ok((status, data)) => {
                    if status == 409 {
                        handle.inner.borrow_mut().notice =
                            error_text(&data, "盤面が更新されました。");
                        handle.notify();
                        handle.fetch_view(&target).await;
                        done(false);
                        return;
                    }
                    if !(200..300).contains(&status) {
                        handle.fail(&error_text(&data, &fallback));
                        done(false);
                        return;
                    }
                    handle.fetch_view(&target).await;
                    done(true);
                }
                Err(_) => {
                    handle.fail("通信に失敗しました。");
                    done(false);
                }
            }
        });
    }

    pub fn start(&self) {
        self.post_with_revision("start", json!({}), "対戦を開始できませんでした。");
    }

    pub fn restart(&self) {
        self.post_with_revision("restart", json!({}), "再戦を準備できませんでした。");
    }

    pub fn move_action(&self, action: Value) {
        self.post_with_revision(
            "move",
            json!({ "action": action }),
            "操作できませんでした。",
        );
    }

    pub fn leave(&self) {
        let Some(session) = self.session() else {
            return;
        };
        if self.busy() {
            return;
        }
        let Some(view) = self.view() else {
            self.save_session(None);
            return;
        };
        self.set_busy(true);
        let body = json!({
            "playerToken": session.token,
            "expectedRevision": view.get("revision").cloned().unwrap_or(Value::Null),
        });
        let url = format!("{}/rooms/{}/leave", self.base(), session.code);
        let handle = self.clone();
        let target = session.clone();
        spawn_local(async move {
            let result = post_json(&url, &body).await;
            handle.set_busy(false);
            match result {
                Ok((status, data)) => {
                    if status == 409 {
                        handle.inner.borrow_mut().notice =
                            error_text(&data, "盤面が更新されました。もう一度退出してください。");
                        handle.notify();
                        handle.fetch_view(&target).await;
                        return;
                    }
                    handle.inner.borrow_mut().error.clear();
                    handle.inner.borrow_mut().notice.clear();
                    handle.save_session(None);
                }
                Err(_) => {
                    handle.save_session(None);
                }
            }
        });
    }

    #[allow(dead_code)]
    pub fn post_chat(&self, text: &str) {
        self.post_chat_cb(text, Rc::new(|_| {}));
    }

    pub fn post_chat_cb(&self, text: &str, done: Rc<dyn Fn(bool)>) {
        let Some(session) = self.session() else {
            done(false);
            return;
        };
        let trimmed = text.trim();
        if trimmed.is_empty() || self.busy() {
            done(false);
            return;
        }
        self.set_busy(true);
        self.inner.borrow_mut().error.clear();
        let body = json!({ "playerToken": session.token, "text": trimmed });
        let url = format!("{}/rooms/{}/chat", self.base(), session.code);
        let handle = self.clone();
        let target = session.clone();
        spawn_local(async move {
            let result = post_json(&url, &body).await;
            handle.set_busy(false);
            match result {
                Ok((status, data)) => {
                    if !(200..300).contains(&status) {
                        handle.fail(&error_text(&data, "メッセージを送信できませんでした。"));
                        done(false);
                        return;
                    }
                    handle.fetch_view(&target).await;
                    done(true);
                }
                Err(_) => {
                    handle.fail("通信に失敗しました。");
                    done(false);
                }
            }
        });
    }

    pub fn set_cpu(&self, action: &str, seat: Option<i64>) {
        let Some(session) = self.session() else {
            return;
        };
        if self.busy() {
            return;
        }
        self.set_busy(true);
        self.inner.borrow_mut().error.clear();
        let mut body = json!({ "playerToken": session.token, "action": action });
        if let Some(seat) = seat {
            body["seat"] = json!(seat);
        }
        let url = format!("{}/rooms/{}/cpu", self.base(), session.code);
        let handle = self.clone();
        let target = session.clone();
        spawn_local(async move {
            let result = post_json(&url, &body).await;
            handle.set_busy(false);
            match result {
                Ok((status, data)) => {
                    if status == 409 {
                        handle.inner.borrow_mut().notice =
                            error_text(&data, "盤面が更新されました。");
                        handle.notify();
                        handle.fetch_view(&target).await;
                        return;
                    }
                    if !(200..300).contains(&status) {
                        handle.fail(&error_text(&data, "CPUを操作できませんでした。"));
                        return;
                    }
                    handle.fetch_view(&target).await;
                }
                Err(_) => {
                    handle.fail("通信に失敗しました。");
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_parse_variants() {
        let s = parse_session(Some(r#"{"code":"ABC123","token":"t"}"#)).unwrap();
        assert_eq!(s.code, "ABC123");
        let s = parse_session(Some(r#"{"code":"ABC123","playerToken":"p"}"#)).unwrap();
        assert_eq!(s.token, "p");
        assert!(parse_session(Some(r#"{"code":"ABC123"}"#)).is_none());
        assert!(parse_session(None).is_none());
    }

    #[test]
    fn name_validation() {
        assert_eq!(valid_name(" あ "), None);
        assert_eq!(valid_name(" あい "), Some("あい".to_string()));
        assert_eq!(valid_name("ab"), Some("ab".to_string()));
        assert!(valid_name(&"x".repeat(25)).is_none());
    }

    #[test]
    fn code_normalization() {
        // 原本 useOnlineRoom / discord-activity の ^[A-Z2-9]{6}$ に一致させる。
        assert_eq!(normalize_code("abc234"), Some("ABC234".to_string()));
        assert_eq!(normalize_code("abc123"), None); // 1 は使わない
        assert_eq!(normalize_code("ABC10Z"), None); // 0 と 1 は使わない
        assert_eq!(normalize_code("ABC12"), None);
    }

    #[test]
    fn adoption_rejects_older_revision() {
        let cur = json!({ "code": "ABC123", "revision": 5 });
        let older = json!({ "code": "ABC123", "revision": 4 });
        let newer = json!({ "code": "ABC123", "revision": 6 });
        assert!(!should_adopt(Some(&cur), &older));
        assert!(should_adopt(Some(&cur), &newer));
        assert!(should_adopt(None, &older));
    }

    #[test]
    fn create_body_shape() {
        let body = create_body("名前", Some(4), true, &None, None);
        assert_eq!(body["displayName"], json!("名前"));
        assert_eq!(body["maxPlayers"], json!(4));
        assert_eq!(body["isPublic"], json!(true));
        assert!(body.get("options").is_none());
        let body = create_body(
            "名前",
            None,
            false,
            &Some(json!({ "a": 1 })),
            Some("http://x"),
        );
        assert!(body.get("maxPlayers").is_none());
        assert_eq!(body["options"]["a"], json!(1));
        assert_eq!(body["avatarUrl"], json!("http://x"));
    }
}
