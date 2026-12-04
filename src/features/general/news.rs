//! ニュース通知の Discord 配線。
//! 元: src/core/general/news/cog.py（NewsCog / NewsSettingsView /
//! _CustomFeedModal）+ feeds.py の fetch_feed / fetch_custom_feed。
//!
//! 呼び出し形態は Python 版どおり:
//! - 専用コマンドは持たない。入口は /support の「通知」→「ニュース通知」
//!   （open_panel。サーバー管理者のみ設定変更可）。
//! - 15分ごとのポーリング（spawn_tasks → poll_once）が、GDELT の新着と
//!   管理者が登録したカスタム RSS/Atom（最大3件）の新着を設定チャンネルへ
//!   まとめて投稿する。初回は既存記事を遡って投稿せず取り込みだけ行う。
//! - 設定は guild_settings の news セクション（既定 OFF）。
//!
//! 既知の差分 / TODO:
//! - GDELT 取得はトピック単位で共有し、Python 版と同じく並列でなく
//!   6秒間隔を空けて順に取る。429 のトピックは最低30分バックオフする。
//! - ポーリング状態（バックオフ時刻）はプロセス内メモリのみ
//!   （Python 版もメモリ保持）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle, Message,
};

use super::econ::{disable_components, now_epoch, wait_owner_action};
use crate::features::game::lobby::respond_ephemeral;
use crate::features::game::party::{modal_field, prompt_modal, respond_modal_ephemeral};
use crate::features::support::GuildSettingsStore;
use crate::features::{Context, Data, Error};
use crate::logic::general::news::{
    self, NewsItem, CUSTOM_FETCH_LIMIT, CUSTOM_FETCH_SPACING_SECONDS, FETCH_SPACING_SECONDS,
    MAX_POSTS_PER_POLL, POLL_MINUTES, RATE_LIMIT_BACKOFF_SECONDS, TOPICS, USER_AGENT,
};
use crate::logic::support::common::Json;
use crate::logic::support::guild_settings::{
    news_settings, CustomFeed, NewsSettings, MAX_CUSTOM_FEEDS, NEWS_SECTION, NEWS_SEEN_LIMIT,
};
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

const PANEL_TIMEOUT: Duration = Duration::from_secs(600);
const CARD_COLOR: u32 = 0xFF_FF_FF;

// ---------------------------------------------------------------------
// 状態と取得（feeds.fetch_feed / fetch_custom_feed）
// ---------------------------------------------------------------------

/// ニュース配線の状態（Data に1つ持つ）。
pub struct NewsFeature {
    transport: Arc<dyn HttpTransport>,
    /// 429 を受けたトピックの再試行時刻（cog._topic_backoff）。
    topic_backoff: HashMap<String, Instant>,
}

impl NewsFeature {
    pub fn load_default() -> Self {
        Self::with_transport(Arc::new(ReqwestTransport))
    }

    pub fn with_transport(transport: Arc<dyn HttpTransport>) -> Self {
        Self {
            transport,
            topic_backoff: HashMap::new(),
        }
    }

    fn backoff_until(&self, topic_key: &str) -> Option<Instant> {
        self.topic_backoff.get(topic_key).copied()
    }

    fn set_backoff(&mut self, topic_key: &str, until: Instant) {
        self.topic_backoff.insert(topic_key.to_string(), until);
    }
}

/// 取得失敗の分類（feeds.RateLimited と、その他の例外）。
#[derive(Debug, Clone, PartialEq)]
pub enum FetchError {
    RateLimited(Option<f64>),
    Failed,
}

/// 1トピックを GDELT から取得する（feeds.fetch_feed）。
pub async fn fetch_feed(
    feature: &Mutex<NewsFeature>,
    topic_key: &str,
) -> Result<Vec<NewsItem>, FetchError> {
    let transport = feature.lock().unwrap().transport.clone();
    let Some(url) = news::build_url(topic_key) else {
        return Err(FetchError::Failed);
    };
    let request = HttpRequest::get(url)
        .with_header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(20));
    let response = transport
        .request(request)
        .await
        .map_err(|_| FetchError::Failed)?;
    if response.status == 429 {
        return Err(FetchError::RateLimited(news::parse_retry_after(
            response.header("Retry-After"),
        )));
    }
    if response.status != 200 {
        return Err(FetchError::Failed);
    }
    Ok(news::parse_doc(&response.text(), topic_key, 20))
}

/// カスタムフィードを1つ取得する（feeds.fetch_custom_feed）。
pub async fn fetch_custom_feed(
    feature: &Mutex<NewsFeature>,
    url: &str,
) -> Result<Vec<NewsItem>, FetchError> {
    let transport = feature.lock().unwrap().transport.clone();
    let request = HttpRequest::get(url)
        .with_header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(20));
    let response = transport
        .request(request)
        .await
        .map_err(|_| FetchError::Failed)?;
    if response.status != 200 {
        return Err(FetchError::Failed);
    }
    Ok(news::parse_feed_xml(&response.text(), CUSTOM_FETCH_LIMIT))
}

// ---------------------------------------------------------------------
// 設定パネル（NewsSettingsView）
// ---------------------------------------------------------------------

/// ニュース設定パネルの状態。
pub struct NewsPanelState {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub feeds: Vec<String>,
    pub custom_feeds: Vec<CustomFeed>,
    pub notice: Option<String>,
}

impl NewsPanelState {
    pub fn from_settings(settings: &NewsSettings) -> Self {
        let mut feeds: Vec<String> = settings
            .feeds
            .iter()
            .filter(|key| news::topic_label(key).is_some())
            .cloned()
            .collect();
        if feeds.is_empty() {
            feeds.push("top".to_string());
        }
        Self {
            enabled: settings.enabled,
            channel_id: settings.channel_id,
            feeds,
            custom_feeds: settings.custom_feeds.clone(),
            notice: None,
        }
    }
}

/// 設定パネルの説明文（Python 版 NewsSettingsView.embed）。
pub fn settings_description(state: &NewsPanelState) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(notice) = &state.notice {
        lines.push(notice.clone());
    }
    let on_off = if state.enabled { "ON" } else { "OFF" };
    let channel = match state.channel_id {
        Some(id) => format!("<#{id}>"),
        None => "未設定".to_string(),
    };
    let labels: Vec<&str> = state
        .feeds
        .iter()
        .filter_map(|key| news::topic_label(key))
        .collect();
    lines.push(format!(
        "現在の設定: **{on_off}** / 投稿先: {channel} / トピック: {}",
        labels.join("・")
    ));
    if state.custom_feeds.is_empty() {
        lines.push(format!(
            "カスタムフィード: なし（最大{MAX_CUSTOM_FEEDS}件まで追加できます）"
        ));
    } else {
        let names: Vec<String> = state
            .custom_feeds
            .iter()
            .map(|feed| format!("「{}」", feed.name))
            .collect();
        lines.push(format!(
            "カスタムフィード（{}/{}）: {}",
            state.custom_feeds.len(),
            MAX_CUSTOM_FEEDS,
            names.join("、")
        ));
    }
    lines.push(
        "保存すると、世界のニュースメディアから集めた新着記事が15分おきにまとめて投稿されます（データ: GDELT Project）。有効にした直後は既存の記事を遡って投稿せず、新着分から届きます。"
            .to_string(),
    );
    lines.join("\n")
}

pub fn settings_embed(state: &NewsPanelState) -> CreateEmbed {
    CreateEmbed::new()
        .title("ニュース通知の設定")
        .description(settings_description(state))
        .color(CARD_COLOR)
}

pub fn settings_components(state: &NewsPanelState) -> Vec<CreateActionRow> {
    let topic_options: Vec<CreateSelectMenuOption> = TOPICS
        .iter()
        .map(|(key, label, _)| {
            CreateSelectMenuOption::new(*label, *key)
                .default_selection(state.feeds.iter().any(|f| f == key))
        })
        .collect();
    let mut rows = vec![
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "news:channel",
                CreateSelectMenuKind::Channel {
                    channel_types: Some(vec![serenity::ChannelType::Text]),
                    default_channels: state.channel_id.map(|id| vec![ChannelId::new(id as u64)]),
                },
            )
            .placeholder("投稿先チャンネル"),
        ),
        CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "news:feeds",
                CreateSelectMenuKind::String {
                    options: topic_options,
                },
            )
            .placeholder("購読するトピック（複数選択可）")
            .min_values(1)
            .max_values(TOPICS.len() as u8),
        ),
        CreateActionRow::Buttons(vec![
            CreateButton::new("news:save")
                .label("保存してONにする")
                .style(ButtonStyle::Primary),
            CreateButton::new("news:off")
                .label("通知をOFFにする")
                .style(ButtonStyle::Secondary),
        ]),
        CreateActionRow::Buttons(vec![CreateButton::new("news:custom_add")
            .label("カスタムフィードを追加")
            .style(ButtonStyle::Secondary)
            .disabled(state.custom_feeds.len() >= MAX_CUSTOM_FEEDS)]),
    ];
    if !state.custom_feeds.is_empty() {
        let options: Vec<CreateSelectMenuOption> = state
            .custom_feeds
            .iter()
            .enumerate()
            .map(|(index, feed)| {
                CreateSelectMenuOption::new(truncate_chars(&feed.name, 100), index.to_string())
                    .description(truncate_chars(&feed.url, 100))
            })
            .collect();
        rows.push(CreateActionRow::SelectMenu(
            CreateSelectMenu::new(
                "news:custom_remove",
                CreateSelectMenuKind::String { options },
            )
            .placeholder("カスタムフィードを削除"),
        ));
    }
    rows
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn string_values(interaction: &serenity::ComponentInteraction) -> Vec<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
        _ => Vec::new(),
    }
}

async fn update_settings(
    http: &serenity::Context,
    interaction: &serenity::ComponentInteraction,
    state: &NewsPanelState,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(settings_embed(state))
                    .components(settings_components(state)),
            ),
        )
        .await?;
    Ok(())
}

fn custom_feeds_json(feeds: &[CustomFeed]) -> Json {
    Json::Arr(
        feeds
            .iter()
            .map(|feed| {
                Json::Obj(vec![
                    ("name".to_string(), Json::Str(feed.name.clone())),
                    ("url".to_string(), Json::Str(feed.url.clone())),
                ])
            })
            .collect(),
    )
}

/// /support の「ニュース通知」からの入口。
/// 非管理者には現在の状態だけを ephemeral で返す（Python 版と同じ）。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let Some(guild_id) = interaction.guild_id.map(|g| g.get()) else {
        respond_ephemeral(http, interaction, "サーバー内でのみ使えます。").await?;
        return Ok(());
    };
    data.guild_settings.ensure_loaded(now_epoch());
    let raw = data
        .guild_settings
        .get_raw_section(guild_id as i64, NEWS_SECTION);
    let settings = news_settings(&raw);
    let is_admin =
        crate::features::support::support_permissions(interaction.member.as_ref()).manage_guild;
    if !is_admin {
        let on_off = if settings.enabled { "ON" } else { "OFF" };
        let channel = match settings.channel_id {
            Some(id) => format!("<#{id}>"),
            None => "未設定".to_string(),
        };
        let labels: Vec<&str> = settings
            .feeds
            .iter()
            .filter_map(|key| news::topic_label(key))
            .collect();
        let labels = if labels.is_empty() {
            "未設定".to_string()
        } else {
            labels.join("・")
        };
        respond_ephemeral(
            http,
            interaction,
            &format!(
                "ニュース通知は現在 **{on_off}** です（投稿先: {channel} / トピック: {labels} / カスタムフィード: {}件）。\n設定の変更にはサーバー管理権限が必要です。",
                settings.custom_feeds.len()
            ),
        )
        .await?;
        return Ok(());
    }
    let state = NewsPanelState::from_settings(&settings);
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(settings_embed(&state))
                    .components(settings_components(&state)),
            ),
        )
        .await?;
    let message = interaction.get_response(http).await?;
    drive_settings_panel(ctx, data, message, owner, guild_id as i64, state).await
}

/// ニュース設定パネルの操作ループ。
pub async fn drive_settings_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
    guild_id: i64,
    mut state: NewsPanelState,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "news:channel" => {
                if let serenity::ComponentInteractionDataKind::ChannelSelect { values } =
                    &interaction.data.kind
                {
                    if let Some(channel) = values.first() {
                        state.channel_id = Some(channel.get() as i64);
                        state.notice = None;
                    }
                }
                update_settings(http, &interaction, &state).await?;
            }
            "news:feeds" => {
                let values = string_values(&interaction);
                if !values.is_empty() {
                    state.feeds = values;
                    state.notice = None;
                }
                update_settings(http, &interaction, &state).await?;
            }
            "news:save" => {
                let Some(channel_id) = state.channel_id else {
                    state.notice = Some("投稿先チャンネルを選んでください。".to_string());
                    update_settings(http, &interaction, &state).await?;
                    continue;
                };
                data.guild_settings.update_raw_section(
                    guild_id,
                    NEWS_SECTION,
                    &[
                        ("enabled".to_string(), Some(Json::Bool(true))),
                        ("channel_id".to_string(), Some(Json::Int(channel_id))),
                        (
                            "feeds".to_string(),
                            Some(Json::Arr(
                                state.feeds.iter().map(|f| Json::Str(f.clone())).collect(),
                            )),
                        ),
                        (
                            "custom_feeds".to_string(),
                            Some(custom_feeds_json(&state.custom_feeds)),
                        ),
                    ],
                    now_epoch(),
                );
                state.enabled = true;
                state.notice =
                    Some("ニュース通知を保存しました。新着記事から届きます。".to_string());
                update_settings(http, &interaction, &state).await?;
            }
            "news:off" => {
                data.guild_settings.update_raw_section(
                    guild_id,
                    NEWS_SECTION,
                    &[("enabled".to_string(), Some(Json::Bool(false)))],
                    now_epoch(),
                );
                state.enabled = false;
                state.notice = Some("ニュース通知をOFFにしました。".to_string());
                update_settings(http, &interaction, &state).await?;
            }
            "news:custom_add" => {
                let modal = CreateModal::new("news:custom_add", "カスタムフィードを追加")
                    .components(vec![
                        CreateActionRow::InputText(
                            CreateInputText::new(InputTextStyle::Short, "フィード名", "name")
                                .max_length(50)
                                .required(false)
                                .placeholder("例: ○○公式ブログ"),
                        ),
                        CreateActionRow::InputText(
                            CreateInputText::new(
                                InputTextStyle::Short,
                                "RSS / Atom フィードのURL",
                                "url",
                            )
                            .max_length(500)
                            .required(true)
                            .placeholder("https://example.com/feed"),
                        ),
                    ]);
                if let Some(submit) = prompt_modal(
                    http,
                    &shard,
                    &interaction,
                    modal,
                    "news:custom_add",
                    owner,
                    300,
                )
                .await
                {
                    let name = modal_field(&submit, "name").trim().to_string();
                    let url = modal_field(&submit, "url").trim().to_string();
                    if !url.starts_with("https://") && !url.starts_with("http://") {
                        state.notice = Some(
                            "URLは http:// または https:// で始まるものを入力してください。"
                                .to_string(),
                        );
                    } else if state.custom_feeds.len() >= MAX_CUSTOM_FEEDS {
                        state.notice = Some(format!(
                            "カスタムフィードは{MAX_CUSTOM_FEEDS}件までです。不要なものを削除してください。"
                        ));
                    } else {
                        let shown = if name.is_empty() {
                            url.clone()
                        } else {
                            name.clone()
                        };
                        state.custom_feeds.push(CustomFeed {
                            name: if name.is_empty() { url.clone() } else { name },
                            url,
                        });
                        state.notice = Some(format!(
                            "カスタムフィード「{shown}」を追加しました（保存ボタンで反映されます）。"
                        ));
                    }
                    let notice = state.notice.clone().unwrap_or_default();
                    let _ = respond_modal_ephemeral(http, &submit, &notice).await;
                    let _ = message
                        .channel_id
                        .edit_message(
                            http,
                            message.id,
                            serenity::EditMessage::new()
                                .embed(settings_embed(&state))
                                .components(settings_components(&state)),
                        )
                        .await;
                }
            }
            "news:custom_remove" => {
                if let Some(value) = string_values(&interaction).first() {
                    if let Ok(index) = value.parse::<usize>() {
                        if index < state.custom_feeds.len() {
                            let removed = state.custom_feeds.remove(index);
                            state.notice = Some(format!(
                                "カスタムフィード「{}」を削除しました（保存ボタンで反映されます）。",
                                removed.name
                            ));
                        }
                    }
                }
                update_settings(http, &interaction, &state).await?;
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------
// 定期ポーリング（cog.poll_once）
// ---------------------------------------------------------------------

fn append_seen(seen: &mut Vec<String>, items: &[NewsItem]) {
    for item in items {
        if !seen.contains(&item.link) {
            seen.push(item.link.clone());
        }
    }
}

fn tail_limit(values: Vec<String>, limit: usize) -> Vec<String> {
    if values.len() > limit {
        values[values.len() - limit..].to_vec()
    } else {
        values
    }
}

fn str_arr(values: &[String]) -> Json {
    Json::Arr(values.iter().map(|v| Json::Str(v.clone())).collect())
}

async fn send_text(ctx: &serenity::Context, channel_id: i64, content: &str) -> bool {
    ChannelId::new(channel_id as u64)
        .send_message(ctx, CreateMessage::new().content(content))
        .await
        .is_ok()
}

/// 有効なサーバーへ新着を投稿し、投稿したメッセージ数を返す（cog.poll_once）。
pub async fn poll_once(
    ctx: &serenity::Context,
    feature: &Mutex<NewsFeature>,
    guild_settings: &GuildSettingsStore,
) -> usize {
    guild_settings.ensure_loaded(now_epoch());
    let mut targets: Vec<(i64, NewsSettings)> = Vec::new();
    for (guild_id_text, raw) in guild_settings.all_raw_sections(NEWS_SECTION) {
        let Ok(guild_id) = guild_id_text.parse::<i64>() else {
            continue;
        };
        let settings = news_settings(&raw);
        if !settings.enabled || settings.channel_id.is_none() {
            continue;
        }
        let has_topics = settings
            .feeds
            .iter()
            .any(|key| news::topic_label(key).is_some());
        if !has_topics && settings.custom_feeds.is_empty() {
            continue;
        }
        targets.push((guild_id, settings));
    }
    if targets.is_empty() {
        return 0;
    }

    // 取得はサーバー間で共有する（同じトピックは1回だけ取る）。
    // GDELT の制限に当たらないよう並列でなく間隔を空けて順に取る。
    let mut wanted: Vec<String> = Vec::new();
    for (_, settings) in &targets {
        for key in &settings.feeds {
            if news::topic_label(key).is_some() && !wanted.contains(key) {
                wanted.push(key.clone());
            }
        }
    }
    wanted.sort();
    let mut fetched: HashMap<String, Vec<NewsItem>> = HashMap::new();
    let mut first = true;
    for key in &wanted {
        let backoff_until = feature.lock().unwrap().backoff_until(key);
        if let Some(until) = backoff_until {
            if until > Instant::now() {
                continue;
            }
        }
        if !first {
            tokio::time::sleep(Duration::from_secs(FETCH_SPACING_SECONDS as u64)).await;
        }
        first = false;
        match fetch_feed(feature, key).await {
            Ok(items) => {
                fetched.insert(key.clone(), items);
            }
            Err(FetchError::RateLimited(retry_after)) => {
                let backoff = retry_after
                    .unwrap_or(0.0)
                    .max(RATE_LIMIT_BACKOFF_SECONDS as f64);
                feature
                    .lock()
                    .unwrap()
                    .set_backoff(key, Instant::now() + Duration::from_secs_f64(backoff));
                tracing::info!(
                    "news: GDELT が混雑しています（429）。topic={key} は {:.0} 分ほど取得を休みます",
                    backoff / 60.0
                );
            }
            Err(FetchError::Failed) => {
                tracing::warn!("news: 取得に失敗 topic={key}");
            }
        }
    }
    // カスタムフィードは URL 単位で共有して取る。
    let mut custom_wanted: Vec<String> = Vec::new();
    for (_, settings) in &targets {
        for feed in &settings.custom_feeds {
            if !custom_wanted.contains(&feed.url) {
                custom_wanted.push(feed.url.clone());
            }
        }
    }
    custom_wanted.sort();
    let mut custom_fetched: HashMap<String, Vec<NewsItem>> = HashMap::new();
    for url in &custom_wanted {
        tokio::time::sleep(Duration::from_secs(CUSTOM_FETCH_SPACING_SECONDS as u64)).await;
        match fetch_custom_feed(feature, url).await {
            Ok(items) => {
                custom_fetched.insert(url.clone(), items);
            }
            Err(_) => {
                tracing::warn!("news: カスタムフィードの取得に失敗 url={url}");
            }
        }
    }

    let mut posted = 0usize;
    for (guild_id, settings) in &targets {
        let channel_id = settings.channel_id.unwrap_or(0);
        let mut updates: Vec<(String, Option<Json>)> = Vec::new();

        // --- GDELT トピック ---
        let mut items: Vec<NewsItem> = Vec::new();
        for key in &settings.feeds {
            if let Some(list) = fetched.get(key) {
                items.extend(list.iter().cloned());
            }
        }
        if !items.is_empty() {
            items.sort_by_key(|item| std::cmp::Reverse(item.published.unwrap_or(i64::MIN)));
            let (fresh, seeded) = news::select_new(&items, &settings.seen, MAX_POSTS_PER_POLL);
            // 既読は「投稿できたとき」にだけ付ける。
            let mut delivered = seeded || fresh.is_empty();
            if !seeded && !fresh.is_empty() {
                let feed_keys: Vec<&str> = settings.feeds.iter().map(|k| k.as_str()).collect();
                if send_text(ctx, channel_id, &news::format_post(&fresh, &feed_keys)).await {
                    posted += 1;
                    delivered = true;
                } else {
                    tracing::error!("news: 投稿に失敗 guild={guild_id} channel={channel_id}");
                }
            }
            if delivered {
                let mut seen = settings.seen.clone();
                append_seen(&mut seen, &items);
                updates.push((
                    "seen".to_string(),
                    Some(str_arr(&tail_limit(seen, NEWS_SEEN_LIMIT))),
                ));
            }
        }

        // --- カスタムフィード ---
        if !settings.custom_feeds.is_empty() {
            let mut custom_seen = settings.custom_seen.clone();
            let mut seeded_urls = settings.custom_seeded.clone();
            let mut custom_changed = false;
            for feed in &settings.custom_feeds {
                let Some(feed_items) = custom_fetched.get(&feed.url) else {
                    continue; // 取得失敗時は状態を触らず次回に回す
                };
                custom_changed = true;
                if !seeded_urls.contains(&feed.url) {
                    // 登録後の初回は取り込みだけ（遡って投稿しない）。
                    append_seen(&mut custom_seen, feed_items);
                    seeded_urls.push(feed.url.clone());
                    continue;
                }
                let (fresh, _) = news::select_new(feed_items, &custom_seen, MAX_POSTS_PER_POLL);
                if fresh.is_empty() {
                    append_seen(&mut custom_seen, feed_items);
                    continue;
                }
                if send_text(
                    ctx,
                    channel_id,
                    &news::format_custom_post(&fresh, &feed.name),
                )
                .await
                {
                    posted += 1;
                    append_seen(&mut custom_seen, feed_items);
                } else {
                    // 既読を進めないので、次回のチェックで送り直す。
                    tracing::error!(
                        "news: カスタムフィードの投稿に失敗 guild={guild_id} feed={}",
                        feed.name
                    );
                }
            }
            if custom_changed {
                updates.push((
                    "custom_seen".to_string(),
                    Some(str_arr(&tail_limit(custom_seen, NEWS_SEEN_LIMIT))),
                ));
                updates.push((
                    "custom_seeded".to_string(),
                    Some(str_arr(
                        &seeded_urls[..seeded_urls.len().min(MAX_CUSTOM_FEEDS)],
                    )),
                ));
            }
        }

        if !updates.is_empty() {
            guild_settings.update_raw_section(*guild_id, NEWS_SECTION, &updates, now_epoch());
        }
    }
    posted
}

/// 15分ごとのポーリングループを起動する（Python 版 tasks.loop(minutes=15)）。
/// main.rs の setup から ctx / data.news / data.guild_settings を渡す。
pub fn spawn_tasks(
    ctx: serenity::Context,
    feature: Arc<Mutex<NewsFeature>>,
    guild_settings: Arc<GuildSettingsStore>,
) {
    tokio::spawn(async move {
        loop {
            poll_once(&ctx, &feature, &guild_settings).await;
            tokio::time::sleep(Duration::from_secs(POLL_MINUTES as u64 * 60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::http::MockTransport;

    fn sample_state() -> NewsPanelState {
        NewsPanelState {
            enabled: true,
            channel_id: Some(777),
            feeds: vec!["top".to_string(), "sports".to_string()],
            custom_feeds: vec![CustomFeed {
                name: "公式ブログ".to_string(),
                url: "https://example.com/feed".to_string(),
            }],
            notice: None,
        }
    }

    #[test]
    fn settings_description_matches_python() {
        let description = settings_description(&sample_state());
        assert!(description.contains("**ON**"));
        assert!(description.contains("<#777>"));
        assert!(description.contains("日本のニュース・スポーツ"));
        assert!(description.contains("カスタムフィード（1/3）: 「公式ブログ」"));
        let empty = NewsPanelState {
            enabled: false,
            channel_id: None,
            feeds: vec!["top".to_string()],
            custom_feeds: Vec::new(),
            notice: Some("通知テスト".to_string()),
        };
        let description = settings_description(&empty);
        assert!(description.starts_with("通知テスト\n"));
        assert!(description.contains("カスタムフィード: なし（最大3件まで追加できます）"));
    }

    #[test]
    fn panel_state_defaults_feed_to_top() {
        let raw = Json::Obj(vec![("enabled".to_string(), Json::Bool(true))]);
        let state = NewsPanelState::from_settings(&news_settings(&raw));
        assert_eq!(state.feeds, vec!["top".to_string()]);
        assert!(state.enabled);
        assert_eq!(state.channel_id, None);
    }

    #[test]
    fn seen_helpers_match_python_limits() {
        let items = vec![
            NewsItem {
                feed_key: "top".to_string(),
                title: "a".to_string(),
                link: "https://e/1".to_string(),
                published: None,
            },
            NewsItem {
                feed_key: "top".to_string(),
                title: "b".to_string(),
                link: "https://e/1".to_string(),
                published: None,
            },
            NewsItem {
                feed_key: "top".to_string(),
                title: "c".to_string(),
                link: "https://e/2".to_string(),
                published: None,
            },
        ];
        let mut seen = vec!["https://e/0".to_string()];
        append_seen(&mut seen, &items);
        assert_eq!(seen, vec!["https://e/0", "https://e/1", "https://e/2"]);
        let many: Vec<String> = (0..70).map(|i| format!("L{i}")).collect();
        let tailed = tail_limit(many, NEWS_SEEN_LIMIT);
        assert_eq!(tailed.len(), 60);
        assert_eq!(tailed[0], "L10");
    }

    #[tokio::test]
    async fn fetch_feed_uses_mock_transport() {
        let body = serde_json::json!({
            "articles": [
                {"title": "記事A", "url": "https://example.com/a", "seendate": "20261110T030000Z"}
            ]
        });
        let mock = Arc::new(MockTransport::new(vec![MockTransport::json_response(
            200, &body,
        )]));
        let feature = Mutex::new(NewsFeature::with_transport(mock.clone()));
        let items = fetch_feed(&feature, "top").await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "記事A");
        {
            let requests = mock.requests.lock().unwrap();
            assert_eq!(requests.len(), 1);
            assert!(requests[0].url.starts_with(news::API_URL));
            assert!(requests[0]
                .headers
                .iter()
                .any(|(k, v)| k == "User-Agent" && v == USER_AGENT));
        }
        // 429 は RateLimited
        let mock = Arc::new(MockTransport::new(vec![Ok(
            crate::shared::http::HttpResponse {
                status: 429,
                headers: vec![("Retry-After".to_string(), "30".to_string())],
                body: Vec::new(),
            },
        )]));
        let feature = Mutex::new(NewsFeature::with_transport(mock));
        assert_eq!(
            fetch_feed(&feature, "top").await,
            Err(FetchError::RateLimited(Some(30.0)))
        );
    }

    #[test]
    fn components_include_remove_select_only_with_feeds() {
        let rows = settings_components(&sample_state());
        assert_eq!(rows.len(), 5);
        let mut state = sample_state();
        state.custom_feeds.clear();
        let rows = settings_components(&state);
        assert_eq!(rows.len(), 4);
    }
}
