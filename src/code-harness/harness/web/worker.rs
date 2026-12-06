//! Worker entry point: runs one job in a separate process.
//!
//! The worker's environment contains no DeepAI key, no GitHub token and no
//! Discord secret. Model calls go through the gateway (per-run token);
//! all file/command tools run inside the job workspace under the harness
//! guard.
//!
//! Usage: python -m harness.web.worker <spec.json>
//! Spec: {task, profile_name, mode, workspace, config, gateway_url,
//!        gateway_token, log_path, result_path}

use std::collections::HashMap;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/worker.py:12:0)

// UNIMPLEMENTED: import harness.agent (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/worker.py:20:0)

// UNIMPLEMENTED: import harness.config (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/worker.py:21:0)

// UNIMPLEMENTED: import harness.deepai (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/worker.py:22:0)

fn main() {
    sys.path
        .insert(0, (std::env::current_exe().unwrap().parents[2].to_string()));
    let mut spec = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(&std::path::PathBuf::from(spec_path)).unwrap(),
    )
    .unwrap();
    let mut log_path = std::path::PathBuf::from(spec["log_path"]);
    let mut result_path = std::path::PathBuf::from(spec["result_path"]);
    log_path.parent().unwrap().to_path_buf().mkdir();
    fn _log(line: String) {
        let mut fh = log_path.open("a");
        fh.write((line.to_string()) + "\n");
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/worker.py:35:4)
    let mut cfg = HarnessConfig.from_dict(__truthy(__get(&spec, "config")) || HashMap::new());
    let mut profile = cfg.profile(__truthy(__get(&spec, "profile_name")) || "main") || cfg.main;
    let mut client = GatewayClient(spec["gateway_url"], spec["gateway_token"]);
    let mut factory = || GatewayClient(spec["gateway_url"], spec["gateway_token"]);
    let mut runner = AgentRunner(cfg, spec["workspace"]);
    let mut result = runner.run(spec["task"], profile);
    std::fs::write(&result_path, serde_json::to_string(&result).unwrap()).unwrap();
    return if result.get("status") == "completed" {
        0
    } else {
        3
    };
    // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/code-harness/harness/web/worker.py:57:4)
    panic!("raise");
}
