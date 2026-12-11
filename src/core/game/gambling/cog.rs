//! ギャンブル系: /general のマネージャンルから使うスロット／ダブルアップ／
//! ブラックジャック／ダイスの入口。
//!
//! 本体は core/game/gambling/gambling.py（内部状態・セッション・抽選と判定）で、ここは
//! Discord 側の表示と、AGO コイン残高の実移動だけを担う。コインの増減は
//! 必ず cogs/wallet.py の安全な経路（CAS 更新 _change_balance と
//! transaction_history への記録）を通す（cogs/circulation.py と同じ組み立て）。
//!
//! - ベットは開始時に wallet から差し引いてセッションに預ける
//!   （エスクロー）。セッション状態は core/game/gambling/gambling.py のストアに永続化
//!   されるため、Bot が再起動してもベットが消えることはない: 起動後の
//!   定期ループで未完了セッションを reconcile し、ベットを返金する
//! - 実行部は execute_* メソッドに分離してある（将来の統合パネルからも
//!   そのまま呼べる形）
//! - 表示はセッション1メッセージ方式: パネルの embed をその場で編集して
//!   更新し続け、スピン／GO／ヒット等のたびに新規メッセージを投稿しない
//!   （結果表示の公開化でログが流れるのを防ぐ）。まとめて回す操作は
//!   内部で複数回消化してから1回だけ編集する（編集レート制限対策）。
//!   全額没収・超JACKPOT 等の大きなイベントも同じ embed 内で色と結果欄を
//!   切り替えて目立たせ、別途の新規投稿はしない
//!
//! 入口は新規スラッシュを作らず、/general パネルの action 経由
//! （general:slot / general:double / general:blackjack / general:dice）
//! だけ。いずれも AI tools の代理実行対象外（AI_BLOCKED_IDS）。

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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}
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

pub use crate::core::support::emojis::COIN;
pub use crate::core::support::emojis::DICE;
pub use crate::core::support::emojis::SUCCESS;

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import random (mapped)

// typing import (Callable) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/gambling/cog.py:36:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/gambling/cog.py:37:0)

// project import `config` resolved via crate::

// project import `core.general.circulation` resolved via crate::

// project import `core.game.gambling` resolved via crate::

// project import `core.game.gambling` resolved via crate::

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): cached_display_name (core/game/gambling/cog.py:43:0)

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes (core/game/gambling/cog.py:44:0)

// project import `core.general.items` resolved via crate::

// project import `core.game.hub` resolved via crate::

pub use crate::core::support::messages::ACTION_FAILED_RETRY;
pub use crate::core::support::messages::COIN_UPDATE_FAILED_RETRY;
pub use crate::core::support::messages::GAMBLING_INVALID_AMOUNT;
pub use crate::core::support::messages::REFUND_FAILED_CONTACT;
// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): gambling_action_failed (core/game/gambling/cog.py:47:0)

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/game/gambling/cog.py:54:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_message_v2, edit_panel_v2, wrap_panel_view (core/game/gambling/cog.py:55:0)

// project import `cogs` resolved via crate::

pub const GAMBLING_COLOR: i64 = 10181046;

pub const GAMBLING_ID: &str = "GAMBLING";

pub const _SLOT_EVENT_LINES: &[(&str, &str)] = &[
    ("pity", "🔥 天井発動！！"),
    ("seven_bonus", "🔥 7ボーナス！"),
    ("kakuhen_start", "⚡ 確変突入！！"),
    ("six_confiscate", "💀 66666…所持コイン全額没収"),
    ("six_penalty", "💀 6ペナルティ！"),
    ("kakuhen_decrease", "💀 確変減少"),
    ("kakuhen_multiplier", "✨ 確変倍率！"),
    ("kakuhen_extend", "⚡ 確変延長！"),
    ("super_jackpot", "💎 超JACKPOT！！！"),
    ("kakuhen_end", "⚡ 確変終了..."),
];

pub const _SLOT_RISK_LINE: &str = "⚠️ 6が5つ以上揃うと所持コイン全額没収";

// UNIMPLEMENTED: function _rules_embed: return type annotation has no Rust equivalent in v1 (core/game/gambling/cog.py:118:0)

pub const SLOT_BULK_SPINS: i64 = 10;

pub fn _fit(text: String, limit: i64) -> String {
    if (text.chars().count() as i64) <= limit {
        text
    } else {
        format!(
            "{}{}",
            __xlate_str_index(
                &text,
                todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64
            ),
            "…"
        )
    }
}

// UNIMPLEMENTED: function `_fetch_balance` has unannotated parameter(s): cog (core/game/gambling/cog.py:133:0)

pub struct _SessionPanel {}
impl _SessionPanel {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/game/gambling/cog.py:148:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/game/gambling/cog.py:149:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/game/gambling/cog.py:150:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/game/gambling/cog.py:151:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/game/gambling/cog.py:153:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/game/gambling/cog.py:154:4)
    // UNIMPLEMENTED: function _build_embed: return type annotation has no Rust equivalent in v1 (core/game/gambling/cog.py:156:4)
    // UNIMPLEMENTED: function panel_files: return type annotation has no Rust equivalent in v1 (core/game/gambling/cog.py:159:4)
    pub async fn _prepare_files(&self) {
        ()
    }
    pub fn _sync_buttons(&self) {
        __xlate_raise("NotImplementedError", String::new());
    }
    // UNIMPLEMENTED: function embed: return type annotation has no Rust equivalent in v1 (core/game/gambling/cog.py:173:4)
    pub async fn refresh_message(&self) {
        if self.message.is_none() {
            return;
        }
        self._sync_buttons();
        let mut balance = (_fetch_balance(self.cog, self.user_id)).await;
        self._last_balance = balance;
        (self._prepare_files()).await;
        let mut files = self.panel_files();
        let mut container = getattr(self, "_v2", ());
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/game/gambling/cog.py:186:8)
    }
    // UNIMPLEMENTED: function `render_interaction` has unannotated parameter(s): interaction (core/game/gambling/cog.py:199:4)
    pub async fn _disable_on_timeout(&self) {
        for child in self.children {
            if isinstance(child, discord.ui.Button) {
                child.disabled = true;
            }
        }
        if self.message.is_some() {
            let mut container = getattr(self, "_v2", ());
            // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/game/gambling/cog.py:223:12)
        }
    }
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/cog.py:233:0)

// UNIMPLEMENTED: class SlotStartModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/gambling/cog.py:274:0)

// UNIMPLEMENTED: class SlotView: inheritance from _SessionPanel, discord.ui.View is not supported in v1 (core/game/gambling/cog.py:306:0)

pub fn _fmt_multiplier(value: f64) -> String {
    let mut text =
        todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1").rstrip("0");
    if text.endswith(".") {
        text += "00";
    } else if (text.rsplit(".", 1)[1 as usize].len() as i64) == 1 {
        text += "0";
    }
    text
}

// UNIMPLEMENTED: function `_double_payable` has unannotated parameter(s): cog (core/game/gambling/cog.py:386:0)

// UNIMPLEMENTED: function `_double_status_text` has unannotated parameter(s): cog (core/game/gambling/cog.py:405:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/cog.py:418:0)

// UNIMPLEMENTED: class BetModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/gambling/cog.py:435:0)

// UNIMPLEMENTED: class DoubleView: inheritance from _SessionPanel, discord.ui.View is not supported in v1 (core/game/gambling/cog.py:465:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/cog.py:524:0)

// UNIMPLEMENTED: class BlackjackView: inheritance from _SessionPanel, discord.ui.View is not supported in v1 (core/game/gambling/cog.py:553:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/cog.py:710:0)

// UNIMPLEMENTED: class DiceModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/gambling/cog.py:720:0)

// UNIMPLEMENTED: class DiceView: inheritance from _SessionPanel, discord.ui.View is not supported in v1 (core/game/gambling/cog.py:753:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/game/gambling/cog.py:792:0)

// UNIMPLEMENTED: class DuelBetModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/gambling/cog.py:831:0)

// UNIMPLEMENTED: class DuelView: inheritance from _SessionPanel, discord.ui.View is not supported in v1 (core/game/gambling/cog.py:858:0)

// UNIMPLEMENTED: class GamblingCog: inheritance from commands.Cog is not supported in v1 (core/game/gambling/cog.py:963:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/gambling/cog.py:1952:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.game.gambling.cog");
        let mut GAMBLING_RULES = serde_json::json!({ "slot": todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1"), "double": "ベットして、GOで倍率を伸ばすか、CASHOUTで確定するか選ぶゲーム。GO成功で倍率が伸び、失敗するとベットは失われます。成功率は内部状態で変動します。", "blackjack": format!("ディーラーとの対戦。ベットは {} AGO から。21に近い方が勝ち、超えるとバーストで負けです。ディーラーは17未満で引き続けます。", crate::core::game::gambling::gambling::BLACKJACK_MIN_BET), "dice": format!("1〜範囲（{}〜{}）の数字を1つ予想してベットし、出目が一致すれば賞金です。ベットは {} AGO から。", crate::core::game::gambling::gambling::DICE_MIN_MAX, crate::core::game::gambling::gambling::DICE_MAX_MAX, crate::core::game::gambling::gambling::DICE_MIN_BET), "bj_duel": format!("プレイヤー同士のブラックジャック対決。対決を作って同じ額をベットした相手が参加すると始まります。両者がヒット／スタンドを選び、バーストしたら負け、21に近い方が勝ちです。同点は引き分けで双方にベットが戻ります。対戦中の中断（タイムアウトを含む）は中断した側の敗北になります。募集の取り消しは返金です。ベットは {} AGO から。", crate::core::game::gambling::gambling::DUEL_MIN_BET) });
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
