//! Safely reconcile a local bot_kv.json snapshot with the local botdb.
//!
//! Default mode is read-only. Normal JSON entries are inserted only when their
//! (namespace, key) is absent in PostgreSQL. The durable __pending__ journal is
//! then applied last: pending values overwrite their key and pending deletes remove
//! it, matching KVStore's latest intended local state. Values are never printed.

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:9:0)

// UNIMPLEMENTED: import argparse (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:11:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:15:0)

// UNIMPLEMENTED: import psycopg (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:17:0)

// UNIMPLEMENTED: import psycopg.conninfo (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:18:0)

// UNIMPLEMENTED: import psycopg.types.json (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:19:0)

const INSERT_MISSING: &str = "INSERT INTO public.bot_kv (namespace, key, value, updated_at) VALUES (%s, %s, %s, now()) ON CONFLICT (namespace, key) DO NOTHING";

const UPSERT_PENDING: &str = "INSERT INTO public.bot_kv (namespace, key, value, updated_at) VALUES (%s, %s, %s, now()) ON CONFLICT (namespace, key) DO UPDATE SET value = EXCLUDED.value, updated_at = EXCLUDED.updated_at";

fn read_snapshot(path: Path) -> (Vec<(String, String, Any)>, Vec<(String, String, bool, Any)>) {
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:36:4)
    let mut document = serde_json::from_str::<serde_json::Value>(&path.read_text()).unwrap();
    if !document.is_object() {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:41:8)
        panic!("raise");
    }
    let mut normal: Vec<(String, String, Any)> = vec![];
    for (namespace, records) in document.as_object().unwrap().iter() {
        if namespace == "__pending__" {
            continue;
        }
        if !records.is_object() {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:48:12)
            panic!("raise");
        }
        normal.extend(
            records
                .as_object()
                .unwrap()
                .iter()
                .map(|(key, value)| ((namespace.to_string()), (key.to_string()), value))
                .collect()
                .iter()
                .cloned(),
        );
    }
    let mut pending_ops: Vec<(String, String, bool, Any)> = vec![];
    let mut pending_root = __get_or(&document, "__pending__", serde_json::json!({}));
    if !pending_root.is_object() {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:54:8)
        panic!("raise");
    }
    for (namespace, records) in pending_root.as_object().unwrap().iter() {
        if !records.is_object() {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:57:12)
            panic!("raise");
        }
        for (key, item) in records.as_object().unwrap().iter() {
            if !item.is_object() {
                // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:60:16)
                panic!("raise");
            }
            if __get(&item, "deleted").as_bool() == Some(true) {
                pending_ops.push(((namespace.to_string()), (key.to_string()), true, ()));
            } else if __truthy(&item["value"]) {
                pending_ops.push((
                    (namespace.to_string()),
                    (key.to_string()),
                    false,
                    item["value"],
                ));
            } else {
                // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:66:16)
                panic!("raise");
            }
        }
    }
    (normal, pending_ops)
}

fn local_dsn() -> String {
    let mut dsn = os.environ.get("DATABASE_URL", "").strip();
    if !dsn {
        // UNIMPLEMENTED: import dotenv (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:73:8)
        let mut env_file = std::path::PathBuf::from(
            os.environ
                .get("BOT_API_ENV_FILE", "/etc/bot-postgres-api.env"),
        );
        dsn = (dotenv_values(env_file).get("DATABASE_URL") || "".to_string())
            .trim()
            .to_string();
    }
    if dsn.is_empty() {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:77:8)
        panic!("raise");
    }
    let mut info = conninfo_to_dict(dsn);
    let mut database = info.get("dbname") || info.get("database");
    let mut host = info.get("host", "");
    if database != "botdb" || !unimplemented!().contains(&host) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:82:8)
        panic!("raise");
    }
    dsn
}

// UNIMPLEMENTED: function reconcile: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tools/import_bot_kv_json.py:86:0)

fn main() {
    let mut parser = argparse::ArgumentParser();
    parser.add_argument("--file");
    parser.add_argument("--apply");
    let mut args = parser.parse_args();
    reconcile(args.file);
}
