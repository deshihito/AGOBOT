//! 「爆弾処理班」（Bomb Busters 系の協力推理ゲーム）。
//!
//! 盤面表現: ラウンド5では「位置＋公開メモの列挙が本質」として V2 構造化
//! テキストを選んだが、実プレイで「画像がないと何もわからん」と判定された
//! ため方針転換（レビュー対応 2026-11-06）: 共有の進行表示は PIL 盤面画像
//! （core/game/board_image.render_wirecut_board）にし、各ラックを位置番号
//! つきスロットで描く。未カットタイルの数字そのものは画像にも共有テキスト
//! にも出さず、公開済み情報（偶奇ヒント・≠メモ）だけをタイル上に併記する。
//! 自分のタイルは ephemeral でのみ表示する。
//! 操作は対象セレクト（ephemeral）→モーダルで位置と数字を入力する分離方式で、
//! ラックが長くてもセレクト上限に触れない。

use std::collections::HashMap;

use serde_json::Value;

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
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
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

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/wirecut/cog.py:18:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/wirecut/cog.py:19:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_wirecut_board (core/game/wirecut/cog.py:22:0)

pub use crate::core::game::hub::game_guides::preview_notice_line;
pub use crate::core::game::hub::game_v2::lobby_auto_start_text;
pub use crate::core::game::hub::game_v2::lobby_not_enough_text;
pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/game/wirecut/cog.py:23:0)

pub use crate::core::game::wirecut::wirecut::MAX_MISS;
// UNIMPLEMENTED: project import `core.game.wirecut.wirecut` has unresolved symbol(s): WireCutGame (core/game/wirecut/cog.py:24:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2 (core/game/wirecut/cog.py:25:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.wirecut.cog"))
}

pub const GAME_ID: &str = "wirecut";

pub const RECRUIT_SECONDS: i64 = 60;

pub const MIN_PLAYERS: i64 = 2;

pub const MAX_PLAYERS: i64 = 5;

pub fn player_labels(game: WireCutGame) -> HashMap<i64, String> {
    game.players
        .into_iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|__comp_item| {
            let (i, uid) = __comp_item.clone();
            Some((uid, format!("プレイヤー{}", i + 1)))
        })
        .collect::<std::collections::HashMap<_, _>>()
}

// UNIMPLEMENTED: function board_slots: return type annotation has no Rust equivalent in v1 (core/game/wirecut/cog.py:39:0)

pub fn board_png(game: WireCutGame) -> Vec<u8> {
    let mut labels = player_labels(game);
    let mut players = game
        .players
        .into_iter()
        .map(|uid| {
            serde_json::Value::Object(
                vec![
                    (
                        ("label").to_string(),
                        serde_json::to_value(
                            &(format!(
                                "{}（情報トークン {}）",
                                labels
                                    .get(&uid)
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("{:?}", uid)
                                    ))
                                    .clone(),
                                game.info_left[uid]
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("slots").to_string(),
                        serde_json::to_value(&(board_slots(game, uid))).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )
        })
        .collect::<Vec<_>>();
    let mut fuse_left = game.max_miss - game.misses;
    let mut key = (
        "wirecut",
        players
            .iter()
            .cloned()
            .map(|p| {
                (
                    (p).get("label")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "label")))
                        .clone(),
                    {
                        let __v = ((p)
                            .get("slots")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "slots")))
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
                    .collect::<Vec<_>>(),
                )
            })
            .into_iter()
            .collect::<Vec<_>>(),
        game.remaining_numbers(),
        fuse_left,
        game.max_miss,
    );
    render_cached(key, || render_wirecut_board(players))
}

// UNIMPLEMENTED: function board_file: return type annotation has no Rust equivalent in v1 (core/game/wirecut/cog.py:68:0)

pub fn status_text(game: WireCutGame) -> String {
    let mut labels = player_labels(game);
    let mut lines = vec![format!(
        "残り数字ワイヤー: **{}本**／ヒューズ: **{}/{}**",
        game.remaining_numbers(),
        game.max_miss - game.misses,
        game.max_miss
    )];
    for uid in game.players {
        let mut cut_count = (0..((game.rack(uid)).len() as i64))
            .collect::<Vec<i64>>()
            .iter()
            .filter(|i| game.is_cut(uid, **i))
            .count() as i64;
        lines.push(format!(
            "{} <@{}>（情報 {}／カット済み {}枚）",
            labels
                .get(&uid)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                .clone(),
            uid,
            game.info_left[uid],
            cut_count
        ));
    }
    lines.push(
        "各タイルの状態は盤面画像を見てください（数字は左から小さい順、赤の位置だけ不明）。"
            .to_string(),
    );
    if !(game.finished) {
        lines.push(format!(
            "\n手番は {} <@{}> です。",
            labels
                .get(&game.current)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", game.current)))
                .clone(),
            game.current
        ));
    }
    lines.join("\n")
}

// UNIMPLEMENTED: class DeclareModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/wirecut/cog.py:84:0)

// UNIMPLEMENTED: class InfoModal: inheritance from discord.ui.Modal is not supported in v1 (core/game/wirecut/cog.py:99:0)

// UNIMPLEMENTED: class TargetView: inheritance from discord.ui.View is not supported in v1 (core/game/wirecut/cog.py:112:0)

// UNIMPLEMENTED: class WireCut: inheritance from commands.Cog is not supported in v1 (core/game/wirecut/cog.py:151:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/wirecut/cog.py:339:0)

fn main() {}
