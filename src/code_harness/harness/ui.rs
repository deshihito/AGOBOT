//! Configuration Web UI for AGO CODE HARNESS.
//!
//! Local-only (127.0.0.1) stdlib HTTP server. Edits the same JSON config the
//! CLI uses, lists free models and sessions, and can start runs in the
//! background with a live log.

use std::collections::HashMap;

use std::path::PathBuf;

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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import threading (mapped)

// UNIMPLEMENTED: import `uuid` has no Rust mapping (code-harness/harness/ui.py:11:0)

// UNIMPLEMENTED: import `http.server` has no Rust mapping (code-harness/harness/ui.py:12:0)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `agent` has unresolved symbol(s): AgentRunner (code-harness/harness/ui.py:15:0)

pub use crate::code_harness::harness::config::save_config;
pub use crate::code_harness::harness::config::HarnessConfig;

// UNIMPLEMENTED: project import `deepai` has unresolved symbol(s): DeepAIClient, DeepAIError (code-harness/harness/ui.py:17:0)

pub fn _start_run(
    cfg: HarnessConfig,
    project: &PathBuf,
    task: String,
    profile_name: String,
    mode: String,
) -> String {
    let mut run_id = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
    let mut state =
        serde_json::json!({ "id": run_id, "status": "running", "log": vec![], "result": () });
    // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/ui.py:27:4)
    fn _log(line: String) {
        state
            .get("log")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log")))
            .clone()
            .push(format!("{}", line));
    }
    fn _work() {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut profile = cfg.profile(profile_name) || cfg.main;
                    let mut runner = AgentRunner(cfg, project);
                    let mut result = runner.run(task, profile);
                    state["result"] = serde_json::json!(result
                        .items()
                        .into_iter()
                        .filter_map(|__comp_item| {
                            let (k, v) = __comp_item.clone();
                            Some((k, v))
                        })
                        .collect::<std::collections::HashMap<_, _>>());
                    state["status"] = serde_json::json!("done");
                    None
                }));
            match __try_res_0 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_1 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    let exc: String = __exc.msg.clone();
                                    state["status"] = serde_json::json!("failed");
                                    state["result"] = serde_json::json!(HashMap::from([(
                                        "error".to_string(),
                                        format!("{}: {}", r#type(exc).__name__, exc)
                                    )]));
                                    None
                                },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_2 = Some(__payload);
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return;
            }
        }
    }
    threading.Thread().start();
    run_id
}

pub fn serve(cfg: HarnessConfig, cfg_path: &PathBuf, project: &PathBuf, port: i64) {
    let mut state = serde_json::json!({ "cfg": cfg, "models_cache": () });
    // UNIMPLEMENTED: class Handler: inheritance from BaseHTTPRequestHandler is not supported in v1 (code-harness/harness/ui.py:51:4)
    let mut server = ThreadingHTTPServer(("127.0.0.1", port), Handler);
    println!(
        "AGO CODE HARNESS UI: http://127.0.0.1:{}/  (project: {}, config: {})",
        port,
        project.display(),
        cfg_path.display()
    );
    println!("{}", "Ctrl+C to stop.");
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<()> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                server.serve_forever();
                None
            }));
        match __try_res_4 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_5 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "KeyboardInterrupt") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> { None },
                        ));
                        match __h_res_7 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_6 = Some(__payload);
                    }
                } else {
                    __try_pend_6 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_6 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_5 {
            return;
        }
    }
}

pub const HTML: &str = "<!DOCTYPE html>\n<html lang=\"ja\"><head><meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>AGO CODE HARNESS — 設定</title>\n<style>\n:root{--bg:#0f1115;--card:#171a21;--line:#2a2f3a;--tx:#e8eaf0;--mut:#9aa3b2;--acc:#5ea8ff}\n*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--tx);\nfont-family:system-ui,-apple-system,\"Hiragino Sans\",sans-serif}\nheader{padding:16px 20px;border-bottom:1px solid var(--line);display:flex;gap:12px;align-items:baseline}\nheader h1{font-size:18px;margin:0}header span{color:var(--mut);font-size:12px}\nmain{max-width:980px;margin:0 auto;padding:16px;display:grid;gap:16px}\n.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:16px}\n.card h2{margin:0 0 12px;font-size:15px}\n.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:10px}\nlabel{display:block;font-size:12px;color:var(--mut);margin-bottom:4px}\ninput,select,textarea{width:100%;background:#0c0e12;color:var(--tx);border:1px solid var(--line);\nborder-radius:6px;padding:8px;font-size:13px}\ntextarea{min-height:64px;resize:vertical}\n.tools{display:flex;flex-wrap:wrap;gap:6px 12px;font-size:12px;color:var(--tx)}\n.tools label{display:flex;gap:4px;align-items:center;color:var(--tx);margin:0}\n.tools input{width:auto}\nbutton{background:var(--acc);color:#06121f;border:0;border-radius:6px;padding:9px 16px;\nfont-weight:600;cursor:pointer;font-size:13px}\nbutton.sub{background:#242a36;color:var(--tx)}\nbutton.danger{background:#3a2430;color:#ff9db0}\n.row{display:flex;gap:8px;align-items:center;flex-wrap:wrap}\n.mut{color:var(--mut);font-size:12px}\npre{background:#0c0e12;border:1px solid var(--line);border-radius:6px;padding:10px;\nmax-height:300px;overflow:auto;font-size:12px;white-space:pre-wrap}\n.subhead{display:flex;justify-content:space-between;align-items:center}\n.chk{display:flex;gap:6px;align-items:center;font-size:13px;color:var(--tx)}\n.chk input{width:auto}\n</style></head><body>\n<header><h1>AGO CODE HARNESS</h1><span id=\"cfgpath\"></span><span>free モデルのみ</span></header>\n<main>\n<section class=\"card\"><h2>タスク実行</h2>\n<div class=\"grid\">\n<div style=\"grid-column:1/-1\"><label>タスク</label><textarea id=\"run-task\" placeholder=\"例: utils.py の add 関数のバグを直してテストを通して\"></textarea></div>\n<div><label>プロファイル</label><select id=\"run-profile\"></select></div>\n<div><label>モード</label><select id=\"run-mode\">\n<option value=\"plan\">plan（計画のみ）</option>\n<option value=\"accept-edits\" selected>accept-edits</option>\n<option value=\"auto\">auto</option></select></div>\n</div>\n<div class=\"row\" style=\"margin-top:10px\"><button id=\"run-btn\">実行する</button>\n<span class=\"mut\" id=\"run-status\"></span></div>\n<pre id=\"run-log\" style=\"display:none\"></pre>\n</section>\n\n<section class=\"card\"><h2>メインエージェント</h2><div id=\"main-form\"></div></section>\n\n<section class=\"card\"><div class=\"subhead\"><h2>サブエージェント</h2>\n<button class=\"sub\" id=\"add-sub\">＋ 追加</button></div><div id=\"subs\"></div></section>\n\n<section class=\"card\"><h2>全体設定</h2><div class=\"grid\">\n<div><label>サブエージェント並行数</label><input type=\"number\" id=\"set-parallelism\" min=\"1\" max=\"8\"></div>\n<div><label>同一エラー打ち切り回数</label><input type=\"number\" id=\"set-sameerr\" min=\"1\" max=\"10\"></div>\n<div><label>コマンドタイムアウト（秒）</label><input type=\"number\" id=\"set-timeout\" min=\"10\" max=\"600\"></div>\n<div><label class=\"chk\"><input type=\"checkbox\" id=\"set-web\"> Web検索を有効にする</label></div>\n</div></section>\n\n<div class=\"row\"><button id=\"save\">設定を保存</button><span class=\"mut\" id=\"save-msg\"></span></div>\n\n<section class=\"card\"><h2>最近のセッション</h2><div id=\"sessions\" class=\"mut\">読み込み中…</div></section>\n</main>\n<datalist id=\"models\"></datalist>\n<script>\nconst ALL_TOOLS=[\"list_files\",\"read_file\",\"write_file\",\"edit_file\",\"search_code\",\"run_command\",\"web_search\",\"web_fetch\"];\nlet CFG=null, MODELS=[];\nconst $=id=>document.getElementById(id);\nfunction modelOptions(cur){\n  const ids=[...MODELS]; if(cur&&!ids.includes(cur)) ids.unshift(cur);\n  return ids.map(id=>`<option value=\"${id}\" ${id===cur?\"selected\":\"\"}>${id}</option>`).join(\"\");\n}\nfunction fillModelSelects(){\n  document.querySelectorAll('select[data-k=\"model\"]').forEach(sel=>{sel.innerHTML=modelOptions(sel.value)});\n}\nfunction profileForm(p, prefix){\n  const tools=ALL_TOOLS.map(t=>`<label><input type=\"checkbox\" data-p=\"${prefix}\" data-k=\"tool:${t}\" ${p.tools.includes(t)?\"checked\":\"\"}>${t}</label>`).join(\"\");\n  return `<div class=\"grid\">\n  <div><label>名前</label><input data-p=\"${prefix}\" data-k=\"name\" value=\"${p.name||\"\"}\"></div>\n  <div><label>役割</label><input data-p=\"${prefix}\" data-k=\"role\" value=\"${p.role||\"\"}\"></div>\n  <div><label>モデル（free から自動取得）</label><select data-p=\"${prefix}\" data-k=\"model\">${modelOptions(p.model||\"\")}</select></div>\n  <div><label>最大ステップ</label><input type=\"number\" data-p=\"${prefix}\" data-k=\"max_steps\" value=\"${p.max_steps||40}\"></div>\n  <div><label class=\"chk\"><input type=\"checkbox\" data-p=\"${prefix}\" data-k=\"enabled\" ${p.enabled?\"checked\":\"\"}> 有効</label></div>\n  <div style=\"grid-column:1/-1\"><label>使用ツール</label><div class=\"tools\">${tools}</div></div>\n  <div style=\"grid-column:1/-1\"><label>追加 system prompt</label><textarea data-p=\"${prefix}\" data-k=\"system_prompt_extra\">${p.system_prompt_extra||\"\"}</textarea></div>\n  </div>`;\n}\nfunction readProfile(prefix, base){\n  const q=s=>document.querySelector(`[data-p=\"${prefix}\"]${s}`);\n  const get=k=>document.querySelector(`[data-p=\"${prefix}\"][data-k=\"${k}\"]`);\n  const tools=ALL_TOOLS.filter(t=>{const el=document.querySelector(`[data-p=\"${prefix}\"][data-k=\"tool:${t}\"]`);return el&&el.checked});\n  return {name:get(\"name\").value, role:get(\"role\").value, model:get(\"model\").value,\n    enabled:get(\"enabled\").checked, max_steps:+get(\"max_steps\").value||40,\n    tools,\n    system_prompt_extra:get(\"system_prompt_extra\").value};\n}\nfunction render(){\n  $(\"main-form\").innerHTML=profileForm(CFG.main,\"main\");\n  $(\"subs\").innerHTML=CFG.subagents.map((s,i)=>`<div class=\"card\" style=\"margin-bottom:10px\">\n    <div class=\"subhead\"><strong>${s.name||(\"sub\"+i)}</strong>\n    <button class=\"danger\" onclick=\"delSub(${i})\">削除</button></div>${profileForm(s,\"sub\"+i)}</div>`).join(\"\");\n  $(\"set-parallelism\").value=CFG.settings.parallelism;\n  $(\"set-sameerr\").value=CFG.settings.same_error_limit;\n  $(\"set-timeout\").value=CFG.settings.command_timeout;\n  $(\"set-web\").checked=CFG.settings.web_search_enabled;\n  const names=[\"main\",...CFG.subagents.map(s=>s.name)];\n  $(\"run-profile\").innerHTML=names.map(n=>`<option>${n}</option>`).join(\"\");\n}\nfunction delSub(i){collect();CFG.subagents.splice(i,1);render()}\nfunction collect(){\n  CFG.main=readProfile(\"main\",CFG.main);\n  CFG.subagents=CFG.subagents.map((s,i)=>readProfile(\"sub\"+i,s));\n  CFG.settings.parallelism=+$(\"set-parallelism\").value||3;\n  CFG.settings.same_error_limit=+$(\"set-sameerr\").value||3;\n  CFG.settings.command_timeout=+$(\"set-timeout\").value||120;\n  CFG.settings.web_search_enabled=$(\"set-web\").checked;\n}\n$(\"add-sub\").onclick=()=>{collect();CFG.subagents.push({name:\"sub\"+(CFG.subagents.length+1),role:\"\",model:MODELS[0]||\"glm-5.3-flash\",enabled:true,max_steps:20,tools:[...ALL_TOOLS],system_prompt_extra:\"\"});render()};\n$(\"save\").onclick=async()=>{collect();\n  const r=await fetch(\"/api/config\",{method:\"POST\",headers:{\"Content-Type\":\"application/json\"},body:JSON.stringify({config:CFG})});\n  const j=await r.json();$(\"save-msg\").textContent=r.ok?(\"保存しました: \"+j.path):(\"エラー: \"+j.error)};\nlet pollTimer=null;\n$(\"run-btn\").onclick=async()=>{\n  const task=$(\"run-task\").value.trim();if(!task)return;\n  const r=await fetch(\"/api/run\",{method:\"POST\",headers:{\"Content-Type\":\"application/json\"},\n    body:JSON.stringify({task,profile:$(\"run-profile\").value,mode:$(\"run-mode\").value})});\n  const j=await r.json();if(!r.ok){$(\"run-status\").textContent=\"エラー: \"+j.error;return}\n  $(\"run-log\").style.display=\"block\";$(\"run-status\").textContent=\"実行中…\";\n  clearInterval(pollTimer);\n  pollTimer=setInterval(async()=>{\n    const rr=await fetch(\"/api/run/\"+j.run_id);const s=await rr.json();\n    $(\"run-log\").textContent=(s.log||[]).join(\"\\n\")+(s.result?(\"\\n\\n\"+JSON.stringify(s.result,null,1)):\"\");\n    if(s.status!==\"running\"){$(\"run-status\").textContent=\"状態: \"+s.status;clearInterval(pollTimer);loadSessions()}\n  },1500);\n};\nasync function loadSessions(){\n  const r=await fetch(\"/api/sessions\");const j=await r.json();\n  $(\"sessions\").innerHTML=j.sessions.length?j.sessions.map(s=>\n    `<div>${s.updated||\"\"} [${s.status||\"\"}] ${s.profile||\"\"}/${s.model||\"\"} — ${String(s.task||\"\").slice(0,80)}</div>`).join(\"\"):\"まだありません\";\n}\n(async()=>{\n  const r=await fetch(\"/api/config\");const j=await r.json();\n  CFG=j.config;$(\"cfgpath\").textContent=j.path;render();loadSessions();\n  try{const mr=await fetch(\"/api/models\");const mj=await mr.json();\n    MODELS=(mj.models||[]).map(m=>m.id);\n    fillModelSelects();\n  }catch(e){}\n})();\n</script></body></html>\n";

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // UNIMPLEMENTED: annotated assignment `_RUNS` has an unsupported type annotation (code-harness/harness/ui.py:19:0)
        let mut _RUNS_LOCK = __XlateLock::new();
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
