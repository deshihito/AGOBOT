//! アクションレジストリ: AGO BOT の全機能（アクション）定義の単一の真実。
//!
//! コマンド一本化（/general /vc /game /support /help のパネル方式）では、機能の
//! 定義が入口ごとに二重管理されていた（パネル用リスト、SHORTCUT_ROOTS、
//! AI tools の BLOCKED_ACTIONS など）。そのため「機能を足してもショートカットや
//! AI tools の候補に自動で増えない」というズレが起きていた。
//!
//! このモジュールがアクション定義の唯一の置き場所になる:
//!
//! - 各ルートの登録は、既存の正リスト（GENERAL_ACTIONS / SUPPORT_ACTIONS /
//!   GAME_ORDER など）から導出するビルダ関数で行う。手書きの複写は増やさない。
//! - ``build_shortcut_roots()`` が SHORTCUT_ROOTS と同形状の辞書を生成する。
//! - AI 代理実行の候補は ``surfaces`` に "aitools" を含み ``risk != "blocked"``
//!   なアクションだけにする（候補の定義はこのモジュールの surfaces / risk が正）。
//!
//! risk の意味（このモジュールでの定義）:
//! - "safe": AI tools の代理実行可
//! - "confirm": AI tools の候補に入るが、実行前に確認ビューを挟む（AI_CONFIRM_IDS が対象）
//! - "blocked": AI tools の代理実行対象外。パネル／ショートカットは surfaces で決まる
//!
//! surfaces は入口ごとの可否（"panel" / "shortcut" / "aitools" / "palette"）が正。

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

// from __future__ import annotations (compile-time only)

// import dataclasses (mapped)

// typing import (Any, Iterable) (erased)

pub const ROOT_ORDER: (&str, &str, &str, &str, &str) = ("general", "vc", "game", "support", "help");

pub const ROOT_LABELS: &[(&str, &str)] = &[
    ("general", "/general"),
    ("vc", "/vc"),
    ("game", "/game"),
    ("support", "/support"),
    ("help", "/help"),
];

pub struct ParamSpec {}
impl ParamSpec {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:179:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:180:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:181:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:182:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:183:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:184:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:185:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:186:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:187:4)
    pub fn __post_init__(&self) {
        if !PARAM_TYPES.contains(&self.r#type) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("ParamSpec {}: 未知の型 {}", self.name, self.r#type)
                ),
            );
        }
        let mut values = if self.choices {
            self.choices
                .into_iter()
                .map(|_label, value| value)
                .collect()
        } else {
            vec![]
        };
        if (values.len() as i64) != (set(values).len() as i64) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("ParamSpec {}: choices の値が重複しています", self.name)
                ),
            );
        }
        if self.r#type == "choice" && !(self.choices) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("ParamSpec {}: choice 型には choices が必要です", self.name)
                ),
            );
        }
        if self.choices && self.r#type != "choice" {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ParamSpec {}: choices は choice 型でのみ使えます",
                        self.name
                    )
                ),
            );
        }
        if self.min_value.is_some() && self.max_value.is_some() && self.min_value > self.max_value {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ParamSpec {}: min_value が max_value を上回っています",
                        self.name
                    )
                ),
            );
        }
        if self.default.is_some() {
            if self.r#type == "choice" && !values.contains(&self.default) {
                __xlate_raise(
                    "ValueError",
                    format!(
                        "{}",
                        format!(
                            "ParamSpec {}: 既定値が choices に含まれていません",
                            self.name
                        )
                    ),
                );
            }
            if todo!("UNIMPLEMENTED: expression Set is not supported in v1").contains(&self.r#type)
            {
                if self.min_value.is_some() && self.default < self.min_value {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "{}",
                            format!("ParamSpec {}: 既定値が min_value 未満です", self.name)
                        ),
                    );
                }
                if self.max_value.is_some() && self.default > self.max_value {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "{}",
                            format!("ParamSpec {}: 既定値が max_value を超えています", self.name)
                        ),
                    );
                }
            }
        }
    }
}

pub struct ActionSpec {}
impl ActionSpec {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:215:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:216:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:217:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:218:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:219:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:220:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:221:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:222:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:223:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:224:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:225:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:226:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/action_registry.py:227:4)
    pub fn __post_init__(&self) {
        if self.id != format!("{}:{}", self.root, self.value) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("ActionSpec: id {} が root:value と一致しません", self.id)
                ),
            );
        }
        if !RISK_LEVELS.contains(&self.risk) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("ActionSpec {}: 未知の risk {}", self.id, self.risk)
                ),
            );
        }
        let mut unknown = set(self.surfaces) - SURFACE_NAMES;
        if unknown {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("ActionSpec {}: 未知の surfaces {}", self.id, {
                        let mut __v = unknown.clone();
                        __v.sort();
                        __v
                    })
                ),
            );
        }
        if !(self.surfaces) {
            __xlate_raise(
                "ValueError",
                format!("{}", format!("ActionSpec {}: surfaces が空です", self.id)),
            );
        }
        let mut names = self.params.into_iter().map(|param| param.name).collect();
        if (names.len() as i64) != (set(names).len() as i64) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("ActionSpec {}: params の名前が重複しています", self.id)
                ),
            );
        }
    }
}

// UNIMPLEMENTED: function `convert_param_input` has unannotated parameter(s): param (core/general/action_registry.py:244:0)

// UNIMPLEMENTED: function `validate_params` has unannotated parameter(s): params (core/general/action_registry.py:297:0)

// UNIMPLEMENTED: function `_validate_param_value` has unannotated parameter(s): param, value (core/general/action_registry.py:318:0)

// UNIMPLEMENTED: function `_check_param_range` has unannotated parameter(s): param (core/general/action_registry.py:349:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/action_registry.py:357:0)

pub struct ActionRegistry {}
impl ActionRegistry {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): specs (core/general/action_registry.py:380:4)
    pub fn register(&self, spec: ActionSpec) -> ActionSpec {
        if self._by_id.contains(&spec.id) {
            __xlate_raise(
                "ValueError",
                format!("{}", format!("アクション id が重複しています: {}", spec.id)),
            );
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/general/action_registry.py:387:8)
        spec
    }
    // UNIMPLEMENTED: function `register_many` has unannotated parameter(s): specs (core/general/action_registry.py:390:4)
    // UNIMPLEMENTED: function all: return type annotation has no Rust equivalent in v1 (core/general/action_registry.py:394:4)
    pub fn __len__(&self) -> i64 {
        (self._by_id.len() as i64)
    }
    pub fn __contains__(&self, action_id: String) -> bool {
        self._by_id.contains(&action_id)
    }
    pub fn by_id(&self, action_id: String) -> ActionSpec {
        self._by_id[action_id]
    }
    pub fn get(&self, action_id: String, default: Option<ActionSpec>) -> Option<ActionSpec> {
        Some(self._by_id.get(action_id, default))
    }
    // UNIMPLEMENTED: function by_root: return type annotation has no Rust equivalent in v1 (core/general/action_registry.py:409:4)
    // UNIMPLEMENTED: function for_surface: return type annotation has no Rust equivalent in v1 (core/general/action_registry.py:412:4)
}

// UNIMPLEMENTED: function `build_general_actions` has unannotated parameter(s): general_actions, general_genres (core/general/action_registry.py:420:0)

pub fn build_vc_actions() -> Vec<ActionSpec> {
    let mut specs: Vec<ActionSpec> = vec![];
    for (label, value) in VC_SHORTCUT_ACTIONS {
        // UNIMPLEMENTED: annotated assignment `kwargs` has an unsupported type annotation (core/general/action_registry.py:574:8)
        if VC_FORM_ACTION_VALUES.contains(&value) {
            // UNIMPLEMENTED: assignment target is unsupported (core/general/action_registry.py:576:12)
        }
        specs.push(make_action(
            "vc".to_string(),
            value,
            label,
            "vc".to_string(),
            ROOT_LABELS
                .iter()
                .find(|(__k, _)| *__k == "vc")
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "vc")))
                .to_string(),
        ));
    }
    specs
}

// UNIMPLEMENTED: function `build_game_actions` has unannotated parameter(s): game_order, game_guides (core/general/action_registry.py:581:0)

// UNIMPLEMENTED: function `build_support_actions` has unannotated parameter(s): support_actions, actions_by_genre, support_genres (core/general/action_registry.py:600:0)

pub fn build_help_actions() -> Vec<ActionSpec> {
    vec![make_action(
        "help".to_string(),
        "overview".to_string(),
        "ヘルプを表示".to_string(),
        "help".to_string(),
        ROOT_LABELS
            .iter()
            .find(|(__k, _)| *__k == "help")
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "help")))
            .to_string(),
    )]
}

pub fn default_action_specs() -> Vec<ActionSpec> {
    // UNIMPLEMENTED: project import `core.general.entry` has unresolved symbol(s): GENERAL_ACTIONS, GENERAL_GENRES (core/general/action_registry.py:652:4)
    // UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES (core/general/action_registry.py:653:4)
    use crate::core::game::hub::game_guides::GAME_ORDER;
    // UNIMPLEMENTED: project import `core.game.hub.game_guides` has unresolved symbol(s): GAME_GUIDES (core/general/action_registry.py:654:4)
    let mut specs: Vec<ActionSpec> = vec![];
    specs += build_general_actions(GENERAL_ACTIONS, GENERAL_GENRES);
    specs += build_vc_actions();
    specs += build_game_actions(GAME_ORDER, GAME_GUIDES);
    specs += build_support_actions(SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES);
    specs += build_help_actions();
    specs
}

pub fn default_registry() -> ActionRegistry {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/general/action_registry.py:670:4)
    if _default_registry.is_none() {
        let mut _default_registry = ActionRegistry::new(default_action_specs());
    }
    _default_registry
}

// UNIMPLEMENTED: function `build_shortcut_roots` has unannotated parameter(s): specs (core/general/action_registry.py:676:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut PARAM_TYPES = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        let mut SURFACE_NAMES = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        let mut RISK_LEVELS = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        let mut ALL_SURFACES = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        let mut AI_BLOCKED_IDS = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        let mut MESSAGE_SHORTCUT_BLOCKED_IDS = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        let mut AI_CONFIRM_IDS = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        let mut SUPPORT_AI_EXCLUDED_VALUES = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        // UNIMPLEMENTED: annotated assignment `VC_SHORTCUT_ACTIONS` has an unsupported type annotation (core/general/action_registry.py:442:0)
        let mut VC_FORM_ACTION_VALUES = frozenset(todo!(
            "UNIMPLEMENTED: expression Set is not supported in v1"
        ));
        // UNIMPLEMENTED: annotated assignment `_CHANGER_PARAMS` has an unsupported type annotation (core/general/action_registry.py:495:0)
        // UNIMPLEMENTED: annotated assignment `VC_ACTION_PARAMS` has an unsupported type annotation (core/general/action_registry.py:504:0)
        let mut _default_registry: Option<ActionRegistry> = ();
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
