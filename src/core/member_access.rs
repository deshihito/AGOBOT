//! メンバーキャッシュ方針と、キャッシュに頼らないメンバー取得。
//!
//! メモリ方針（2026-11-12）:
//! - 起動時の全ギルド一括チャンク（chunk_guilds_at_startup）は行わない。
//!   チャンクすると全サーバーの全メンバーが起動直後に常駐し、Pi の
//!   メモリを圧迫する（実測で Bot プロセス約 1.3GB の主因候補）。
//! - その代わり、メンバー全件が本当に必要な機能は必要な瞬間に
//!   ``fetch_members`` で取得する（discord.py の fetch 系はキャッシュに
//!   残らないため、一時的な使用で済む）。
//! - member_cache_flags は既定（joined / voice）のままにする。
//!   joined を切ると GUILD_CREATE 由来や参加・更新イベントで得た
//!   メンバーまで落ち、プレゼンス更新の配信範囲（fujo status の
//!   PRESENCE 検知）も狭まるため、削減対象はチャンクに絞る。
//! - メッセージキャッシュは 500 件に絞る（編集・削除検知は直近分で足りる）。
//! - typing intent は on_typing を使う機能が無いため切る（受信量の削減）。

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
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
        if lvl >= self.eff_level() {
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

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/member_access.py:23:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.member_access"))
}

pub const MAX_MESSAGES: i64 = 500;

pub const MAX_RATELIMIT_TIMEOUT_SECONDS: f64 = 30.0;

// UNIMPLEMENTED: function build_intents: return type annotation has no Rust equivalent in v1 (core/member_access.py:39:0)

// UNIMPLEMENTED: function bot_client_kwargs: return type annotation has no Rust equivalent in v1 (core/member_access.py:47:0)

// UNIMPLEMENTED: function `list_all_members` has unannotated parameter(s): guild (core/member_access.py:57:0)

// UNIMPLEMENTED: function `get_or_fetch_member` has unannotated parameter(s): guild (core/member_access.py:79:0)

fn main() {}
