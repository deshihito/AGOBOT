//! Bot が参加しているサーバーの一覧（guild_registry）の純粋ロジック。
//! 元: core/support/guild_registry.py（count_recent_joins / _structure /
//! _guild_value の組み立て規則）
//!
//! 対象外: KVStore への保存・削除・全件同期（sync_all の実行部）。
//! ここでは履歴イベントの集計と、ダッシュボード用スナップショットの
//! 組み立て（入力は値オブジェクトで受ける）を移植する。
//!
//! Python 版との差分:
//! - 日時は Unix 秒（f64）で受ける。fromisoformat の解釈は
//!   parse_iso8601_utc が代表形式（"YYYY-MM-DDTHH:MM:SS" + 任意の
//!   小数秒・オフセット）の範囲で再現する。
//! - member_count 等の int(...) or 0 は、呼び出し側が i64 で渡す前提。

pub const NAMESPACE: &str = "guild_registry";
pub const HISTORY_NAMESPACE: &str = "guild_history";

/// ISO 8601 文字列を Unix 秒に読む（失敗は None）。
/// オフセットが無ければ UTC として解釈する（原本の count_recent_joins）。
pub fn parse_iso8601_utc(text: &str) -> Option<f64> {
    let text = text.trim();
    let (date_part, time_part) = text.split_once(['T', ' '])?;
    let mut date = date_part.split('-');
    let year: i64 = date.next()?.parse().ok()?;
    let month: i64 = date.next()?.parse().ok()?;
    let day: i64 = date.next()?.parse().ok()?;
    if date.next().is_some() {
        return None;
    }
    let (time_main, offset_seconds) = split_offset(time_part)?;
    let mut time = time_main.split(':');
    let hour: i64 = time.next()?.parse().ok()?;
    let minute: i64 = time.next()?.parse().ok()?;
    let second_text = time.next()?;
    if time.next().is_some() {
        return None;
    }
    let (second_int, frac) = match second_text.split_once('.') {
        Some((head, tail)) => {
            let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                return None;
            }
            let frac: f64 = format!("0.{digits}").parse().ok()?;
            (head.parse::<i64>().ok()?, frac)
        }
        None => (second_text.parse::<i64>().ok()?, 0.0),
    };
    let days = days_from_civil(year, month, day);
    let local = days * 86400 + hour * 3600 + minute * 60 + second_int;
    Some(local as f64 + frac - offset_seconds as f64)
}

fn split_offset(time_part: &str) -> Option<(&str, i64)> {
    if let Some(main) = time_part.strip_suffix('Z') {
        return Some((main, 0));
    }
    // 時刻部分の後ろに +HH:MM / -HH:MM が付く形（日付側の '-' と混同しない
    // よう、時刻の後半だけを見る）
    for (idx, ch) in time_part.char_indices().rev() {
        if ch == '+' || ch == '-' {
            let offset = &time_part[idx + 1..];
            let mut parts = offset.split(':');
            let oh: i64 = parts.next()?.parse().ok()?;
            let om: i64 = parts.next().unwrap_or("0").parse().ok()?;
            let seconds = oh * 3600 + om * 60;
            return Some((
                &time_part[..idx],
                if ch == '-' { -seconds } else { seconds },
            ));
        }
        if !ch.is_ascii_digit() && ch != ':' && ch != '.' {
            break;
        }
    }
    Some((time_part, 0))
}

/// Howard Hinnant の days-from-civil（1970-01-01 起点の日数）。
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// 履歴イベント1件（guild_history の値）。
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEvent {
    pub event: String,
    /// "at" の ISO 文字列（解釈できない値は None として数えない）。
    pub at: Option<String>,
}

/// count_recent_joins: 履歴イベントから直近 days 日以内の joined 件数。
/// 境界ちょうど（cutoff と同時刻）も含む。壊れたイベントは読み飛ばす。
pub fn count_recent_joins(events: &[HistoryEvent], now: f64, days: i64) -> usize {
    let cutoff = now - days as f64 * 86400.0;
    events
        .iter()
        .filter(|event| {
            if event.event != "joined" {
                return false;
            }
            match event.at.as_deref().and_then(parse_iso8601_utc) {
                Some(when) => when >= cutoff,
                None => false,
            }
        })
        .count()
}

/// スナップショットの入力（discord.py の Guild から写した値）。
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelInfo {
    pub id: i64,
    pub name: String,
    pub channel_type: i64,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoleInfo {
    pub id: i64,
    pub name: String,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberInfo {
    pub id: i64,
    /// display_name（無ければ name を呼び出し側で寄せる）。
    pub name: String,
    pub bot: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuildStructureInput {
    pub channels: Vec<ChannelInfo>,
    pub roles: Vec<RoleInfo>,
    pub members: Vec<MemberInfo>,
    /// guild.me（Bot 自身）。無ければ bot は None。
    pub me: Option<MemberInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IdName {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSnapshot {
    pub id: String,
    pub name: String,
    pub channel_type: i64,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoleSnapshot {
    pub id: String,
    pub name: String,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuildStructure {
    pub channels: Vec<ChannelSnapshot>,
    pub roles: Vec<RoleSnapshot>,
    pub bots: Vec<IdName>,
    pub bot: Option<IdName>,
}

/// _structure: ID・名前・種別・並び順だけの最小スナップショット。
/// チャンネルは (position, id) 昇順、ロールは position 降順→ id 昇順、
/// bots は id 昇順（原本の sort キーどおり）。
pub fn build_structure(input: &GuildStructureInput) -> GuildStructure {
    let mut channels: Vec<ChannelSnapshot> = input
        .channels
        .iter()
        .map(|c| ChannelSnapshot {
            id: c.id.to_string(),
            name: c.name.clone(),
            channel_type: c.channel_type,
            position: c.position,
        })
        .collect();
    channels.sort_by(|a, b| {
        a.position.cmp(&b.position).then_with(|| {
            a.id.parse::<i64>()
                .unwrap_or(0)
                .cmp(&b.id.parse::<i64>().unwrap_or(0))
        })
    });
    let mut roles: Vec<RoleSnapshot> = input
        .roles
        .iter()
        .map(|r| RoleSnapshot {
            id: r.id.to_string(),
            name: r.name.clone(),
            position: r.position,
        })
        .collect();
    roles.sort_by(|a, b| {
        b.position.cmp(&a.position).then_with(|| {
            a.id.parse::<i64>()
                .unwrap_or(0)
                .cmp(&b.id.parse::<i64>().unwrap_or(0))
        })
    });
    let mut bots: Vec<IdName> = input
        .members
        .iter()
        .filter(|m| m.bot)
        .map(|m| IdName {
            id: m.id.to_string(),
            name: m.name.clone(),
        })
        .collect();
    bots.sort_by_key(|b| b.id.parse::<i64>().unwrap_or(0));
    let bot = input.me.as_ref().map(|me| IdName {
        id: me.id.to_string(),
        name: me.name.clone(),
    });
    GuildStructure {
        channels,
        roles,
        bots,
        bot,
    }
}

/// _guild_value の組み立て（updated_at は呼び出し側が現在時刻を渡す）。
#[derive(Debug, Clone, PartialEq)]
pub struct GuildValue {
    pub name: String,
    pub member_count: i64,
    pub icon: Option<String>,
    pub updated_at: String,
    pub structure: GuildStructure,
}

pub fn build_guild_value(
    name: &str,
    member_count: i64,
    icon_key: Option<&str>,
    updated_at: &str,
    input: &GuildStructureInput,
) -> GuildValue {
    GuildValue {
        name: name.to_string(),
        member_count,
        icon: icon_key.map(str::to_string),
        updated_at: updated_at.to_string(),
        structure: build_structure(input),
    }
}

/// record_event の対象イベントか（"joined" / "removed" 以外は記録しない）。
pub fn is_recordable_event(event: &str) -> bool {
    matches!(event, "joined" | "removed")
}

/// 履歴のキー形式 "{at}:{guild_id}:{event}"。
pub fn history_key(at: &str, guild_id: i64, event: &str) -> String {
    format!("{at}:{guild_id}:{event}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(event: &str, at: Option<&str>) -> HistoryEvent {
        HistoryEvent {
            event: event.to_string(),
            at: at.map(str::to_string),
        }
    }

    #[test]
    fn recent_joins_counting() {
        // オラクル recent_joins: now=2026-12-04T12:00Z, days=30 → 3件
        // （境界の 2026-11-04T12:00:01 は内側、naive は UTC 解釈、壊れた
        // イベント・removed は数えない）
        let now = parse_iso8601_utc("2026-12-04T12:00:00+00:00").unwrap();
        let events = vec![
            ev("joined", Some("2026-12-03T12:00:00+00:00")),
            ev("joined", Some("2026-11-01T12:00:00+00:00")),
            ev("removed", Some("2026-12-03T12:00:00+00:00")),
            ev("joined", Some("2026-12-04T11:00:00")),
            ev("joined", Some("not-a-date")),
            ev("joined", None),
            ev("joined", Some("2026-11-04T12:00:01+00:00")),
        ];
        assert_eq!(count_recent_joins(&events, now, 30), 3);
        assert_eq!(count_recent_joins(&[], now, 30), 0);
        // ちょうど cutoff と同時刻も含む
        let boundary = vec![ev("joined", Some("2026-11-04T12:00:00+00:00"))];
        assert_eq!(count_recent_joins(&boundary, now, 30), 1);
        // オフセット付き（JST）は UTC に直して判定する
        let jst = vec![ev("joined", Some("2026-12-04T20:00:00+09:00"))];
        assert_eq!(count_recent_joins(&jst, now, 30), 1);
    }

    #[test]
    fn structure_sorting() {
        // オラクル structure: チャンネルは (position, id)、ロールは
        // (-position, id)、bots は bot のみ id 昇順・名前は display_name
        let input = GuildStructureInput {
            channels: vec![
                ChannelInfo {
                    id: 5,
                    name: "b".into(),
                    channel_type: 0,
                    position: 2,
                },
                ChannelInfo {
                    id: 3,
                    name: "a".into(),
                    channel_type: 0,
                    position: 2,
                },
                ChannelInfo {
                    id: 9,
                    name: "c".into(),
                    channel_type: 2,
                    position: 1,
                },
            ],
            roles: vec![
                RoleInfo {
                    id: 7,
                    name: "r1".into(),
                    position: 1,
                },
                RoleInfo {
                    id: 8,
                    name: "r2".into(),
                    position: 5,
                },
                RoleInfo {
                    id: 6,
                    name: "r3".into(),
                    position: 5,
                },
            ],
            members: vec![
                MemberInfo {
                    id: 100,
                    name: "Bot A".into(),
                    bot: true,
                },
                MemberInfo {
                    id: 50,
                    name: "Human".into(),
                    bot: false,
                },
                MemberInfo {
                    id: 30,
                    name: "botB".into(),
                    bot: true,
                },
            ],
            me: Some(MemberInfo {
                id: 999,
                name: "AGO".into(),
                bot: true,
            }),
        };
        let structure = build_structure(&input);
        assert_eq!(
            structure
                .channels
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            vec!["9", "3", "5"]
        );
        assert_eq!(
            structure
                .roles
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            vec!["6", "8", "7"]
        );
        assert_eq!(
            structure.bots,
            vec![
                IdName {
                    id: "30".into(),
                    name: "botB".into()
                },
                IdName {
                    id: "100".into(),
                    name: "Bot A".into()
                },
            ]
        );
        assert_eq!(
            structure.bot,
            Some(IdName {
                id: "999".into(),
                name: "AGO".into()
            })
        );
        let value = build_guild_value("TestGuild", 123, Some("iconkey123"), "T", &input);
        assert_eq!(value.member_count, 123);
        assert_eq!(value.icon.as_deref(), Some("iconkey123"));
    }

    #[test]
    fn event_and_key_helpers() {
        assert!(is_recordable_event("joined"));
        assert!(is_recordable_event("removed"));
        assert!(!is_recordable_event("updated"));
        assert_eq!(
            history_key("2026-12-04T00:00:00+00:00", 42, "joined"),
            "2026-12-04T00:00:00+00:00:42:joined"
        );
        assert_eq!(
            parse_iso8601_utc("2026-12-04T12:00:00.5Z"),
            Some(parse_iso8601_utc("2026-12-04T12:00:00+00:00").unwrap() + 0.5)
        );
        assert_eq!(parse_iso8601_utc("garbage"), None);
    }
}
