//! 人狼のフェーズ境界スナップショット（再起動復旧・最低ライン）。
//!
//! 人狼はフェーズ内の入力収集（夜のアクション・投票の途中経過）が
//! プロセス前提で、そのままでは再起動復旧できない。そこで、入力が
//! 集まりきった「フェーズ境界」でだけ状態を保存し、再起動後は
//! 直近の境界から対局を再構築して続行できるようにする。
//!
//! 保存する境界:
//! - roles_assigned: 役職を配った直後（特別ディスカッション前）
//! - night_start: 夜フェーズ開始直前（その夜のアクションは未収集）
//! - day_start: 夜の結果が確定し、昼の議論に入る直前
//! - vote_done: 投票と処刑が確定した直後
//!
//! 復旧できるもの: 参加者・役職・生死・日数・モードと、境界までに確定した
//! 補助状態（裏役職の判明状態、議長の決行使用済み、リア充ペアなど）。
//! 復旧できないもの（正直な線引き）:
//! - フェーズの途中経過（その夜に集めかけたアクション、その日の発言、
//!   投票の途中経過）は失われる。境界の直前まで巻き戻る。
//! - 振り返り（review）の記録は復旧対象外。
//! - グローバルモード（複数チャンネルにまたがる）は対象外（ローカルのみ）。
//! - 死亡者の発言制限は silenced_players を境界時点で保存するため、
//!   夜開始時点の制限は再現されるが、議論中の制限変化は境界まで戻る。
//!
//! 保存先は他の対局中ゲームと同じ core/game/hub/game_restore.py のストア
//! （game_id="jinrou"）。保存はすべて best-effort で、失敗しても対局は止めない。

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

// import logging (mapped)

// project import `core.game.hub` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.jinrou.jinrou_snapshot"))
}

pub const GAME_ID: &str = "jinrou";

pub const BOUNDARIES: (&str, &str, &str, &str) =
    ("roles_assigned", "night_start", "day_start", "vote_done");

pub const _INT_KEY_DICTS: (&str, &str, &str, &str, &str, &str, &str, &str) = (
    "roles",
    "display_roles",
    "ura_reveal_triggers",
    "aho_fake_role",
    "wan_owner",
    "masai_evasion",
    "kizoku_slave",
    "yandere_targets",
);

// UNIMPLEMENTED: function `_member_id` has unannotated parameter(s): member (core/game/jinrou/jinrou_snapshot.py:41:0)

// UNIMPLEMENTED: function `build_state` has unannotated parameter(s): game (core/game/jinrou/jinrou_snapshot.py:45:0)

// UNIMPLEMENTED: function `save_boundary_safely` has unannotated parameter(s): game (core/game/jinrou/jinrou_snapshot.py:97:0)

// UNIMPLEMENTED: function `clear_safely` has unannotated parameter(s): game (core/game/jinrou/jinrou_snapshot.py:115:0)

// UNIMPLEMENTED: function `apply_state` has unannotated parameter(s): game, state, resolve_member (core/game/jinrou/jinrou_snapshot.py:127:0)

fn main() {}
