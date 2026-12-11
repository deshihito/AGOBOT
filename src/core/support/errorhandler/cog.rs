//! コマンドのエラーをまとめて処理する cog（プレフィックスコマンドとスラッシュコマンドの両方）。
//!
//! - 存在しないコマンド（ふつうの「!」で始まる会話など）には反応しない
//! - よくある失敗（クールダウン・権限不足・DM での実行・引数の間違いなど）は日本語で短く案内する
//! - 想定外のエラーは利用者にはエラー ID だけを見せ、詳しい内容（トレースバック）はログに残す
//! - コマンドや cog が自分のエラーハンドラーを持っている場合は、そちらに任せて何もしない
//! - 応答期限切れ（10062 Unknown interaction）は想定内として警告1行に落とす（失効した
//!   インタラクションには何も返せず、トレースバックを残しても直せないため）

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
}

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// UNIMPLEMENTED: import `uuid` has no Rust mapping (core/support/errorhandler/cog.py:13:0)

// typing import (Optional) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/errorhandler/cog.py:16:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/errorhandler/cog.py:17:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/errorhandler/cog.py:18:0)

pub use crate::core::help::help::command_catalog::permission_label;

pub use crate::core::support::emojis::FAILED;

pub fn new_error_id() -> String {
    todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")
}

// UNIMPLEMENTED: function `_permissions_text` has unannotated parameter(s): names (core/support/errorhandler/cog.py:30:0)

pub fn _unwrap(error: Exception) -> Exception {
    if isinstance(
        error,
        (commands.CommandInvokeError, commands.HybridCommandError),
    ) {
        error = error.original;
    }
    if isinstance(error, app_commands.CommandInvokeError) {
        error = error.original;
    }
    error
}

pub fn is_unknown_interaction(error: Exception) -> bool {
    let mut err = _unwrap(error);
    isinstance(err, discord.NotFound) && err.code == 10062
}

// UNIMPLEMENTED: function `prefix_usage` has unannotated parameter(s): command (core/support/errorhandler/cog.py:53:0)

pub fn _with_usage(text: String, usage: Option<String>) -> String {
    if (usage).is_some() {
        format!("{}\n使い方: `{}`", text, usage)
    } else {
        text
    }
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/errorhandler/cog.py:72:0)

pub fn unexpected_message(error_id: String) -> String {
    format!(
        "{} 予期しないエラーが起きました。管理者に伝えるときはエラーID `{}` を添えてください。",
        FAILED, error_id
    )
}

// UNIMPLEMENTED: function `_cog_overrides` has unannotated parameter(s): cog (core/support/errorhandler/cog.py:135:0)

// UNIMPLEMENTED: function `prefix_has_local_handler` has unannotated parameter(s): ctx (core/support/errorhandler/cog.py:143:0)

// UNIMPLEMENTED: function `app_has_local_handler` has unannotated parameter(s): interaction (core/support/errorhandler/cog.py:150:0)

// UNIMPLEMENTED: class ErrorHandler: inheritance from commands.Cog is not supported in v1 (core/support/errorhandler/cog.py:164:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/support/errorhandler/cog.py:234:0)

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.errorhandler"));
}
