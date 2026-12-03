//! 自前 PostgreSQL API クライアントのリクエスト構築と応答解釈。
//! 元: core/support/api_client.py
//!
//! 対象外: HTTP 実行そのもの（requests.post）。ここではクエリ/RPC の
//! ペイロード組み立て、リクエストの (URL, ヘッダ, ボディ) 決定、
//! レスポンス本文の解釈、環境変数からのクライアント設定の解決を移植する。
//!
//! Python 版との差分:
//! - _json_default が変換する datetime / Decimal / UUID は、呼び出し側が
//!   json_default_scalar で Json に変換してからペイロードへ入れる。
//! - float の JSON 表記は Python の repr と細部が異なり得る（通常の範囲は一致）。

use super::common::{dump_json, Json};

/// BOT_API_BASE_URL / BOT_API_KEY が未設定で API を使えないときの文。
pub const API_NOT_CONFIGURED_MESSAGE: &str =
    "BOT_API_BASE_URL または BOT_API_KEY が設定されていません";

/// API に到達できなかったことを示す APIError.code。
pub const API_CONNECTION_ERROR_CODE: &str = "API_CONNECTION_ERROR";

/// API エラー（Python 版 APIError）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub message: String,
    pub code: String,
    pub status_code: Option<u16>,
}

impl ApiError {
    pub fn new(message: impl Into<String>) -> Self {
        ApiError {
            message: message.into(),
            code: "API_ERROR".to_string(),
            status_code: None,
        }
    }

    pub fn with_code(
        message: impl Into<String>,
        code: impl Into<String>,
        status_code: Option<u16>,
    ) -> Self {
        ApiError {
            message: message.into(),
            code: code.into(),
            status_code,
        }
    }
}

/// 接続自体に失敗したときのエラー。
pub fn connection_error() -> ApiError {
    ApiError::with_code(
        "自前DB APIに接続できません",
        API_CONNECTION_ERROR_CODE,
        None,
    )
}

/// exc が「DB API に到達できなかった」エラーか。
pub fn is_connection_error(error: &ApiError) -> bool {
    error.code == API_CONNECTION_ERROR_CODE
}

/// _json_default の対象スカラー（datetime / date / time は ISO 文字列化済みの値、
/// Decimal は整数部のみか否かで分けたもの、UUID は文字列）。
#[derive(Debug, Clone, PartialEq)]
pub enum DefaultScalar {
    IsoDateTime(String),
    DecimalInt(i64),
    DecimalFloat(f64),
    Uuid(String),
}

/// Python 版 _json_default の変換規則。
pub fn json_default_scalar(value: &DefaultScalar) -> Json {
    match value {
        DefaultScalar::IsoDateTime(s) => Json::Str(s.clone()),
        DefaultScalar::DecimalInt(n) => Json::Int(*n),
        DefaultScalar::DecimalFloat(n) => Json::Num(*n),
        DefaultScalar::Uuid(s) => Json::Str(s.clone()),
    }
}

fn obj_mut(value: &mut Json) -> &mut Vec<(String, Json)> {
    match value {
        Json::Obj(pairs) => pairs,
        _ => unreachable!("payload は常に Obj"),
    }
}

fn obj_set(value: &mut Json, key: &str, item: Json) {
    let pairs = obj_mut(value);
    if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
        slot.1 = item;
    } else {
        pairs.push((key.to_string(), item));
    }
}

fn obj_push(value: &mut Json, key: &str, item: Json) {
    if let Some(Json::Arr(items)) = value.get_mut(key) {
        items.push(item);
    }
}

impl Json {
    fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        match self {
            Json::Obj(pairs) => pairs.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

/// テーブルクエリの組み立て（Python 版 _Query）。execute の HTTP 部は対象外で、
/// ペイロードの決定までを移植する。
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub payload: Json,
}

impl Query {
    pub fn new(table: &str) -> Query {
        Query {
            payload: Json::Obj(vec![
                ("table".to_string(), Json::Str(table.to_string())),
                ("action".to_string(), Json::Str("select".to_string())),
                ("columns".to_string(), Json::Str("*".to_string())),
                ("filters".to_string(), Json::Arr(vec![])),
                ("order".to_string(), Json::Arr(vec![])),
            ]),
        }
    }

    pub fn select(mut self, columns: &str) -> Query {
        obj_set(&mut self.payload, "columns", Json::Str(columns.to_string()));
        self
    }

    pub fn insert(mut self, values: Json) -> Query {
        obj_set(&mut self.payload, "action", Json::Str("insert".to_string()));
        obj_set(&mut self.payload, "values", values);
        self
    }

    pub fn upsert(mut self, values: Json, on_conflict: Option<&str>) -> Query {
        obj_set(&mut self.payload, "action", Json::Str("upsert".to_string()));
        obj_set(&mut self.payload, "values", values);
        obj_set(
            &mut self.payload,
            "on_conflict",
            match on_conflict {
                Some(s) => Json::Str(s.to_string()),
                None => Json::Null,
            },
        );
        self
    }

    pub fn update(mut self, values: Json) -> Query {
        obj_set(&mut self.payload, "action", Json::Str("update".to_string()));
        obj_set(&mut self.payload, "values", values);
        self
    }

    pub fn delete(mut self) -> Query {
        obj_set(&mut self.payload, "action", Json::Str("delete".to_string()));
        self
    }

    fn filter(mut self, column: &str, operator: &str, value: Json) -> Query {
        obj_push(
            &mut self.payload,
            "filters",
            Json::Obj(vec![
                ("column".to_string(), Json::Str(column.to_string())),
                ("op".to_string(), Json::Str(operator.to_string())),
                ("value".to_string(), value),
            ]),
        );
        self
    }

    pub fn eq(self, column: &str, value: Json) -> Query {
        self.filter(column, "eq", value)
    }

    pub fn neq(self, column: &str, value: Json) -> Query {
        self.filter(column, "neq", value)
    }

    pub fn gt(self, column: &str, value: Json) -> Query {
        self.filter(column, "gt", value)
    }

    pub fn gte(self, column: &str, value: Json) -> Query {
        self.filter(column, "gte", value)
    }

    pub fn lt(self, column: &str, value: Json) -> Query {
        self.filter(column, "lt", value)
    }

    pub fn lte(self, column: &str, value: Json) -> Query {
        self.filter(column, "lte", value)
    }

    pub fn like(self, column: &str, value: &str) -> Query {
        self.filter(column, "like", Json::Str(value.to_string()))
    }

    pub fn ilike(self, column: &str, value: &str) -> Query {
        self.filter(column, "ilike", Json::Str(value.to_string()))
    }

    pub fn contains(self, column: &str, value: Json) -> Query {
        self.filter(column, "contains", value)
    }

    pub fn is_(self, column: &str, value: Json) -> Query {
        self.filter(column, "is", value)
    }

    pub fn in_(self, column: &str, values: Vec<Json>) -> Query {
        self.filter(column, "in", Json::Arr(values))
    }

    pub fn order(mut self, column: &str, desc: bool) -> Query {
        obj_push(
            &mut self.payload,
            "order",
            Json::Obj(vec![
                ("column".to_string(), Json::Str(column.to_string())),
                ("desc".to_string(), Json::Bool(desc)),
            ]),
        );
        self
    }

    pub fn limit(mut self, count: i64) -> Query {
        obj_set(&mut self.payload, "limit", Json::Int(count));
        self
    }

    /// Python 版 range: offset = start / limit = end - start + 1。
    /// start < 0 または end < start なら Err（Python 版は ValueError）。
    pub fn range(mut self, start: i64, end: i64) -> Result<Query, String> {
        if start < 0 || end < start {
            return Err("range must have start >= 0 and end >= start".to_string());
        }
        obj_set(&mut self.payload, "offset", Json::Int(start));
        obj_set(&mut self.payload, "limit", Json::Int(end - start + 1));
        Ok(self)
    }
}

/// RPC 呼び出しの組み立て（Python 版 _RPC）。
#[derive(Debug, Clone, PartialEq)]
pub struct Rpc {
    pub name: String,
    pub params: Json,
}

impl Rpc {
    pub fn new(name: &str, params: Option<Json>) -> Rpc {
        Rpc {
            name: name.to_string(),
            params: params.unwrap_or_else(|| Json::Obj(vec![])),
        }
    }

    pub fn payload(&self) -> Json {
        Json::Obj(vec![
            ("name".to_string(), Json::Str(self.name.clone())),
            ("params".to_string(), self.params.clone()),
        ])
    }
}

/// 送信リクエストの決定内容（URL / ヘッダ / ボディ）。
#[derive(Debug, Clone, PartialEq)]
pub struct RequestParts {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// API クライアントの設定（Python 版 APIClient の保持値）。
#[derive(Debug, Clone, PartialEq)]
pub struct ApiClient {
    pub base_url: String,
    pub api_key: String,
    pub timeout: f64,
}

impl ApiClient {
    pub fn new(base_url: &str, api_key: &str, timeout: f64) -> ApiClient {
        ApiClient {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            timeout,
        }
    }

    pub fn table(&self, name: &str) -> Query {
        Query::new(name)
    }

    pub fn rpc(&self, name: &str, params: Option<Json>) -> Rpc {
        Rpc::new(name, params)
    }

    /// _execute のリクエスト組み立て部（URL・ヘッダ・JSON ボディ）。
    pub fn request_parts(&self, path: &str, payload: &Json) -> RequestParts {
        RequestParts {
            url: format!("{}{}", self.base_url, path),
            headers: vec![
                (
                    "Authorization".to_string(),
                    format!("Bearer {}", self.api_key),
                ),
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Accept".to_string(), "application/json".to_string()),
            ],
            body: dump_json(payload),
        }
    }

    pub fn query_request(&self, query: &Query) -> RequestParts {
        self.request_parts("/v1/query", &query.payload)
    }

    pub fn rpc_request(&self, rpc: &Rpc) -> RequestParts {
        self.request_parts("/v1/rpc", &rpc.payload())
    }
}

/// _execute の応答解釈部。body は JSON パース済みの値で、パース失敗時は None
/// （Python 版は {} として扱う）。成功時は data を、失敗時は APIError を返す。
pub fn interpret_response(
    ok: bool,
    status_code: u16,
    body: Option<&Json>,
) -> Result<Json, ApiError> {
    let body = body.cloned().unwrap_or_else(|| Json::Obj(vec![]));
    if !ok {
        let detail = match &body {
            Json::Obj(_) => body
                .get("detail")
                .cloned()
                .unwrap_or_else(|| Json::Obj(vec![])),
            _ => Json::Obj(vec![]),
        };
        let (message, code) = match &detail {
            Json::Str(s) => (s.clone(), "API_ERROR".to_string()),
            Json::Obj(_) => (
                match detail.get("message") {
                    Some(v) => super::common::py_str(v),
                    None => "DB API request failed".to_string(),
                },
                match detail.get("code") {
                    Some(v) => super::common::py_str(v),
                    None => "API_ERROR".to_string(),
                },
            ),
            _ => ("DB API request failed".to_string(), "API_ERROR".to_string()),
        };
        return Err(ApiError::with_code(message, code, Some(status_code)));
    }
    let data = match &body {
        Json::Obj(_) => body
            .get("data")
            .cloned()
            .unwrap_or_else(|| Json::Arr(vec![])),
        _ => Json::Arr(vec![]),
    };
    Ok(data)
}

/// 環境変数からのクライアント生成（Python 版 create_client_from_env）。
/// 未設定なら Ok(None)、タイムアウトの数値変換に失敗したら Err
/// （Python 版は ValueError を送出する）。
pub fn create_client_from_env(env: &[(String, String)]) -> Result<Option<ApiClient>, String> {
    let get = |key: &str| {
        env.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    };
    let base_url = get("BOT_API_BASE_URL").trim();
    let api_key = get("BOT_API_KEY").trim();
    if base_url.is_empty() || api_key.is_empty() {
        return Ok(None);
    }
    let timeout_raw = {
        let v = get("BOT_API_TIMEOUT");
        if v.is_empty() && !env.iter().any(|(k, _)| k == "BOT_API_TIMEOUT") {
            "10"
        } else {
            v
        }
    };
    let timeout: f64 = timeout_raw
        .trim()
        .parse()
        .map_err(|_| format!("could not convert string to float: '{timeout_raw}'"))?;
    Ok(Some(ApiClient::new(base_url, api_key, timeout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn client() -> ApiClient {
        ApiClient::new("https://example.test/", "secret-key", 3.5)
    }

    #[test]
    fn query_payload_matches_python() {
        let q = client()
            .table("wallet")
            .select("id,balance")
            .eq("user_id", Json::Int(42))
            .neq("kind", Json::Str("x".into()))
            .gt("balance", Json::Int(0))
            .gte("a", Json::Int(1))
            .lt("b", Json::Int(2))
            .lte("c", Json::Int(3))
            .like("name", "%a%")
            .ilike("name", "%b%")
            .contains("tags", obj(vec![("k", Json::Int(1))]))
            .is_("deleted_at", Json::Null)
            .in_("id", vec![Json::Int(1), Json::Int(2), Json::Int(3)])
            .order("created_at", true)
            .order("id", false)
            .limit(5);
        let filters = match q.payload.get("filters") {
            Some(Json::Arr(items)) => items.clone(),
            _ => panic!("filters"),
        };
        let ops: Vec<&str> = filters
            .iter()
            .map(|f| match f.get("op") {
                Some(Json::Str(s)) => s.as_str(),
                _ => "?",
            })
            .collect();
        assert_eq!(
            ops,
            ["eq", "neq", "gt", "gte", "lt", "lte", "like", "ilike", "contains", "is", "in"]
        );
        assert_eq!(
            filters[10],
            obj(vec![
                ("column", Json::Str("id".into())),
                ("op", Json::Str("in".into())),
                (
                    "value",
                    Json::Arr(vec![Json::Int(1), Json::Int(2), Json::Int(3)])
                ),
            ])
        );
        assert_eq!(
            q.payload.get("order"),
            Some(&Json::Arr(vec![
                obj(vec![
                    ("column", Json::Str("created_at".into())),
                    ("desc", Json::Bool(true))
                ]),
                obj(vec![
                    ("column", Json::Str("id".into())),
                    ("desc", Json::Bool(false))
                ]),
            ]))
        );
        assert_eq!(q.payload.get("limit"), Some(&Json::Int(5)));
        assert_eq!(
            q.payload.get("columns"),
            Some(&Json::Str("id,balance".into()))
        );
    }

    #[test]
    fn query_actions_and_range_match_python() {
        let insert = client().table("t").insert(obj(vec![("a", Json::Int(1))]));
        assert_eq!(
            insert.payload.get("action"),
            Some(&Json::Str("insert".into()))
        );
        let upsert = client()
            .table("t")
            .upsert(obj(vec![("a", Json::Int(1))]), Some("namespace,key"));
        assert_eq!(
            upsert.payload.get("on_conflict"),
            Some(&Json::Str("namespace,key".into()))
        );
        let deleted = client()
            .table("t")
            .update(obj(vec![("a", Json::Int(2))]))
            .delete();
        assert_eq!(
            deleted.payload.get("action"),
            Some(&Json::Str("delete".into()))
        );
        assert_eq!(
            deleted.payload.get("values"),
            Some(&obj(vec![("a", Json::Int(2))]))
        );
        let ranged = client().table("t").select("*").range(10, 19).unwrap();
        assert_eq!(ranged.payload.get("offset"), Some(&Json::Int(10)));
        assert_eq!(ranged.payload.get("limit"), Some(&Json::Int(10)));
        assert_eq!(
            client().table("t").range(5, 3).unwrap_err(),
            "range must have start >= 0 and end >= start"
        );
        assert!(client().table("t").range(-1, 3).is_err());
    }

    #[test]
    fn request_parts_match_python() {
        let parts = client().query_request(&client().table("t").select("*"));
        assert_eq!(parts.url, "https://example.test/v1/query");
        assert_eq!(
            parts.body,
            "{\"table\": \"t\", \"action\": \"select\", \"columns\": \"*\", \"filters\": [], \"order\": []}"
        );
        assert_eq!(
            parts.headers[0],
            ("Authorization".to_string(), "Bearer secret-key".to_string())
        );
        assert_eq!(client().timeout, 3.5);
        // base_url の末尾スラッシュは落とされる
        assert_eq!(
            ApiClient::new("https://x.test///", "k", 1.0).base_url,
            "https://x.test"
        );
        let rpc = client().rpc("transfer_coins", Some(obj(vec![("amount", Json::Int(5))])));
        assert_eq!(
            rpc.payload(),
            obj(vec![
                ("name", Json::Str("transfer_coins".into())),
                ("params", obj(vec![("amount", Json::Int(5))])),
            ])
        );
        assert_eq!(client().rpc("noop", None).params, Json::Obj(vec![]));
    }

    #[test]
    fn json_default_body_matches_python() {
        let payload = client()
            .table("t")
            .insert(obj(vec![
                (
                    "at",
                    json_default_scalar(&DefaultScalar::IsoDateTime("2026-01-02T03:04:05".into())),
                ),
                (
                    "d",
                    json_default_scalar(&DefaultScalar::IsoDateTime("2026-01-02".into())),
                ),
                (
                    "dec_int",
                    json_default_scalar(&DefaultScalar::DecimalInt(12)),
                ),
                (
                    "dec_frac",
                    json_default_scalar(&DefaultScalar::DecimalFloat(1.25)),
                ),
                (
                    "uuid",
                    json_default_scalar(&DefaultScalar::Uuid(
                        "12345678-1234-5678-1234-567812345678".into(),
                    )),
                ),
            ]))
            .payload;
        assert_eq!(
            dump_json(&payload),
            "{\"table\": \"t\", \"action\": \"insert\", \"columns\": \"*\", \"filters\": [], \"order\": [], \
             \"values\": {\"at\": \"2026-01-02T03:04:05\", \"d\": \"2026-01-02\", \"dec_int\": 12, \
             \"dec_frac\": 1.25, \"uuid\": \"12345678-1234-5678-1234-567812345678\"}}"
        );
    }

    #[test]
    fn interpret_response_matches_python() {
        let ok_body = obj(vec![(
            "data",
            Json::Arr(vec![obj(vec![("id", Json::Int(1))])]),
        )]);
        assert_eq!(
            interpret_response(true, 200, Some(&ok_body)),
            Ok(Json::Arr(vec![obj(vec![("id", Json::Int(1))])]))
        );
        assert_eq!(
            interpret_response(true, 200, Some(&obj(vec![]))),
            Ok(Json::Arr(vec![]))
        );
        assert_eq!(
            interpret_response(true, 200, Some(&Json::Arr(vec![Json::Int(1)]))),
            Ok(Json::Arr(vec![]))
        );
        let err = interpret_response(
            false,
            400,
            Some(&obj(vec![("detail", Json::Str("だめです".into()))])),
        )
        .unwrap_err();
        assert_eq!(err.message, "だめです");
        assert_eq!(err.code, "API_ERROR");
        assert_eq!(err.status_code, Some(400));
        let err = interpret_response(
            false,
            403,
            Some(&obj(vec![(
                "detail",
                obj(vec![
                    ("message", Json::Str("禁止".into())),
                    ("code", Json::Str("FORBIDDEN".into())),
                ]),
            )])),
        )
        .unwrap_err();
        assert_eq!(
            (err.message.as_str(), err.code.as_str()),
            ("禁止", "FORBIDDEN")
        );
        let err =
            interpret_response(false, 500, Some(&obj(vec![("detail", obj(vec![]))]))).unwrap_err();
        assert_eq!(
            (err.message.as_str(), err.code.as_str()),
            ("DB API request failed", "API_ERROR")
        );
        let err = interpret_response(false, 500, Some(&obj(vec![("detail", Json::Int(42))])))
            .unwrap_err();
        assert_eq!(err.message, "DB API request failed");
        let err = interpret_response(false, 502, None).unwrap_err();
        assert_eq!(err.message, "DB API request failed");
        assert_eq!(err.status_code, Some(502));
    }

    #[test]
    fn connection_error_and_env_match_python() {
        assert!(is_connection_error(&connection_error()));
        assert!(!is_connection_error(&ApiError::new("x")));
        assert_eq!(connection_error().message, "自前DB APIに接続できません");
        assert_eq!(ApiError::new("msg").code, "API_ERROR");
        assert_eq!(ApiError::new("msg").status_code, None);

        assert_eq!(create_client_from_env(&[]), Ok(None));
        let blank = vec![
            ("BOT_API_BASE_URL".to_string(), "  ".to_string()),
            ("BOT_API_KEY".to_string(), "k".to_string()),
        ];
        assert_eq!(create_client_from_env(&blank), Ok(None));
        let env = vec![
            (
                "BOT_API_BASE_URL".to_string(),
                "https://x.test/".to_string(),
            ),
            ("BOT_API_KEY".to_string(), " key ".to_string()),
            ("BOT_API_TIMEOUT".to_string(), "2.5".to_string()),
        ];
        let created = create_client_from_env(&env).unwrap().unwrap();
        assert_eq!(created.base_url, "https://x.test");
        assert_eq!(created.api_key, "key");
        assert_eq!(created.timeout, 2.5);
        let env_no_timeout = vec![
            ("BOT_API_BASE_URL".to_string(), "https://x.test".to_string()),
            ("BOT_API_KEY".to_string(), "k".to_string()),
        ];
        assert_eq!(
            create_client_from_env(&env_no_timeout)
                .unwrap()
                .unwrap()
                .timeout,
            10.0
        );
    }
}
