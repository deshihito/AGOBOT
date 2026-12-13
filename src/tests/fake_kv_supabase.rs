//! core/support/storage.py のテスト用の、bot_kv テーブルだけを持つ偽の Supabase クライアント。

use serde_json::Value;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}

// import threading (mapped)

#[derive(Clone, Debug, serde::Serialize)]
pub struct APIError {
    pub message: String,
}
impl APIError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for APIError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _Result {
    pub data: Option<Value>,
}
impl _Result {
    pub fn __xlate_placeholder() -> Self {
        Self { data: None }
    }
    pub fn new(data: Value) -> Self {
        let mut __this = Self { data: None };
        __this.data = Some(data);
        __this
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _Query {
    pub contains_filters: Vec<Value>,
    pub op: String,
    pub window: Option<Value>,
}
impl _Query {
    pub fn __xlate_placeholder() -> Self {
        Self {
            contains_filters: Vec::new(),
            op: String::new(),
            window: None,
        }
    }
    pub fn new(db: Value, table: Value) -> Self {
        let mut __this = Self {
            contains_filters: Vec::new(),
            op: String::new(),
            window: None,
        };
        __this.db = db.clone();
        __this.table = table.clone();
        __this.op = "select".to_string();
        __this.payload = ();
        __this.filters = vec![];
        __this.window = None;
        __this.contains_filters = Vec::<serde_json::Value>::new();
        __this
    }
    pub fn select(&mut self, columns: String) -> _Query {
        self.op = "select".to_string();
        self
    }
    pub fn upsert<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `upsert` has unannotated parameter `row`")
    }
    pub fn delete(&mut self) -> _Query {
        self.op = "delete".to_string();
        self
    }
    pub fn eq<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `eq` has unannotated parameter `column`")
    }
    pub fn contains<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `contains` has unannotated parameter `column`")
    }
    pub fn range<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `range` has unannotated parameter `start`")
    }
    pub fn _match<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_match` has unannotated parameter `row`")
    }
    pub fn execute(&mut self) -> _Result {
        self.db.calls.push((self.op, self.table));
        if self.db.error.is_some() {
            __xlate_raise("Exception", format!("{}", self.db.error));
        }
        if self.table != "bot_kv" {
            __xlate_raise(
                "APIError|Exception|Exception",
                format!(
                    "{}",
                    format!("Could not find the table 'public.{}'", self.table)
                ),
            );
        }
        let mut rows = self.db.rows;
        let mut found = ();
        if self.op.as_str() == "select" {
            found = rows
                .into_iter()
                .filter(|r| self._match(r))
                .map(|r| dict(r))
                .collect::<Vec<_>>();
            if (self.window).as_ref().is_some_and(|__x| __truthy(__x)) {
                found = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
            }
        }
        if self.db.gate.is_some() && !(self.db.gate_used) && self.db.gate_ops.contains(&self.op) {
            self.db.gate_used = true;
            self.db.gate_started.set();
            self.db.gate.wait(5);
        }
        if self.op.as_str() == "select" {
            return _Result::new(serde_json::to_value(&(found)).unwrap());
        }
        if self.op.as_str() == "upsert" {
            let mut key = (self.payload["namespace"], self.payload["key"]);
            self.db.rows = rows
                .into_iter()
                .filter(|r| (r["namespace"], r["key"]) != key)
                .map(|r| r)
                .collect::<Vec<_>>()
                + vec![dict(self.payload)];
            return _Result::new(serde_json::to_value(&(vec![self.payload])).unwrap());
        }
        if self.op.as_str() == "delete" {
            self.db.rows = rows
                .into_iter()
                .filter(|r| !(self._match(r)))
                .map(|r| r)
                .collect::<Vec<_>>();
            return _Result::new(serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap());
        }
        __xlate_raise("AssertionError", format!("{}", self.op));
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeKVSupabase {
    pub rows: Option<Value>,
    pub error: Option<Value>,
    pub calls: Vec<Value>,
    pub gate: Option<Value>,
    pub gate_used: bool,
    pub gate_ops: Value,
    pub gate_started: Option<Value>,
}
impl FakeKVSupabase {
    pub fn __xlate_placeholder() -> Self {
        Self {
            rows: None,
            error: None,
            calls: Vec::new(),
            gate: None,
            gate_used: false,
            gate_ops: serde_json::Value::Null,
            gate_started: None,
        }
    }
    pub fn new(rows: Value, error: Value) -> Self {
        let mut __this = Self {
            rows: None,
            error: None,
            calls: Vec::new(),
            gate: None,
            gate_used: false,
            gate_ops: serde_json::Value::Null,
            gate_started: None,
        };
        __this.rows = Some(
            serde_json::to_value(
                &({
                    let __v = ({
                        let __v = (rows).clone();
                        if __truthy(&(__v)) {
                            __v
                        } else {
                            serde_json::to_value(&(vec![])).unwrap()
                        }
                    });
                    let mut __items: Vec<Value> = Vec::new();
                    if let Some(__o) = __v.as_object() {
                        __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
                    } else if let Some(__a) = __v.as_array() {
                        __items = __a.clone();
                    } else if let Some(__s) = __v.as_str() {
                        __items = __s
                            .chars()
                            .map(|__c| Value::String(__c.to_string()))
                            .collect();
                    }
                    __items.into_iter()
                }
                .collect::<Vec<_>>()),
            )
            .unwrap(),
        );
        __this.error = Some(error);
        __this.calls = Vec::<serde_json::Value>::new();
        __this.gate = None;
        __this.gate_used = true;
        __this.gate_ops = serde_json::to_value(&(())).unwrap();
        __this.gate_started = Some(serde_json::to_value(&(threading.Event())).unwrap());
        __this
    }
    pub fn block_next(&mut self, op: String) {
        self.gate = Some(serde_json::to_value(&(threading.Event())).unwrap());
        self.gate_used = false;
        self.gate_ops = if op.as_str() == "write" {
            serde_json::to_value(&(("upsert".to_string(), "delete".to_string()))).unwrap()
        } else {
            serde_json::to_value(&((op,))).unwrap()
        };
        self.gate_started = Some(serde_json::to_value(&(threading.Event())).unwrap());
    }
    pub fn block_next_write(&mut self) {
        self.block_next("write".to_string());
    }
    pub fn release(&mut self) {
        if self.gate.is_some() {
            self.gate.set();
        }
    }
    pub fn table<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `table` has unannotated parameter `name`")
    }
    // UNIMPLEMENTED: return type of `value` cannot be determined uniquely from its return statements (tests/fake_kv_supabase.py:113:4)
}

pub fn missing_table_error() -> APIError {
    APIError::new(
        "Could not find the table 'public.bot_kv' in the schema cache",
        "PGRST205",
    )
}

fn main() {}
