//! ギャンブル系（スロット／ダブルアップ／ブラックジャック／ダイス）の単一の置き場。
//!
//! パンBot 資産移植の追加フェーズ。原典（単一ファイル main.py）のギャンブルは
//! 「見えない内部状態で中毒性を作る」設計が核で、今回はユーザーの指示により
//! 内部状態ごと原典に近い仕様で移植する:
//!
//! - slot7: 7リール、1回 SLOT_BET 固定・回数分を先払い。内部状態として
//!   確変 ``kakuhen``（残り回数）、6の出現カウンタ ``six_counter``、
//!   連敗 ``lose_streak`` / 連勝 ``win_streak`` をユーザー単位で永続化する
//! - double: 原典 DoubleView の GO / CASHOUT。内部モード ``internal_mode``
//!   （NORMAL / HELL / CHARGE / FEVER）で勝率が変わる（FEVER 0.75、他 0.60）。
//!   internal_mode・連敗・連勝は slot7 と共有の内部状態
//! - blackjack: 原典 BlackjackView の対NPC戦（ヒット／スタンド）
//! - dice: 原典の数字当てベット（既存 cogs/dice.py の NdM 表記ローラーは
//!   賭けなしのユーティリティで、こちらとは別物）
//!
//! 原典との差分（AGO 側の都合で変えた点）:
//! - 通貨はチップではなく AGO コインに一本化（Phase 1 の決定で賭け専用
//!   チップは導入しない）。slot7 は原典がコイン建ての blackjack / double と
//!   同じくコインで回す
//! - 原典のアイテム連動（お祓い棒／悪魔的な報酬／神がかり／安牌なギャンブル／
//!   やっぱナシ）は、対応するアイテムが AGO 側に無いため持ち込まない
//! - 原典の global_pool / economy_coin への還流は AGO には無いため行わない
//!   （配当は wallet から直接出し入れする）
//! - セッション（先払い済みスロット、先行ベット済みの double / blackjack）は
//!   このストアに永続化し、Bot 再起動時は未完了セッションのベットを
//!   ``pop_orphaned_sessions`` で返金対象として取り出す（cogs/gambling.py が
//!   起動後に返金を実行する。core/game/hub/game_restore.py の「スナップショットが
//!   あれば常に reconcile する」流儀）
//!
//! このモジュールが持つのは定数・内部状態・セッション・抽選と判定まで。
//! コインの実移動は呼び出し側が wallet の安全な経路（_change_balance の
//! CAS）で行い、transaction_history に gamble_slot / gamble_double /
//! gamble_blackjack / gamble_dice の理由コードを残す。保存は
//! core/general/circulation/steal.py と同じ流儀: 専用 JSON（既定 data/gambling.json、
//! 環境変数 GAMBLING_DATA_PATH で変更可）にメモリ主体＋バッチフラッシュ
//! ＋原子差し替え。

use std::path::PathBuf;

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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/game/gambling/gambling.py:42:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub use crate::core::general::items::items::ItemError;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.gambling.gambling"))
}

pub const SLOT_BET: i64 = 1000;

pub const SLOT_MIN_SPINS: i64 = 10;

pub const SLOT_MAX_SPINS: i64 = 1000;

pub const SLOT_BASE_MULTIPLIERS: &[(i64, f64)] =
    &[(2, 1.1), (3, 6), (4, 25), (5, 120), (6, 500), (7, 2000)];

pub const SLOT_PITY_STREAK: i64 = 3;

pub const SLOT_PITY_MULTIPLIER: i64 = 50;

pub const SLOT_SEVEN_BONUS: i64 = 5;

pub const SLOT_KAKUHEN_SPINS: i64 = 7;

pub const SLOT_KAKUHEN_MULTIPLIER: i64 = 3;

pub const SLOT_SUPER_JACKPOT_MULTIPLIER: i64 = 100000;

pub const SLOT_SIX_PENALTY_MULTIPLIER: i64 = 9;

pub const SLOT_WEIGHT_SIX_NORMAL: i64 = 16;

pub const SLOT_WEIGHT_SIX_KAKUHEN: i64 = 14;

pub const SLOT_WEIGHT_SEVEN: i64 = 5;

pub const SLOT_WEIGHT_OTHER: i64 = 8;

pub const SIX_COUNTER_RATE: f64 = 0.01;

pub const FORCE_SIX_PROBABILITY: f64 = 0.5;

pub const DOUBLE_MIN_BET: i64 = 1;

pub const DOUBLE_MULTIPLIER_STEP: f64 = 1.6;

pub const DOUBLE_RATE_NORMAL: f64 = 0.6;

pub const DOUBLE_RATE_FEVER: f64 = 0.75;

pub const DOUBLE_HELL_LOSE_STREAK: i64 = 3;

pub const DOUBLE_CHARGE_LOSE_STREAK: i64 = 6;

pub const DOUBLE_FEVER_EXIT_WIN_STREAK: i64 = 3;

pub const DOUBLE_HELL_PAYOUT_THRESHOLD: i64 = 500;

pub const BLACKJACK_MIN_BET: i64 = 10;

pub const CARD_VALUES: (
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
) = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10, 10);

pub const DEALER_STAND_TOTAL: i64 = 17;

pub const DUEL_MIN_BET: i64 = 500;

pub const DUEL_HISTORY_REASON: &str = "gamble_bj_duel";

pub const DICE_MIN_BET: i64 = 10;

pub const DICE_MIN_MAX: i64 = 5;

pub const DICE_MAX_MAX: i64 = 10000;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub const INTERNAL_MODES: (&str, &str, &str, &str) = ("NORMAL", "HELL", "CHARGE", "FEVER");

pub const SESSION_KINDS: (&str, &str, &str) = ("slot", "double", "blackjack");

pub fn calc_total(hand: Vec<i64>) -> i64 {
    let mut cards = hand.iter().cloned().collect::<Vec<_>>();
    let mut total = cards.into_iter().sum::<i64>();
    while total > 21 && cards.contains(&11) {
        // UNIMPLEMENTED: assignment target is unsupported (core/game/gambling/gambling.py:152:8)
        total = cards.into_iter().sum::<i64>();
    }
    total
}

pub fn _reel_weights(kakuhen: bool, six_suppressed: bool, six_multiplier: f64) -> Vec<i64> {
    let mut six = if kakuhen {
        SLOT_WEIGHT_SIX_KAKUHEN
    } else {
        SLOT_WEIGHT_SIX_NORMAL
    };
    if six_suppressed {
        six = std::cmp::max(1, ((six as f64) * six_multiplier as i64));
    }
    vec![SLOT_WEIGHT_OTHER] * 6 + vec![six, SLOT_WEIGHT_SEVEN] + vec![SLOT_WEIGHT_OTHER] * 2
}

// UNIMPLEMENTED: function _empty_user: return type annotation has no Rust equivalent in v1 (core/game/gambling/gambling.py:170:0)

// UNIMPLEMENTED: function `_clean_user` has unannotated parameter(s): raw (core/game/gambling/gambling.py:180:0)

// UNIMPLEMENTED: function `_clean_session` has unannotated parameter(s): raw (core/game/gambling/gambling.py:194:0)

// UNIMPLEMENTED: function `_clean_duel` has unannotated parameter(s): raw (core/game/gambling/gambling.py:229:0)

// UNIMPLEMENTED: function _empty_state: return type annotation has no Rust equivalent in v1 (core/game/gambling/gambling.py:257:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw (core/game/gambling/gambling.py:261:0)

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from((std::env::var(&"GAMBLING_DATA_PATH").ok()).is_some() || _DEFAULT_PATH)
}

// UNIMPLEMENTED: class GamblingStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/gambling/gambling.py:294:0)

pub fn main() {
    let mut _DEFAULT_PATH =
        crate::core::support::data_paths::data_path("gambling.json".to_string());
    let mut _STRAY_PATH = data_paths.stray_path(
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("gambling.py"),
        "gambling.json",
    );
}
