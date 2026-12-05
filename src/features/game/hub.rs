//! /game ハブの Discord 配線。
//! 元: core/game/hub/cog.py（GameHub Cog）
//!
//! /game スラッシュコマンドでゲーム一覧パネルを出し、ジャンル絞り込み→
//! ゲーム詳細→「募集する」で各ゲームの start_from_hub を呼ぶ。
//! パネルの送信/更新は Python 版どおり Components V2
//! （PanelLayoutView 形、shared::cv2 経由）。
//! ランキング（サーバーランキング・今月のゲーム王）は party_ranking /
//! elo のメモリ集計をテキスト Embed で出す。
//!
//! game_restore の復旧もここが担う: 起動時に保存スナップショットを
//! 棚卸しし、神経衰弱と盤面ゲーム（五目並べ・四目並べ・オセロ）は
//! ステップ駆動で再開する（[`restore_on_startup`] /
//! [`handle_restored_component`]）。復旧できないエントリ（チャンネル
//! 消滅・状態の破損）は Python 版どおり掃除する。復旧ドライバの無い
//! ゲームの有効なエントリは残す（将来のドライバが拾えるように）。
//!
//! prison は逮捕の発生源（circulation の steal 判定）と脱獄 UI
//! （money_panel）が未配線のため、このバッチでは Data 側の読み込み
//! （features::load_prison_store）と永続化ヘルパー（[`save_prison`] /
//! [`jailbreak_message`]）までを配線する。逮捕ブロック自体は
//! janken 等の既存配線が prison_block 経由で既に参照している。
//!
//! 既知の差分（Python 版との違い）:
//! - ハブは Python 版では永続 View だが、ここでは /game の応答への
//!   コレクタで回す。ゲームを開始するとハブは閉じる（Python 版は
//!   ハブとゲームが並行して残る）。
//! - ランキング表示は PNG ではなくテキスト Embed で、表示名は
//!   メンション（Python 版は PNG＋ユーザー名）。
//! - パネルワープ（core/panel_warps）は未配線のため、ハブに
//!   ワープボタンを出さない。
//! - 大富豪のルール選択・花札の対戦モード選択・ワードウルフの
//!   お題リスト選択はハブに表示するが、Rust 側の各ゲーム配線が
//!   引数を取らないため開始には反映されない（人狼のレーティング
//!   画面と UNO の強制終了も同様に未配線で、押すと案内を返す）。

use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
    CreateEmbedFooter, CreateInteractionResponse, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, Message,
};
use tokio::sync::Mutex as AsyncMutex;

use crate::features::{Context, Data, Error, RestoreCtx};
use crate::logic::game::hub::elo;
use crate::logic::game::hub::party_ranking::{self, PartyRanking};
use crate::logic::game::hub::prison::{self, JailbreakOutcome, PrisonStore};
use crate::logic::game::hub::Json as HubJson;
use crate::logic::game::shinkei::REVEAL_SECONDS;
use crate::logic::support::common::{dump_json, Json};

use super::hub_guides::{guide, is_preview_game, GameGuide, GAME_ORDER};
use super::lobby::respond_ephemeral;
use super::{data_file, jst_year_month, now_epoch};

const HUB_COLOR: u32 = 0xFFFFFF;
const PANEL_TIMEOUT_SECONDS: u64 = 600;
const PAGE_SIZE: usize = 25;
const WORLD_BOX_URL: &str = "https://agobot.app/games/worldbox";
const PREVIEW_LABEL: &str = "開発先行公開";
const PREVIEW_NOTICE: &str = "予期せぬバグが発生することがあります、実装中の機能です";
/// ランキングボタンが出るゲーム（Python 版 RANKED_GAMES）。
const RANKED_GAMES: [&str; 2] = ["ngword", "shiritori"];
/// 「ゲームを終了」ボタンが出るゲーム（Python 版 ENDABLE_GAMES）。
const ENDABLE_GAMES: [&str; 2] = ["jinrou", "uno"];
/// 復旧対象のゲーム（Python 版 game_restore.GAME_IDS）。
const RESTORE_GAME_IDS: [&str; 13] = [
    "shogi",
    "chess",
    "othello",
    "daifugo",
    "babanuki",
    "shinkei",
    "shiritori",
    "uno",
    "wordle",
    "gomoku",
    "connect4",
    "jinrou",
    "trpg",
];
/// ジャンル定義（Python 版 GAME_GENRES、絵文字は元々空）。
const GAME_GENRES: [(&str, &str); 4] = [
    ("party", "パーティーゲーム"),
    ("word", "ワード・推理"),
    ("solo", "ミニゲーム"),
    ("board", "ボード・カードゲーム"),
];

/// ゲームのジャンル（Python 版 GAME_GENRE_BY_GAME）。
fn genre_of(game_id: &str) -> Option<&'static str> {
    match game_id {
        "uno" | "doubt" | "babanuki" | "janken" | "bingo" | "thirtyone" | "loveletter"
        | "ruins" | "hanabi" | "hoshi" | "wirecut" | "liardice" | "mendou" | "nyokki" | "trpg" => {
            Some("party")
        }
        "jinrou" | "wordwolf" | "ngword" | "shiritori" | "quiz" | "liequiz" | "cipher"
        | "justone" | "ito" | "insider" | "codenames" | "twochoice" | "majority" | "onenight"
        | "gauge" | "yotsuba" => Some("word"),
        "wordle" | "shinkei" | "guess" | "flash" | "minesweeper" | "sudoku" | "game2048"
        | "nonogram" | "highlow" => Some("solo"),
        "daifugo" | "othello" | "poker" | "shogi" | "chess" | "koikoi" | "gomoku" | "connect4" => {
            Some("board")
        }
        _ => None,
    }
}

fn genre_name(genre: &str) -> &'static str {
    GAME_GENRES
        .iter()
        .find(|(id, _)| *id == genre)
        .map(|(_, name)| *name)
        .unwrap_or("")
}

/// ジャンルで絞ったゲーム ID 列（GAME_ORDER の順序を保つ）。
fn filtered_ids(genre: Option<&str>) -> Vec<&'static str> {
    GAME_ORDER
        .iter()
        .copied()
        .filter(|id| genre.is_none_or(|g| genre_of(id) == Some(g)))
        .collect()
}

fn page_count(len: usize) -> usize {
    len.div_ceil(PAGE_SIZE).max(1)
}

/// セレクトに出すゲーム名（Python 版 select_label）。
fn select_label(g: &GameGuide) -> String {
    if is_preview_game(g.id) {
        format!("{}（{PREVIEW_LABEL}）", g.name)
    } else {
        g.name.to_string()
    }
}

/// ゲームの操作パネルを表示します
///
/// ハブの開始コマンド（/game）。
#[poise::command(slash_command, rename = "game")]
pub async fn game(ctx: Context<'_>) -> Result<(), Error> {
    run_hub(ctx).await
}

// ---------------------------------------------------------------------------
// Embed / コンポーネント組み立て
// ---------------------------------------------------------------------------

fn hub_embed(genre: Option<&str>) -> CreateEmbed {
    let embed = CreateEmbed::new()
        .title("パーティーゲーム")
        .color(serenity::Colour::new(HUB_COLOR));
    match genre {
        Some(g) => embed.description(format!("**{}** のゲームを選んでください。", genre_name(g))),
        None => embed,
    }
}

fn detail_embed(g: &GameGuide) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .title(g.name)
        .description(g.summary)
        .color(serenity::Colour::new(HUB_COLOR));
    if is_preview_game(g.id) {
        embed = embed.field(format!("⚠ {PREVIEW_LABEL}"), PREVIEW_NOTICE, false);
    }
    embed
        .field("人数の目安", g.players, true)
        .field("所要時間", g.duration, true)
}

fn rules_embed(g: &GameGuide) -> CreateEmbed {
    let commands = g
        .commands
        .iter()
        .map(|c| format!("`{c}`"))
        .collect::<Vec<_>>()
        .join(" / ");
    CreateEmbed::new()
        .title(format!("{} のルール", g.name))
        .description(guide_for_discord(g.id, 4096))
        .color(serenity::Colour::new(HUB_COLOR))
        .field("人数の目安", g.players, true)
        .field("所要時間", g.duration, true)
        .field("個別コマンド", commands, false)
}

/// ガイド本文を Discord 表示用へ変換する（Python 版 guide_for_discord）。
pub fn guide_for_discord(game_id: &str, limit: usize) -> String {
    let Some(g) = guide(game_id) else {
        return String::new();
    };
    let mut sections: Vec<String> = Vec::new();
    for raw in g.guide.split("\n## ") {
        let part = raw.trim();
        if part.is_empty() {
            continue;
        }
        let title = part.lines().next().unwrap_or("");
        if ["人数", "所要時間", "コマンド"].contains(&title) {
            continue;
        }
        let body = part[title.len()..].trim();
        if title == g.name {
            sections.push(format!("**{}**\n\n{}", g.summary, body));
        } else {
            sections.push(format!("**{title}**\n{body}"));
        }
    }
    let mut text = sections.join("\n\n");
    if is_preview_game(game_id) {
        text = format!("⚠ **{PREVIEW_LABEL}**\n{PREVIEW_NOTICE}\n\n{text}");
    }
    let more = "\n\n…（続きは各ゲームのヘルプをご覧ください）";
    if text.chars().count() > limit {
        let budget = limit.saturating_sub(more.chars().count());
        let mut out = String::new();
        for part in &sections {
            let next = if out.is_empty() {
                part.clone()
            } else {
                format!("{out}\n\n{part}")
            };
            if next.chars().count() > budget {
                break;
            }
            out = next;
        }
        if out.is_empty() {
            out = text.chars().take(budget).collect();
        }
        return format!("{out}{more}");
    }
    text
}

fn genre_select_row(current: Option<&str>) -> CreateActionRow {
    let options = GAME_GENRES
        .iter()
        .map(|(id, name)| {
            CreateSelectMenuOption::new(*name, *id).default_selection(current == Some(id))
        })
        .collect();
    CreateActionRow::SelectMenu(
        CreateSelectMenu::new("panel:game:genre", CreateSelectMenuKind::String { options })
            .placeholder("ジャンルを選択してください"),
    )
}

fn game_select_row(ids: &[&str], page: usize, selected: Option<&str>) -> CreateActionRow {
    let pages = page_count(ids.len());
    let page = page.min(pages - 1);
    let options = ids
        .iter()
        .skip(page * PAGE_SIZE)
        .take(PAGE_SIZE)
        .map(|id| {
            let g = guide(id).expect("GAME_ORDER の id はガイドに存在する");
            CreateSelectMenuOption::new(select_label(g), *id)
                .description(format!("{} ｜ {}", g.players, g.duration))
                .default_selection(selected == Some(id))
        })
        .collect();
    let placeholder = if pages > 1 {
        format!("ゲームを選択してください（{}/{}）", page + 1, pages)
    } else {
        "ゲームを選択してください".to_string()
    };
    CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            "panel:game:select",
            CreateSelectMenuKind::String { options },
        )
        .placeholder(placeholder),
    )
}

fn page_buttons_row(page: usize, pages: usize) -> CreateActionRow {
    CreateActionRow::Buttons(vec![
        CreateButton::new("panel:game:page_prev")
            .label("◀ 前へ")
            .style(ButtonStyle::Secondary)
            .disabled(page == 0),
        CreateButton::new("panel:game:page_indicator")
            .label(format!("{} / {}ページ", page + 1, pages))
            .style(ButtonStyle::Secondary)
            .disabled(true),
        CreateButton::new("panel:game:page_next")
            .label("次へ ▶")
            .style(ButtonStyle::Secondary)
            .disabled(page + 1 >= pages),
    ])
}

fn hub_link_row() -> CreateActionRow {
    CreateActionRow::Buttons(vec![
        CreateButton::new_link(WORLD_BOX_URL).label("WORLD BOX"),
        CreateButton::new("panel:game:monthly")
            .label("👑 今月のゲーム王")
            .style(ButtonStyle::Primary),
    ])
}

fn hub_components(genre: Option<&str>, page: usize) -> Vec<CreateActionRow> {
    let ids = filtered_ids(genre);
    let pages = page_count(ids.len());
    let page = page.min(pages - 1);
    let mut rows = vec![genre_select_row(genre), game_select_row(&ids, page, None)];
    if pages > 1 {
        rows.push(page_buttons_row(page, pages));
    }
    rows.push(hub_link_row());
    rows
}

/// 詳細画面のオプション保持（Python 版 GameDetailView の属性）。
#[derive(Debug, Clone)]
pub struct DetailOptions {
    wordlist: String,
    ng_minutes: i64,
    ng_mode: String,
    wordle_mode: String,
    jinrou_mode: String,
    wager: i64,
    board_mode: String,
    board_difficulty: i64,
    daifugo_eight_cut: bool,
    daifugo_spade3: bool,
}

impl Default for DetailOptions {
    fn default() -> Self {
        Self {
            wordlist: "standard".to_string(),
            ng_minutes: 3,
            ng_mode: "word".to_string(),
            wordle_mode: "shared".to_string(),
            jinrou_mode: "local".to_string(),
            wager: 0,
            board_mode: "human".to_string(),
            board_difficulty: 5,
            daifugo_eight_cut: true,
            daifugo_spade3: false,
        }
    }
}

fn option_select_row(
    custom_id: &str,
    placeholder: &str,
    options: &[(&str, &str)],
    current: &str,
) -> CreateActionRow {
    let options = options
        .iter()
        .map(|(value, label)| {
            CreateSelectMenuOption::new(*label, *value).default_selection(*value == current)
        })
        .collect();
    CreateActionRow::SelectMenu(
        CreateSelectMenu::new(custom_id, CreateSelectMenuKind::String { options })
            .placeholder(placeholder),
    )
}

/// 詳細画面のゲーム別オプションセレクト（Python 版 _add_option_selects）。
fn option_rows(game_id: &str, o: &DetailOptions) -> Vec<CreateActionRow> {
    let mut rows = Vec::new();
    match game_id {
        "janken" => rows.push(option_select_row(
            "panel:game:janken_wager",
            "賭け金（1人あたり）",
            &[
                ("0", "賭け金なし"),
                ("10", "10 AGO"),
                ("50", "50 AGO"),
                ("100", "100 AGO"),
                ("500", "500 AGO"),
            ],
            &o.wager.to_string(),
        )),
        "wordwolf" => rows.push(option_select_row(
            "panel:game:wordlist",
            "お題リスト",
            &[
                ("standard", "標準"),
                ("starail", "崩壊：スターレイル"),
                ("genshin", "原神"),
            ],
            &o.wordlist,
        )),
        "wordle" => rows.push(option_select_row(
            "panel:game:wordle_mode",
            "モード",
            &[
                ("shared", "全員で協力"),
                ("solo", "ソロ"),
                ("daily", "デイリー（全員同じ問題）"),
            ],
            &o.wordle_mode,
        )),
        "ngword" => {
            rows.push(option_select_row(
                "panel:game:ng_time",
                "制限時間",
                &[("3", "3分"), ("5", "5分"), ("10", "10分")],
                &o.ng_minutes.to_string(),
            ));
            rows.push(option_select_row(
                "panel:game:ng_mode",
                "モード",
                &[("word", "単語モード"), ("char", "文字モード")],
                &o.ng_mode,
            ));
        }
        "jinrou" => rows.push(option_select_row(
            "panel:game:jinrou_mode",
            "モード",
            &[
                ("local", "このサーバー"),
                ("global", "全体（他サーバーとマッチング）"),
            ],
            &o.jinrou_mode,
        )),
        "daifugo" => {
            rows.push(option_select_row(
                "panel:game:daifugo_eight_cut",
                "8切りルール",
                &[("true", "8切り あり"), ("false", "8切り なし")],
                if o.daifugo_eight_cut { "true" } else { "false" },
            ));
            rows.push(option_select_row(
                "panel:game:daifugo_spade3",
                "スペ3返しルール",
                &[("true", "スペ3返し あり"), ("false", "スペ3返し なし")],
                if o.daifugo_spade3 { "true" } else { "false" },
            ));
        }
        "chess" | "othello" | "shogi" | "gomoku" | "connect4" | "koikoi" => {
            rows.push(option_select_row(
                "panel:game:chess_mode",
                "対戦モード",
                &[("human", "2人対戦"), ("cpu", "CPU対戦")],
                &o.board_mode,
            ));
            let difficulties: Vec<(String, String)> = (1..=10)
                .map(|n| (n.to_string(), format!("難易度 {n}")))
                .collect();
            let refs: Vec<(&str, &str)> = difficulties
                .iter()
                .map(|(v, l)| (v.as_str(), l.as_str()))
                .collect();
            rows.push(option_select_row(
                "panel:game:chess_difficulty",
                "CPU難易度",
                &refs,
                &o.board_difficulty.to_string(),
            ));
        }
        _ => {}
    }
    rows
}

fn detail_components(
    game_id: &str,
    options: &DetailOptions,
    ranking: &PartyRanking,
) -> Vec<CreateActionRow> {
    let ids = filtered_ids(None);
    let index = ids.iter().position(|id| *id == game_id).unwrap_or(0);
    let page = index / PAGE_SIZE;
    let mut rows = vec![game_select_row(&ids, page, Some(game_id))];
    rows.extend(option_rows(game_id, options));
    let mut actions = vec![
        CreateButton::new("panel:game:rules")
            .label("ルール")
            .style(ButtonStyle::Secondary),
        CreateButton::new("panel:game:recruit")
            .label("募集する")
            .style(ButtonStyle::Success),
    ];
    if RANKED_GAMES.contains(&game_id) || ranking.is_ranked(game_id) {
        actions.push(
            CreateButton::new("panel:game:ranking")
                .label("ランキング")
                .style(ButtonStyle::Primary),
        );
    }
    actions.push(
        CreateButton::new("panel:game:back")
            .label("戻る")
            .style(ButtonStyle::Secondary),
    );
    rows.push(CreateActionRow::Buttons(actions));
    let mut extra = Vec::new();
    if game_id == "jinrou" {
        extra.push(
            CreateButton::new("panel:game:rating")
                .label("レート")
                .style(ButtonStyle::Secondary),
        );
    }
    if ENDABLE_GAMES.contains(&game_id) {
        extra.push(
            CreateButton::new("panel:game:end")
                .label("ゲームを終了")
                .style(ButtonStyle::Danger),
        );
    }
    if !extra.is_empty() {
        rows.push(CreateActionRow::Buttons(extra));
    }
    rows
}

// ---------------------------------------------------------------------------
// ランキング表示（Python 版 monthly_board / ranking_board のテキスト版）
// ---------------------------------------------------------------------------

const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

fn rank_label(index: usize) -> String {
    match MEDALS.get(index) {
        Some(medal) => medal.to_string(),
        None => format!("{}位", index + 1),
    }
}

/// 今月のゲーム王のタイトル（Python 版 monthly_board）。
fn monthly_title() -> String {
    let (year, month) = jst_year_month(now_epoch());
    format!("今月のゲーム王（{year}年{month}月）")
}

/// 今月のゲーム王の順位表テキスト。記録が無ければ None。
fn monthly_body(ranking: &PartyRanking, guild_id: u64) -> Option<String> {
    let (year, month) = jst_year_month(now_epoch());
    let key = party_ranking::month_key(year, month);
    let rows = ranking.monthly_top_memory(guild_id as i64, &key, 10);
    if rows.is_empty() {
        return None;
    }
    Some(
        rows.iter()
            .enumerate()
            .map(|(i, (uid, wins))| format!("{} <@{uid}> — **{wins}勝**", rank_label(i)))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// 今月のゲーム王（Python 版 monthly_board。PNG の代わりにテキスト）。
fn monthly_embed(ranking: &PartyRanking, guild_id: u64) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .title(monthly_title())
        .color(serenity::Colour::new(HUB_COLOR))
        .footer(CreateEmbedFooter::new(
            "月が変わると集計はリセットされます（累積のランキングは各ゲームの画面で見られます）。",
        ));
    embed = match monthly_body(ranking, guild_id) {
        Some(body) => embed.description(body),
        None => embed.description(
            "今月はまだ記録がありません。ゲームに勝って最初のゲーム王を目指しましょう。",
        ),
    };
    embed
}

/// サーバーランキング（Python 版 ranking_board。PNG の代わりにテキスト）。
/// ランキング本文（勝利数＋Elo）。記録が無ければ None。
fn ranking_body(data: &Data, guild_id: u64, game_id: &str) -> Option<String> {
    let wins = data
        .party_ranking
        .lock()
        .unwrap()
        .top_memory(guild_id as i64, game_id, 10);
    let elo_rows = if elo::GAMES.contains(&game_id) {
        data.elo.lock().unwrap().top(guild_id as i64, game_id, 10)
    } else {
        Vec::new()
    };
    if wins.is_empty() && elo_rows.is_empty() {
        return None;
    }
    let mut text = String::new();
    if !wins.is_empty() {
        text.push_str("**勝利数**\n");
        for (i, (uid, w)) in wins.iter().enumerate() {
            text.push_str(&format!("{}. <@{uid}> — {w}勝\n", i + 1));
        }
    }
    if !elo_rows.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str("**レート上位（対人戦）**\n");
        for (i, (uid, rating, w, l, d)) in elo_rows.iter().enumerate() {
            text.push_str(&format!(
                "{}. <@{uid}> — レート {rating:.0}（{w}勝{l}敗{d}分）\n",
                i + 1
            ));
        }
    }
    Some(text.trim_end().to_string())
}

fn ranking_embed(data: &Data, guild_id: u64, game_id: &str) -> CreateEmbed {
    let name = guide(game_id).map(|g| g.name).unwrap_or(game_id);
    let embed = CreateEmbed::new()
        .title(format!("{name} のサーバーランキング"))
        .color(serenity::Colour::new(HUB_COLOR));
    match ranking_body(data, guild_id, game_id) {
        Some(body) => embed.description(body),
        None => embed.description("まだ記録がありません。"),
    }
}

// ---------------------------------------------------------------------------
// ハブの進行
// ---------------------------------------------------------------------------

/// ハブの表示状態。他パネルからの着地・復旧時に状態駆動で続行する
/// ため Data 側にも保持できるよう公開する（バッチ BT）。
#[derive(Clone)]
pub enum PanelState {
    Hub {
        genre: Option<&'static str>,
        page: usize,
    },
    Detail {
        game_id: String,
        options: DetailOptions,
    },
}

enum HubFlow {
    Continue,
    /// ゲームを開始したのでハブを閉じる。
    Started,
}

/// パネル状態の描画（着地・開き直し用）。
fn render_state(data: &Data, state: &PanelState) -> (CreateEmbed, Vec<CreateActionRow>) {
    match state {
        PanelState::Hub { genre, page } => (hub_embed(*genre), hub_components(*genre, *page)),
        PanelState::Detail { game_id, options } => {
            let embed = guide(game_id)
                .map(detail_embed)
                .unwrap_or_else(|| hub_embed(None));
            let components = {
                let ranking = data.party_ranking.lock().unwrap();
                detail_components(game_id, options, &ranking)
            };
            (embed, components)
        }
    }
}

/// 他パネル・復旧経路からゲームハブを ephemeral で開き直す
/// （バッチ BT）。状態を台帳へ登録し、以降は状態駆動で受ける。
pub async fn open_hub_ephemeral_state(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    _owner: u64,
) -> bool {
    let state = PanelState::Hub {
        genre: None,
        page: 0,
    };
    let (embed, rows) = render_state(data, &state);
    let Some(message) =
        crate::features::panel_v2::respond_game_panel_ephemeral(http, interaction, &embed, &rows)
            .await
    else {
        return false;
    };
    data.game_panels
        .lock()
        .unwrap()
        .insert(message.id.get(), state);
    true
}

/// ジャンルワープの着地（現在のメッセージをゲームハブへ差し替え）。
pub async fn land_hub_on_message(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    _owner: u64,
) {
    let state = PanelState::Hub {
        genre: None,
        page: 0,
    };
    let (embed, rows) = render_state(data, &state);
    if crate::shared::cv2::respond_update(
        &http.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &rows),
    )
    .await
    .is_ok()
    {
        data.game_panels
            .lock()
            .unwrap()
            .insert(interaction.message.id.get(), state);
    }
}

/// 状態駆動のフォールバック処理（panel_recovery 経由、バッチ BT）。
/// 航行は handle_hub_interaction を poise なしで再利用し、ゲーム
/// 開始だけは /game 起点に限る（recruit 内で案内する）。
pub async fn handle_component(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) -> bool {
    let message_id = interaction.message.id.get();
    if data.live_panels.lock().unwrap().contains(&message_id) {
        return true;
    }
    let state = data.game_panels.lock().unwrap().get(&message_id).cloned();
    let Some(mut state) = state else {
        return false;
    };
    let guild_id = interaction.guild_id.map(|g| g.get()).unwrap_or(0);
    match handle_hub_interaction(
        None,
        http,
        data,
        guild_id,
        &mut state,
        &interaction.message,
        interaction,
    )
    .await
    {
        Ok(HubFlow::Continue) => {
            data.game_panels.lock().unwrap().insert(message_id, state);
            true
        }
        Ok(HubFlow::Started) => {
            data.game_panels.lock().unwrap().remove(&message_id);
            true
        }
        Err(_) => true,
    }
}

async fn run_hub(ctx: Context<'_>) -> Result<(), Error> {
    let owner_id = ctx.author().id;
    let shard = ctx.serenity_context().shard.clone();
    let mut state = PanelState::Hub {
        genre: None,
        page: 0,
    };
    let data = ctx.data();
    let http = ctx.serenity_context();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let message = crate::features::panel_v2::send_panel_initial(
        ctx,
        hub_embed(None),
        hub_components(None, 0),
        false,
    )
    .await?;
    data.live_panels.lock().unwrap().insert(message.id.get());
    data.game_panels
        .lock()
        .unwrap()
        .insert(message.id.get(), state.clone());
    let mut stream = Box::pin(
        message
            .await_component_interactions(&shard)
            .author_id(owner_id)
            .timeout(Duration::from_secs(PANEL_TIMEOUT_SECONDS))
            .stream(),
    );
    let mut timed_out = true;
    while let Some(interaction) = stream.next().await {
        match handle_hub_interaction(
            Some(ctx),
            http,
            data,
            guild_id,
            &mut state,
            &message,
            &interaction,
        )
        .await?
        {
            HubFlow::Continue => {
                data.game_panels
                    .lock()
                    .unwrap()
                    .insert(message.id.get(), state.clone());
            }
            HubFlow::Started => {
                timed_out = false;
                break;
            }
        }
    }
    data.live_panels.lock().unwrap().remove(&message.id.get());
    data.game_panels.lock().unwrap().remove(&message.id.get());
    if timed_out {
        // Python 版 delete_message_on_timeout 相当。
        let _ = message.delete(ctx.serenity_context()).await;
    }
    Ok(())
}

async fn update_panel(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
    components: Vec<CreateActionRow>,
) -> Result<(), Error> {
    crate::shared::cv2::respond_update(
        &http.http,
        interaction,
        &crate::shared::cv2::panel_edit_data(&embed, &components),
    )
    .await?;
    Ok(())
}

async fn send_new_embed(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
) -> Result<(), Error> {
    crate::shared::cv2::respond_message(
        &http.http,
        interaction,
        &crate::shared::cv2::display_data(&embed),
        false,
    )
    .await?;
    Ok(())
}

fn select_value(interaction: &ComponentInteraction) -> Option<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.first().cloned(),
        _ => None,
    }
}

async fn handle_hub_interaction(
    poise: Option<Context<'_>>,
    http: &serenity::Context,
    data: &Data,
    guild_id: u64,
    state: &mut PanelState,
    hub_message: &Message,
    interaction: &ComponentInteraction,
) -> Result<HubFlow, Error> {
    match interaction.data.custom_id.as_str() {
        "panel:game:genre" => {
            let Some(value) = select_value(interaction) else {
                return Ok(HubFlow::Continue);
            };
            let Some(genre) = GAME_GENRES.iter().find(|(id, _)| *id == value) else {
                return Ok(HubFlow::Continue);
            };
            *state = PanelState::Hub {
                genre: Some(genre.0),
                page: 0,
            };
            update_panel(
                http,
                interaction,
                hub_embed(Some(genre.0)),
                hub_components(Some(genre.0), 0),
            )
            .await?;
        }
        "panel:game:select" => {
            let Some(game_id) = select_value(interaction) else {
                return Ok(HubFlow::Continue);
            };
            let Some(g) = guide(&game_id) else {
                return Ok(HubFlow::Continue);
            };
            *state = PanelState::Detail {
                game_id: game_id.clone(),
                options: DetailOptions::default(),
            };
            let components = {
                let ranking = data.party_ranking.lock().unwrap();
                detail_components(&game_id, &DetailOptions::default(), &ranking)
            };
            update_panel(http, interaction, detail_embed(g), components).await?;
        }
        "panel:game:page_prev" | "panel:game:page_next" => {
            if let PanelState::Hub { genre, page } = state {
                let pages = page_count(filtered_ids(*genre).len());
                if interaction.data.custom_id == "panel:game:page_prev" {
                    *page = page.saturating_sub(1);
                } else {
                    *page = (*page + 1).min(pages - 1);
                }
                let (genre, page) = (*genre, *page);
                update_panel(
                    http,
                    interaction,
                    hub_embed(genre),
                    hub_components(genre, page),
                )
                .await?;
            }
        }
        "panel:game:monthly" => {
            let embed = {
                let ranking = data.party_ranking.lock().unwrap();
                monthly_embed(&ranking, guild_id)
            };
            send_new_embed(http, interaction, embed).await?;
        }
        "panel:game:rules" => {
            if let PanelState::Detail { game_id, .. } = state {
                if let Some(g) = guide(game_id) {
                    send_new_embed(http, interaction, rules_embed(g)).await?;
                }
            }
        }
        "panel:game:ranking" => {
            if let PanelState::Detail { game_id, .. } = state {
                let embed = ranking_embed(data, guild_id, game_id);
                send_new_embed(http, interaction, embed).await?;
            }
        }
        "panel:game:back" => {
            if let PanelState::Detail { game_id, .. } = state {
                let ids = filtered_ids(None);
                let index = ids.iter().position(|id| id == game_id).unwrap_or(0);
                let page = index / PAGE_SIZE;
                *state = PanelState::Hub { genre: None, page };
                update_panel(
                    http,
                    interaction,
                    hub_embed(None),
                    hub_components(None, page),
                )
                .await?;
            }
        }
        "panel:game:rating" => {
            if let PanelState::Detail { game_id, .. } = state {
                if game_id == "jinrou" {
                    // 人狼のレーティング画面（バッチ AT で配線）。
                    let name = interaction
                        .user
                        .global_name
                        .clone()
                        .unwrap_or_else(|| interaction.user.name.clone());
                    let embed = super::jinrou::rating_embed(data, interaction.user.id.get(), &name);
                    send_new_embed(http, interaction, embed).await?;
                } else {
                    respond_ephemeral(
                        http,
                        interaction,
                        "レーティング画面は人狼の配線後に有効になります。",
                    )
                    .await?;
                }
            }
        }
        "panel:game:end" => {
            let is_jinrou =
                matches!(state, PanelState::Detail { game_id, .. } if game_id == "jinrou");
            if is_jinrou {
                // 人狼の投了・強制終了（バッチ AT で配線）。実際の終了処理は
                // 対局ループが end_request を検知して行う。
                let has_admin = interaction
                    .member
                    .as_ref()
                    .and_then(|m| m.permissions)
                    .is_some_and(|p| {
                        p.contains(serenity::Permissions::ADMINISTRATOR)
                            || p.contains(serenity::Permissions::MANAGE_GUILD)
                    });
                match super::jinrou::force_end(
                    data,
                    interaction.channel_id.get(),
                    interaction.user.id.get(),
                    has_admin,
                ) {
                    super::jinrou::ForceEnd::NotRunning => {
                        respond_ephemeral(
                            http,
                            interaction,
                            "このチャンネルで実行中のゲームはありません。",
                        )
                        .await?;
                    }
                    super::jinrou::ForceEnd::NotAllowed => {
                        respond_ephemeral(
                            http,
                            interaction,
                            "人狼を終了できるのは参加者・ホスト・管理者だけです。",
                        )
                        .await?;
                    }
                    super::jinrou::ForceEnd::Accepted {
                        surrender_winner_is_wolf,
                    } => {
                        // 文面は Python 版 force_end どおり（メンション形式）。
                        let user_id = interaction.user.id.get();
                        let text = match surrender_winner_is_wolf {
                            Some(wolf_wins) => {
                                let winner_label = if wolf_wins {
                                    "人狼陣営"
                                } else {
                                    "村人陣営"
                                };
                                format!(
                                    "<@{user_id}> さんが投了しました。投了した方の陣営の敗北として記録し、{winner_label}の勝利とします。"
                                )
                            }
                            None => {
                                format!("<@{user_id}> さんがゲームを強制終了しました。")
                            }
                        };
                        let _ = interaction.channel_id.say(http, text).await;
                        interaction
                            .create_response(http, serenity::CreateInteractionResponse::Acknowledge)
                            .await?;
                    }
                }
            } else {
                // 強制終了（force_end）は対象ゲーム側の配線待ち。
                respond_ephemeral(http, interaction, "終了できませんでした。").await?;
            }
        }
        "panel:game:recruit" => {
            if let PanelState::Detail { game_id, options } = state {
                return recruit(
                    poise,
                    http,
                    data,
                    hub_message,
                    interaction,
                    game_id.clone(),
                    options.clone(),
                )
                .await;
            }
        }
        custom_id => {
            // オプションセレクトは保持だけ更新する（応答は見えない受理）。
            if let PanelState::Detail { options, .. } = state {
                let Some(value) = select_value(interaction) else {
                    return Ok(HubFlow::Continue);
                };
                match custom_id {
                    "panel:game:janken_wager" => {
                        options.wager = value.parse().unwrap_or(0);
                    }
                    "panel:game:wordlist" => options.wordlist = value,
                    "panel:game:wordle_mode" => options.wordle_mode = value,
                    "panel:game:ng_time" => options.ng_minutes = value.parse().unwrap_or(3),
                    "panel:game:ng_mode" => options.ng_mode = value,
                    "panel:game:jinrou_mode" => options.jinrou_mode = value,
                    "panel:game:daifugo_eight_cut" => options.daifugo_eight_cut = value == "true",
                    "panel:game:daifugo_spade3" => options.daifugo_spade3 = value == "true",
                    "panel:game:chess_mode" => options.board_mode = value,
                    "panel:game:chess_difficulty" => {
                        options.board_difficulty = value.parse().unwrap_or(5);
                    }
                    _ => return Ok(HubFlow::Continue),
                }
                interaction
                    .create_response(http, CreateInteractionResponse::Acknowledge)
                    .await?;
            }
        }
    }
    Ok(HubFlow::Continue)
}

/// 「募集する」の処理（Python 版 start_game の配線分）。
async fn recruit(
    poise: Option<Context<'_>>,
    http: &serenity::Context,
    data: &Data,
    hub_message: &Message,
    interaction: &ComponentInteraction,
    game_id: String,
    options: DetailOptions,
) -> Result<HubFlow, Error> {
    // 数字当てはモーダルがボタンの応答になるため、ハブを閉じずに開く。
    if game_id == "guess" {
        super::guess::start_from_hub(http, interaction, data).await?;
        return Ok(HubFlow::Continue);
    }
    // 人狼は設定パネルがボタンの ephemeral 応答になるため、ハブを閉じずに開く。
    if game_id == "jinrou" {
        let Some(ctx) = poise else {
            respond_ephemeral(
                http,
                interaction,
                "ゲームの開始は /game パネルから行ってください。",
            )
            .await?;
            return Ok(HubFlow::Continue);
        };
        return match super::jinrou::start_from_hub(
            ctx,
            hub_message,
            interaction,
            &options.jinrou_mode,
        )
        .await?
        {
            super::jinrou::HubStart::Started => Ok(HubFlow::Started),
            super::jinrou::HubStart::Continue => Ok(HubFlow::Continue),
        };
    }
    // BOT fixer のコマンド制限と利用履歴（Python 版 start_game の入口）。
    let action_id = format!("game:game:{game_id}");
    if !crate::features::support::guard::guard_component(http, data, interaction, &action_id).await
    {
        return Ok(HubFlow::Continue);
    }
    {
        let mut usage = data.support_ops.usage.lock().unwrap();
        usage.record_action(&action_id, crate::features::support::ops_state::now_unix());
    }
    if let Some(guild_id) = interaction.guild_id {
        crate::features::general::quick::record_action_usage(
            data,
            guild_id.get() as i64,
            interaction.user.id.get() as i64,
            &action_id,
        );
    }
    if !is_wired(&game_id) {
        let name = guide(&game_id).map(|g| g.name).unwrap_or(&game_id);
        respond_ephemeral(http, interaction, &format!("{name} は現在利用できません。")).await?;
        return Ok(HubFlow::Continue);
    }
    if is_preview_game(&game_id) {
        match poise {
            Some(ctx) => {
                let _ = ctx
                    .send(
                        poise::CreateReply::default()
                            .content(format!("⚠ **{PREVIEW_LABEL}**\n{PREVIEW_NOTICE}"))
                            .ephemeral(true),
                    )
                    .await;
            }
            None => {
                let _ = hub_message
                    .channel_id
                    .send_message(
                        http,
                        serenity::CreateMessage::new()
                            .content(format!("⚠ **{PREVIEW_LABEL}**\n{PREVIEW_NOTICE}")),
                    )
                    .await;
            }
        }
    }
    interaction
        .create_response(http, CreateInteractionResponse::Acknowledge)
        .await?;
    // ハブはここで閉じる（ボタン類を外す）。
    let hub_message = hub_message.clone();
    let close_embed = guide(&game_id)
        .map(detail_embed)
        .unwrap_or_else(|| hub_embed(None));
    let _ = crate::shared::cv2::edit_message(
        &http.http,
        hub_message.channel_id,
        hub_message.id,
        &crate::shared::cv2::panel_edit_data(&close_embed, &[]),
    )
    .await;
    match poise {
        Some(ctx) => {
            dispatch_start(ctx, &game_id, &options).await?;
            Ok(HubFlow::Started)
        }
        None => {
            respond_ephemeral(
                http,
                interaction,
                "ゲームの開始は /game パネルから行ってください。",
            )
            .await?;
            Ok(HubFlow::Continue)
        }
    }
}

/// ハブから開始できる（配線済みの）ゲームか。
fn is_wired(game_id: &str) -> bool {
    matches!(
        game_id,
        "babanuki"
            | "bingo"
            | "codenames"
            | "connect4"
            | "daifugo"
            | "doubt"
            | "game2048"
            | "gauge"
            | "gomoku"
            | "hanabi"
            | "highlow"
            | "insider"
            | "ito"
            | "janken"
            | "jinrou"
            | "justone"
            | "koikoi"
            | "liardice"
            | "liequiz"
            | "loveletter"
            | "majority"
            | "mendou"
            | "minesweeper"
            | "ngword"
            | "onenight"
            | "othello"
            | "quiz"
            | "shinkei"
            | "sudoku"
            | "thirtyone"
            | "trpg"
            | "twochoice"
            | "uno"
            | "wordwolf"
    )
}

/// ゲーム開始の振り分け（Python 版 start_game の引数渡し）。
pub async fn dispatch_start(
    ctx: Context<'_>,
    game_id: &str,
    options: &DetailOptions,
) -> Result<(), Error> {
    let cpu = options.board_mode == "cpu";
    let difficulty = options.board_difficulty;
    match game_id {
        "babanuki" => super::babanuki::start_from_hub(ctx).await,
        "bingo" => super::bingo::start_from_hub(ctx).await,
        "codenames" => super::codenames::start_from_hub(ctx).await,
        "connect4" => super::connect4::start_from_hub(ctx, cpu, difficulty).await,
        "daifugo" => {
            super::daifugo::start_from_hub(ctx, options.daifugo_eight_cut, options.daifugo_spade3)
                .await
        }
        "doubt" => super::doubt::start_from_hub(ctx).await,
        "game2048" => super::game2048::start_from_hub(ctx).await,
        "gauge" => crate::features::general::gauge::start_from_hub(ctx).await,
        "gomoku" => super::gomoku::start_from_hub(ctx, cpu, difficulty).await,
        "hanabi" => super::hanabi::start_from_hub(ctx).await,
        "highlow" => super::highlow::start_from_hub(ctx).await,
        "insider" => super::insider::start_from_hub(ctx).await,
        "ito" => super::ito::start_from_hub(ctx).await,
        "janken" => super::janken::start_from_hub(ctx, options.wager).await,
        "justone" => super::justone::start_from_hub(ctx).await,
        "koikoi" => super::koikoi::start_from_hub(ctx, cpu, difficulty).await,
        "liardice" => super::liardice::start_from_hub(ctx).await,
        "liequiz" => super::liequiz::start_from_hub(ctx).await,
        "loveletter" => super::loveletter::start_from_hub(ctx).await,
        "majority" => super::majority::start_from_hub(ctx).await,
        "mendou" => super::mendou::start_from_hub(ctx).await,
        "minesweeper" => super::minesweeper::start_from_hub(ctx).await,
        "ngword" => super::ngword::start_from_hub(ctx, options.ng_minutes, &options.ng_mode).await,
        "onenight" => super::onenight::start_from_hub(ctx).await,
        "othello" => super::othello::start_from_hub(ctx, cpu, difficulty).await,
        "quiz" => super::quiz::start_from_hub(ctx).await,
        "shinkei" => super::shinkei::start_from_hub(ctx).await,
        "sudoku" => super::sudoku::start_from_hub(ctx).await,
        "thirtyone" => super::thirtyone::start_from_hub(ctx).await,
        "trpg" => super::trpg::start_from_hub(ctx).await,
        "twochoice" => super::twochoice::start_from_hub(ctx).await,
        "uno" => super::uno::start_from_hub(ctx).await,
        "wordwolf" => super::wordwolf::start_from_hub(ctx, &options.wordlist).await,
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// game_restore の復旧（元: game_restore.restore_after_restart）
// ---------------------------------------------------------------------------

/// 復旧セッションの保持スロット（Data.restored_games の値）。
#[derive(Clone)]
pub struct RestoredSlot {
    pub game_id: &'static str,
    pub session: Arc<AsyncMutex<RestoredGame>>,
    /// 最後に操作があった時刻（手番タイマーの起点）。
    pub last_activity: Arc<StdMutex<Instant>>,
}

/// 復旧したセッション本体。
pub enum RestoredGame {
    Shinkei(super::shinkei::RestoredShinkei),
    Gomoku(super::gomoku::RestoredGomoku),
    Connect4(super::connect4::RestoredConnect4),
    Othello(super::othello::RestoredOthello),
}

/// このインタラクションが復旧セッション宛てか（main のルーティング用）。
pub fn is_restored_component(data: &Data, interaction: &ComponentInteraction) -> bool {
    let map = data.restored_games.lock().unwrap();
    let Some(slot) = map.get(&interaction.channel_id.get()) else {
        return false;
    };
    let prefix = match slot.game_id {
        "shinkei" => "shinkei:",
        "gomoku" => "gomoku:",
        "connect4" => "connect4:",
        "othello" => "othello:",
        _ => return false,
    };
    interaction.data.custom_id.starts_with(prefix)
}

fn json_i64(v: Option<&Json>) -> Option<i64> {
    match v {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

/// 起動時の復旧（main の setup から呼ぶ）。
pub async fn restore_on_startup(http: &serenity::Context, data: &Data) {
    let ctx = data.restore_ctx();
    let snapshot = ctx.game_restore.lock().unwrap().state().clone();
    for game_id in RESTORE_GAME_IDS {
        let Some(Json::Obj(section)) = snapshot.get(game_id) else {
            continue;
        };
        let entries: Vec<(String, Json)> = section.clone();
        for (key, entry) in entries {
            restore_entry(http, &ctx, data, game_id, &key, &entry).await;
        }
    }
}

async fn restore_entry(
    http: &serenity::Context,
    ctx: &RestoreCtx,
    data: &Data,
    game_id: &str,
    key: &str,
    entry: &Json,
) {
    let channel_id = json_i64(entry.get("channel_id"))
        .map(|v| v as u64)
        .or_else(|| key.parse::<u64>().ok());
    let Some(channel_id) = channel_id else {
        clear_restore_entry(ctx, game_id, key);
        return;
    };
    // チャンネルが消えていれば掃除する（Python 版 reconcile）。
    let channel = serenity::ChannelId::new(channel_id).to_channel(http).await;
    let Ok(channel) = channel else {
        clear_restore_entry(ctx, game_id, key);
        return;
    };
    let guild_id = json_i64(entry.get("guild_id"))
        .map(|v| v as u64)
        .or_else(|| channel.guild().map(|g| g.id.get()))
        .unwrap_or(0);
    let Some(state) = entry.get("state").filter(|s| matches!(s, Json::Obj(_))) else {
        clear_restore_entry(ctx, game_id, key);
        return;
    };
    match game_id {
        "shinkei" => {
            match super::shinkei::restore_start(http, ctx, guild_id, channel_id, state).await {
                Ok(Some(restored)) => {
                    ctx.shinkei_active_channels
                        .lock()
                        .unwrap()
                        .insert(channel_id);
                    register_restored(
                        http,
                        ctx,
                        channel_id,
                        "shinkei",
                        RestoredGame::Shinkei(restored),
                    );
                }
                _ => clear_restore_entry(ctx, game_id, key),
            }
        }
        "gomoku" => {
            match super::gomoku::restore_start(http, ctx, guild_id, channel_id, state).await {
                Ok(Some(restored)) => {
                    ctx.gomoku_active_channels
                        .lock()
                        .unwrap()
                        .insert(channel_id);
                    register_restored(
                        http,
                        ctx,
                        channel_id,
                        "gomoku",
                        RestoredGame::Gomoku(restored),
                    );
                }
                _ => clear_restore_entry(ctx, game_id, key),
            }
        }
        "connect4" => {
            match super::connect4::restore_start(http, ctx, guild_id, channel_id, state).await {
                Ok(Some(restored)) => {
                    ctx.connect4_active_channels
                        .lock()
                        .unwrap()
                        .insert(channel_id);
                    register_restored(
                        http,
                        ctx,
                        channel_id,
                        "connect4",
                        RestoredGame::Connect4(restored),
                    );
                }
                _ => clear_restore_entry(ctx, game_id, key),
            }
        }
        "othello" => {
            match super::othello::restore_start(http, ctx, guild_id, channel_id, state).await {
                Ok(Some(restored)) => {
                    ctx.othello_active_channels
                        .lock()
                        .unwrap()
                        .insert(channel_id);
                    register_restored(
                        http,
                        ctx,
                        channel_id,
                        "othello",
                        RestoredGame::Othello(restored),
                    );
                }
                _ => clear_restore_entry(ctx, game_id, key),
            }
        }
        "jinrou" => {
            // 人狼は再開パネル送信＋対局タスク起動まで行う復旧
            // （Deps が要るため Data 経由で呼ぶ）。
            if !super::jinrou::flow::restore_session(http, data, channel_id, guild_id, state).await
            {
                clear_restore_entry(ctx, game_id, key);
            }
        }
        // 復旧ドライバの無いゲームは、有効なエントリを残す。
        _ => {}
    }
}

fn register_restored(
    http: &serenity::Context,
    ctx: &RestoreCtx,
    channel_id: u64,
    game_id: &'static str,
    game: RestoredGame,
) {
    let slot = RestoredSlot {
        game_id,
        session: Arc::new(AsyncMutex::new(game)),
        last_activity: Arc::new(StdMutex::new(Instant::now())),
    };
    ctx.restored_games
        .lock()
        .unwrap()
        .insert(channel_id, slot.clone());
    spawn_turn_timer(http.clone(), ctx.clone(), channel_id, slot);
}

fn clear_restore_entry(ctx: &RestoreCtx, game_id: &str, key: &str) {
    let mut store = ctx.game_restore.lock().unwrap();
    store.update(|root| {
        if let Json::Obj(sections) = root {
            if let Some((_, Json::Obj(entries))) = sections.iter_mut().find(|(k, _)| k == game_id) {
                entries.retain(|(k, _)| k != key);
            }
        }
    });
}

fn unregister_restored(ctx: &RestoreCtx, channel_id: u64, game_id: &str) {
    ctx.restored_games.lock().unwrap().remove(&channel_id);
    match game_id {
        "shinkei" => {
            ctx.shinkei_active_channels
                .lock()
                .unwrap()
                .remove(&channel_id);
        }
        "gomoku" => {
            ctx.gomoku_active_channels
                .lock()
                .unwrap()
                .remove(&channel_id);
        }
        "connect4" => {
            ctx.connect4_active_channels
                .lock()
                .unwrap()
                .remove(&channel_id);
        }
        "othello" => {
            ctx.othello_active_channels
                .lock()
                .unwrap()
                .remove(&channel_id);
        }
        _ => {}
    }
}

/// 復旧セッションの手番時間（各ゲームの TURN_SECONDS と同じ）。
fn turn_seconds(game_id: &str) -> u64 {
    match game_id {
        "shinkei" => 30,
        _ => 60,
    }
}

/// 復旧セッションの手番タイマー（Python 版は復旧後もループで時間切れ
/// 処理をする）。手番時間が過ぎたまま操作が無ければ、各ゲームの
/// 時間切れステップを1手番分だけ進める。
fn spawn_turn_timer(http: serenity::Context, ctx: RestoreCtx, channel_id: u64, slot: RestoredSlot) {
    let secs = turn_seconds(slot.game_id);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(secs)).await;
            // 登録が外れている（終了・差し替え）なら止める。
            {
                let map = ctx.restored_games.lock().unwrap();
                match map.get(&channel_id) {
                    Some(current) if Arc::ptr_eq(&current.session, &slot.session) => {}
                    _ => break,
                }
            }
            // 直近の操作から手番時間が経っていなければ待つ。
            if slot.last_activity.lock().unwrap().elapsed() < Duration::from_secs(secs) {
                continue;
            }
            let active = {
                let mut guard = slot.session.lock().await;
                restore_timeout_step(&http, &ctx, &mut guard).await
            };
            if !active {
                unregister_restored(&ctx, channel_id, slot.game_id);
                break;
            }
            *slot.last_activity.lock().unwrap() = Instant::now();
        }
    });
}

/// 復旧セッションの時間切れを1手番分進める。true = 継続。
async fn restore_timeout_step(
    http: &serenity::Context,
    ctx: &RestoreCtx,
    game: &mut RestoredGame,
) -> bool {
    match game {
        RestoredGame::Shinkei(session) => {
            match super::shinkei::restore_timeout_step(http, ctx, session).await {
                Ok(super::shinkei::RestoredStep::Finished) => false,
                Ok(_) => true,
                Err(_) => true,
            }
        }
        RestoredGame::Gomoku(session) => super::gomoku::restore_timeout_step(http, ctx, session)
            .await
            .unwrap_or(true),
        RestoredGame::Connect4(session) => {
            super::connect4::restore_timeout_step(http, ctx, session)
                .await
                .unwrap_or(true)
        }
        RestoredGame::Othello(session) => super::othello::restore_timeout_step(http, ctx, session)
            .await
            .unwrap_or(true),
    }
}

/// 復旧セッションへのインタラクションを1件処理する（main から呼ばれる）。
pub async fn handle_restored_component(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) {
    let channel_id = interaction.channel_id.get();
    let slot = data
        .restored_games
        .lock()
        .unwrap()
        .get(&channel_id)
        .cloned();
    let Some(slot) = slot else {
        return;
    };
    *slot.last_activity.lock().unwrap() = Instant::now();
    let ctx = data.restore_ctx();
    let mut guard = slot.session.lock().await;
    let active = match &mut *guard {
        RestoredGame::Shinkei(session) => {
            match super::shinkei::restore_step(http, &ctx, session, interaction).await {
                Ok(super::shinkei::RestoredStep::Active) => true,
                Ok(super::shinkei::RestoredStep::MissPending) => {
                    // 外した 2 枚は少し見せてから裏返す（遅延タスク）。
                    let slot = slot.session.clone();
                    let http = http.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(REVEAL_SECONDS)).await;
                        let mut guard = slot.lock().await;
                        if let RestoredGame::Shinkei(session) = &mut *guard {
                            let _ = super::shinkei::restored_miss_refresh(&http, session).await;
                        }
                    });
                    true
                }
                Ok(super::shinkei::RestoredStep::Finished) => false,
                Err(_) => true,
            }
        }
        RestoredGame::Gomoku(session) => {
            super::gomoku::restore_step(http, &ctx, session, interaction)
                .await
                .unwrap_or(true)
        }
        RestoredGame::Connect4(session) => {
            super::connect4::restore_step(http, &ctx, session, interaction)
                .await
                .unwrap_or(true)
        }
        RestoredGame::Othello(session) => {
            super::othello::restore_step(http, &ctx, session, interaction)
                .await
                .unwrap_or(true)
        }
    };
    drop(guard);
    if !active {
        unregister_restored(&ctx, channel_id, slot.game_id);
    }
}

// ---------------------------------------------------------------------------
// prison の永続化と脱獄（発生源・UI は未配線）
// ---------------------------------------------------------------------------

/// 逮捕ストアを Python 版 prison と同じ JSON 形式へ戻す。
/// 戻り値は logic::game::hub 側の Json（prison の入出力形式）。
pub fn prison_to_json(store: &PrisonStore) -> HubJson {
    let mut users: Vec<(String, HubJson)> = store
        .users
        .iter()
        .map(|(uid, entry)| {
            let mut fields = vec![
                ("until".to_string(), HubJson::Str(entry.until.clone())),
                ("reason".to_string(), HubJson::Str(entry.reason.clone())),
            ];
            if let Some(since) = &entry.since {
                fields.push(("since".to_string(), HubJson::Str(since.clone())));
            }
            if let Some(cap) = &entry.cap {
                fields.push(("cap".to_string(), HubJson::Str(cap.clone())));
            }
            if let Some(jb_next) = &entry.jb_next {
                fields.push(("jb_next".to_string(), HubJson::Str(jb_next.clone())));
            }
            if let Some(attempts) = entry.jb_attempts {
                fields.push(("jb_attempts".to_string(), HubJson::Int(attempts)));
            }
            (uid.clone(), HubJson::Obj(fields))
        })
        .collect();
    users.sort_by(|a, b| a.0.cmp(&b.0));
    HubJson::Obj(vec![("users".to_string(), HubJson::Obj(users))])
}

/// common::Json と hub::Json の相互変換（形は同一）。
fn hub_json_from_common(value: &Json) -> HubJson {
    match value {
        Json::Null => HubJson::Null,
        Json::Bool(b) => HubJson::Bool(*b),
        Json::Int(n) => HubJson::Int(*n),
        Json::Num(n) => HubJson::Num(*n),
        Json::Str(text) => HubJson::Str(text.clone()),
        Json::Arr(items) => HubJson::Arr(items.iter().map(hub_json_from_common).collect()),
        Json::Obj(pairs) => HubJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), hub_json_from_common(v)))
                .collect(),
        ),
    }
}

fn hub_json_to_common(value: &HubJson) -> Json {
    match value {
        HubJson::Null => Json::Null,
        HubJson::Bool(b) => Json::Bool(*b),
        HubJson::Int(n) => Json::Int(*n),
        HubJson::Num(n) => Json::Num(*n),
        HubJson::Str(text) => Json::Str(text.clone()),
        HubJson::Arr(items) => Json::Arr(items.iter().map(hub_json_to_common).collect()),
        HubJson::Obj(pairs) => Json::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), hub_json_to_common(v)))
                .collect(),
        ),
    }
}

/// 逮捕ストアを data/prison.json から読む（元: prison.PrisonStore._load）。
/// 読めなければ空で始める。features::Data の初期化から呼ばれる。
pub fn load_prison_store() -> PrisonStore {
    let path = data_file("prison.json");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return PrisonStore::new();
    };
    match crate::logic::support::common::parse_json(&raw) {
        Some(json) => PrisonStore::from_json(&hub_json_from_common(&json)),
        None => PrisonStore::new(),
    }
}

/// 逮捕ストアを data/prison.json へ書く（元: PrisonStore._save、原子的）。
pub fn save_prison(store: &PrisonStore) {
    let path = data_file("prison.json");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    let text = dump_json(&hub_json_to_common(&prison_to_json(store)));
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// 脱獄を試みて結果文を返す（元: money_panel の _jailbreak）。
/// money_panel 本体が未配線のため、呼び出し側はまだ無い。
pub fn jailbreak_message(data: &Data, user_id: u64) -> String {
    let mut store = data.prison.lock().unwrap();
    match store.attempt_jailbreak(user_id as i64, now_epoch(), &mut rand::thread_rng()) {
        JailbreakOutcome::Success { .. } => {
            save_prison(&store);
            "🔓 **脱獄成功！** 釈放されました。".to_string()
        }
        JailbreakOutcome::Failure { remaining, .. } => {
            save_prison(&store);
            format!(
                "🔒 脱獄に失敗しました…（釈放まであと{}）",
                prison::format_remaining(remaining)
            )
        }
        JailbreakOutcome::Cooldown { wait_seconds, .. } => format!(
            "まだ脱獄を試みられません（あと{}）。",
            prison::format_remaining(wait_seconds)
        ),
        JailbreakOutcome::NotImprisoned => "逮捕されていません。".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genre_split_counts() {
        assert_eq!(filtered_ids(Some("party")).len(), 15);
        assert_eq!(filtered_ids(Some("word")).len(), 16);
        assert_eq!(filtered_ids(Some("solo")).len(), 9);
        assert_eq!(filtered_ids(Some("board")).len(), 8);
        assert_eq!(filtered_ids(None).len(), 48);
    }

    #[test]
    fn paging() {
        assert_eq!(page_count(48), 2);
        assert_eq!(page_count(25), 1);
        assert_eq!(page_count(15), 1);
        assert_eq!(page_count(0), 1);
    }

    #[test]
    fn select_label_preview_suffix() {
        let ito = guide("ito").unwrap();
        assert_eq!(select_label(ito), "たとえナンバー（開発先行公開）");
        let uno = guide("uno").unwrap();
        assert_eq!(select_label(uno), uno.name);
    }

    #[test]
    fn guide_for_discord_omits_meta_sections() {
        let text = guide_for_discord("uno", 4096);
        assert!(!text.is_empty());
        // 「人数」「所要時間」「コマンド」の節は丸ごと落ちる。
        assert!(!text.contains("**人数**"));
        assert!(!text.contains("**所要時間**"));
        assert!(!text.contains("**コマンド**"));
    }

    #[test]
    fn guide_for_discord_preview_prefix_and_truncation() {
        let text = guide_for_discord("ito", 4096);
        assert!(text.starts_with("⚠ **開発先行公開**"));
        let short = guide_for_discord("ito", 200);
        assert!(short.chars().count() <= 200);
        assert!(short.ends_with("…（続きは各ゲームのヘルプをご覧ください）"));
    }

    #[test]
    fn ranking_body_empty_and_filled() {
        let data = Data::new();
        assert_eq!(ranking_body(&data, 42, "gomoku"), None);
        {
            let mut ranking = data.party_ranking.lock().unwrap();
            ranking.record_win(42, 7, "gomoku", "2026-12");
        }
        {
            let mut elo = data.elo.lock().unwrap();
            elo.record_match(42, "gomoku", 7, 8);
        }
        let body = ranking_body(&data, 42, "gomoku").unwrap();
        assert!(body.contains("**勝利数**"));
        assert!(body.contains("<@7> — 1勝"));
        assert!(body.contains("**レート上位（対人戦）**"));
        assert!(body.contains("レート"));
    }

    #[test]
    fn monthly_body_empty_and_filled() {
        let mut ranking = PartyRanking::new(false);
        assert_eq!(monthly_body(&ranking, 42), None);
        assert!(monthly_title().starts_with("今月のゲーム王（"));
        let (year, month) = jst_year_month(now_epoch());
        let key = party_ranking::month_key(year, month);
        ranking.record_win(42, 7, "gomoku", &key);
        let body = monthly_body(&ranking, 42).unwrap();
        assert!(body.contains("<@7> — **1勝**"));
        assert!(body.contains("🥇"));
    }

    #[test]
    fn prison_json_roundtrip() {
        let mut store = PrisonStore::new();
        let now = 1_900_000_000.0;
        store.imprison(7, 30.0, 0.0, "steal", now);
        let json = prison_to_json(&store);
        let mut restored = PrisonStore::from_json(&json);
        assert!(restored.is_imprisoned(7, now));
        assert_eq!(
            restored.users.get("7").map(|e| e.reason.as_str()),
            Some("steal")
        );
        let text = dump_json(&hub_json_to_common(&json));
        assert!(text.contains("\"users\""));
    }

    #[test]
    fn jailbreak_not_imprisoned() {
        let data = Data::new();
        assert_eq!(jailbreak_message(&data, 999), "逮捕されていません。");
    }

    #[test]
    fn board_sessions_from_state() {
        let players = |black: &str, white: Option<&str>| {
            let white_json = match white {
                Some(name) => Json::Obj(vec![
                    ("id".to_string(), Json::Int(2)),
                    ("name".to_string(), Json::Str(name.to_string())),
                ]),
                None => Json::Null,
            };
            Json::Obj(vec![
                (
                    black.to_string(),
                    Json::Obj(vec![
                        ("id".to_string(), Json::Int(1)),
                        ("name".to_string(), Json::Str("host".to_string())),
                    ]),
                ),
                ("white".to_string(), white_json),
            ])
        };
        // gomoku（players は black/white）
        let mut rows = vec!["...............".to_string(); 15];
        rows[7] = ".......●.......".to_string();
        let state = Json::Obj(vec![
            ("difficulty".to_string(), Json::Int(5)),
            ("host_id".to_string(), Json::Int(1)),
            ("players".to_string(), players("black", Some("guest"))),
            (
                "board".to_string(),
                Json::Arr(rows.into_iter().map(Json::Str).collect()),
            ),
            ("turn".to_string(), Json::Str("○".to_string())),
            (
                "last_move".to_string(),
                Json::Arr(vec![Json::Int(7), Json::Int(7)]),
            ),
        ]);
        let session = super::super::gomoku::session_from_state(&state).unwrap();
        assert_eq!(session.black, 1);
        assert_eq!(session.white, Some(2));
        assert_eq!(session.last_move, Some((7, 7)));
        // connect4（turn は red/yellow）
        let mut rows = vec![".......".to_string(); 6];
        rows[5] = "...R...".to_string();
        let state = Json::Obj(vec![
            ("difficulty".to_string(), Json::Int(3)),
            ("host_id".to_string(), Json::Int(1)),
            (
                "players".to_string(),
                Json::Obj(vec![
                    (
                        "red".to_string(),
                        Json::Obj(vec![
                            ("id".to_string(), Json::Int(1)),
                            ("name".to_string(), Json::Str("host".to_string())),
                        ]),
                    ),
                    ("yellow".to_string(), Json::Null),
                ]),
            ),
            (
                "board".to_string(),
                Json::Arr(rows.into_iter().map(Json::Str).collect()),
            ),
            ("turn".to_string(), Json::Str("red".to_string())),
            ("last_move".to_string(), Json::Null),
        ]);
        let session = super::super::connect4::session_from_state(&state).unwrap();
        assert_eq!(session.red, 1);
        assert_eq!(session.yellow, None);
        // othello
        let mut rows = vec!["........".to_string(); 8];
        rows[3] = "...○●...".to_string();
        rows[4] = "...●○...".to_string();
        let state = Json::Obj(vec![
            ("difficulty".to_string(), Json::Int(5)),
            ("host_id".to_string(), Json::Int(1)),
            ("players".to_string(), players("black", Some("guest"))),
            (
                "board".to_string(),
                Json::Arr(rows.into_iter().map(Json::Str).collect()),
            ),
            ("turn".to_string(), Json::Str("●".to_string())),
            ("pass_count".to_string(), Json::Int(1)),
        ]);
        let session = super::super::othello::session_from_state(&state).unwrap();
        assert_eq!(session.pass_count, 1);
        assert_eq!(session.white, Some(2));
    }

    #[test]
    fn shinkei_session_from_state() {
        let cards: Vec<Json> = "AABB".chars().map(|c| Json::Str(c.to_string())).collect();
        let state = Json::Obj(vec![
            ("host_id".to_string(), Json::Int(9)),
            (
                "players".to_string(),
                Json::Arr(vec![
                    Json::Arr(vec![
                        Json::Int(1),
                        Json::Obj(vec![
                            ("id".to_string(), Json::Int(1)),
                            ("name".to_string(), Json::Str("a".to_string())),
                        ]),
                    ]),
                    Json::Arr(vec![
                        Json::Int(2),
                        Json::Obj(vec![
                            ("id".to_string(), Json::Int(2)),
                            ("name".to_string(), Json::Str("b".to_string())),
                        ]),
                    ]),
                ]),
            ),
            ("cards".to_string(), Json::Arr(cards)),
            (
                "matched".to_string(),
                Json::Arr(vec![Json::Arr(vec![Json::Int(0), Json::Int(1)])]),
            ),
            (
                "scores".to_string(),
                Json::Arr(vec![
                    Json::Arr(vec![Json::Int(1), Json::Int(1)]),
                    Json::Arr(vec![Json::Int(2), Json::Int(0)]),
                ]),
            ),
            ("turn_index".to_string(), Json::Int(1)),
        ]);
        // カードは PAIRS*2 枚必要なので、この形（4枚）は弾かれる。
        assert!(super::super::shinkei::session_from_state(&state).is_none());
    }
}
