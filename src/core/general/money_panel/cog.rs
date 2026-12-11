//! マネーパネル: マネー系の実行を1つのパネルに集約する統合画面。
//!
//! /general のマネージャンルには個別アクションが20件以上並んでいて、
//! 1操作ごとにパネルを開き直す必要があった。このパネルは /game の画面の
//! ように、上部にその場の判断に必要なステータス（コイン残高・トークン
//! 残高とレート・所持アイテム・加工機・宝くじ・採掘）を集約表示し、
//! カテゴリ切替で各機能をそのまま実行できる入口にする。
//!
//! 実行そのものは各 cog の既存の実行部と dispatch を再利用し、ここでは
//! 二重化しない:
//! - モーダル系・別ビューを開く系は GeneralCog.dispatch_general 経由で
//!   既存アクション（general:token_buy 等）をそのまま呼ぶ
//! - その場で完結する系（採掘・受け取り・宝箱）は各 cog の execute_* を
//!   呼び、結果表示後にパネルを最新ステータスへ更新する
//!
//! パネルは他の経済系パネルと同様、core/support/panel_v2.py の PanelLayoutView
//! で包んでコンポーネントV2表示にする（embed は非同期に集約するため、
//! ビルド結果をキャッシュして embed() から返す）。賭け金エスクロー等の
//! 資産保全は各 cog 側の仕組みに任せるため、
//! パネルが死んでも資産は消えない。入口は新規スラッシュを作らず、
//! /general の action 経由（general:money_panel）だけ。表示は他のマネー系
//! パネルと同じく公開で、操作は interaction_check で本人のみに制限する。
//! パネルを開く自体は読み取り扱いで AI tools の対象外にはしないが、
//! メッセージ経由ショートカットの候補には入れない
//! （core/action_registry の MESSAGE_SHORTCUT_BLOCKED_IDS、items /
//! workshop と同じ扱い）。

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/general/money_panel/cog.py:32:0)

// import io (mapped)

// import logging (mapped)

// import random (mapped)

// import re (mapped)

// import datetime (mapped)

// typing import (Callable) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/money_panel/cog.py:40:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/money_panel/cog.py:41:0)

// project import `config` resolved via crate::

// project import `core.general` resolved via crate::

pub use crate::core::economy_image::PanelHero;
pub use crate::core::economy_image::PanelRow;
// UNIMPLEMENTED: project import `core.economy_image` has unresolved symbol(s): render_panel_png (core/general/money_panel/cog.py:45:0)

// project import `core.general.money_panel` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `core.general.market` resolved via crate::

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): resolve_display_names (core/general/money_panel/cog.py:49:0)

// project import `core.game.hub` resolved via crate::

// project import `core.general.money_panel` resolved via crate::

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes (core/general/money_panel/cog.py:52:0)

pub use crate::core::support::messages::feature_not_loaded;
pub use crate::core::support::messages::ACTION_FAILED_RETRY;
pub use crate::core::support::messages::CLAIM_FAILED_RETRY;
pub use crate::core::support::messages::ITEMS_NOT_LOADED;
pub use crate::core::support::messages::WORKSHOP_NOT_LOADED;

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/general/money_panel/cog.py:54:0)

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2, edit_panel_v2, wrap_panel_view (core/general/money_panel/cog.py:55:0)

// project import `cogs` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.money_panel.cog"))
}

pub const MONEY_PANEL_COLOR: i64 = 15965202;

pub const STATUS_FILENAME: &str = "money_status.png";

pub const MONEY_ACCENT: (i64, i64, i64) = (217, 164, 32);

pub fn __data_CATEGORIES() -> &'static Vec<(String, String)> {
    static DATA: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            ("home", "概要"),
            ("market", "市場（交換）"),
            ("items", "アイテム"),
            ("craft", "合成・工房（生産）"),
            ("play", "あそぶ"),
            ("more", "その他"),
        )
    })
}

pub const _SESSION_LABELS: &[(&str, &str)] = &[
    ("slot", "スロット"),
    ("double", "ダブルアップ"),
    ("blackjack", "ブラックジャック"),
];

pub fn _fmt_minutes(seconds: f64) -> String {
    crate::core::game::hub::prison::format_remaining(seconds)
}

// UNIMPLEMENTED: function `_next_step_line` has unannotated parameter(s): status (core/general/money_panel/cog.py:93:0)

// UNIMPLEMENTED: function `status_embed` has unannotated parameter(s): status (core/general/money_panel/cog.py:118:0)

// UNIMPLEMENTED: function `_status_field_value` has unannotated parameter(s): row (core/general/money_panel/cog.py:156:0)

pub fn __data__BANNER_EMOJI_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^[\\U0001F000-\\U0001FAFF☀-➿️]+\\s*"))
}

// UNIMPLEMENTED: function `status_panel_content` has unannotated parameter(s): status (core/general/money_panel/cog.py:176:0)

// UNIMPLEMENTED: function `status_panel_png` has unannotated parameter(s): status (core/general/money_panel/cog.py:251:0)

// UNIMPLEMENTED: class MoneyPanelView: inheritance from discord.ui.View is not supported in v1 (core/general/money_panel/cog.py:264:0)

// UNIMPLEMENTED: class MoneyPanelCog: inheritance from commands.Cog is not supported in v1 (core/general/money_panel/cog.py:554:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/general/money_panel/cog.py:878:0)

pub fn main() {
    let mut CATEGORY_LABELS = dict(__data_CATEGORIES());
    let mut _fmt_tokens = crate::core::general::economy_helpers::fmt_tokens;
}
