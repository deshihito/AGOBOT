//! サーバー対抗ランキング配線（原本: src/core/general/server_ranking/
//! ui.py + board.py + scoring.py、入口は src/core/general/entry.py の
//! dispatch_general の "server_ranking"）。
//!
//! 集計データの供給元はサーバー分析ストア（Python 版
//! ServerAnalyticsStore.all_guild_snapshots）。保存先ファイル
//! server_analytics.json（{"guilds": {gid: {"started_at", "days"}}}}）を
//! 読み取り専用で読み、ロジック側 GuildSnapshot へ変換する。
//! ランキング参加状態（オプトアウト）は guild_settings の
//! "server_analytics" セクションの ranking_optout（明示 True のみ除外）。
//!
//! 盤面は board.py 相当の PNG（共通レンダラ shared::leaderboard）で出し、
//! サーバーアイコンをアバター欄に描く。盤面フォントが読めない環境では
//! テキスト Embed にフォールバックする。
//!
//! Python 版との差分:
//! - ハイライトは ui.py どおり自ギルドを highlight_guild_id に渡す。
//! - サーバー分析の収集側（メッセージ/VC の記録）は support runtime
//!   側で同じ server_analytics.json へ記録しており、本ファイルは
//!   その読み取り専用ビューとして接続済み。

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateAttachment, CreateButton,
    CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage, GuildId,
};

use super::econ::{disable_components, now_epoch};
use crate::features::game::board::load_board_font;
use crate::features::game::data_file;
use crate::features::{Context, Data, Error};
use crate::logic::general::server_ranking::{
    board_row_text, board_title, build_rows, paginate, period_label, rival_info, thousands, Date,
    DayActivity, GuildSnapshot, RankingRow, PAGE_SIZE,
};
use crate::logic::support::common::Json;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};
use crate::shared::image::TextFont;
use crate::shared::json_store::{DirtyFlush, JsonStore};
use crate::shared::leaderboard::{board_safe_name, render_leaderboard_png, BoardRow};

const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
const ANALYTICS_SECTION: &str = "server_analytics";
const ANALYTICS_FILE: &str = "server_analytics.json";
/// 盤面ファイル名（Python 版 ui.py の BOARD_FILENAME）。
pub const BOARD_FILENAME: &str = "server_ranking_board.png";
/// 盤面アクセント（Python 版 board.py の ACCENT）。
pub const ACCENT: (u8, u8, u8) = (32, 145, 178);

fn json_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(v)) => *v,
        Some(Json::Num(v)) => *v as i64,
        Some(Json::Bool(b)) => *b as i64,
        _ => 0,
    }
}

fn counter_map(value: Option<&Json>) -> BTreeMap<String, i64> {
    match value {
        Some(Json::Obj(pairs)) => pairs
            .iter()
            .map(|(key, value)| (key.clone(), json_i64(Some(value))))
            .collect(),
        _ => BTreeMap::new(),
    }
}

/// server_analytics.json の guilds から全ギルド分のスナップショットを読む。
/// ファイルが無い・壊れている場合は空（収集していないサーバーは載らない）。
pub fn load_snapshots() -> Vec<(String, GuildSnapshot)> {
    let store = JsonStore::load_with(
        data_file(ANALYTICS_FILE),
        DirtyFlush::new(1, Duration::from_secs(0)),
    );
    let Some(Json::Obj(guilds)) = store.state().get("guilds") else {
        return Vec::new();
    };
    guilds
        .iter()
        .map(|(gid, entry)| {
            let mut days = BTreeMap::new();
            if let Some(Json::Obj(raw_days)) = entry.get("days") {
                for (key, day) in raw_days {
                    days.insert(
                        key.clone(),
                        DayActivity {
                            messages: json_i64(day.get("messages")),
                            users: counter_map(day.get("users")),
                            vc_seconds: counter_map(day.get("vc_seconds")),
                        },
                    );
                }
            }
            (gid.clone(), GuildSnapshot { days })
        })
        .collect()
}

/// guild_settings の server_analytics セクションからランキングの
/// オプトアウト済みギルド ID（文字列）の一覧を返す。
pub fn opted_out_guilds(data: &Data) -> Vec<String> {
    data.guild_settings
        .all_raw_sections(ANALYTICS_SECTION)
        .into_iter()
        .filter(|(_, section)| matches!(section.get("ranking_optout"), Some(Json::Bool(true))))
        .map(|(gid, _)| gid)
        .collect()
}

/// JST の今日（ロジック側 Date）。
pub fn today_jst() -> Date {
    let text = super::econ::jst_date_string(now_epoch());
    Date::parse(&text).unwrap_or(Date {
        year: 1970,
        month: 1,
        day: 1,
    })
}

/// 現在のランキング行を集計する。
pub fn collect_rows(data: &Data, period: &str) -> Vec<RankingRow> {
    let snapshots = load_snapshots();
    let opted_out = opted_out_guilds(data);
    build_rows(&snapshots, period, today_jst(), &opted_out)
}

/// 自サーバーの順位テキスト（ui.py の _build_own_text 相当）。
pub fn own_text(rows: &[RankingRow], guild_id: i64, period: &str, opted_out: bool) -> String {
    let label = period_label(period);
    if opted_out {
        return "このサーバーはランキングに参加していません。参加に戻すには、サーバー管理者が /support の「サーバー分析」から設定を変更してください。"
            .to_string();
    }
    let Some(info) = rival_info(rows, guild_id) else {
        return format!(
            "このサーバーは{label}のランキングにまだ載っていません。活動データが集まると自動で載ります。"
        );
    };
    if info.above_guild_id.is_none() {
        return format!(
            "このサーバー: **{}位**（{} pt）— {label}の首位です。",
            info.rank,
            thousands(info.points)
        );
    }
    format!(
        "このサーバー: **{}位**（{} pt）。真上のサーバーまであと **{} pt**。",
        info.rank,
        thousands(info.points),
        thousands(info.gap)
    )
}

fn ranking_components(period: &str, page: usize, total_pages: usize) -> Vec<CreateActionRow> {
    let style = |active: bool| {
        if active {
            ButtonStyle::Primary
        } else {
            ButtonStyle::Secondary
        }
    };
    vec![
        CreateActionRow::Buttons(vec![
            CreateButton::new("server_ranking:today")
                .label("今日")
                .style(style(period == "today")),
            CreateButton::new("server_ranking:week")
                .label("7日")
                .style(style(period == "week")),
            CreateButton::new("server_ranking:month")
                .label("30日")
                .style(style(period == "month")),
            CreateButton::new("server_ranking:refresh")
                .label("更新")
                .style(ButtonStyle::Secondary),
        ]),
        CreateActionRow::Buttons(vec![
            CreateButton::new("server_ranking:prev")
                .label("◀")
                .style(ButtonStyle::Secondary)
                .disabled(page == 0),
            CreateButton::new("server_ranking:next")
                .label("▶")
                .style(ButtonStyle::Secondary)
                .disabled(page + 1 >= total_pages),
        ]),
    ]
}

async fn ranking_embed(
    http: &serenity::Context,
    rows: &[RankingRow],
    period: &str,
    page: usize,
    _guild_id: i64,
    own: &str,
) -> CreateEmbed {
    let (page_rows, _total_pages, _page) = paginate(rows, page as i64, PAGE_SIZE);
    let top_points = rows.first().map(|row| row.points).unwrap_or(0);
    let mut lines = vec![format!(
        "{}の活動量で競うサーバー同士のランキング（全{}サーバー）",
        period_label(period),
        rows.len()
    )];
    if page_rows.is_empty() {
        lines.push("（データがありません）".to_string());
    }
    for row in page_rows {
        let name = match GuildId::new(row.guild_id as u64)
            .to_partial_guild(http)
            .await
        {
            Ok(guild) => guild.name,
            Err(_) => format!("サーバー{}", row.guild_id),
        };
        let (value, sub, _bar) = board_row_text(row, top_points);
        lines.push(format!("{}. {} — {}\n　{}", row.rank, name, value, sub));
    }
    lines.push(own.to_string());
    CreateEmbed::new()
        .title(board_title(period))
        .description(lines.join("\n"))
        .color(0x2091B2)
}

/// 盤面1行を作る（board.py の BoardRow 組み立て相当）。
/// user_id 欄にはギルドIDを入れ、アバター欄にサーバーアイコンを描く。
fn server_board_row(
    font: &TextFont,
    row: &RankingRow,
    raw_name: &str,
    top_points: i64,
) -> BoardRow {
    let (value, sub, bar) = board_row_text(row, top_points);
    let name = board_safe_name(font, raw_name, "サーバー");
    let mut board_row = BoardRow::new(name, value)
        .with_user(row.guild_id as u64)
        .with_sub(sub);
    if let Some(bar) = bar {
        board_row = board_row.with_bar(bar);
    }
    board_row
}

/// サーバーアイコンの画像 bytes を取得する（board.py の _fetch_icon 相当。
/// 取れない場合は None = 頭文字プレースホルダ表示）。
async fn fetch_guild_icon(url: &str) -> Option<Vec<u8>> {
    let transport = ReqwestTransport;
    let request = HttpRequest::get(url.to_string()).timeout(Duration::from_secs(10));
    match transport.request(request).await {
        Ok(response) if response.status == 200 && !response.body.is_empty() => Some(response.body),
        _ => None,
    }
}

/// 盤面パネル（Embed＋任意の PNG 添付）を返す。盤面フォントが読めれば
/// board.py 相当の PNG 盤面、読めなければテキスト Embed（添付なし）。
async fn ranking_panel(
    http: &serenity::Context,
    rows: &[RankingRow],
    period: &str,
    page: usize,
    own: &str,
    highlight_guild_id: Option<u64>,
) -> (CreateEmbed, Option<CreateAttachment>) {
    let Some(font) = load_board_font() else {
        return (ranking_embed(http, rows, period, page, 0, own).await, None);
    };
    let (page_rows, total_pages, fixed_page) = paginate(rows, page as i64, PAGE_SIZE);
    let top_points = rows.first().map(|row| row.points).unwrap_or(0);
    let mut board_rows = Vec::new();
    let mut icons: HashMap<u64, Option<Vec<u8>>> = HashMap::new();
    for row in page_rows {
        let guild_id = row.guild_id as u64;
        let (raw_name, icon_url) = match GuildId::new(guild_id).to_partial_guild(http).await {
            Ok(guild) => (guild.name.clone(), guild.icon_url()),
            Err(_) => ("サーバー".to_string(), None),
        };
        let icon = match &icon_url {
            Some(url) => fetch_guild_icon(url).await,
            None => None,
        };
        icons.insert(guild_id, icon);
        board_rows.push(server_board_row(&font, row, &raw_name, top_points));
    }
    let png = render_leaderboard_png(
        &font,
        &board_title(period),
        &[(None, board_rows)],
        ACCENT,
        &format!("{}/{} ページ", fixed_page + 1, total_pages),
        fixed_page == 0,
        highlight_guild_id,
        &icons,
        "まだランキングに載っているサーバーがありません。",
        "server-ranking-board",
    );
    let description = format!(
        "{}の活動量で競うサーバー同士のランキング（全{}サーバー）\n{}",
        period_label(period),
        rows.len(),
        own
    );
    let embed = CreateEmbed::new()
        .title("サーバー対抗ランキング")
        .description(description)
        .color(0x2091B2)
        .image(format!("attachment://{BOARD_FILENAME}"));
    (
        embed,
        Some(CreateAttachment::bytes(png, BOARD_FILENAME.to_string())),
    )
}

/// /general パネルからの入口（dispatch 値: "server_ranking"）。
/// 公開表示・誰でも操作可（Python 版 ServerRankingView と同じ）。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    _owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0) as i64;
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let mut period = "today".to_string();
    let mut page: i64 = 0;
    let rows = collect_rows(data, &period);
    let opted_out = opted_out_guilds(data)
        .iter()
        .any(|gid| gid == &guild_id.to_string());
    let own = own_text(&rows, guild_id, &period, opted_out);
    let (_, total_pages, fixed) = paginate(&rows, page, PAGE_SIZE);
    page = fixed as i64;
    let (embed, file) = ranking_panel(
        http,
        &rows,
        &period,
        page as usize,
        &own,
        Some(guild_id as u64),
    )
    .await;
    let mut followup = serenity::CreateInteractionResponseFollowup::new()
        .embed(embed)
        .components(ranking_components(&period, page as usize, total_pages));
    if let Some(file) = file {
        followup = followup.add_file(file);
    }
    let message = interaction.create_followup(http, followup).await?;
    let shard = http.shard.clone();
    let mut stream = message
        .await_component_interactions(&shard)
        .timeout(PANEL_TIMEOUT)
        .stream();
    let mut rows = rows;
    while let Some(action) = stream.next().await {
        match action.data.custom_id.as_str() {
            "server_ranking:today" | "server_ranking:week" | "server_ranking:month" => {
                period = action
                    .data
                    .custom_id
                    .trim_start_matches("server_ranking:")
                    .to_string();
                page = 0;
                rows = collect_rows(data, &period);
            }
            "server_ranking:refresh" => {
                rows = collect_rows(data, &period);
            }
            "server_ranking:prev" => page = page.saturating_sub(1),
            "server_ranking:next" => page += 1,
            _ => continue,
        }
        let own = own_text(&rows, guild_id, &period, opted_out);
        let (_, total_pages, fixed) = paginate(&rows, page, PAGE_SIZE);
        page = fixed as i64;
        let (embed, file) = ranking_panel(
            http,
            &rows,
            &period,
            page as usize,
            &own,
            Some(guild_id as u64),
        )
        .await;
        let mut update = CreateInteractionResponseMessage::new()
            .embed(embed)
            .components(ranking_components(&period, page as usize, total_pages));
        if let Some(file) = file {
            update = update.add_file(file);
        }
        action
            .create_response(http, CreateInteractionResponse::UpdateMessage(update))
            .await?;
    }
    disable_components(http, &message).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(guild_id: i64, points: i64, rank: usize) -> RankingRow {
        RankingRow {
            guild_id,
            points,
            messages: points,
            vc_seconds: 0,
            actives: 1,
            rank,
        }
    }

    #[test]
    fn own_text_branches() {
        // find_row は圏外判定に使う（own_text の内部 rival_info と対）。
        use crate::logic::general::server_ranking::find_row;
        let rows = [row(100, 500, 1), row(200, 300, 2)];
        assert!(own_text(&rows, 100, "today", false).contains("首位"));
        let second = own_text(&rows, 200, "week", false);
        assert!(second.contains("2位") && second.contains("200 pt"));
        assert!(own_text(&rows, 999, "today", false).contains("まだ載っていません"));
        assert!(own_text(&rows, 100, "today", true).contains("参加していません"));
        assert!(find_row(&rows, 200).is_some());
    }

    #[test]
    fn snapshots_default_empty_without_file() {
        // テスト環境に server_analytics.json が無くても panic しない。
        let _ = load_snapshots();
    }

    /// shared/leaderboard.rs の tests と同じフォント解決（無ければ skip）。
    fn test_font() -> Option<TextFont> {
        use std::path::Path;
        if let Ok(path) = std::env::var("AGOBOT_TEST_FONT") {
            if let Some(font) = TextFont::load(Path::new(&path)) {
                return Some(font);
            }
        }
        TextFont::load_first(&[
            Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
            Path::new("font.ttf"),
        ])
    }

    #[test]
    fn server_board_rows_render_png() {
        let Some(font) = test_font() else { return };
        let rows = [row(100, 500, 1), row(200, 300, 2)];
        let top_points = rows.first().map(|row| row.points).unwrap_or(0);
        let board_rows: Vec<BoardRow> = rows
            .iter()
            .map(|row| server_board_row(&font, row, "テストサーバー", top_points))
            .collect();
        assert_eq!(board_rows[0].user_id, Some(100));
        assert_eq!(board_rows[0].value, "500 pt");
        assert_eq!(board_rows[0].bar, Some(1.0));
        assert_eq!(board_rows[1].bar, Some(0.6));
        let png = render_leaderboard_png(
            &font,
            &board_title("today"),
            &[(None, board_rows)],
            ACCENT,
            "1/1 ページ",
            true,
            None,
            &HashMap::new(),
            "まだランキングに載っているサーバーがありません。",
            "server-ranking-board-test",
        );
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!(img.width(), 1000);
        assert!(img.height() > 0);
        assert_eq!(BOARD_FILENAME, "server_ranking_board.png");
    }
}
