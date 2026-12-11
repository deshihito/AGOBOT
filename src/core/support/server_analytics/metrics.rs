//! サーバー分析の集計計算（純関数・表示時にその場で計算）。
//!
//! 入力は store の guild_snapshot（{"started_at": str, "days": {...}}）。
//! 保存形式とは独立させ、既知の小さい日次データで単体テストできるように
//! する。期間は終了日を含む直近 ``days`` 日（既定14日）。

// from __future__ import annotations (compile-time only)

// import dataclasses (mapped)

// import datetime (mapped)

#[derive(Clone, Debug, PartialEq)]
pub struct Overview {
    pub total_messages: i64,
    pub active_users: i64,
    pub voice_seconds: i64,
    pub new_members: i64,
    pub recorded_days: i64,
}
impl std::fmt::Display for Overview {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Overview(")?;
        write!(__f, "total_messages={}", self.total_messages)?;
        write!(__f, ", ")?;
        write!(__f, "active_users={}", self.active_users)?;
        write!(__f, ", ")?;
        write!(__f, "voice_seconds={}", self.voice_seconds)?;
        write!(__f, ", ")?;
        write!(__f, "new_members={}", self.new_members)?;
        write!(__f, ", ")?;
        write!(__f, "recorded_days={}", self.recorded_days)?;
        write!(__f, ")")
    }
}
impl Overview {
    pub fn new(
        total_messages: i64,
        active_users: i64,
        voice_seconds: i64,
        new_members: i64,
        recorded_days: i64,
    ) -> Self {
        Self {
            total_messages,
            active_users,
            voice_seconds,
            new_members,
            recorded_days,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/metrics.py:18:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/metrics.py:19:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/metrics.py:25:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/metrics.py:26:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/metrics.py:27:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/metrics.py:28:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/metrics.py:29:4)
}

// UNIMPLEMENTED: function `_window` has unannotated parameter(s): snapshot, end (core/support/server_analytics/metrics.py:33:0)

// UNIMPLEMENTED: function `_merge_counter` has unannotated parameter(s): window (core/support/server_analytics/metrics.py:43:0)

// UNIMPLEMENTED: function `_top` has unannotated parameter(s): counter (core/support/server_analytics/metrics.py:51:0)

// UNIMPLEMENTED: function `build_overview` has unannotated parameter(s): snapshot, end (core/support/server_analytics/metrics.py:55:0)

// UNIMPLEMENTED: function `build_heatmap` has unannotated parameter(s): snapshot, end (core/support/server_analytics/metrics.py:81:0)

fn main() {}
