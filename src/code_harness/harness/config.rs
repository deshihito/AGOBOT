//! Configuration for AGO CODE HARNESS.
//!
//! One JSON file (default: ./ago-harness.config.json, overridable with
//! AGO_HARNESS_CONFIG or --config) shared by the CLI and the Web UI.
//! Agents and subagents are configured as profiles: model, limits, allowed
//! tools and an extra system prompt.

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import dataclasses (mapped)

// import pathlib (mapped)

pub const ALL_TOOLS: &[&str] = &[
    "list_files",
    "read_file",
    "write_file",
    "edit_file",
    "search_code",
    "run_command",
    "web_search",
    "web_fetch",
    "push_changes",
    "create_pull_request",
];

pub const READONLY_TOOLS: &[&str] = &[
    "list_files",
    "read_file",
    "search_code",
    "web_search",
    "web_fetch",
];

pub const REVIEW_PROTOCOL: &str = "Structured review protocol:\n- The harness already measured the project map (file tree, sizes, entry points, test commands) — it is in the system prompt. Trust it. Do NOT spend steps re-listing the project; orientation is at most 1/3 of your step budget.\n- Then pick the highest-risk code — entry points, the largest files, state and data handling, anything touching money, auth or external input — and READ it properly, in ranges. Skimming everything shallowly is a failed review.\n- Your final message is findings only, in this shape:\n  1. Findings, most severe first. Each one: [critical|major|minor] path:line — what is wrong, the evidence you actually read, and the impact.\n  2. \"Checked, no issues found\": the areas you genuinely read and cleared.\n  3. \"Not checked\": everything you did not reach. Say so plainly.\n- Never narrate process (\"I looked at X\") without a finding attached. Never report step counts or your own tool usage. Never state facts about a file you did not actually read.\n- If you run out of steps, the same format applies to what you have: partial findings beat a tour of the project.";

pub const _OLD_REVIEWER_EXTRA: &str =
    "Review only. Do not edit files. Point out defects with file and line references.";

pub fn __data_REVIEWER_EXTRA() -> &'static String {
    static DATA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DATA.get_or_init(|| format!("{}{}", "Review only. Do not edit files.\n", REVIEW_PROTOCOL))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct AgentProfile {
    pub name: String,
    pub role: String,
    pub model: String,
    pub enabled: bool,
    pub max_steps: i64,
    pub tools: Vec<String>,
    pub system_prompt_extra: String,
}
impl std::fmt::Display for AgentProfile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "AgentProfile(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "role='{}'",
            self.role.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "model='{}'",
            self.model.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "enabled={}",
            if self.enabled { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "max_steps={}", self.max_steps)?;
        write!(__f, ", ")?;
        write!(__f, "tools={:?}", self.tools)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "system_prompt_extra='{}'",
            self.system_prompt_extra
                .replace('\\', "\\\\")
                .replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl AgentProfile {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            role: String::new(),
            model: String::new(),
            enabled: false,
            max_steps: 0i64,
            tools: Vec::new(),
            system_prompt_extra: String::new(),
        }
    }
    pub fn new(
        name: String,
        role: String,
        model: String,
        enabled: bool,
        max_steps: i64,
        tools: Vec<String>,
        system_prompt_extra: String,
    ) -> Self {
        Self {
            name,
            role,
            model,
            enabled,
            max_steps,
            tools,
            system_prompt_extra,
        }
    }
    pub fn from_dict(d: &Value) -> AgentProfile {
        let mut known = AgentProfile
            .__dataclass_fields__
            .into_iter()
            .map(|f| f)
            .collect::<std::collections::HashSet<_>>();
        todo!("UNIMPLEMENTED: keyword arguments are not supported")
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct GlobalSettings {
    pub parallelism: i64,
    pub web_search_enabled: bool,
    pub same_error_limit: i64,
    pub bad_tool_call_limit: i64,
    pub command_timeout: i64,
}
impl std::fmt::Display for GlobalSettings {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "GlobalSettings(")?;
        write!(__f, "parallelism={}", self.parallelism)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "web_search_enabled={}",
            if self.web_search_enabled {
                "True"
            } else {
                "False"
            }
        )?;
        write!(__f, ", ")?;
        write!(__f, "same_error_limit={}", self.same_error_limit)?;
        write!(__f, ", ")?;
        write!(__f, "bad_tool_call_limit={}", self.bad_tool_call_limit)?;
        write!(__f, ", ")?;
        write!(__f, "command_timeout={}", self.command_timeout)?;
        write!(__f, ")")
    }
}
impl GlobalSettings {
    pub fn __xlate_placeholder() -> Self {
        Self {
            parallelism: 0i64,
            web_search_enabled: false,
            same_error_limit: 0i64,
            bad_tool_call_limit: 0i64,
            command_timeout: 0i64,
        }
    }
    pub fn new(
        parallelism: i64,
        web_search_enabled: bool,
        same_error_limit: i64,
        bad_tool_call_limit: i64,
        command_timeout: i64,
    ) -> Self {
        Self {
            parallelism,
            web_search_enabled,
            same_error_limit,
            bad_tool_call_limit,
            command_timeout,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct HarnessConfig {
    pub main: AgentProfile,
    pub subagents: Vec<AgentProfile>,
    pub settings: GlobalSettings,
}
impl std::fmt::Display for HarnessConfig {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "HarnessConfig(")?;
        write!(__f, "main={:?}", self.main)?;
        write!(__f, ", ")?;
        write!(__f, "subagents={:?}", self.subagents)?;
        write!(__f, ", ")?;
        write!(__f, "settings={:?}", self.settings)?;
        write!(__f, ")")
    }
}
impl HarnessConfig {
    pub fn __xlate_placeholder() -> Self {
        Self {
            main: AgentProfile::__xlate_placeholder(),
            subagents: Vec::new(),
            settings: GlobalSettings::__xlate_placeholder(),
        }
    }
    pub fn new(main: AgentProfile, subagents: Vec<AgentProfile>, settings: GlobalSettings) -> Self {
        Self {
            main,
            subagents,
            settings,
        }
    }
    pub fn defaults() -> HarnessConfig {
        let mut cfg = cls();
        cfg.subagents = vec![
            AgentProfile::new(
                "researcher".to_string(),
                ("research / investigation").to_string(),
                "mimo-2.6-flash".to_string(),
                true,
                15,
                {
                    let __src: Vec<&str> = ((READONLY_TOOLS).iter().cloned().collect::<Vec<_>>());
                    __src
                        .into_iter()
                        .map(|__x| __x.to_string())
                        .collect::<Vec<String>>()
                },
                ("Investigate only. Do not edit files. Report concrete findings with file paths.")
                    .to_string(),
            ),
            AgentProfile::new(
                "implementer".to_string(),
                "implementation".to_string(),
                "glm-5.3-flash".to_string(),
                true,
                40,
                {
                    let __src: Vec<&str> = ((ALL_TOOLS).iter().cloned().collect::<Vec<_>>());
                    __src
                        .into_iter()
                        .map(|__x| __x.to_string())
                        .collect::<Vec<String>>()
                },
                "".to_string(),
            ),
            AgentProfile::new(
                "reviewer".to_string(),
                ("diff review and test verification").to_string(),
                "qwen-3.8-flash".to_string(),
                true,
                30,
                vec![
                    "list_files".to_string(),
                    "read_file".to_string(),
                    "search_code".to_string(),
                    "run_command".to_string(),
                ],
                __data_REVIEWER_EXTRA(),
            ),
        ];
        cfg
    }
    pub fn from_dict(d: &Value) -> HarnessConfig {
        let mut cfg = {
            let _ = &HarnessConfig;
            HarnessConfig::defaults()
        };
        if d.get("main").is_some() {
            cfg.main = AgentProfile::from_dict(
                &((d)
                    .get("main")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "main")))
                    .clone()),
            );
        }
        if d.get("subagents").is_some() {
            cfg.subagents = {
                let __v = ((d)
                    .get("subagents")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "subagents")))
                    .clone());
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
            .map(|s| AgentProfile::from_dict(&(s)))
            .collect::<Vec<_>>();
        }
        if d.get("settings").is_some() {
            let mut known = todo!("UNIMPLEMENTED: attribute `__dataclass_fields__` of class `GlobalSettings` is not a proven associated item (nested classes are not emitted as Rust types)").into_iter().map(|f| f).collect::<std::collections::HashSet<_>>();
            cfg.settings = todo!("UNIMPLEMENTED: keyword arguments are not supported");
        }
        for prof in {
            let mut __star_0: Vec<AgentProfile> = Vec::new();
            __star_0.push(cfg.main);
            __star_0.extend(cfg.subagents.iter().cloned());
            __star_0
        } {
            if !prof.tools.contains(&("list_files".to_string())) {
                prof.tools = {
                    let mut __star_1: Vec<String> = Vec::new();
                    __star_1.push("list_files".to_string());
                    __star_1.extend(prof.tools.iter().cloned());
                    __star_1
                };
            }
        }
        for prof in cfg.subagents {
            if prof.name.as_str() == "reviewer"
                && prof.system_prompt_extra.as_str() == _OLD_REVIEWER_EXTRA
            {
                prof.system_prompt_extra = __data_REVIEWER_EXTRA().clone();
            }
        }
        cfg
    }
    pub fn to_dict(&self) -> Value {
        serde_json::Value::Object(
            vec![
                (
                    ("main").to_string(),
                    serde_json::to_value(&(asdict(self.main))).unwrap(),
                ),
                (
                    ("subagents").to_string(),
                    serde_json::to_value(
                        &(self
                            .subagents
                            .iter()
                            .map(|s| asdict((*s)))
                            .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("settings").to_string(),
                    serde_json::to_value(&(asdict(self.settings))).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn profile(&self, name: String) -> Option<AgentProfile> {
        if name == self.main.name {
            return Some(self.main);
        }
        for s in self.subagents {
            if s.name == name {
                return Some(s);
            }
        }
        {
            None
        }
    }
}

pub fn config_path(explicit: Option<String>) -> PathBuf {
    if (explicit).as_ref().is_some_and(|__x| !__x.is_empty()) {
        return std::path::PathBuf::from(explicit.clone().unwrap());
    }
    let mut env = std::env::var(&"AGO_HARNESS_CONFIG").ok();
    if (env).as_ref().is_some_and(|__x| !__x.is_empty()) {
        return std::path::PathBuf::from(env.clone().unwrap());
    }
    __truediv((Path.cwd() as f64), ("ago-harness.config.json" as f64))
}

pub fn load_config(explicit: Option<String>) -> (HarnessConfig, PathBuf) {
    let mut path = config_path(explicit);
    if path.exists() {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_3: Option<(HarnessConfig, PathBuf)> = None;
            let mut __try_pend_4: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_2 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<(HarnessConfig, PathBuf)> {
                    return Some((
                        HarnessConfig::from_dict(
                            &(serde_json::from_str::<serde_json::Value>(
                                &std::fs::read_to_string(&path).unwrap(),
                            )
                            .unwrap()),
                        ),
                        path,
                    ));
                    None
                },
            ));
            match __try_res_2 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_3 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "json.JSONDecodeError|TypeError|ValueError")
                        {
                            let __h_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<(HarnessConfig, PathBuf)> { None },
                            ));
                            match __h_res_5 {
                                Ok(__hr) => {
                                    __try_ret_3 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_4 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_4 = Some(__payload);
                        }
                    } else {
                        __try_pend_4 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_4 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_3 {
                return __v;
            }
        }
    }
    (HarnessConfig::defaults(), path)
}

pub fn save_config(cfg: HarnessConfig, explicit: Option<String>) -> PathBuf {
    let mut path = config_path(explicit);
    {
        let __s = &serde_json::to_string(&cfg.to_dict()).unwrap();
        std::fs::write(&path, __s).unwrap();
        __s.chars().count() as i64
    };
    path
}

fn main() {}
