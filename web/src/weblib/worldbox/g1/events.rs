//! 原本 web/lib/worldbox/events.ts の移植（季節イベント / 期間ダンジョン）。

/// 期間ダンジョンの予約入口座標。
pub const EVENT_DUNGEON_ENTRANCE: (i64, i64) = (-9999, -9999);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldEventDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    /// 開始（月, 日）UTC。
    pub start_month: i64,
    pub start_day: i64,
    /// 終了（月, 日）UTC。この日いっぱいまで。
    pub end_month: i64,
    pub end_day: i64,
}

pub const WORLD_EVENTS: &[WorldEventDef] = &[
    WorldEventDef {
        id: "stardust_festival",
        name: "星屑祭り",
        kind: "seasonal",
        start_month: 12,
        start_day: 20,
        end_month: 1,
        end_day: 5,
    },
    WorldEventDef {
        id: "stardust_ruins",
        name: "星屑の遺跡",
        kind: "limited_dungeon",
        start_month: 12,
        start_day: 20,
        end_month: 1,
        end_day: 5,
    },
];

/// UTC の (年, 月, 日) をミリ秒から得る。
fn utc_ymd(now_ms: i64) -> (i64, u32, u32) {
    let days = now_ms.div_euclid(86_400_000);
    crate::weblib::civil_from_days(days)
}

fn utc_date_ms(year: i64, month: u32, day: u32) -> i64 {
    crate::weblib::days_from_civil(year, month, day) * 86_400_000
}

/// 年をまたぐ窓でも正しく判定する。
pub fn is_event_active(def: &WorldEventDef, now: i64) -> bool {
    let (_, month, day) = utc_ymd(now);
    let cur = month as i64 * 100 + day as i64;
    let start = def.start_month * 100 + def.start_day;
    let end = def.end_month * 100 + def.end_day;
    if start <= end {
        cur >= start && cur <= end
    } else {
        cur >= start || cur <= end
    }
}

/// 開催中イベントの一覧。
pub fn active_events(now: i64) -> Vec<&'static WorldEventDef> {
    WORLD_EVENTS
        .iter()
        .filter(|def| is_event_active(def, now))
        .collect()
}

/// 開催中の期間ダンジョン。
pub fn active_limited_dungeon(now: i64) -> Option<&'static WorldEventDef> {
    WORLD_EVENTS
        .iter()
        .find(|def| def.kind == "limited_dungeon" && is_event_active(def, now))
}

/// その入口座標が期間ダンジョンの予約入口かどうか。
pub fn is_event_dungeon_entrance(x: i64, y: i64) -> bool {
    x == EVENT_DUNGEON_ENTRANCE.0 && y == EVENT_DUNGEON_ENTRANCE.1
}

/// 開催中イベントの残り日数（終了日当日は 0）。非開催は -1。
pub fn event_days_left(def: &WorldEventDef, now: i64) -> i64 {
    if !is_event_active(def, now) {
        return -1;
    }
    let (year, month, day) = utc_ymd(now);
    let start = def.start_month * 100 + def.start_day;
    let end = def.end_month * 100 + def.end_day;
    let cur = month as i64 * 100 + day as i64;
    let end_year = if start <= end || cur <= end {
        year
    } else {
        year + 1
    };
    let end_date = utc_date_ms(end_year, def.end_month as u32, def.end_day as u32);
    let today = utc_date_ms(year, month, day);
    ((end_date - today) as f64 / 86_400_000.0).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(y: i64, m: u32, d: u32) -> i64 {
        utc_date_ms(y, m, d)
    }

    #[test]
    fn year_crossing_window() {
        let def = &WORLD_EVENTS[0];
        assert!(is_event_active(def, ms(2026, 12, 25)));
        assert!(is_event_active(def, ms(2027, 1, 5)));
        assert!(!is_event_active(def, ms(2027, 1, 6)));
        assert!(!is_event_active(def, ms(2026, 6, 1)));
        assert_eq!(active_events(ms(2026, 12, 25)).len(), 2);
        assert_eq!(event_days_left(def, ms(2026, 12, 25)), 11);
        assert_eq!(event_days_left(def, ms(2027, 1, 5)), 0);
        assert_eq!(event_days_left(def, ms(2026, 6, 1)), -1);
    }
}
