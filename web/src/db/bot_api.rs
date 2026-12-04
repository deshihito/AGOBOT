//! BOT 自前 API（/v1/query・/v1/rpc）への薄いクライアント（サーバー専用。
//! BOT_API_KEY をクライアントへ出さない）。
//!
//! 原本: deshihito/BOT web/lib/bot-api.ts
//! 大きな整数（Discord の ID 等）は dashboard-core の番兵文字列で受け渡し、
//! 精度を落とさない。実接続は reqwest で行い、リクエスト構築とレスポンス
//! 解釈は純粋関数に分けてテストする（テストでは実接続しない）。

use std::time::Duration;

use serde_json::{json, Map, Value};

use crate::config::Config;
use crate::weblib::dashboard_core::{parse_json_preserving_ints, stringify_with_ints};

/// 原本の fetch タイムアウト（AbortSignal.timeout(10_000)）。
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq)]
pub struct BotApiFilter {
    pub column: String,
    pub op: String,
    pub value: Value,
}

impl BotApiFilter {
    pub fn eq(column: &str, value: Value) -> Self {
        Self {
            column: column.to_string(),
            op: "eq".to_string(),
            value,
        }
    }

    fn to_json(&self) -> Value {
        json!({ "column": self.column, "op": self.op, "value": self.value })
    }
}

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

/// /v1/query のリクエストボディ（原本: QueryBody）。
#[derive(Debug, Clone, PartialEq)]
pub struct QueryBody {
    pub table: String,
    pub action: QueryAction,
    pub columns: Option<String>,
    pub filters: Vec<BotApiFilter>,
    pub values: Option<Value>,
    pub on_conflict: Option<String>,
    pub limit: Option<u64>,
}

impl QueryBody {
    pub fn new(table: &str, action: QueryAction) -> Self {
        Self {
            table: table.to_string(),
            action,
            columns: None,
            filters: Vec::new(),
            values: None,
            on_conflict: None,
            limit: None,
        }
    }

    /// JSON 値へ。undefined のフィールドは原本の stringifyWithInts が
    /// 落とすため、None の項目はキー自体を出さない。
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("table".to_string(), json!(self.table));
        map.insert("action".to_string(), json!(self.action.as_str()));
        if let Some(columns) = &self.columns {
            map.insert("columns".to_string(), json!(columns));
        }
        if !self.filters.is_empty() {
            map.insert(
                "filters".to_string(),
                Value::Array(self.filters.iter().map(|f| f.to_json()).collect()),
            );
        }
        if let Some(values) = &self.values {
            map.insert("values".to_string(), values.clone());
        }
        if let Some(on_conflict) = &self.on_conflict {
            map.insert("on_conflict".to_string(), json!(on_conflict));
        }
        if let Some(limit) = self.limit {
            map.insert("limit".to_string(), json!(limit));
        }
        Value::Object(map)
    }

    /// 送信テキスト（番兵文字列を生の JSON 数値に戻す）。
    pub fn to_body_text(&self) -> String {
        stringify_with_ints(&self.to_json())
    }
}

/// bot-api がエラーを返したときに使うエラー（rpc 用。status と API 側コードを保持）。
/// 原本: BotApiError。
#[derive(Debug)]
pub struct BotApiError {
    pub status: u16,
    pub code: Option<String>,
    pub message: String,
}

impl std::fmt::Display for BotApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for BotApiError {}

impl BotApiError {
    fn new(status: u16, code: Option<String>) -> Self {
        let message = match &code {
            Some(code) => format!("database API returned {status} ({code})"),
            None => format!("database API returned {status}"),
        };
        Self {
            status,
            code,
            message,
        }
    }
}

/// /v1/query の応答解釈。原本 query(): `result.data` が配列ならそれ、無ければ []。
/// HTTP エラー時はステータスだけのエラー（コードは読まない）。
pub fn parse_query_response(status: u16, text: &str) -> Result<Vec<Value>, BotApiError> {
    if !(200..300).contains(&status) {
        return Err(BotApiError::new(status, None));
    }
    let result = parse_json_preserving_ints(text).map_err(|_| BotApiError::new(status, None))?;
    match result.get("data") {
        Some(Value::Array(rows)) => Ok(rows.clone()),
        _ => Ok(Vec::new()),
    }
}

/// /v1/rpc の応答解釈。原本 rpc(): 戻り値は API の data そのまま。
/// エラー時は本文の detail.code を拾う（読めなければ status だけ）。
pub fn parse_rpc_response(status: u16, text: &str) -> Result<Value, BotApiError> {
    if !(200..300).contains(&status) {
        let code = serde_json::from_str::<Value>(text).ok().and_then(|parsed| {
            parsed
                .get("detail")
                .and_then(|d| d.get("code"))
                .and_then(|c| c.as_str())
                .map(str::to_string)
        });
        return Err(BotApiError::new(status, code));
    }
    let result = parse_json_preserving_ints(text).map_err(|_| BotApiError::new(status, None))?;
    Ok(result.get("data").cloned().unwrap_or(Value::Null))
}

/// BOT 自前 API クライアント。未設定（env 不足）なら生成できない。
#[derive(Debug, Clone)]
pub struct BotApiClient {
    base_url: String,
    api_key: String,
    http: reqwest::Client,
}

impl BotApiClient {
    /// Config（env）から作る。原本 isBotApiConfigured() が false なら None。
    pub fn from_config(config: &Config) -> Option<Self> {
        let base_url = config.bot_api_base_url.as_ref()?;
        let api_key = config.bot_api_key.as_ref()?;
        let http = reqwest::Client::builder().timeout(TIMEOUT).build().ok()?;
        Some(Self {
            // 原本: baseUrl.replace(/\/$/, "")（末尾スラッシュ1つだけ除去）。
            base_url: base_url.strip_suffix('/').unwrap_or(base_url).to_string(),
            api_key: api_key.clone(),
            http,
        })
    }

    pub fn query_url(&self) -> String {
        format!("{}/v1/query", self.base_url)
    }

    pub fn rpc_url(&self) -> String {
        format!("{}/v1/rpc", self.base_url)
    }

    async fn post(&self, url: &str, body_text: String) -> Result<(u16, String), BotApiError> {
        let response = self
            .http
            .post(url)
            .header(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {}", self.api_key),
            )
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(reqwest::header::ACCEPT, "application/json")
            .body(body_text)
            .send()
            .await
            .map_err(|e| BotApiError {
                status: 0,
                code: None,
                message: format!("database API request failed: {e}"),
            })?;
        let status = response.status().as_u16();
        let text = response.text().await.map_err(|e| BotApiError {
            status,
            code: None,
            message: format!("database API response read failed: {e}"),
        })?;
        Ok((status, text))
    }

    /// 原本 query()。
    pub async fn query(&self, body: &QueryBody) -> Result<Vec<Value>, BotApiError> {
        let (status, text) = self.post(&self.query_url(), body.to_body_text()).await?;
        parse_query_response(status, &text)
    }

    /// 許可テーブルへの汎用 select（原本 tableSelect、limit 既定 1）。
    pub async fn table_select(
        &self,
        table: &str,
        columns: &str,
        filters: Vec<BotApiFilter>,
        limit: u64,
    ) -> Result<Vec<Value>, BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Select);
        body.columns = Some(columns.to_string());
        body.filters = filters;
        body.limit = Some(limit);
        self.query(&body).await
    }

    /// 許可テーブルへの汎用 upsert（原本 tableUpsert）。
    pub async fn table_upsert(
        &self,
        table: &str,
        values: Value,
        on_conflict: &str,
    ) -> Result<(), BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Upsert);
        body.values = Some(values);
        body.on_conflict = Some(on_conflict.to_string());
        self.query(&body).await?;
        Ok(())
    }

    /// 許可テーブルへの汎用 insert（原本 tableInsert）。
    pub async fn table_insert(&self, table: &str, values: Value) -> Result<(), BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Insert);
        body.values = Some(values);
        self.query(&body).await?;
        Ok(())
    }

    /// 許可テーブルへの条件付き update。更新された行（RETURNING）を返す（原本 tableUpdate）。
    pub async fn table_update(
        &self,
        table: &str,
        values: Value,
        filters: Vec<BotApiFilter>,
    ) -> Result<Vec<Value>, BotApiError> {
        let mut body = QueryBody::new(table, QueryAction::Update);
        body.values = Some(values);
        body.filters = filters;
        self.query(&body).await
    }

    /// 許可 RPC の呼び出し（/v1/rpc、原本 rpc）。
    pub async fn rpc(&self, name: &str, params: Value) -> Result<Value, BotApiError> {
        let body = json!({ "name": name, "params": params });
        let (status, text) = self
            .post(&self.rpc_url(), stringify_with_ints(&body))
            .await?;
        parse_rpc_response(status, &text)
    }

    // ------------------------------------------------------------ bot_kv

    /// 原本 kvGet。
    pub async fn kv_get(&self, namespace: &str, key: &str) -> Result<Option<Value>, BotApiError> {
        let mut body = QueryBody::new(KV_TABLE, QueryAction::Select);
        body.columns = Some("key,value".to_string());
        body.filters = vec![
            BotApiFilter::eq("namespace", json!(namespace)),
            BotApiFilter::eq("key", json!(key)),
        ];
        body.limit = Some(1);
        let rows = self.query(&body).await?;
        Ok(rows
            .first()
            .and_then(|row| row.get("value").cloned())
            .filter(|v| !v.is_null()))
    }

    /// 原本 kvList。
    pub async fn kv_list(&self, namespace: &str) -> Result<Vec<(String, Value)>, BotApiError> {
        let mut body = QueryBody::new(KV_TABLE, QueryAction::Select);
        body.columns = Some("key,value".to_string());
        body.filters = vec![BotApiFilter::eq("namespace", json!(namespace))];
        body.limit = Some(10_000);
        let rows = self.query(&body).await?;
        Ok(rows
            .iter()
            .map(|row| {
                let key = match row.get("key") {
                    Some(Value::String(s)) => s.clone(),
                    Some(other) => other.to_string(),
                    None => String::new(),
                };
                let value = row.get("value").cloned().unwrap_or(Value::Null);
                (key, value)
            })
            .collect())
    }

    /// 原本 kvSet（updated_at は呼び出し時刻の ISO 文字列）。
    pub async fn kv_set(
        &self,
        namespace: &str,
        key: &str,
        value: Value,
    ) -> Result<(), BotApiError> {
        self.kv_set_at(namespace, key, value, unix_ms_now()).await
    }

    /// updated_at を注入できる版（テスト用）。
    pub async fn kv_set_at(
        &self,
        namespace: &str,
        key: &str,
        value: Value,
        now_ms: i64,
    ) -> Result<(), BotApiError> {
        let values = json!({
            "namespace": namespace,
            "key": key,
            "value": value,
            "updated_at": iso_from_unix_ms(now_ms),
        });
        self.table_upsert(KV_TABLE, values, "namespace,key").await
    }

    /// 原本 kvDelete。
    pub async fn kv_delete(&self, namespace: &str, key: &str) -> Result<(), BotApiError> {
        let mut body = QueryBody::new(KV_TABLE, QueryAction::Delete);
        body.filters = vec![
            BotApiFilter::eq("namespace", json!(namespace)),
            BotApiFilter::eq("key", json!(key)),
        ];
        self.query(&body).await?;
        Ok(())
    }
}

const KV_TABLE: &str = "bot_kv";

pub fn unix_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// JS の new Date(ms).toISOString() 形式（UTC、ミリ秒3桁、末尾 Z）。
pub fn iso_from_unix_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    let (y, m, d) = crate::weblib::civil_from_days(days);
    let hh = rem / 3_600_000;
    let mm = (rem % 3_600_000) / 60_000;
    let ss = (rem % 60_000) / 1_000;
    let mmm = rem % 1_000;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}.{mmm:03}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config::from_pairs([
            ("BOT_API_BASE_URL", "http://127.0.0.1:18080/"),
            ("BOT_API_KEY", "test-key"),
        ])
    }

    #[test]
    fn client_requires_both_envs_and_strips_one_trailing_slash() {
        let client = BotApiClient::from_config(&test_config()).unwrap();
        assert_eq!(client.query_url(), "http://127.0.0.1:18080/v1/query");
        assert_eq!(client.rpc_url(), "http://127.0.0.1:18080/v1/rpc");
        assert!(BotApiClient::from_config(&Config::default()).is_none());
        let partial = Config::from_pairs([("BOT_API_BASE_URL", "http://x")]);
        assert!(BotApiClient::from_config(&partial).is_none());
    }

    #[test]
    fn query_body_matches_original_shape() {
        let mut body = QueryBody::new("bot_kv", QueryAction::Select);
        body.columns = Some("key,value".to_string());
        body.filters = vec![
            BotApiFilter::eq("namespace", json!("web_sessions")),
            BotApiFilter::eq("key", json!("abc")),
        ];
        body.limit = Some(1);
        let text = body.to_body_text();
        let parsed: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            parsed,
            json!({
                "table": "bot_kv",
                "action": "select",
                "columns": "key,value",
                "filters": [
                    {"column": "namespace", "op": "eq", "value": "web_sessions"},
                    {"column": "key", "op": "eq", "value": "abc"},
                ],
                "limit": 1,
            })
        );
    }

    #[test]
    fn query_body_restores_int_tokens() {
        let mut body = QueryBody::new("bump_rta_settings", QueryAction::Upsert);
        body.values = Some(json!({ "guild_id": "#int:123456789012345678", "role_id": null }));
        body.on_conflict = Some("guild_id".to_string());
        let text = body.to_body_text();
        assert!(text.contains("\"guild_id\":123456789012345678"), "{text}");
        assert!(text.contains("\"on_conflict\":\"guild_id\""), "{text}");
    }

    #[test]
    fn parse_query_response_variants() {
        let rows = parse_query_response(200, r#"{"data":[{"id":123456789012345678}]}"#).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["id"], json!("#int:123456789012345678"));
        // data が無ければ空配列。
        assert_eq!(
            parse_query_response(200, "{}").unwrap(),
            Vec::<Value>::new()
        );
        assert_eq!(
            parse_query_response(200, r#"{"data":null}"#).unwrap(),
            Vec::<Value>::new()
        );
        // エラー時は status のみ（本文のコードは読まない）。
        let err = parse_query_response(503, r#"{"detail":{"code":"X"}}"#).unwrap_err();
        assert_eq!(err.status, 503);
        assert_eq!(err.code, None);
        assert_eq!(err.message, "database API returned 503");
    }

    #[test]
    fn parse_rpc_response_variants() {
        assert_eq!(
            parse_rpc_response(200, r#"{"data":42}"#).unwrap(),
            json!(42)
        );
        let rows = parse_rpc_response(200, r#"{"data":[{"a":1}]}"#).unwrap();
        assert_eq!(rows, json!([{ "a": 1 }]));
        let err =
            parse_rpc_response(400, r#"{"detail":{"code":"INSUFFICIENT_FUNDS"}}"#).unwrap_err();
        assert_eq!(err.status, 400);
        assert_eq!(err.code.as_deref(), Some("INSUFFICIENT_FUNDS"));
        assert_eq!(
            err.message,
            "database API returned 400 (INSUFFICIENT_FUNDS)"
        );
        let err = parse_rpc_response(500, "not json").unwrap_err();
        assert_eq!(err.code, None);
    }

    #[test]
    fn iso_format_matches_js() {
        assert_eq!(iso_from_unix_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            iso_from_unix_ms(1_796_083_200_123),
            "2026-12-01T00:00:00.123Z"
        );
    }
}
