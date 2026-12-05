//! BOT 自前 API（PostgreSQL API、/v1/query・/v1/rpc）への Bot 本体側
//! クライアントと、それを使う保存層バックエンド。
//! 元: core/support/api_client.py（APIClient / get_client）と
//! core/support/storage.py の遠隔アクセス部、core/general/wallet/cog.py の
//! users テーブル読み書き。
//!
//! Python 版との対応:
//! - 接続先は環境変数 BOT_API_BASE_URL / BOT_API_KEY（任意で
//!   BOT_API_TIMEOUT、秒・既定10）。どちらか欠ければクライアントは
//!   無い（None）になり、保存層はローカルへフォールバックする
//!   （Python 版 config.db_api が None のときと同じ）。
//! - [`shared_client`] が Python 版 get_client() 相当の遅延シングルトン。
//! - リクエスト形式は Web クレート（web/src/db/bot_api.rs）と同形式:
//!   POST /v1/query に {table, action, columns?, filters?, values?,
//!   on_conflict?, limit?, offset?}、POST /v1/rpc に {name, params}。
//!   認証は Authorization: Bearer、応答は {data: ...}。
//! - Python 版クライアントは同期（requests）で、cog 側は to_thread で
//!   逃がしていた。Rust 版も同期 API にし、実 transport は専用スレッドで
//!   非同期 HTTP（shared::http）を駆動する。テストは
//!   [`MockBotApiTransport`] に差し替えて検証する（実接続しない）。
//!
//! 移行手順（ローカル保存から遠隔へ切り替えるとき）:
//! - wallet: env を設定すると次回起動から users テーブルが正になる。
//!   data/wallet_local.json の既存残高は自動移行されない。切り替えは
//!   Python 版 BOT を止めた状態で、ローカル残高を users テーブルへ
//!   投入してから行うこと（移行ツールは本モジュールに含まない）。
//!   env を外すと古いローカル残高に戻って見えるため、切り替えは
//!   一方向として扱う。
//! - KV: KvStore は遠隔接続時もローカルファイルへ控え＋未送信
//!   ジャーナルを書き続ける（shared::kv の意味論）。そのため KV は
//!   env 設定だけで切り替わり、未送信分はジャーナルから再送される。
//!   ただしローカルにしか無い既存キーは、次にそのキーが書かれるか
//!   flush されるまでは遠隔へ載らない。
//!
//! 既知の差分:
//! - BOT_API_TIMEOUT のパースに失敗した場合、Python 版は例外になるが
//!   Rust 版は既定の10秒に倒す。
//! - エラー文字列は KvStore のテーブル欠落判定（is_missing_table）が
//!   コードを見つけられるよう、API の detail.code を含めて整形する。

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::logic::support::common::{dump_json, parse_json, Json};
use crate::logic::support::storage::{make_row, PAGE_SIZE, TABLE as KV_TABLE};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::kv::{KvBackend, KvError};

/// Python 版 APIError の「接続自体ができない」コード。
pub const API_CONNECTION_ERROR_CODE: &str = "API_CONNECTION_ERROR";
/// Python 版 API_NOT_CONFIGURED_MESSAGE（利用側と共用する文）。
pub const API_NOT_CONFIGURED_MESSAGE: &str =
    "BOT_API_BASE_URL または BOT_API_KEY が設定されていません";

/// BOT 自前 API のエラー。Python 版 APIError 相当。
/// Display は message にコードとステータスを添えた形で、KV の
/// テーブル欠落判定がコード（PGRST205 等）を拾えるようにする。
#[derive(Debug, Clone, PartialEq)]
pub struct BotApiError {
    /// HTTP ステータス。接続失敗時は 0。
    pub status: u16,
    /// API 側のコード（detail.code）。無ければ None。
    pub code: Option<String>,
    /// API 側の文（detail.message / detail 文字列）。接続失敗時は固定文。
    pub message: String,
}

impl BotApiError {
    /// 接続自体ができなかったエラー（Python 版の API_CONNECTION_ERROR）。
    pub fn connection() -> Self {
        BotApiError {
            status: 0,
            code: Some(API_CONNECTION_ERROR_CODE.to_string()),
            message: "自前DB APIに接続できません".to_string(),
        }
    }

    /// HTTP エラー応答の解釈（Python 版 _execute のエラー分岐）。
    /// detail が文字列ならそれが文、dict なら message/code を拾う。
    fn from_response(status: u16, body: &Json) -> Self {
        let mut message = "DB API request failed".to_string();
        let mut code = "API_ERROR".to_string();
        if let Some(detail) = body.get("detail") {
            match detail {
                Json::Str(text) => {
                    message = text.clone();
                    code = "API_ERROR".to_string();
                }
                Json::Obj(_) => {
                    if let Some(Json::Str(text)) = detail.get("message") {
                        message = text.clone();
                    }
                    if let Some(Json::Str(text)) = detail.get("code") {
                        code = text.clone();
                    }
                }
                _ => {}
            }
        }
        BotApiError {
            status,
            code: Some(code),
            message,
        }
    }
}

impl std::fmt::Display for BotApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.code {
            Some(code) => write!(
                f,
                "{} (code: {}, status: {})",
                self.message, code, self.status
            ),
            None => write!(f, "{} (status: {})", self.message, self.status),
        }
    }
}

impl std::error::Error for BotApiError {}

// ============================================================
// transport（同期境界）
// ============================================================

/// transport へ渡すリクエスト。ヘッダーはクライアント側で組み立てる。
#[derive(Debug, Clone, PartialEq)]
pub struct BotApiHttpRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub timeout: Duration,
}

/// 同期 HTTP の差し替え境界。実運用は [`ThreadHttpTransport`]、
/// テストは [`MockBotApiTransport`]。
pub trait BotApiTransport: Send + Sync {
    /// POST して (ステータス, 本文) を返す。通信レベルの失敗は
    /// BotApiError（接続エラー）で返す。
    fn post(&self, req: &BotApiHttpRequest) -> Result<(u16, String), BotApiError>;
}

/// 実 transport。専用スレッドで tokio ランタイムを組み、既存の
/// 非同期 HttpTransport（ReqwestTransport）を駆動する（Python 版が
/// requests を to_thread で逃がしていたのと同じ分離）。
pub struct ThreadHttpTransport;

impl BotApiTransport for ThreadHttpTransport {
    fn post(&self, req: &BotApiHttpRequest) -> Result<(u16, String), BotApiError> {
        let req = req.clone();
        let handle = std::thread::spawn(move || -> Result<(u16, String), BotApiError> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| BotApiError::connection())?;
            runtime.block_on(async move {
                let http_req = HttpRequest {
                    method: "POST".to_string(),
                    url: req.url.clone(),
                    headers: req.headers.clone(),
                    body: Some(req.body.clone().into_bytes()),
                    timeout: req.timeout,
                    follow_redirects: true,
                };
                let response = ReqwestTransport
                    .request(http_req)
                    .await
                    .map_err(|_| BotApiError::connection())?;
                Ok((response.status, response.text()))
            })
        });
        handle
            .join()
            .unwrap_or_else(|_| Err(BotApiError::connection()))
    }
}

/// テスト用の差し替え transport。登録した応答を順に返し、受け取った
/// リクエストを記録する。
pub struct MockBotApiTransport {
    responses: Mutex<VecDeque<Result<(u16, String), BotApiError>>>,
    pub requests: Mutex<Vec<BotApiHttpRequest>>,
}

impl MockBotApiTransport {
    pub fn new(responses: Vec<Result<(u16, String), BotApiError>>) -> Self {
        MockBotApiTransport {
            responses: Mutex::new(responses.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// (ステータス, JSON 本文) の応答を簡単に作る。
    pub fn json_response(status: u16, body: &str) -> Result<(u16, String), BotApiError> {
        Ok((status, body.to_string()))
    }
}

impl BotApiTransport for MockBotApiTransport {
    fn post(&self, req: &BotApiHttpRequest) -> Result<(u16, String), BotApiError> {
        self.requests.lock().unwrap().push(req.clone());
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(BotApiError::connection()))
    }
}

// ============================================================
// クエリ組み立て（/v1/query のボディ）
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryAction {
    Select,
    Insert,
    Upsert,
    Update,
    Delete,
}

impl QueryAction {
    fn as_str(&self) -> &'static str {
        match self {
            QueryAction::Select => "select",
            QueryAction::Insert => "insert",
            QueryAction::Upsert => "upsert",
            QueryAction::Update => "update",
            QueryAction::Delete => "delete",
        }
    }
}

/// フィルタ1件（Python 版 _Query._filter / Web 版 BotApiFilter）。
#[derive(Debug, Clone, PartialEq)]
pub struct BotApiFilter {
    pub column: String,
    pub op: String,
    pub value: Json,
}

impl BotApiFilter {
    pub fn eq(column: &str, value: Json) -> Self {
        BotApiFilter {
            column: column.to_string(),
            op: "eq".to_string(),
            value,
        }
    }

    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("column".to_string(), Json::Str(self.column.clone())),
            ("op".to_string(), Json::Str(self.op.clone())),
            ("value".to_string(), self.value.clone()),
        ])
    }
}

/// 並び替え1件（Python 版 _Query.order / payload の "order" 要素）。
#[derive(Debug, Clone, PartialEq)]
pub struct BotApiOrder {
    pub column: String,
    pub desc: bool,
}

impl BotApiOrder {
    pub fn new(column: &str, desc: bool) -> Self {
        BotApiOrder {
            column: column.to_string(),
            desc,
        }
    }

    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("column".to_string(), Json::Str(self.column.clone())),
            ("desc".to_string(), Json::Bool(self.desc)),
        ])
    }
}

/// /v1/query のリクエストボディ。None の項目はキー自体を出さない
/// （Web クレートの QueryBody と同形式）。
#[derive(Debug, Clone, PartialEq)]
pub struct QueryBody {
    pub table: String,
    pub action: QueryAction,
    pub columns: Option<String>,
    pub filters: Vec<BotApiFilter>,
    pub order: Vec<BotApiOrder>,
    pub values: Option<Json>,
    pub on_conflict: Option<String>,
    pub limit: Option<u64>,
    pub offset: Option<u64>,
}

impl QueryBody {
    pub fn new(table: &str, action: QueryAction) -> Self {
        QueryBody {
            table: table.to_string(),
            action,
            columns: None,
            filters: Vec::new(),
            order: Vec::new(),
            values: None,
            on_conflict: None,
            limit: None,
            offset: None,
        }
    }

    pub fn to_json(&self) -> Json {
        let mut pairs: Vec<(String, Json)> = vec![
            ("table".to_string(), Json::Str(self.table.clone())),
            (
                "action".to_string(),
                Json::Str(self.action.as_str().to_string()),
            ),
        ];
        if let Some(columns) = &self.columns {
            pairs.push(("columns".to_string(), Json::Str(columns.clone())));
        }
        if !self.filters.is_empty() {
            pairs.push((
                "filters".to_string(),
                Json::Arr(self.filters.iter().map(|f| f.to_json()).collect()),
            ));
        }
        if !self.order.is_empty() {
            pairs.push((
                "order".to_string(),
                Json::Arr(self.order.iter().map(|o| o.to_json()).collect()),
            ));
        }
        if let Some(values) = &self.values {
            pairs.push(("values".to_string(), values.clone()));
        }
        if let Some(on_conflict) = &self.on_conflict {
            pairs.push(("on_conflict".to_string(), Json::Str(on_conflict.clone())));
        }
        if let Some(limit) = self.limit {
            pairs.push(("limit".to_string(), Json::Int(limit as i64)));
        }
        if let Some(offset) = self.offset {
            pairs.push(("offset".to_string(), Json::Int(offset as i64)));
        }
        Json::Obj(pairs)
    }
}

// ============================================================
// クライアント
// ============================================================

/// BOT 自前 API クライアント。Python 版 APIClient 相当。
#[derive(Clone)]
pub struct BotApiClient {
    base_url: String,
    api_key: String,
    timeout: Duration,
    transport: Arc<dyn BotApiTransport>,
}

impl BotApiClient {
    /// 部品から作る（テスト用。transport を差し替えられる）。
    pub fn with_transport(
        base_url: &str,
        api_key: &str,
        timeout: Duration,
        transport: Arc<dyn BotApiTransport>,
    ) -> Self {
        BotApiClient {
            // Python 版 APIClient は末尾のスラッシュを全て落とす。
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            timeout,
            transport,
        }
    }

    /// 環境変数の写しから作る（Python 版 create_client_from_env）。
    /// BOT_API_BASE_URL / BOT_API_KEY のどちらか欠ければ None。
    pub fn from_env_map(env: &dyn Fn(&str) -> Option<String>) -> Option<Self> {
        let base_url = env("BOT_API_BASE_URL")?.trim().to_string();
        let api_key = env("BOT_API_KEY")?.trim().to_string();
        if base_url.is_empty() || api_key.is_empty() {
            return None;
        }
        let timeout_secs = env("BOT_API_TIMEOUT")
            .and_then(|raw| raw.trim().parse::<f64>().ok())
            .filter(|secs| *secs > 0.0)
            .unwrap_or(10.0);
        Some(Self::with_transport(
            &base_url,
            &api_key,
            Duration::from_secs_f64(timeout_secs),
            Arc::new(ThreadHttpTransport),
        ))
    }

    /// 実環境変数から作る。
    pub fn from_env() -> Option<Self> {
        Self::from_env_map(&|key| std::env::var(key).ok())
    }

    pub fn query_url(&self) -> String {
        format!("{}/v1/query", self.base_url)
    }

    pub fn rpc_url(&self) -> String {
        format!("{}/v1/rpc", self.base_url)
    }

    fn execute(&self, url: &str, payload: &Json) -> Result<Json, BotApiError> {
        let req = BotApiHttpRequest {
            url: url.to_string(),
            headers: vec![
                (
                    "Authorization".to_string(),
                    format!("Bearer {}", self.api_key),
                ),
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Accept".to_string(), "application/json".to_string()),
            ],
            body: dump_json(payload),
            timeout: self.timeout,
        };
        let (status, text) = self.transport.post(&req)?;
        // Python 版は本文が JSON でなければ {} として扱う。
        let body = parse_json(&text).unwrap_or(Json::Obj(Vec::new()));
        if !(200..300).contains(&status) {
            return Err(BotApiError::from_response(status, &body));
        }
        Ok(body.get("data").cloned().unwrap_or(Json::Null))
    }

    /// /v1/query を実行し、data の行配列を返す（配列でなければ空）。
    pub fn query(&self, body: &QueryBody) -> Result<Vec<Json>, BotApiError> {
        let url = self.query_url();
        match self.execute(&url, &body.to_json())? {
            Json::Arr(rows) => Ok(rows),
            _ => Ok(Vec::new()),
        }
    }

    /// /v1/rpc を実行し、data そのものを返す（Python 版 _RPC）。
    pub fn rpc(&self, name: &str, params: Json) -> Result<Json, BotApiError> {
        let url = self.rpc_url();
        let payload = Json::Obj(vec![
            ("name".to_string(), Json::Str(name.to_string())),
            ("params".to_string(), params),
        ]);
        self.execute(&url, &payload)
    }

    /// 汎用 select（Python 版 table(...).select(...).eq(...)...）。
    pub fn select(
        &self,
        table: &str,
        columns: Option<&str>,
        filters: Vec<BotApiFilter>,
        limit: Option<u64>,
        offset: Option<u64>,
    ) -> Result<Vec<Json>, BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Select);
        body.columns = columns.map(str::to_string);
        body.filters = filters;
        body.limit = limit;
        body.offset = offset;
        self.query(&body)
    }

    /// 汎用 insert。挿入された行を返す。
    pub fn insert(&self, table: &str, values: Json) -> Result<Vec<Json>, BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Insert);
        body.values = Some(values);
        self.query(&body)
    }

    /// 汎用 upsert。
    pub fn upsert(
        &self,
        table: &str,
        values: Json,
        on_conflict: &str,
    ) -> Result<Vec<Json>, BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Upsert);
        body.values = Some(values);
        body.on_conflict = Some(on_conflict.to_string());
        self.query(&body)
    }

    /// 条件付き update。更新された行を返す。
    pub fn update(
        &self,
        table: &str,
        values: Json,
        filters: Vec<BotApiFilter>,
    ) -> Result<Vec<Json>, BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Update);
        body.values = Some(values);
        body.filters = filters;
        self.query(&body)
    }

    /// 条件付き delete。
    pub fn delete(
        &self,
        table: &str,
        filters: Vec<BotApiFilter>,
    ) -> Result<Vec<Json>, BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Delete);
        body.filters = filters;
        self.query(&body)
    }
}

/// プロセス共有のクライアント（Python 版 get_client() の遅延シングルトン）。
/// env 未設定なら None（保存層はローカルへフォールバックする）。
pub fn shared_client() -> Option<Arc<BotApiClient>> {
    static CLIENT: OnceLock<Option<Arc<BotApiClient>>> = OnceLock::new();
    CLIENT
        .get_or_init(|| BotApiClient::from_env().map(Arc::new))
        .clone()
}

// ============================================================
// KV バックエンド（bot_kv テーブル）
// ============================================================

/// KvStore の遠隔バックエンドを BOT 自前 API で実装したもの。
/// Python 版 storage.py の _fetch_remote / _upsert_remote /
/// _delete_remote / load_one に相当する。
pub struct BotApiKvBackend {
    client: Arc<BotApiClient>,
    page_size: u64,
}

impl BotApiKvBackend {
    pub fn new(client: Arc<BotApiClient>) -> Self {
        BotApiKvBackend {
            client,
            page_size: PAGE_SIZE as u64,
        }
    }

    /// ページサイズを指定する（テスト用）。
    pub fn with_page_size(client: Arc<BotApiClient>, page_size: u64) -> Self {
        BotApiKvBackend { client, page_size }
    }

    fn row_key(row: &Json) -> Option<String> {
        match row.get("key") {
            Some(Json::Str(s)) => Some(s.clone()),
            Some(Json::Int(n)) => Some(n.to_string()),
            Some(other) => Some(dump_json(other)),
            None => None,
        }
    }
}

fn kv_err(error: BotApiError) -> KvError {
    KvError::new(error.to_string())
}

impl KvBackend for BotApiKvBackend {
    fn fetch_all(&self, namespace: &str) -> Result<BTreeMap<String, Json>, KvError> {
        let mut out = BTreeMap::new();
        let mut offset: u64 = 0;
        loop {
            let rows = self
                .client
                .select(
                    KV_TABLE,
                    Some("key,value"),
                    vec![BotApiFilter::eq(
                        "namespace",
                        Json::Str(namespace.to_string()),
                    )],
                    Some(self.page_size),
                    Some(offset),
                )
                .map_err(kv_err)?;
            let fetched = rows.len() as u64;
            for row in rows {
                if let (Some(key), Some(value)) = (Self::row_key(&row), row.get("value")) {
                    out.insert(key, value.clone());
                }
            }
            if fetched < self.page_size {
                break;
            }
            offset += self.page_size;
        }
        Ok(out)
    }

    fn fetch_one(&self, namespace: &str, key: &str) -> Result<Option<Json>, KvError> {
        let rows = self
            .client
            .select(
                KV_TABLE,
                Some("key,value"),
                vec![
                    BotApiFilter::eq("namespace", Json::Str(namespace.to_string())),
                    BotApiFilter::eq("key", Json::Str(key.to_string())),
                ],
                Some(1),
                None,
            )
            .map_err(kv_err)?;
        Ok(rows
            .first()
            .and_then(|row| row.get("value").cloned())
            .filter(|value| !matches!(value, Json::Null)))
    }

    fn upsert(&self, namespace: &str, key: &str, value: &Json) -> Result<(), KvError> {
        let row = make_row(namespace, key, value.clone(), &utc_now_iso());
        self.client
            .upsert(KV_TABLE, row, "namespace,key")
            .map_err(kv_err)?;
        Ok(())
    }

    fn delete(&self, namespace: &str, key: &str) -> Result<(), KvError> {
        self.client
            .delete(
                KV_TABLE,
                vec![
                    BotApiFilter::eq("namespace", Json::Str(namespace.to_string())),
                    BotApiFilter::eq("key", Json::Str(key.to_string())),
                ],
            )
            .map_err(kv_err)?;
        Ok(())
    }
}

/// UTC 現在時刻を Python の datetime.now(timezone.utc).isoformat() 形式
/// （マイクロ秒6桁・+00:00）で返す。KV 行の updated_at 用。
pub fn utc_now_iso() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as i64;
    let micros = now.subsec_micros();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{micros:06}+00:00",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// 日数（1970-01-01 起点）から年月日を求める（Howard Hinnant の変換）。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_map(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    fn mock_client(
        responses: Vec<Result<(u16, String), BotApiError>>,
    ) -> (Arc<BotApiClient>, Arc<MockBotApiTransport>) {
        let transport = Arc::new(MockBotApiTransport::new(responses));
        let client = Arc::new(BotApiClient::with_transport(
            "http://127.0.0.1:18080/",
            "test-key",
            Duration::from_secs(10),
            transport.clone(),
        ));
        (client, transport)
    }

    #[test]
    fn from_env_map_requires_both_and_normalizes() {
        // 両方そろえば作れる。末尾スラッシュは落ち、タイムアウト既定10秒。
        let client = BotApiClient::from_env_map(&env_map(&[
            ("BOT_API_BASE_URL", " http://localhost:18080/// "),
            ("BOT_API_KEY", " key "),
        ]))
        .unwrap();
        assert_eq!(client.query_url(), "http://localhost:18080/v1/query");
        assert_eq!(client.rpc_url(), "http://localhost:18080/v1/rpc");
        assert_eq!(client.timeout, Duration::from_secs(10));
        // 片方欠ければ None（Python 版 create_client_from_env と同じ）。
        assert!(
            BotApiClient::from_env_map(&env_map(&[("BOT_API_BASE_URL", "http://x")])).is_none()
        );
        assert!(BotApiClient::from_env_map(&env_map(&[("BOT_API_KEY", "k")])).is_none());
        assert!(BotApiClient::from_env_map(&env_map(&[
            ("BOT_API_BASE_URL", "  "),
            ("BOT_API_KEY", "k"),
        ]))
        .is_none());
        // BOT_API_TIMEOUT が読める。
        let client = BotApiClient::from_env_map(&env_map(&[
            ("BOT_API_BASE_URL", "http://x"),
            ("BOT_API_KEY", "k"),
            ("BOT_API_TIMEOUT", "2.5"),
        ]))
        .unwrap();
        assert_eq!(client.timeout, Duration::from_millis(2500));
    }

    #[test]
    fn query_sends_original_shape_and_reads_data() {
        let (client, transport) = mock_client(vec![MockBotApiTransport::json_response(
            200,
            r#"{"data": [{"user_id": "42", "balance": 1500}]}"#,
        )]);
        let mut body = QueryBody::new("users", QueryAction::Select);
        body.columns = Some("balance".to_string());
        body.filters = vec![BotApiFilter::eq("user_id", Json::Str("42".to_string()))];
        body.limit = Some(1);
        let rows = client.query(&body).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get("balance"), Some(&Json::Int(1500)));

        let recorded = transport.requests.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].url, "http://127.0.0.1:18080/v1/query");
        assert_eq!(
            recorded[0].headers[0],
            ("Authorization".to_string(), "Bearer test-key".to_string())
        );
        let sent = parse_json(&recorded[0].body).unwrap();
        assert_eq!(sent.get("table"), Some(&Json::Str("users".to_string())));
        assert_eq!(sent.get("action"), Some(&Json::Str("select".to_string())));
        assert_eq!(sent.get("columns"), Some(&Json::Str("balance".to_string())));
        assert_eq!(sent.get("limit"), Some(&Json::Int(1)));
        // data が配列でなければ空（Python 版 query の解釈）。
        let (client2, _) = mock_client(vec![MockBotApiTransport::json_response(
            200,
            r#"{"data": null}"#,
        )]);
        assert_eq!(
            client2
                .query(&QueryBody::new("users", QueryAction::Select))
                .unwrap(),
            Vec::<Json>::new()
        );
    }

    #[test]
    fn rpc_sends_name_and_params_and_returns_data() {
        let (client, transport) = mock_client(vec![MockBotApiTransport::json_response(
            200,
            r#"{"data": 4200}"#,
        )]);
        let data = client
            .rpc(
                "transfer_coins",
                Json::Obj(vec![("p_amount".to_string(), Json::Int(100))]),
            )
            .unwrap();
        assert_eq!(data, Json::Int(4200));
        let recorded = transport.requests.lock().unwrap();
        assert_eq!(recorded[0].url, "http://127.0.0.1:18080/v1/rpc");
        let sent = parse_json(&recorded[0].body).unwrap();
        assert_eq!(
            sent.get("name"),
            Some(&Json::Str("transfer_coins".to_string()))
        );
    }

    #[test]
    fn error_response_parses_detail_code_and_message() {
        let (client, _) = mock_client(vec![MockBotApiTransport::json_response(
            404,
            r#"{"detail": {"code": "PGRST205", "message": "table not found"}}"#,
        )]);
        let err = client
            .query(&QueryBody::new("bot_kv", QueryAction::Select))
            .unwrap_err();
        assert_eq!(err.status, 404);
        assert_eq!(err.code.as_deref(), Some("PGRST205"));
        // KvStore の is_missing_table が拾えるよう、文字列にコードを含む。
        assert!(err.to_string().contains("PGRST205"), "{err}");

        // detail が文字列の形。
        let (client, _) = mock_client(vec![MockBotApiTransport::json_response(
            500,
            r#"{"detail": "boom"}"#,
        )]);
        let err = client
            .query(&QueryBody::new("bot_kv", QueryAction::Select))
            .unwrap_err();
        assert_eq!(err.message, "boom");
        assert_eq!(err.code.as_deref(), Some("API_ERROR"));

        // 接続エラーはそのまま伝わる。
        let (client, _) = mock_client(vec![Err(BotApiError::connection())]);
        let err = client
            .query(&QueryBody::new("bot_kv", QueryAction::Select))
            .unwrap_err();
        assert_eq!(err.code.as_deref(), Some(API_CONNECTION_ERROR_CODE));
    }

    #[test]
    fn kv_backend_paginates_fetch_all() {
        let (client, transport) = mock_client(vec![
            MockBotApiTransport::json_response(
                200,
                r#"{"data": [{"key": "a", "value": 1}, {"key": "b", "value": "x"}]}"#,
            ),
            MockBotApiTransport::json_response(200, r#"{"data": [{"key": "c", "value": true}]}"#),
        ]);
        let backend = BotApiKvBackend::with_page_size(client, 2);
        let all = backend.fetch_all("ns1").unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all.get("a"), Some(&Json::Int(1)));
        assert_eq!(all.get("b"), Some(&Json::Str("x".to_string())));
        assert_eq!(all.get("c"), Some(&Json::Bool(true)));
        // 2ページ目が offset=2 で引かれている。
        let recorded = transport.requests.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        let second = parse_json(&recorded[1].body).unwrap();
        assert_eq!(second.get("offset"), Some(&Json::Int(2)));
        assert_eq!(second.get("limit"), Some(&Json::Int(2)));
        assert_eq!(second.get("table"), Some(&Json::Str("bot_kv".to_string())));
    }

    #[test]
    fn kv_backend_fetch_one_upsert_delete_shapes() {
        let (client, transport) = mock_client(vec![
            MockBotApiTransport::json_response(200, r#"{"data": [{"key": "k", "value": 7}]}"#),
            MockBotApiTransport::json_response(200, r#"{"data": [{"key": "k"}]}"#),
            MockBotApiTransport::json_response(200, r#"{"data": []}"#),
            MockBotApiTransport::json_response(200, r#"{"data": []}"#),
        ]);
        let backend = BotApiKvBackend::new(client);
        assert_eq!(backend.fetch_one("ns", "k").unwrap(), Some(Json::Int(7)));
        backend.upsert("ns", "k", &Json::Int(9)).unwrap();
        backend.delete("ns", "k").unwrap();
        // 行が無ければ None。
        assert_eq!(backend.fetch_one("ns", "missing").unwrap(), None);

        let recorded = transport.requests.lock().unwrap();
        // upsert: values に updated_at が入り、on_conflict は "namespace,key"。
        let upsert_body = parse_json(&recorded[1].body).unwrap();
        assert_eq!(
            upsert_body.get("action"),
            Some(&Json::Str("upsert".to_string()))
        );
        assert_eq!(
            upsert_body.get("on_conflict"),
            Some(&Json::Str("namespace,key".to_string()))
        );
        let values = upsert_body.get("values").unwrap();
        assert_eq!(values.get("namespace"), Some(&Json::Str("ns".to_string())));
        assert_eq!(values.get("key"), Some(&Json::Str("k".to_string())));
        assert_eq!(values.get("value"), Some(&Json::Int(9)));
        assert!(matches!(values.get("updated_at"), Some(Json::Str(_))));
        // delete: action=delete で namespace/key の eq フィルタ。
        let delete_body = parse_json(&recorded[2].body).unwrap();
        assert_eq!(
            delete_body.get("action"),
            Some(&Json::Str("delete".to_string()))
        );
    }

    #[test]
    fn kv_backend_error_becomes_kv_error_with_code() {
        let (client, _) = mock_client(vec![MockBotApiTransport::json_response(
            404,
            r#"{"detail": {"code": "42P01", "message": "missing"}}"#,
        )]);
        let backend = BotApiKvBackend::new(client);
        let err = backend.fetch_all("ns").unwrap_err();
        assert!(err.message.contains("42P01"), "{}", err.message);
    }

    #[test]
    fn utc_now_iso_shape() {
        let text = utc_now_iso();
        assert!(text.ends_with("+00:00"), "{text}");
        assert_eq!(text.len(), 32, "{text}");
        assert_eq!(&text[10..11], "T");
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }
}
