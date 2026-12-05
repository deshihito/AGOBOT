//! ランキングとステータス。
//!
//! 原本: deshihito/BOT web/app/ranking/page.tsx と web/app/status/page.tsx。
//! ランキングのタブ切替は原本どおりリンク（クエリパラメータ）で表現できるため
//! 全面サーバー描画する。ステータスのチャート類（StatusCharts）は
//! クライアント部品のため、サーバー描画ではバー/SVG の静的描画に置き換える。

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;

use super::{
    breadcrumbs_labels, esc, facts_strip, fmt_num, format_date_time, header_user, invite_button,
    render_page, PageMeta,
};
use crate::api::build_status::{load_build_status, BuildState};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::site::{
    is_bot_status_fresh, parse_bot_status_history, parse_bot_status_snapshot,
    parse_ranking_snapshot, rta_service_label, BotStatusHistory, PublicRankingSnapshot,
    RankingEntry, RtaEntry, ServerRankingEntry, BOT_STATUS_HISTORY_KEY, BOT_STATUS_KEY,
    BOT_STATUS_NAMESPACE, PUBLIC_RANKING_KEY, PUBLIC_RANKING_NAMESPACE, SERVER_PERIODS,
    SUPPORT_SERVER_URL,
};
use crate::AppState;

fn invite_cta_block() -> String {
    format!(
        "<div class=\"invite-cta-block\"><p>使いたいこと、全部このボットでいい。</p>{}</div>",
        invite_button("invite-button")
    )
}

async fn load_kv(state: &AppState, namespace: &str, key: &str) -> Option<serde_json::Value> {
    let client = state.bot_api.as_ref()?;
    client.kv_get(namespace, key).await.ok().flatten()
}

// ---------------------------------------------------------------- ランキング

#[derive(Debug, Deserialize)]
pub struct RankingParams {
    axis: Option<String>,
    order: Option<String>,
    speed: Option<String>,
    period: Option<String>,
}

struct Axis {
    key: &'static str,
    label: &'static str,
    natural: &'static str,
    value_label: &'static str,
}

const AXES: &[Axis] = &[
    Axis {
        key: "exp",
        label: "EXP総合",
        natural: "desc",
        value_label: "EXP",
    },
    Axis {
        key: "coin",
        label: "コイン保有",
        natural: "desc",
        value_label: "コイン",
    },
    Axis {
        key: "rta",
        label: "bump系RTA",
        natural: "asc",
        value_label: "タイム",
    },
    Axis {
        key: "servers",
        label: "サーバー対抗",
        natural: "desc",
        value_label: "pt",
    },
];

fn ranking_href(axis: &str, speed: &str, period: &str, order: Option<&str>) -> String {
    let mut params: Vec<String> = Vec::new();
    if axis != "exp" {
        params.push(format!("axis={axis}"));
    }
    if axis == "rta" {
        if speed != "fast" {
            params.push(format!("speed={speed}"));
        }
    } else if axis == "servers" {
        if period != "today" {
            params.push(format!("period={period}"));
        }
    } else if let Some(order) = order {
        params.push(format!("order={order}"));
    }
    if params.is_empty() {
        "/ranking".to_string()
    } else {
        format!("/ranking?{}", params.join("&"))
    }
}

fn format_vc(seconds: i64) -> String {
    let total_minutes = (seconds.max(0)) / 60;
    let hours = total_minutes / 60;
    let minutes = total_minutes % 60;
    if hours > 0 {
        format!("{hours}時間{minutes}分")
    } else {
        format!("{minutes}分")
    }
}

fn format_plain_value(axis: &str, entry: &RankingEntry) -> String {
    if axis == "coin" {
        format!("{} AGO", fmt_num(entry.value))
    } else {
        fmt_num(entry.value)
    }
}

fn format_rta_value(entry: &RtaEntry) -> String {
    format!("{:.2}秒", entry.value as f64 / 1000.0)
}

/// GET /ranking （原本: app/ranking/page.tsx）
pub async fn ranking_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<RankingParams>,
) -> Response {
    // 旧リンク互換: axis=bump / axis=up は bump系RTA として読む（原本どおり）。
    let axis_param = match params.axis.as_deref() {
        Some("bump") | Some("up") => Some("rta"),
        other => other,
    };
    let active = AXES
        .iter()
        .find(|a| Some(a.key) == axis_param)
        .unwrap_or(&AXES[0]);
    let chosen_order: Option<&str> = match params.order.as_deref() {
        Some(o @ ("asc" | "desc")) => Some(o),
        _ => None,
    };
    let effective_order = chosen_order.unwrap_or(active.natural);
    let speed = if params.speed.as_deref() == Some("slow") {
        "slow"
    } else {
        "fast"
    };
    let period = params
        .period
        .as_deref()
        .filter(|p| matches!(*p, "week" | "month"))
        .unwrap_or("today");

    let snapshot: Option<PublicRankingSnapshot> =
        match load_kv(&state, PUBLIC_RANKING_NAMESPACE, PUBLIC_RANKING_KEY).await {
            Some(raw) => parse_ranking_snapshot(&raw),
            None => None,
        };

    let mut body = String::new();
    body.push_str(&breadcrumbs_labels(&[("ランキング", None)]));
    body.push_str("<h1>ランキング</h1>");
    body.push_str(&facts_strip(
        &[
            ("集計範囲", "全サーバー横断".to_string()),
            ("種類", "EXP・コイン・bump系RTA・サーバー対抗".to_string()),
            ("更新", "1時間ごと".to_string()),
            ("表示件数", "各ボード上位50件".to_string()),
        ],
        "ランキングの判断材料",
    ));
    body.push_str("<div class=\"ranking-tabs\" role=\"tablist\" aria-label=\"ランキングの種類\">");
    for axis in AXES {
        let href = ranking_href(axis.key, speed, period, chosen_order);
        let class = if axis.key == active.key {
            "ranking-tab active"
        } else {
            "ranking-tab"
        };
        body.push_str(&format!(
            "<a href=\"{}\" class=\"{}\" role=\"tab\" aria-selected=\"{}\">{}</a>",
            esc(&href),
            class,
            axis.key == active.key,
            axis.label
        ));
    }
    body.push_str("</div>");

    match &snapshot {
        None => {
            body.push_str(
                "<div class=\"simple-panel\"><p>ランキングはまだ準備中です。集計が終わり次第、ここに表示されます。</p>\
<p><a href=\"/\">トップへ戻る</a></p></div>",
            );
        }
        Some(snapshot) if active.key == "servers" => {
            body.push_str("<div class=\"ranking-tabs\" role=\"group\" aria-label=\"集計期間\"><span class=\"muted\">期間：</span>");
            for p in SERVER_PERIODS {
                let class = if period == p.key {
                    "ranking-tab active"
                } else {
                    "ranking-tab"
                };
                body.push_str(&format!(
                    "<a href=\"{}\" class=\"{}\" aria-pressed=\"{}\">{}</a>",
                    esc(&ranking_href("servers", speed, p.key, chosen_order)),
                    class,
                    period == p.key,
                    p.label
                ));
            }
            body.push_str("</div>");
            let entries: &[ServerRankingEntry] = match period {
                "week" => &snapshot.servers.week,
                "month" => &snapshot.servers.month,
                _ => &snapshot.servers.today,
            };
            body.push_str(
                "<table class=\"ranking-table\"><thead><tr><th scope=\"col\">順位</th>\
<th scope=\"col\">サーバー</th><th scope=\"col\">pt</th><th scope=\"col\">活動人数</th>\
<th scope=\"col\">発言数</th><th scope=\"col\">VC時間</th></tr></thead><tbody>",
            );
            for (i, entry) in entries.iter().enumerate() {
                let icon = match &entry.icon {
                    Some(url) => format!(
                        "<img src=\"{}\" alt=\"\" width=\"24\" height=\"24\" style=\"border-radius:50%;vertical-align:middle;margin-right:8px\" />",
                        esc(url)
                    ),
                    None => String::new(),
                };
                let name = if entry.name.is_empty() {
                    "（名前を取得できませんでした）"
                } else {
                    &entry.name
                };
                body.push_str(&format!(
                    "<tr><td>{}</td><td>{}{}</td><td>{}</td><td>{}人</td><td>{}</td><td>{}</td></tr>",
                    i + 1,
                    icon,
                    esc(name),
                    fmt_num(entry.points),
                    fmt_num(entry.actives),
                    fmt_num(entry.messages),
                    format_vc(entry.vc_seconds)
                ));
            }
            body.push_str("</tbody></table>");
            if entries.is_empty() {
                body.push_str(
                    "<p class=\"muted\">まだこのボードに載っているサーバーがありません。</p>",
                );
            }
            body.push_str(&format!(
                "<p class=\"muted\">最終更新：{}</p>",
                esc(&format_date_time(&snapshot.updated_at))
            ));
        }
        Some(snapshot) if active.key == "rta" => {
            body.push_str("<div class=\"ranking-tabs\" role=\"group\" aria-label=\"最速か最遅か\"><span class=\"muted\">記録：</span>");
            for (key, label) in [("fast", "最速"), ("slow", "最遅")] {
                let class = if speed == key {
                    "ranking-tab active"
                } else {
                    "ranking-tab"
                };
                body.push_str(&format!(
                    "<a href=\"{}\" class=\"{}\" aria-pressed=\"{}\">{}</a>",
                    esc(&ranking_href("rta", key, period, chosen_order)),
                    class,
                    speed == key,
                    label
                ));
            }
            body.push_str("</div>");
            let entries: &[RtaEntry] = if speed == "slow" {
                &snapshot.rta.slow
            } else {
                &snapshot.rta.fast
            };
            body.push_str(
                "<table class=\"ranking-table\"><thead><tr><th scope=\"col\">順位</th>\
<th scope=\"col\">ユーザー</th><th scope=\"col\">サービス</th><th scope=\"col\">タイム</th>\
<th scope=\"col\">記録日時</th></tr></thead><tbody>",
            );
            for (i, entry) in entries.iter().enumerate() {
                let name = if entry.name.is_empty() {
                    "（名前を取得できませんでした）"
                } else {
                    &entry.name
                };
                let service = entry
                    .service
                    .as_deref()
                    .and_then(rta_service_label)
                    .or(entry.service.as_deref())
                    .unwrap_or("—");
                let at = entry
                    .at
                    .as_deref()
                    .map(format_date_time)
                    .unwrap_or_else(|| "—".to_string());
                body.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    i + 1,
                    esc(name),
                    esc(service),
                    format_rta_value(entry),
                    esc(&at)
                ));
            }
            body.push_str("</tbody></table>");
            if entries.is_empty() {
                body.push_str(
                    "<p class=\"muted\">まだこのボードに載っている記録がありません。</p>",
                );
            }
            body.push_str(&format!(
                "<p class=\"muted\">最終更新：{}</p>",
                esc(&format_date_time(&snapshot.updated_at))
            ));
        }
        Some(snapshot) => {
            body.push_str("<div class=\"ranking-tabs\" role=\"group\" aria-label=\"並び順\"><span class=\"muted\">並び順：</span>");
            for (key, label) in [("asc", "昇順"), ("desc", "降順")] {
                let class = if effective_order == key {
                    "ranking-tab active"
                } else {
                    "ranking-tab"
                };
                body.push_str(&format!(
                    "<a href=\"{}\" class=\"{}\" aria-pressed=\"{}\">{}</a>",
                    esc(&ranking_href(active.key, speed, period, Some(key))),
                    class,
                    effective_order == key,
                    label
                ));
            }
            body.push_str("</div>");
            let mut entries: Vec<RankingEntry> = if active.key == "coin" {
                snapshot.coin.clone()
            } else {
                snapshot.exp.clone()
            };
            if effective_order != active.natural {
                entries.reverse();
            }
            body.push_str("<table class=\"ranking-table\"><thead><tr><th scope=\"col\">順位</th><th scope=\"col\">ユーザー</th>");
            if active.key == "exp" {
                body.push_str("<th scope=\"col\">レベル</th>");
            }
            body.push_str(&format!(
                "<th scope=\"col\">{}</th></tr></thead><tbody>",
                active.value_label
            ));
            for (i, entry) in entries.iter().enumerate() {
                let name = if entry.name.is_empty() {
                    "（名前を取得できませんでした）"
                } else {
                    &entry.name
                };
                body.push_str(&format!("<tr><td>{}</td><td>{}</td>", i + 1, esc(name)));
                if active.key == "exp" {
                    let level = entry.level.map(fmt_num).unwrap_or_else(|| "—".to_string());
                    body.push_str(&format!("<td>{level}</td>"));
                }
                body.push_str(&format!(
                    "<td>{}</td></tr>",
                    format_plain_value(active.key, entry)
                ));
            }
            body.push_str("</tbody></table>");
            if entries.is_empty() {
                body.push_str("<p class=\"muted\">まだランキングに載っている人がいません。</p>");
            }
            body.push_str(&format!(
                "<p class=\"muted\">最終更新：{}</p>",
                esc(&format_date_time(&snapshot.updated_at))
            ));
        }
    }
    body.push_str(&invite_cta_block());

    let meta = PageMeta {
        title: Some("ランキング".to_string()),
        description: Some("AGOBOTのランキング。経験値・コイン保有と、bump系RTA（DISBOARD bump・Dis速 up・鯖ちゃんねる・TakasumiBOT・Dicoall・Discord Cafe・SharkBot・DiscordServers.io・DISCOM）の全サーバー記録を、サービス種類別のエントリで1つのボードにまとめて表示します。サーバー同士の活動量で競うサーバー対抗ランキングもあります。".to_string()),
        canonical: Some("/ranking".to_string()),
        ..Default::default()
    };
    render_page(
        &state,
        "/ranking",
        &meta,
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

// ---------------------------------------------------------------- ステータス

const SAMPLES_PER_DAY: i64 = 288;

/// JST の日付キー（今日から遡って count 日分、古い順）。
fn last_jst_dates(now_ms: i64, count: i64) -> Vec<String> {
    let jst = now_ms + 9 * 3_600_000;
    let today_days = jst.div_euclid(86_400_000);
    (0..count)
        .rev()
        .map(|i| {
            let (y, m, d) = crate::weblib::civil_from_days(today_days - i);
            format!("{y:04}-{m:02}-{d:02}")
        })
        .collect()
}

/// JST の時間キー（現在の時間から遡って count 件、古い順）。
fn last_jst_hour_keys(now_ms: i64, count: i64) -> Vec<String> {
    let jst = now_ms + 9 * 3_600_000;
    let days = jst.div_euclid(86_400_000);
    let hour = jst.rem_euclid(86_400_000) / 3_600_000;
    (0..count)
        .rev()
        .map(|i| {
            let total = days * 24 + hour - i;
            let (y, m, d) = crate::weblib::civil_from_days(total.div_euclid(24));
            format!("{y:04}-{m:02}-{d:02}T{:02}", total.rem_euclid(24))
        })
        .collect()
}

fn expected_samples(date: &str, today: &str, now_ms: i64) -> i64 {
    if date != today {
        return SAMPLES_PER_DAY;
    }
    let jst = now_ms + 9 * 3_600_000;
    let elapsed_minutes = jst.rem_euclid(86_400_000) / 60_000;
    SAMPLES_PER_DAY.min((elapsed_minutes / 5).max(1))
}

fn format_uptime(started_at: Option<&str>, now_ms: i64) -> String {
    let Some(started_at) = started_at else {
        return "—".to_string();
    };
    let Some(start_ms) = crate::weblib::parse_iso8601_ms(started_at) else {
        return "—".to_string();
    };
    let total_minutes = ((now_ms - start_ms) / 60_000).max(0);
    let days = total_minutes / 1440;
    let hours = (total_minutes % 1440) / 60;
    let minutes = total_minutes % 60;
    if days > 0 {
        format!("{days}日 {hours}時間")
    } else if hours > 0 {
        format!("{hours}時間 {minutes}分")
    } else {
        format!("{minutes}分")
    }
}

/// JSON を script タグへ埋める（`</script>` の混入だけを避ける）。
fn json_for_script(value: &serde_json::Value) -> String {
    value.to_string().replace("</", "<\\/")
}

/// 系列グラフの静的 SVG（原本 InteractiveSeriesChart のサーバー描画）。
fn series_svg(points: &[(String, i64)], color: &str, label: &str) -> String {
    // 原本 StatusCharts.tsx の InteractiveSeriesChart:
    // 560x140・pad 8・min-max 正規化・面ポリゴン（opacity 0.14）・最終点の丸・
    // chart-wrap + status-chart clickable。クリック選択は WASM が担い、
    // 点データは JSON で渡す。
    let width = 560.0f64;
    let height = 140.0f64;
    let pad = 8.0f64;
    let max = points.iter().map(|(_, v)| *v).max().unwrap_or(0) as f64;
    let min = points.iter().map(|(_, v)| *v).min().unwrap_or(0) as f64;
    let range = if max - min == 0.0 { 1.0 } else { max - min };
    let step_x = if points.len() > 1 {
        (width - pad * 2.0) / (points.len() - 1) as f64
    } else {
        0.0
    };
    let coords: Vec<(f64, f64)> = points
        .iter()
        .enumerate()
        .map(|(i, (_, v))| {
            (
                pad + i as f64 * step_x,
                height - pad - ((*v as f64 - min) / range) * (height - pad * 2.0),
            )
        })
        .collect();
    let line = coords
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");
    let (last_x, last_y) = coords.last().copied().unwrap_or((pad, height - pad));
    let area = format!(
        "{},{} {} {},{}",
        fmt_svg_num(pad),
        fmt_svg_num(height - pad),
        line,
        fmt_svg_num(pad + points.len().saturating_sub(1) as f64 * step_x),
        fmt_svg_num(height - pad)
    );
    let points_json = serde_json::json!(points
        .iter()
        .map(|(label, value)| serde_json::json!({"label": label, "value": value}))
        .collect::<Vec<_>>());
    format!(
        "<div class=\"chart-wrap\" data-chart=\"series\" data-color=\"{}\"><svg viewBox=\"0 0 560 140\" class=\"status-chart clickable\" role=\"img\" aria-label=\"{}\">\
<polygon points=\"{}\" fill=\"{}\" opacity=\"0.14\" />\
<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" />\
<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3.5\" fill=\"{}\" /></svg>\
<script type=\"application/json\" class=\"chart-points\">{}</script></div>",
        esc(color),
        esc(label),
        area,
        color,
        line,
        color,
        last_x,
        last_y,
        color,
        json_for_script(&points_json)
    )
}

/// SVG 座標の数値表記（原本 React の数値レンダリング相当: 整数は整数のまま）。
fn fmt_svg_num(value: f64) -> String {
    if (value - value.round()).abs() < 0.001 {
        format!("{}", value.round() as i64)
    } else {
        let text = format!("{value:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// GET /status （原本: app/status/page.tsx）
pub async fn status_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let now_ms = unix_ms_now();
    let snapshot = match load_kv(&state, BOT_STATUS_NAMESPACE, BOT_STATUS_KEY).await {
        Some(raw) => parse_bot_status_snapshot(&raw),
        None => None,
    };
    let history: Option<BotStatusHistory> =
        match load_kv(&state, BOT_STATUS_NAMESPACE, BOT_STATUS_HISTORY_KEY).await {
            Some(raw) => parse_bot_status_history(&raw),
            None => None,
        };
    let build_status = load_build_status(&state.config.build_status_path);

    let mut body = String::new();
    body.push_str(&breadcrumbs_labels(&[("ステータス", None)]));
    body.push_str("<h1>ステータス</h1>");
    body.push_str("<p class=\"muted\">AGOBOT の稼働状況です。Bot が5分ごとに書き出す情報を表示しています。</p>");

    match &snapshot {
        None => {
            body.push_str(
                "<div class=\"simple-panel\"><p>ステータス情報を取得できませんでした。時間をおいて再度ご確認ください。</p>\
<p><a href=\"/\">トップへ戻る</a></p></div>",
            );
        }
        Some(snapshot) => {
            let fresh = is_bot_status_fresh(snapshot, now_ms);
            body.push_str(&format!(
                "<div class=\"{}\" role=\"status\"><span class=\"status-dot\" aria-hidden=\"true\"></span><div>\
<p class=\"status-banner-title\">{}</p><p class=\"status-banner-note\">{}</p></div></div>",
                if fresh { "status-banner ok" } else { "status-banner warn" },
                if fresh { "正常に稼働しています" } else { "ステータス情報が古くなっています" },
                if fresh {
                    "現在、すべての機能が利用できます。"
                } else {
                    "Bot が停止・再起動中か、情報の書き出しが遅れている可能性があります。"
                }
            ));
            let latency = snapshot
                .latency_ms
                .map(|v| format!("{} ms", fmt_num(v)))
                .unwrap_or_else(|| "—".to_string());
            let started = snapshot
                .started_at
                .as_deref()
                .map(format_date_time)
                .unwrap_or_else(|| "—".to_string());
            body.push_str(&format!(
                "<table class=\"status-table\"><tbody>\
<tr><th scope=\"row\">導入サーバー数</th><td>{}</td></tr>\
<tr><th scope=\"row\">メンバー数（概算）</th><td>{}</td></tr>\
<tr><th scope=\"row\">応答速度</th><td>{}</td></tr>\
<tr><th scope=\"row\">稼働時間</th><td>{}</td></tr>\
<tr><th scope=\"row\">起動日時</th><td>{}</td></tr>\
<tr><th scope=\"row\">最終更新</th><td>{}</td></tr>\
</tbody></table>",
                fmt_num(snapshot.guild_count),
                fmt_num(snapshot.member_count),
                latency,
                format_uptime(snapshot.started_at.as_deref(), now_ms),
                esc(&started),
                esc(&format_date_time(&snapshot.updated_at))
            ));

            match &history {
                None => {
                    body.push_str("<p class=\"quiet-note\">稼働率と推移グラフの履歴は収集中です。Bot の書き出しが続くと、ここに表示されます。</p>");
                }
                Some(history) => {
                    let dates = last_jst_dates(now_ms, 30);
                    let today = dates.last().cloned().unwrap_or_default();
                    let by_date: BTreeMap<&str, &crate::weblib::site::BotStatusDay> =
                        history.days.iter().map(|d| (d.date.as_str(), d)).collect();
                    // 原本 InteractiveUptime の構造: chart-wrap > uptime-bars
                    // （ボタン列・高さは CSS 固定）+ uptime-caption。選択と
                    // ポップアップは WASM が担い、データは JSON で渡す。
                    let mut bars = String::new();
                    let mut items_json: Vec<serde_json::Value> = Vec::new();
                    let mut recorded: Vec<f64> = Vec::new();
                    for date in &dates {
                        let expected = expected_samples(date, &today, now_ms);
                        let day = by_date.get(date.as_str());
                        let ratio = day.map(|day| (day.samples as f64 / expected as f64).min(1.0));
                        if let Some(r) = ratio {
                            recorded.push(r);
                        }
                        let class = match ratio {
                            None => "uptime-bar none",
                            Some(r) if r >= 0.99 => "uptime-bar",
                            Some(r) if r >= 0.5 => "uptime-bar warn",
                            Some(_) => "uptime-bar low",
                        };
                        let title = match ratio {
                            Some(r) => format!("{date}: 稼働率 {:.1}%", r * 100.0),
                            None => format!("{date}: 記録なし"),
                        };
                        bars.push_str(&format!(
                            "<button type=\"button\" class=\"{class}\" title=\"{}\"></button>",
                            esc(&title)
                        ));
                        items_json.push(serde_json::json!({
                            "date": date,
                            "ratio": ratio,
                            "samples": day.map(|day| day.samples),
                            "expected": expected,
                        }));
                    }
                    let uptime_pct = if recorded.is_empty() {
                        None
                    } else {
                        Some(recorded.iter().sum::<f64>() / recorded.len() as f64 * 100.0)
                    };
                    let uptime_data = serde_json::json!({
                        "items": items_json,
                        "pct": uptime_pct,
                        "recordedDays": recorded.len(),
                    });
                    body.push_str(&format!(
                        "<section class=\"status-section\" aria-label=\"稼働率\">\
<div class=\"uptime-head\"><h2>AGOBOT</h2><span class=\"{}\">{}</span></div>\
<div class=\"chart-wrap\" data-chart=\"uptime\">\
<div class=\"uptime-bars\">{bars}</div>\
<div class=\"uptime-caption\"><span>30日前</span>\
<button type=\"button\" class=\"uptime-pct\">{}</button><span>今日</span></div>\
<script type=\"application/json\" class=\"uptime-data\">{}</script>\
</div></section>",
                        if fresh {
                            "uptime-state"
                        } else {
                            "uptime-state stale"
                        },
                        if fresh {
                            "正常稼働中"
                        } else {
                            "情報が古い"
                        },
                        uptime_pct
                            .map(|p| format!("{p:.1} % uptime"))
                            .unwrap_or_else(|| "—".to_string()),
                        json_for_script(&uptime_data)
                    ));

                    // 推移グラフ（ユーザー数・サーバー数）。
                    let days = &history.days;
                    body.push_str("<div class=\"chart-grid\">");
                    for (title, color, pick) in [
                        ("ユーザー数", "#2f9e44", 0usize),
                        ("サーバー数", "#1971c2", 1usize),
                    ] {
                        let last_value =
                            days.last()
                                .map(|d| if pick == 0 { d.users } else { d.guilds });
                        body.push_str(&format!(
                            "<section class=\"chart-card\" aria-label=\"{}の推移\"><h2>{}</h2>\
<p class=\"chart-value\">{}</p>",
                            title,
                            title,
                            last_value.map(fmt_num).unwrap_or_else(|| "—".to_string())
                        ));
                        if days.len() >= 2 {
                            let points: Vec<(String, i64)> = days
                                .iter()
                                .map(|d| {
                                    (d.date.clone(), if pick == 0 { d.users } else { d.guilds })
                                })
                                .collect();
                            body.push_str(&series_svg(
                                &points,
                                color,
                                &format!("{title}の推移グラフ"),
                            ));
                            let first = days.first().unwrap().date.clone();
                            let last = days.last().unwrap().date.clone();
                            let short = |d: &str| d.get(5..).unwrap_or(d).replace('-', "/");
                            body.push_str(&format!(
                                "<div class=\"chart-range\"><span>{}</span><span>{}</span></div>",
                                short(&first),
                                short(&last)
                            ));
                        } else {
                            body.push_str("<p class=\"muted\">データを収集中です。</p>");
                        }
                        body.push_str("</section>");
                    }
                    body.push_str("</div>");

                    // 1時間ごとの実行数。
                    let hour_keys = last_jst_hour_keys(now_ms, 24);
                    let counts: BTreeMap<&str, i64> = history
                        .cmd_hours
                        .iter()
                        .map(|e| (e.hour.as_str(), e.count))
                        .collect();
                    let points: Vec<(String, i64)> = hour_keys
                        .iter()
                        .map(|key| {
                            let label = format!(
                                "{} {}時",
                                key.get(5..10).unwrap_or(""),
                                key.get(11..13).unwrap_or("")
                            );
                            (label, counts.get(key.as_str()).copied().unwrap_or(0))
                        })
                        .collect();
                    let total: i64 = points.iter().map(|(_, v)| *v).sum();
                    let max = points.iter().map(|(_, v)| *v).max().unwrap_or(0).max(1);
                    // 原本 InteractiveHoursChart の静的描画版: 560x140・gap 2・
                    // バー高 = max(1, value/max * 124)・rx 2・fill #2f9e44。
                    // クリック選択（選択色 #1f7a33）はクライアント処理の担当。
                    let gap = 2.0f64;
                    let bar_width = (560.0 - gap * points.len().saturating_sub(1) as f64)
                        / points.len().max(1) as f64;
                    let mut hour_rects = String::new();
                    for (index, (label, value)) in points.iter().enumerate() {
                        let bar_height = (*value as f64 / max as f64 * 124.0).max(1.0);
                        hour_rects.push_str(&format!(
                            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"2\" fill=\"#2f9e44\">\
<title>{}: {}回</title></rect>",
                            fmt_svg_num(index as f64 * (bar_width + gap)),
                            fmt_svg_num(140.0 - bar_height),
                            fmt_svg_num(bar_width),
                            fmt_svg_num(bar_height),
                            esc(label),
                            value
                        ));
                    }
                    let points_json = serde_json::json!(points
                        .iter()
                        .map(|(label, value)| {
                            serde_json::json!({"label": label, "value": value})
                        })
                        .collect::<Vec<_>>());
                    body.push_str(&format!(
                        "<section class=\"status-section\" aria-label=\"1時間ごとの実行数\">\
<div class=\"uptime-head\"><h2>1時間ごとの実行数（直近24時間）</h2>\
<span class=\"muted\">合計 {} 回</span></div>\
<div class=\"chart-wrap\" data-chart=\"hours\"><svg viewBox=\"0 0 560 140\" class=\"status-chart clickable\" role=\"img\" aria-label=\"直近24時間の1時間ごとの実行数\">{hour_rects}</svg>\
<script type=\"application/json\" class=\"chart-points\">{}</script></div>\
<div class=\"chart-range\"><span>{}</span><span>コマンドとアクションの合計</span><span>{}</span></div></section>",
                        fmt_num(total),
                        json_for_script(&points_json),
                        esc(&points.first().map(|(l, _)| l.clone()).unwrap_or_default()),
                        esc(&points.last().map(|(l, _)| l.clone()).unwrap_or_default())
                    ));
                }
            }
            body.push_str(&format!(
                "<p class=\"quiet-note\">障害や不具合の報告は<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">サポートサーバー</a>へお願いします。</p>",
                esc(SUPPORT_SERVER_URL)
            ));
        }
    }

    if let Some(build) = &build_status {
        let (state_class, state_label) = match build.state {
            BuildState::Deployed => ("uptime-state", "反映済み".to_string()),
            BuildState::Failed => ("uptime-state stale", "ビルド失敗".to_string()),
            BuildState::Building => {
                let started_ms = crate::weblib::parse_iso8601_ms(&build.started_at);
                let active = started_ms
                    .map(|ms| now_ms - ms <= 30 * 60 * 1000)
                    .unwrap_or(false);
                (
                    "uptime-state stale",
                    if active {
                        "ビルド中".to_string()
                    } else {
                        "ビルド中（情報が古い）".to_string()
                    },
                )
            }
        };
        let prs = if build.prs.is_empty() {
            "—".to_string()
        } else {
            build
                .prs
                .iter()
                .map(|pr| {
                    format!(
                        "<a href=\"https://github.com/deshihito/BOT/pull/{}\" target=\"_blank\" rel=\"noreferrer\">#{}</a>",
                        pr.number, pr.number
                    )
                })
                .collect::<Vec<_>>()
                .join("・")
        };
        let title_row = build
            .prs
            .iter()
            .find(|pr| !pr.title.is_empty())
            .map(|pr| {
                format!(
                    "<tr><th scope=\"row\">タイトル</th><td>{}</td></tr>",
                    esc(&pr.title)
                )
            })
            .unwrap_or_default();
        let commit = if build.commit.is_empty() {
            "—".to_string()
        } else {
            build.commit.chars().take(7).collect()
        };
        let finished_row = build
            .finished_at
            .as_deref()
            .map(|at| {
                format!(
                    "<tr><th scope=\"row\">完了</th><td>{}</td></tr>",
                    esc(&format_date_time(at))
                )
            })
            .unwrap_or_default();
        body.push_str(&format!(
            "<section class=\"status-section\" aria-label=\"Webデプロイ\">\
<div class=\"uptime-head\"><h2>Webデプロイ</h2><span class=\"{state_class}\">{state_label}</span></div>\
<table class=\"status-table\"><tbody>\
<tr><th scope=\"row\">対象PR</th><td>{prs}</td></tr>{title_row}\
<tr><th scope=\"row\">コミット</th><td>{}</td></tr>\
<tr><th scope=\"row\">ビルド開始</th><td>{}</td></tr>{finished_row}\
</tbody></table></section>",
            esc(&commit),
            esc(&format_date_time(&build.started_at))
        ));
    }
    body.push_str(&invite_cta_block());

    let meta = PageMeta {
        title: Some("ステータス".to_string()),
        description: Some(
            "AGOBOTの稼働状況（導入サーバー数・メンバー数・応答速度・稼働時間）を表示します。"
                .to_string(),
        ),
        canonical: Some("/status".to_string()),
        ..Default::default()
    };
    render_page(
        &state,
        "/status",
        &meta,
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vc_format() {
        assert_eq!(format_vc(0), "0分");
        assert_eq!(format_vc(3600), "1時間0分");
        assert_eq!(format_vc(3661), "1時間1分");
    }

    #[test]
    fn jst_keys() {
        // 2026-12-04T03:00:00Z = JST 12:00。
        let ms = crate::weblib::parse_iso8601_ms("2026-12-04T03:00:00Z").unwrap();
        let dates = last_jst_dates(ms, 3);
        assert_eq!(dates, vec!["2026-12-02", "2026-12-03", "2026-12-04"]);
        let hours = last_jst_hour_keys(ms, 3);
        assert_eq!(
            hours,
            vec!["2026-12-04T10", "2026-12-04T11", "2026-12-04T12"]
        );
    }

    #[test]
    fn ranking_href_rules() {
        assert_eq!(ranking_href("exp", "fast", "today", None), "/ranking");
        assert_eq!(
            ranking_href("rta", "slow", "today", None),
            "/ranking?axis=rta&speed=slow"
        );
        assert_eq!(
            ranking_href("servers", "fast", "week", None),
            "/ranking?axis=servers&period=week"
        );
        assert_eq!(
            ranking_href("coin", "fast", "today", Some("asc")),
            "/ranking?axis=coin&order=asc"
        );
    }
}
