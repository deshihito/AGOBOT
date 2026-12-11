//! 「コメントガチャ」の投稿に反応して、そのチャンネルの過去の発言を1件再投稿する機能。
//!
//! イースターエッグ枠（今北産業と同じ置き方）で既定は常時オン。
//! サーバー管理者は /support「自動化」>「コメントガチャ」で制限できる
//! （core/general/commentgacha/settings.py: 有効/無効・クールダウン・
//! 掘り返し元ブラックリスト・発動チャンネルブラックリスト。未設定は
//! 従来どおり）。BOT fixer のコマンド制限の対象（アクションIDは
//! general:commentgacha）でもあり、制限されているサーバーでは無言で発動しない。
//! トリガー語を含む発言に反応し、そのチャンネルの過去の発言から1件を
//! 抜き出して、元の投稿者の名前とアバターを付けた webhook で再投稿する。
//!
//! 抜き出しは TakasumiBOT の /top と同じカーソル取得の応用: チャンネル
//! 作成（＝チャンネルID）から最新の発言IDの範囲でランダムなIDを引き、
//! after カーソルでその直後の発言をピンポイント取得する。全履歴の走査は
//! しない（通常は窓取得1回＋再投稿1回で完結）。最古発言の取得（after=0）は
//! 履歴が多いチャンネルほど重いため通常経路では使わない。
//! 代わりに均一性は「発言数」ではなく「時間」基準になる（発言が密集した
//! 時期の発言は当たりにくい）。
//!
//! 「コメントガチャ#チャンネル名」（末尾の #名前、またはチャンネル
//! メンション）で掘り返し先のチャンネルを指定できる。再投稿は発動した
//! チャンネルへ行う。再投稿の本文は、メンションが飛ばないよう
//! allowed_mentions=none に加えてトークン自体も無力化する。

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

// import logging (mapped)

// import random (mapped)

// import re (mapped)

// import time (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/commentgacha/cog.py:34:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/commentgacha/cog.py:35:0)

// project import `core.general` resolved via crate::

// project import `core.general.commentgacha` resolved via crate::

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.commentgacha")))
}

pub const TRIGGER_PHRASE: &str = "コメントガチャ";

pub const WEBHOOK_NAME: &str = "AGOBOT-CommentGacha";

pub const DRAW_WINDOW: i64 = 50;

pub const DRAW_ATTEMPTS: i64 = 3;

// UNIMPLEMENTED: function `_eligible` has unannotated parameter(s): message, exclude_id (core/general/commentgacha/cog.py:54:0)

// UNIMPLEMENTED: function `_edge_message` has unannotated parameter(s): channel (core/general/commentgacha/cog.py:80:0)

// UNIMPLEMENTED: function `draw_random_message` has unannotated parameter(s): channel, exclude_id (core/general/commentgacha/cog.py:93:0)

pub fn __data__USER_MENTION_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<@!?(\\d+)>"))
}

pub fn __data__ROLE_MENTION_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<@&(\\d+)>"))
}

pub fn __data__TRAILING_CHANNEL_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"#([^\\s#]+)\\s*$"))
}

pub const _ZERO_WIDTH: &str = "​";

// UNIMPLEMENTED: function `_neutralize_mentions` has unannotated parameter(s): source (core/general/commentgacha/cog.py:146:0)

// UNIMPLEMENTED: function `_resolve_source_channel` has unannotated parameter(s): message (core/general/commentgacha/cog.py:178:0)

// UNIMPLEMENTED: class CommentGachaCog: inheritance from commands.Cog is not supported in v1 (core/general/commentgacha/cog.py:206:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/general/commentgacha/cog.py:334:0)

pub fn main() {
    let mut COOLDOWN_SECONDS =
        crate::core::general::commentgacha::settings::DEFAULT_COOLDOWN_SECONDS;
}
