//! `!ai` チャットAIの Discord 配線。
//! 元: core/general/ai/cog.py（AICog.ai / panel_chat）
//!
//! 呼び出し形態は Python 版どおりプレフィックスコマンド `!ai`。
//! プロバイダー選択・履歴判定・コンテキスト構築・Web 検索・数式整形の
//! 規則は logic 層（`crate::logic::general::ai`）と実行層
//! （`crate::features::general::ai_client`）に寄せ、ここは Discord との
//! やり取り（添付DL・履歴収集・typing・Embed 送信）だけを担う。
//!
//! 既知の差分:
//! - 数式画像（matplotlib の PNG）は Rust 版に無いため、Python 版で
//!   matplotlib が無い場合のフォールバック（文中数式は Unicode 変換、
//!   独立数式は latex コードブロック）で表示する。画像添付は行わない。
//! - PDF / DOCX 添付のテキスト抽出（pypdf / python-docx）は未移植で、
//!   原本の「読み取れませんでした」エラー文言を返す。
//! - リンク本文の charset は UTF-8 前提で読む（Python 版は charset
//!   推定を行う）。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use poise::serenity_prelude as serenity;
use serenity::{CreateEmbed, GetMessages, Message, Permissions};

use crate::features::{Context, Error};
use crate::logic::general::ai::{
    self, cog as ai_cog, context as ai_context, deepai_code, input as ai_input, latex, omnirush,
    preferences, provider_router, Json,
};
use crate::logic::general::web_search;
use crate::shared::http::HttpRequest;
use crate::shared::kv::KvStore;

use super::ai_client::{AiClients, AiFailure, OmniFailure};

/// ai_latex.SYSTEM_HINT（logic 層に無いため原本から転記）。
const LATEX_SYSTEM_HINT: &str = "数式はLaTeX記法で書いてください。独立した数式は $$...$$、文中の数式は $...$ を使います。数式の中に日本語は入れず、\\frac, \\sqrt, \\sum, \\int, 上付き・下付き、ギリシャ文字などの基本的なコマンドだけを使い、\\begin{pmatrix} や \\begin{cases} などの環境は避けてください。複数行になる式は行ごとに別々の $$...$$ に分けてください。ドル記号そのものは \\$ と書いてください。";

const BASE_SYSTEM: &str =
    "あなたはDiscord上の親切なアシスタントです。日本語で簡潔かつ正確に回答してください。";
const FAILURE_MESSAGE: &str =
    "AIへの問い合わせに失敗しました。しばらくしてから再試行してください。";
const UNAVAILABLE_MESSAGE: &str = "AI機能は現在利用できません。";
const USAGE_MESSAGE: &str = "使い方: `!ai 質問内容`（URLを含めると本文を読み込みます。履歴が必要な質問は自動で直近の会話も参照します。`--history=10` で明示指定、`--nolink` でリンク読み込みを無効化）";

/// AI 配線の状態（Data に1つ持つ）。
pub struct AiFeature {
    pub clients: Arc<AiClients>,
    prefs: std::sync::Mutex<AiPrefs>,
    cooldowns: std::sync::Mutex<HashMap<u64, Instant>>,
}

struct AiPrefs {
    model: KvStore,
    reasoning: KvStore,
}

impl AiFeature {
    pub fn load_default() -> Self {
        AiFeature {
            clients: Arc::new(AiClients::new()),
            prefs: std::sync::Mutex::new(AiPrefs {
                model: KvStore::new("ai_preferences"),
                reasoning: KvStore::new("reasoning_preferences"),
            }),
            cooldowns: std::sync::Mutex::new(HashMap::new()),
        }
    }

    /// 保存済みモデル設定（ai_preferences.get_model）。
    pub fn saved_model(&self, user_id: u64) -> Option<String> {
        let prefs = self.prefs.lock().ok()?;
        let map = convert_store(prefs.model.load_local());
        preferences::get_preference(&map, user_id as i64)
    }

    /// 保存済みの思考強度（ai_preferences.get_reasoning_effort）。
    pub fn saved_reasoning_effort(&self, user_id: u64) -> Option<String> {
        let prefs = self.prefs.lock().ok()?;
        let map = convert_store(prefs.reasoning.load_local());
        preferences::get_preference(&map, user_id as i64)
    }

    /// 既定モデルの保存（ai_preferences.set_model、バッチ BI で ai_ui から）。
    pub fn save_model(&self, user_id: u64, model: &str) {
        if let Ok(mut prefs) = self.prefs.lock() {
            let _ = prefs.model.set(
                &user_id.to_string(),
                crate::logic::support::common::Json::Str(model.to_string()),
            );
        }
    }

    /// 思考強度の保存（ai_preferences.set_reasoning_effort、バッチ BI）。
    pub fn save_reasoning_effort(&self, user_id: u64, effort: &str) {
        if let Ok(mut prefs) = self.prefs.lock() {
            let _ = prefs.reasoning.set(
                &user_id.to_string(),
                crate::logic::support::common::Json::Str(effort.to_string()),
            );
        }
    }

    /// 思考強度の削除（ai_preferences の reasoning 側 delete、バッチ BI）。
    pub fn clear_reasoning_effort(&self, user_id: u64) {
        if let Ok(mut prefs) = self.prefs.lock() {
            let _ = prefs.reasoning.delete(&user_id.to_string());
        }
    }

    /// コマンドクールダウン（1回/5秒/ユーザー）。残り秒を返す。
    pub fn cooldown_remaining(&self, user_id: u64) -> Option<f64> {
        let mut cooldowns = self.cooldowns.lock().ok()?;
        let now = Instant::now();
        if let Some(until) = cooldowns.get(&user_id) {
            if *until > now {
                return Some(until.duration_since(now).as_secs_f64());
            }
        }
        cooldowns.insert(user_id, now + Duration::from_secs(5));
        None
    }
}

/// KV ストア（support 側 Json）を ai 側 Json の表へ変換する。
fn convert_store(
    map: std::collections::BTreeMap<String, crate::logic::support::common::Json>,
) -> HashMap<String, Json> {
    map.into_iter()
        .map(|(key, value)| (key, convert_json(value)))
        .collect()
}

fn convert_json(value: crate::logic::support::common::Json) -> Json {
    use crate::logic::support::common::Json as SupportJson;
    match value {
        SupportJson::Null => Json::Null,
        SupportJson::Bool(b) => Json::Bool(b),
        SupportJson::Int(n) => Json::Int(n),
        SupportJson::Num(n) => Json::Num(n),
        SupportJson::Str(s) => Json::Str(s),
        SupportJson::Arr(items) => Json::Arr(items.into_iter().map(convert_json).collect()),
        SupportJson::Obj(pairs) => Json::Obj(
            pairs
                .into_iter()
                .map(|(k, v)| (k, convert_json(v)))
                .collect(),
        ),
    }
}

/// 解決済みのプロバイダー選択（cog.py の preferred 分解）。
#[derive(Debug, Clone, PartialEq)]
struct ProviderChoice {
    preferred: String,
    auto: bool,
    kios: Option<String>,
    apinex: Option<String>,
    numes: Option<String>,
    deepaicode: Option<String>,
    omnirush: Option<String>,
}

fn select_provider(preferred: &str) -> ProviderChoice {
    let part = |prefix: &str| -> Option<String> {
        preferred.strip_prefix(prefix).map(|rest| rest.to_string())
    };
    ProviderChoice {
        preferred: preferred.to_string(),
        auto: preferred == provider_router::AUTO_MODEL,
        kios: part("kiosapi::"),
        apinex: part("apinex::"),
        numes: part("numes::"),
        deepaicode: part("deepaicode::"),
        omnirush: if preferred.starts_with("omnirush::") {
            Some(preferred.to_string())
        } else {
            None
        },
    }
}

impl ProviderChoice {
    fn any_specific(&self) -> bool {
        self.kios.is_some()
            || self.apinex.is_some()
            || self.numes.is_some()
            || self.omnirush.is_some()
    }
}

/// 失敗分類 → プレフィックス版の返信文言（cog.py の except 節）。
fn prefix_failure_reply(failure: &AiFailure) -> String {
    match failure {
        AiFailure::Shown(message) => message.clone(),
        AiFailure::DeepAiAuth(_) => UNAVAILABLE_MESSAGE.to_string(),
        AiFailure::Omni(OmniFailure::LoginRequired(_))
        | AiFailure::Omni(OmniFailure::Unavailable(_)) => UNAVAILABLE_MESSAGE.to_string(),
        _ => FAILURE_MESSAGE.to_string(),
    }
}

/// 失敗分類 → パネル版の返信文言（panel_chat の except 節）。
fn panel_failure_reply(failure: &AiFailure) -> String {
    match failure {
AiFailure::Shown(message)
| AiFailure::DeepAiAuth(message)
| AiFailure::DeepAiGeneral(message) => message.clone(),
AiFailure::Omni(OmniFailure::LoginRequired(_)) => {
"OmniRushが未ログインです。Botと同じLinuxユーザーで `omnirush login` を実行してください。"
.to_string()
}
AiFailure::Omni(OmniFailure::Unavailable(_)) => {
"OmniRush CLIが見つかりません。Botの実行ユーザーから利用可能か確認してください。"
.to_string()
}
AiFailure::Omni(OmniFailure::Busy(message))
| AiFailure::Omni(OmniFailure::Error(message)) => message.clone(),
AiFailure::Failed => FAILURE_MESSAGE.to_string(),
}
}

/// 履歴判定用の軽い1回呼び出し（cog.py の ask_plain）。
async fn ask_plain(
    clients: &AiClients,
    choice: &ProviderChoice,
    messages: &[Json],
) -> Result<String, AiFailure> {
    if choice.auto {
        return clients.router_chat(messages, 1200).await.map(|a| a.text);
    }
    if let Some(model) = &choice.kios {
        return clients
            .router_chat_with_model("kiosapi", model, messages, None, 1200)
            .await
            .map(|a| a.text);
    }
    if let Some(model) = &choice.apinex {
        return clients
            .router_chat_with_model("apinex", model, messages, None, 1200)
            .await
            .map(|a| a.text);
    }
    if let Some(model) = &choice.numes {
        return clients
            .router_chat_with_model("numes", model, messages, None, 1200)
            .await
            .map(|a| a.text);
    }
    if choice.deepaicode.is_some() {
        return clients.deepai_chat(&choice.preferred, messages, None).await;
    }
    if let Some(model) = &choice.omnirush {
        let prompt = format!(
            "{}\n\n{}",
            ai::py_str_or_empty(messages.first().and_then(|m| m.get("content"))),
            ai::py_str_or_empty(messages.get(1).and_then(|m| m.get("content")))
        );
        return clients.omnirush_chat(model, &prompt, None).await;
    }
    clients.deepai_chat(&choice.preferred, messages, None).await
}

/// 履歴が必要かを判定する（cog.py の _judge_history）。
async fn judge_history(clients: &AiClients, choice: &ProviderChoice, prompt: &str) -> i64 {
    if ai_cog::history_hint_matches(prompt) {
        return ai_cog::HISTORY_AUTO_DEFAULT;
    }
    let messages = vec![
        ai::obj(vec![
            ("role", Json::Str("system".to_string())),
            (
                "content",
                Json::Str(ai_cog::HISTORY_JUDGE_PROMPT.to_string()),
            ),
        ]),
        ai::obj(vec![
            ("role", Json::Str("user".to_string())),
            ("content", Json::Str(ai::trunc_chars(prompt, 1500))),
        ]),
    ];
    let asked = tokio::time::timeout(
        Duration::from_secs(ai_cog::HISTORY_JUDGE_TIMEOUT as u64),
        ask_plain(clients, choice, &messages),
    )
    .await;
    match asked {
        Ok(Ok(text)) => ai_cog::parse_history_decision(&text),
        _ => 0,
    }
}

// ---------------------------------------------------------------------
// コンテキスト構築（ai_context.build_context）
// ---------------------------------------------------------------------

struct LinkOutcome {
    url: String,
    final_url: String,
    title: String,
    text: String,
    error: Option<String>,
    truncated: bool,
}

struct BuiltContext {
    text: String,
    links: Vec<LinkOutcome>,
    history_count: usize,
    reply_included: bool,
}

impl BuiltContext {
    /// ContextResult.summary_lines。
    fn summary_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for link in &self.links {
            let shown = if link.final_url.is_empty() {
                &link.url
            } else {
                &link.final_url
            };
            let host = url_host(shown);
            match &link.error {
                None => {
                    let label = if link.title.is_empty() {
                        host.clone()
                    } else {
                        ai::trunc_chars(&link.title, 60)
                    };
                    lines.push(format!("<:success:1490985168100659322> {label}（{host}）"));
                }
                Some(error) => lines.push(format!("⚠️ {host}: {error}")),
            }
        }
        if self.history_count > 0 {
            lines.push(format!("💬 直近{}件の会話", self.history_count));
        }
        if self.reply_included {
            lines.push("↩️ 返信元メッセージ".to_string());
        }
        lines
    }
}

fn url_host(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or("");
    rest.split(['/', '?', '#']).next().unwrap_or("").to_string()
}

/// JST の %m/%d %H:%M 表記。
fn format_jst(unix: i64) -> String {
    let jst = unix + 9 * 3600;
    let days = jst.div_euclid(86_400);
    let secs = jst.rem_euclid(86_400);
    let (hour, minute) = (secs / 3600, (secs % 3600) / 60);
    let z = days + 719_468;
    let _era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{month:02}/{day:02} {hour:02}:{minute:02}")
}

/// _message_text: 本文 + Embed 要約 + 添付名。
fn message_text(message: &Message) -> String {
    let mut parts: Vec<String> = vec![message.content.clone()];
    for embed in &message.embeds {
        let title = embed.title.clone().unwrap_or_default();
        let description = embed.description.clone().unwrap_or_default();
        if !title.is_empty() || !description.is_empty() {
            parts.push(format!("{title} {description}").trim().to_string());
        }
    }
    if !message.attachments.is_empty() {
        let names: Vec<&str> = message
            .attachments
            .iter()
            .take(5)
            .map(|a| a.filename.as_str())
            .collect();
        parts.push(format!("（添付: {}）", names.join(", ")));
    }
    let joined = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    ai_context::sanitize(joined.replace('\n', " ").trim())
}

/// _line: `[MM/DD HH:MM] 名前: 本文`。
fn history_line(message: &Message) -> String {
    let stamp = format_jst(message.timestamp.unix_timestamp());
    let nick = message
        .member
        .as_ref()
        .and_then(|member| member.nick.clone());
    let name = nick.unwrap_or_else(|| message.author.name.clone());
    let name = ai_context::sanitize(&name);
    let name = if message.author.bot {
        format!("{name}(bot)")
    } else {
        name
    };
    format!(
        "[{stamp}] {name}: {}",
        ai_context::clip(&message_text(message), ai_context::MAX_MESSAGE_CHARS)
    )
}

/// 履歴権限の確認（_check_history_permission）。DM では無条件で可。
fn check_history_permission(ctx: Context<'_>) -> Result<(), String> {
    let Some(guild_id) = ctx.guild_id() else {
        return Ok(());
    };
    let cache = &ctx.serenity_context().cache;
    let Some(guild) = cache.guild(guild_id) else {
        return Ok(());
    };
    let Some(channel) = guild.channels.get(&ctx.channel_id()) else {
        return Ok(());
    };
    let author_id = ctx.author().id;
    let bot_id = ctx.framework().bot_id;
    if let Some(member) = guild.members.get(&author_id) {
        let perms = guild.user_permissions_in(channel, member);
        if !perms.contains(Permissions::READ_MESSAGE_HISTORY) {
            return Err(
                "このチャンネルの履歴を閲覧する権限がないため、会話履歴は参照できません。"
                    .to_string(),
            );
        }
    }
    if let Some(member) = guild.members.get(&bot_id) {
        let perms = guild.user_permissions_in(channel, member);
        if !perms.contains(Permissions::READ_MESSAGE_HISTORY) {
            return Err(
                "Botにこのチャンネルの「メッセージ履歴を読む」権限がありません。".to_string(),
            );
        }
    }
    Ok(())
}

/// collect_history: コマンド直前から遡り、文字数予算に収まる新しい側を残す。
async fn collect_history(
    ctx: Context<'_>,
    before: serenity::MessageId,
    limit: i64,
) -> Result<Vec<String>, Error> {
    check_history_permission(ctx).map_err(|message| -> Error { message.into() })?;
    let messages = ctx
        .channel_id()
        .messages(
            ctx.serenity_context(),
            GetMessages::new().before(before).limit(limit as u8),
        )
        .await?;
    let mut lines: Vec<String> = Vec::new();
    let mut used = 0usize;
    for message in &messages {
        if message_text(message).is_empty() {
            continue;
        }
        let line = history_line(message);
        if used + ai::char_len(&line) > ai_context::MAX_HISTORY_CHARS {
            break;
        }
        used += ai::char_len(&line);
        lines.push(line);
    }
    lines.reverse();
    Ok(lines)
}

/// リンク1件の読み込み（ai_context の _download + _read_link）。
async fn read_link(clients: &AiClients, url: &str) -> LinkOutcome {
    let mut outcome = LinkOutcome {
        url: url.to_string(),
        final_url: String::new(),
        title: String::new(),
        text: String::new(),
        error: None,
        truncated: false,
    };
    match download_link(clients, url).await {
        Ok((final_url, content_type, body, truncated)) => {
            outcome.final_url = final_url;
            outcome.truncated = truncated;
            let is_pdf = content_type == "application/pdf"
                || outcome
                    .final_url
                    .to_lowercase()
                    .split('?')
                    .next()
                    .unwrap_or("")
                    .ends_with(".pdf");
            if is_pdf {
                outcome.error = Some(if truncated {
                    "PDFが大きすぎます（2MBまで）。".to_string()
                } else {
                    "PDFからテキストを読み取れませんでした。".to_string()
                });
            } else if content_type.starts_with("text/html")
                || content_type == "application/xhtml+xml"
                || content_type.is_empty()
            {
                let (title, text) = web_search::extract_text(&String::from_utf8_lossy(&body));
                outcome.title = title;
                outcome.text = text;
            } else if content_type.starts_with("text/")
                || [
                    "application/json",
                    "application/ld+json",
                    "application/xml",
                    "application/xhtml+xml",
                    "application/rss+xml",
                    "application/atom+xml",
                ]
                .contains(&content_type.as_str())
            {
                outcome.text = ai_context::normalize_text(&String::from_utf8_lossy(&body));
            } else if content_type.starts_with("image/") {
                outcome.error =
                    Some("画像リンクは読み込めません（画像は添付してください）。".to_string());
            } else {
                outcome.error = Some(format!(
                    "未対応の形式です（{}）。",
                    if content_type.is_empty() {
                        "不明".to_string()
                    } else {
                        content_type.clone()
                    }
                ));
            }
            if outcome.error.is_none() && outcome.text.is_empty() {
                outcome.error =
                    Some("本文を取得できませんでした（JavaScript描画のページ等）。".to_string());
            }
        }
        Err(error) => outcome.error = Some(error),
    }
    outcome
}

/// リダイレクト手動追従つきダウンロード（ai_context の _download）。
/// 戻り値は (最終URL, Content-Type, 本文, 切り捨て有無)。
async fn download_link(
    clients: &AiClients,
    url: &str,
) -> Result<(String, String, Vec<u8>, bool), String> {
    let mut current = url.to_string();
    for _ in 0..=ai_context::MAX_REDIRECTS {
        ai_context::check_url(&current)?;
        let req = HttpRequest::get(current.clone())
            .with_header("User-Agent", ai_context::USER_AGENT)
            .timeout(Duration::from_secs(ai_context::FETCH_TIMEOUT_SECONDS))
            .follow_redirects(false);
        let response = clients.transport_request(req).await.map_err(|error| {
            if error.message.contains("timed out") || error.message.contains("timeout") {
                format!(
                    "{}秒以内に応答がありませんでした。",
                    ai_context::FETCH_TIMEOUT_SECONDS
                )
            } else {
                "接続に失敗しました（HttpError）。".to_string()
            }
        })?;
        if [301, 302, 303, 307, 308].contains(&response.status) {
            let location = response
                .header("Location")
                .ok_or_else(|| "リダイレクト先が不明です。".to_string())?;
            current = web_search::url_join(&current, location);
            continue;
        }
        if response.status >= 400 {
            return Err(format!("HTTP {} で取得できませんでした。", response.status));
        }
        let content_type = response
            .header("Content-Type")
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let mut body = response.body;
        let truncated = body.len() > ai_context::MAX_FETCH_BYTES;
        if truncated {
            body.truncate(ai_context::MAX_FETCH_BYTES);
        }
        return Ok((current, content_type, body, truncated));
    }
    Err("リダイレクトが多すぎます。".to_string())
}

/// build_context 本体。
async fn build_context(
    ctx: Context<'_>,
    clients: &AiClients,
    options: &ai_context::ContextOptions,
    command_message: &Message,
) -> Result<BuiltContext, Error> {
    let mut result = BuiltContext {
        text: String::new(),
        links: Vec::new(),
        history_count: 0,
        reply_included: false,
    };
    let mut blocks: Vec<String> = Vec::new();
    let mut urls: Vec<String> = if options.read_links {
        ai_context::extract_urls(&options.prompt)
    } else {
        Vec::new()
    };

    // 返信元メッセージ
    let referenced = resolve_referenced(ctx, command_message).await;
    if let Some(referenced) = &referenced {
        let ref_text = ai_context::clip(&message_text(referenced), ai_context::MAX_REPLY_CHARS);
        if !ref_text.is_empty() {
            let who = ai_context::sanitize(&referenced.author.name);
            blocks.push(format!(
                "\u{3010}返信元メッセージ: {who}\u{3011}\n{ref_text}"
            ));
            result.reply_included = true;
        }
        if options.read_links {
            for url in ai_context::extract_urls(&referenced.content) {
                if !urls.contains(&url) {
                    urls.push(url);
                }
            }
        }
    }

    // リンク読み込み
    if !urls.is_empty() {
        let targets: Vec<String> = urls.into_iter().take(ai_context::MAX_LINKS).collect();
        let mut outcomes = Vec::new();
        for target in &targets {
            outcomes.push(read_link(clients, target).await);
        }
        let mut budget = ai_context::MAX_LINK_TOTAL_CHARS as i64;
        for (index, link) in outcomes.iter().enumerate() {
            let number = index + 1;
            if let Some(error) = &link.error {
                blocks.push(format!(
                    "\u{3010}参照リンク {number}: {}\u{3011}\n取得失敗: {error}",
                    link.url
                ));
                continue;
            }
            let shown_url = if link.final_url.is_empty() {
                &link.url
            } else {
                &link.final_url
            };
            let allowance = (ai_context::MAX_PAGE_CHARS as i64).min(budget.max(0)) as usize;
            let body = ai_context::sanitize(&ai::trunc_chars(&link.text, allowance));
            budget -= ai::char_len(&body) as i64;
            let cut = if link.truncated || ai::char_len(&link.text) > ai::char_len(&body) {
                " …（以降省略）"
            } else {
                ""
            };
            let title = if link.title.is_empty() {
                String::new()
            } else {
                format!("タイトル: {}\n", ai_context::sanitize(&link.title))
            };
            blocks.push(format!(
                "\u{3010}参照リンク {number}: {shown_url}\u{3011}\n{title}{body}{cut}"
            ));
        }
        result.links = outcomes;
    }

    // チャット履歴
    if options.history > 0 {
        let lines = collect_history(ctx, command_message.id, options.history).await?;
        result.history_count = lines.len();
        if lines.is_empty() {
            blocks.push(
                "\u{3010}チャット履歴\u{3011}\n（参照できる履歴はありませんでした）".to_string(),
            );
        } else {
            blocks.push(format!(
                "\u{3010}チャット履歴（古い順）\u{3011}\n{}",
                lines.join("\n")
            ));
        }
    }

    result.text = blocks.join("\n\n");
    Ok(result)
}

/// 返信元メッセージの解決（_referenced_message）。
async fn resolve_referenced(ctx: Context<'_>, message: &Message) -> Option<Message> {
    if let Some(resolved) = &message.referenced_message {
        return Some((**resolved).clone());
    }
    let reference = message.message_reference.as_ref()?;
    let message_id = reference.message_id?;
    ctx.channel_id()
        .message(ctx.serenity_context(), message_id)
        .await
        .ok()
}

// ---------------------------------------------------------------------
// 数式整形（ai_latex.process のフォールバック経路）
// ---------------------------------------------------------------------

/// 回答の数式を整形する。画像化できない環境での Python 版フォール
/// バックと同じ: 文中数式は Unicode 変換できれば変換し、できなければ
/// バッククォート、独立数式は latex コードブロックにする。
pub fn process_latex(answer: &str) -> String {
    if !answer.contains('$')
        && !answer.contains("\\[")
        && !answer.contains("\\(")
        && !answer.contains("\\begin")
    {
        return answer.to_string();
    }
    let mut out = String::new();
    for segment in latex::extract_formulas(answer) {
        match segment {
            latex::Segment::Text(text) | latex::Segment::Code(text) => out.push_str(&text),
            latex::Segment::Formula { body, display } => {
                let src = body.trim();
                if src.is_empty() {
                    continue;
                }
                if display {
                    out.push_str(&format!("\n```latex\n{src}\n```\n"));
                } else if let Some(converted) = latex::to_unicode(src) {
                    out.push_str(&converted);
                } else {
                    out.push_str(&format!("`{src}`"));
                }
            }
        }
    }
    // \n{3,} → \n\n
    let mut collapsed = String::new();
    let mut run = 0;
    for c in out.chars() {
        if c == '\n' {
            run += 1;
            if run > 2 {
                continue;
            }
        } else {
            run = 0;
        }
        collapsed.push(c);
    }
    collapsed
}

// ---------------------------------------------------------------------
// コマンド本体
// ---------------------------------------------------------------------

/// typing 表示を繰り返すタスクを起動する（ctx.typing() 相当）。
fn start_typing(ctx: Context<'_>) -> tokio::task::JoinHandle<()> {
    let http = ctx.serenity_context().http.clone();
    let channel_id = ctx.channel_id();
    tokio::spawn(async move {
        loop {
            let _ = channel_id.broadcast_typing(&http).await;
            tokio::time::sleep(Duration::from_secs(8)).await;
        }
    })
}

async fn reply_text(ctx: Context<'_>, text: &str) -> Result<(), Error> {
    ctx.send(poise::CreateReply::default().content(text).reply(true))
        .await?;
    Ok(())
}

/// 添付をダウンロードして logic 層の Attachment にする。
async fn download_attachments(clients: &AiClients, message: &Message) -> Vec<ai_input::Attachment> {
    let mut attachments = Vec::new();
    for attachment in &message.attachments {
        let data = clients
            .download_bytes(&attachment.url)
            .await
            .unwrap_or_default();
        attachments.push(ai_input::Attachment {
            filename: attachment.filename.clone(),
            content_type: attachment.content_type.clone(),
            size: attachment.size as i64,
            data,
        });
    }
    attachments
}

/// PDF 抽出は未移植（原本の失敗文言へ倒れる）。
fn extract_pdf_unsupported(_data: &[u8]) -> Result<String, String> {
    Err("未対応".to_string())
}

/// DOCX 抽出は未移植（原本の失敗文言へ倒れる）。
fn extract_docx_unsupported(_data: &[u8]) -> Result<String, String> {
    Err("未対応".to_string())
}

/// 回答 Embed の構築（cog.py の Embed 組み立て）。
fn answer_embed(
    answer: &str,
    footer: &str,
    context: &BuiltContext,
    history_auto: bool,
    sources: &[Json],
) -> CreateEmbed {
    let processed = process_latex(answer);
    let description = ai::trunc_chars(&processed, 4096);
    let mut embed = CreateEmbed::new()
        .title("AI回答")
        .description(description)
        .color(0x5865F2)
        .footer(serenity::CreateEmbedFooter::new(footer));
    let mut context_lines = context.summary_lines();
    if history_auto {
        context_lines.push("AI判断で直近の会話履歴を読み込みました".to_string());
    }
    if !context_lines.is_empty() {
        embed = embed.field(
            "読み込んだ情報",
            ai::trunc_chars(&context_lines.join("\n"), 1024),
            false,
        );
    }
    // 参照ソース（URL で一意化、最大5件）
    let mut seen: Vec<String> = Vec::new();
    let mut links: Vec<String> = Vec::new();
    for source in sources {
        let url = ai::py_str_or_empty(source.get("url"));
        if url.is_empty() || seen.contains(&url) {
            continue;
        }
        seen.push(url.clone());
        let title = source
            .get("title")
            .map(ai::py_str)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "参照".to_string());
        links.push(format!("[{}]({url})", ai::trunc_chars(&title, 80)));
        if links.len() >= 5 {
            break;
        }
    }
    if !links.is_empty() {
        embed = embed.field(
            "参照ソース",
            ai::trunc_chars(&links.join("\n"), 1024),
            false,
        );
    }
    embed
}

/// AIに質問します（!ai）
#[poise::command(prefix_command, rename = "ai")]
pub async fn ai_command(ctx: Context<'_>, #[rest] prompt: Option<String>) -> Result<(), Error> {
    let data = ctx.data();
    let author_id = ctx.author().id.get();

    // クールダウン（commands.cooldown(1, 5.0, user) + ai_error の文言）
    if let Some(remaining) = data.ai.cooldown_remaining(author_id) {
        return reply_text(
            ctx,
            &format!("少し待ってから再試行してください（{remaining:.1}秒）。"),
        )
        .await;
    }

    let mut options = ai_context::parse_options(prompt.as_deref().unwrap_or(""));
    let command_message = match ctx {
        poise::Context::Prefix(prefix) => prefix.msg.clone(),
        _ => return Ok(()),
    };
    let attachments = download_attachments(&data.ai.clients, &command_message).await;
    let logic_attachments: Vec<ai_input::Attachment> = attachments.clone();
    let has_images = ai_input::has_image_attachment(&logic_attachments);

    let mut prompt_text = options.prompt.clone();
    if prompt_text.is_empty() && options.history > 0 {
        prompt_text = "このチャンネルの直近の会話を要約してください。".to_string();
    }
    if prompt_text.is_empty() && logic_attachments.is_empty() {
        return reply_text(ctx, USAGE_MESSAGE).await;
    }

    let clients = data.ai.clients.clone();
    let preferred = ai_cog::resolve_preferred(
        data.ai.saved_model(author_id).as_deref(),
        &super::ai_client::real_env,
    );
    let choice = select_provider(&preferred);
    if choice.auto && !provider_router::enabled(&super::ai_client::real_env) {
        return reply_text(ctx, "AIの自動切替が未設定です。").await;
    }
    if !choice.auto
        && !choice.any_specific()
        && choice.deepaicode.is_none()
        && deepai_code::api_key(&super::ai_client::real_env).is_empty()
    {
        return reply_text(ctx, UNAVAILABLE_MESSAGE).await;
    }

    // プロバイダー別の事前解決（画像対応の判定など）
    let mut images_supported = false;
    if let Some(model) = &choice.kios {
        if has_images {
            match clients.fetch_kiosapi_models().await {
                Ok(catalog) => {
                    let info = catalog
                        .iter()
                        .find(|item| {
                            item.get("id").and_then(|v| v.as_str()) == Some(model.as_str())
                        })
                        .cloned();
                    images_supported =
                        provider_router::supports_images("kiosapi", model, info.as_ref());
                }
                Err(failure) => {
                    return reply_text(ctx, &prefix_failure_reply(&failure)).await;
                }
            }
        }
    } else if choice.apinex.is_some() {
        images_supported = provider_router::supports_images(
            "apinex",
            choice.apinex.as_deref().unwrap_or(""),
            None,
        );
    } else if (choice.deepaicode.is_some() || (!choice.auto && !choice.any_specific()))
        && has_images
    {
        let _ = clients.deepai_fetch_models().await;
        let cache = clients.deepai_models_cache().await;
        images_supported = deepai_code::supports_images(&cache, &preferred);
    }
    let can_use_web_search = choice.deepaicode.is_some();
    if has_images && !images_supported {
        return reply_text(ctx, ai_input::IMAGE_UNSUPPORTED_MESSAGE).await;
    }

    let reasoning_effort = data.ai.saved_reasoning_effort(author_id);
    let apinex_effort = reasoning_effort.as_deref().filter(|effort| {
        provider_router::supported_reasoning_efforts(
            "apinex",
            choice.apinex.as_deref().unwrap_or(""),
        )
        .contains(effort)
    });
    let omnirush_effort = reasoning_effort.as_deref().filter(|effort| {
        omnirush::supports_reasoning_efforts(choice.omnirush.as_deref().unwrap_or(""))
            .contains(effort)
    });

    // 履歴の自動判定 + コンテキスト構築（typing 表示つき）
    let typing = start_typing(ctx);
    let mut history_auto = false;
    if options.history == 0 && !prompt_text.is_empty() {
        let count = judge_history(&clients, &choice, &prompt_text).await;
        if count > 0 {
            options.history = count;
            options.prompt = prompt_text.clone();
            history_auto = true;
        }
    }
    let context = match build_context(ctx, &clients, &options, &command_message).await {
        Ok(context) => context,
        Err(error) => {
            typing.abort();
            // ContextError は文言をそのまま返す（cog.py の except 節）
            let message = error.to_string();
            if message.contains("権限") {
                return reply_text(ctx, &message).await;
            }
            return reply_text(ctx, FAILURE_MESSAGE).await;
        }
    };
    typing.abort();

    let full_prompt = if context.text.is_empty() {
        prompt_text.clone()
    } else {
        format!("{prompt_text}\n\n{}", context.text)
    };
    let user_content = match ai_input::build_user_content(
        &full_prompt,
        &logic_attachments,
        images_supported,
        &extract_pdf_unsupported,
        &extract_docx_unsupported,
    ) {
        Ok(content) => content,
        Err(message) => return reply_text(ctx, &message).await,
    };
    let user_json = match &user_content {
        ai_input::UserContent::Text(text) => Json::Str(text.clone()),
        ai_input::UserContent::Parts(parts) => Json::Arr(parts.clone()),
    };
    let mut system = BASE_SYSTEM.to_string();
    if can_use_web_search {
        system.push_str("必要に応じてweb_searchを使い、回答に参照URLを含めてください。");
    }
    system.push_str(LATEX_SYSTEM_HINT);
    if !context.text.is_empty() {
        system.push_str(ai_context::SYSTEM_HINT);
    }
    let messages = vec![
        ai::obj(vec![
            ("role", Json::Str("system".to_string())),
            ("content", Json::Str(system)),
        ]),
        ai::obj(vec![
            ("role", Json::Str("user".to_string())),
            ("content", user_json),
        ]),
    ];

    // 本呼び出し（typing 表示つき）
    let typing = start_typing(ctx);
    let outcome: Result<(String, Vec<Json>, String), AiFailure> = async {
        if choice.auto {
            let answer = clients.router_chat(&messages, 1200).await?;
            let footer = format!(
                "モデル: {} / 接続先: {}（自動切替）",
                answer.model, answer.provider
            );
            Ok((answer.text, Vec::new(), footer))
        } else if let Some(model) = &choice.kios {
            let answer = clients
                .router_chat_with_model("kiosapi", model, &messages, None, 1200)
                .await?;
            let footer = format!("モデル: {} / 接続先: KiosAPI", answer.model);
            Ok((answer.text, Vec::new(), footer))
        } else if let Some(model) = &choice.apinex {
            let answer = clients
                .router_chat_with_model("apinex", model, &messages, apinex_effort, 1200)
                .await?;
            let footer = format!("モデル: {} / 接続先: APInex", answer.model);
            Ok((answer.text, Vec::new(), footer))
        } else if let Some(model) = &choice.numes {
            let answer = clients
                .router_chat_with_model("numes", model, &messages, None, 1200)
                .await?;
            let footer = format!("モデル: {} / 接続先: Numes", answer.model);
            Ok((answer.text, Vec::new(), footer))
        } else if choice.deepaicode.is_some() && can_use_web_search {
            let (answer, sources) = clients
                .answer_with_web_search(&messages, &preferred, 1200)
                .await?;
            let cache = clients.deepai_models_cache().await;
            let footer = format!(
                "モデル: {} / 接続先: DeepAI Code",
                deepai_code::model_name(&cache, Some(&preferred))
            );
            Ok((answer, sources, footer))
        } else if choice.deepaicode.is_some() {
            let answer = clients.deepai_chat(&preferred, &messages, None).await?;
            let cache = clients.deepai_models_cache().await;
            let footer = format!(
                "モデル: {} / 接続先: DeepAI Code",
                deepai_code::model_name(&cache, Some(&preferred))
            );
            Ok((answer, Vec::new(), footer))
        } else if let Some(model) = &choice.omnirush {
            let text = match &user_content {
                ai_input::UserContent::Text(text) => text.clone(),
                ai_input::UserContent::Parts(parts) => parts
                    .iter()
                    .filter_map(|part| part.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
            let prompt_for_cli = format!(
                "{}{}{}\n\n{}",
                LATEX_SYSTEM_HINT,
                if context.text.is_empty() {
                    ""
                } else {
                    ai_context::SYSTEM_HINT
                },
                "",
                text
            );
            let answer = clients
                .omnirush_chat(model, &prompt_for_cli, omnirush_effort)
                .await?;
            let footer = format!(
                "モデル: {} / 接続先: OmniRush CLI",
                omnirush::model_name(Some(model))
            );
            Ok((answer, Vec::new(), footer))
        } else {
            let answer = clients.deepai_chat(&preferred, &messages, None).await?;
            let cache = clients.deepai_models_cache().await;
            let footer = format!(
                "モデル: {} / 接続先: DeepAI Code",
                deepai_code::model_name(&cache, Some(&preferred))
            );
            Ok((answer, Vec::new(), footer))
        }
    }
    .await;
    typing.abort();

    let (answer, sources, footer) = match outcome {
        Ok(values) => values,
        Err(failure) => return reply_text(ctx, &prefix_failure_reply(&failure)).await,
    };
    if answer.is_empty() {
        return reply_text(ctx, "AIから空の回答が返りました。").await;
    }
    let embed = answer_embed(&answer, &footer, &context, history_auto, &sources);
    ctx.send(poise::CreateReply::default().embed(embed).reply(true))
        .await?;
    Ok(())
}

/// パネル版!ai（cog.py の panel_chat）。/general パネル配線時に
/// モーダルから呼ぶ想定で、Embed かエラー文面を返す。
pub async fn panel_chat(
    feature: &AiFeature,
    user_id: u64,
    prompt: &str,
) -> Result<CreateEmbed, String> {
    let clients = feature.clients.clone();
    let preferred = ai_cog::resolve_preferred(
        feature.saved_model(user_id).as_deref(),
        &super::ai_client::real_env,
    );
    let choice = select_provider(&preferred);
    if choice.auto && !provider_router::enabled(&super::ai_client::real_env) {
        return Err("AIの自動切替が未設定です。".to_string());
    }
    if !choice.auto
        && !choice.any_specific()
        && choice.deepaicode.is_none()
        && deepai_code::api_key(&super::ai_client::real_env).is_empty()
    {
        return Err(
            "DeepAI Codeが未設定です。`.env` に `DEEPAI_API_KEY` を設定してください。".to_string(),
        );
    }
    let messages = vec![
        ai::obj(vec![
            ("role", Json::Str("system".to_string())),
            (
                "content",
                Json::Str(format!("{BASE_SYSTEM}{LATEX_SYSTEM_HINT}")),
            ),
        ]),
        ai::obj(vec![
            ("role", Json::Str("user".to_string())),
            ("content", Json::Str(prompt.to_string())),
        ]),
    ];
    let reasoning_effort = feature.saved_reasoning_effort(user_id);
    let outcome: Result<(String, String), AiFailure> = async {
        if choice.auto {
            let answer = clients.router_chat(&messages, 1200).await?;
            Ok((
                answer.text.clone(),
                format!(
                    "モデル: {} / 接続先: {}（自動切替）",
                    answer.model, answer.provider
                ),
            ))
        } else if let Some(model) = &choice.kios {
            let answer = clients
                .router_chat_with_model("kiosapi", model, &messages, None, 1200)
                .await?;
            Ok((
                answer.text.clone(),
                format!("モデル: {} / 接続先: KiosAPI", answer.model),
            ))
        } else if let Some(model) = &choice.apinex {
            let effort = reasoning_effort.as_deref().filter(|effort| {
                provider_router::supported_reasoning_efforts("apinex", model).contains(effort)
            });
            let answer = clients
                .router_chat_with_model("apinex", model, &messages, effort, 1200)
                .await?;
            Ok((
                answer.text.clone(),
                format!("モデル: {} / 接続先: APInex", answer.model),
            ))
        } else if let Some(model) = &choice.numes {
            let answer = clients
                .router_chat_with_model("numes", model, &messages, None, 1200)
                .await?;
            Ok((
                answer.text.clone(),
                format!("モデル: {} / 接続先: Numes", answer.model),
            ))
        } else if choice.deepaicode.is_some() {
            let answer = clients.deepai_chat(&preferred, &messages, None).await?;
            let cache = clients.deepai_models_cache().await;
            Ok((
                answer,
                format!(
                    "モデル: {} / 接続先: DeepAI Code",
                    deepai_code::model_name(&cache, Some(&preferred))
                ),
            ))
        } else if let Some(model) = &choice.omnirush {
            let effort = reasoning_effort
                .as_deref()
                .filter(|effort| omnirush::supports_reasoning_efforts(model).contains(effort));
            let answer = clients
                .omnirush_chat(model, &format!("{LATEX_SYSTEM_HINT}\n\n{prompt}"), effort)
                .await?;
            Ok((
                answer,
                format!(
                    "モデル: {} / 接続先: OmniRush CLI",
                    omnirush::model_name(Some(model))
                ),
            ))
        } else {
            let answer = clients.deepai_chat(&preferred, &messages, None).await?;
            let cache = clients.deepai_models_cache().await;
            Ok((
                answer,
                format!(
                    "モデル: {} / 接続先: DeepAI Code",
                    deepai_code::model_name(&cache, Some(&preferred))
                ),
            ))
        }
    }
    .await;
    let (answer, footer) = outcome.map_err(|failure| panel_failure_reply(&failure))?;
    if answer.is_empty() {
        return Err("AIから空の回答が返りました。".to_string());
    }
    let empty_context = BuiltContext {
        text: String::new(),
        links: Vec::new(),
        history_count: 0,
        reply_included: false,
    };
    Ok(answer_embed(&answer, &footer, &empty_context, false, &[]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_selection_matches_python() {
        let choice = select_provider("ai/auto");
        assert!(choice.auto);
        let choice = select_provider("kiosapi::m1");
        assert_eq!(choice.kios.as_deref(), Some("m1"));
        let choice = select_provider("deepaicode::muse-ember");
        assert_eq!(choice.deepaicode.as_deref(), Some("muse-ember"));
        assert!(choice.omnirush.is_none());
        let choice = select_provider("omnirush::omni-1");
        assert_eq!(choice.omnirush.as_deref(), Some("omnirush::omni-1"));
        assert!(choice.any_specific());
    }

    #[test]
    fn failure_reply_mapping() {
        assert_eq!(
            prefix_failure_reply(&AiFailure::Shown("そのまま".to_string())),
            "そのまま"
        );
        assert_eq!(
            prefix_failure_reply(&AiFailure::DeepAiAuth("認証".to_string())),
            UNAVAILABLE_MESSAGE
        );
        assert_eq!(prefix_failure_reply(&AiFailure::Failed), FAILURE_MESSAGE);
        assert_eq!(
            panel_failure_reply(&AiFailure::DeepAiGeneral("汎用".to_string())),
            "汎用"
        );
        assert_eq!(
panel_failure_reply(&AiFailure::Omni(OmniFailure::LoginRequired(
"x".to_string()
))),
"OmniRushが未ログインです。Botと同じLinuxユーザーで `omnirush login` を実行してください。"
);
    }

    #[test]
    fn latex_process_fallback() {
        // 数式が無ければそのまま
        assert_eq!(process_latex("普通の文"), "普通の文");
        // 文中数式は Unicode 化できるものは変換する
        let processed = process_latex("答えは $x^2$ です");
        assert!(!processed.contains("$x^2$"), "{processed}");
        // 独立数式はコードブロック
        let processed = process_latex("次式:\n$$\\frac{1}{2}$$\n終わり");
        assert!(processed.contains("```latex"), "{processed}");
    }

    #[test]
    fn jst_format() {
        // 1765389600 = 2026-12-11 03:00 JST（date コマンドで確認）
        assert_eq!(format_jst(1_765_389_600), "12/11 03:00");
    }
}
