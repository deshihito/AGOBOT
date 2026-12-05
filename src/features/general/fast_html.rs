//! fastHTML（一時 HTML 埋め込み）の Discord 配線。
//! 元: core/general/fast_html.py（FastHtmlMixin._fast_html_start /
//!     _fast_html_wait_for_file / FastHtmlResultView /
//!     FastHtmlCancelView）+ core/general/attachment_wait.py
//!     （wait_for_attachment / AttachmentWaitCancelView）。
//!
//! 呼び出し形態は Python 版に合わせる:
//! - /general パネル dispatch 値 "fast_html" から open_panel で起動し、
//!   チャンネルへ公開の待ち受けメッセージ（キャンセルボタン付き）を
//!   出して、同じチャンネル・同じユーザーの HTML 添付投稿を最大
//!   120 秒待つ（serenity の MessageCollector + コンポーネント待ちの
//!   競合。Python 版 wait_for_attachment の message/cancel/timeout の
//!   3 結果に対応する）。
//! - 実体はダウンロードしない。添付の Discord CDN URL を署名付き
//!   トークンに包み（ロジック層 create_fast_html_token）、結果を
//!   投稿への返信として Embed + 「開く」リンクボタン + 「リンクを
//!   無効化」ボタンで返す。無効化ボタンは永続コンポーネントとして
//!   main.rs 側で custom_id 接頭辞 "fast_html:" を handle_component へ
//!   回してもらう想定（結果の保持は FastHtmlFeature.results）。
//!
//! Python 版との主な差分:
//! - 署名鍵は BOT_API_KEY 環境変数を毎回読む（Python 版と同じ）。
//!   解釈は bg_cutout ロジックの bgcut_signing_key を共用する。
//! - 待ちの競合は tokio::select!（cancel 優先の biased）で解く。
//!   ロジック層 attachment_wait::race_outcome の優先順位（cancel >
//!   message > timeout）と一致させる。
//! - 結果 View の timeout（TTL 3600 秒）はレコードに有効期限を持たせ、
//!   到達後は自動無効化として扱う（原本 View の timeout 到達相当）。
//!   無効化はボタンのみ（レコードは再起動でも消えるインメモリ保持）。

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, CreateActionRow, CreateAllowedMentions, CreateButton, CreateEmbed,
    CreateEmbedFooter, CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage,
    EditMessage, Message,
};

use super::econ::now_epoch;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::{Context, Data, Error};
use crate::logic::general::attachment_wait::WaitOutcome;
use crate::logic::general::bg_cutout::bgcut_signing_key;
use crate::logic::general::fast_html::{
    cooldown_wait_seconds, create_fast_html_token, fast_html_attachment_error,
    fast_html_cdn_url_ok, fast_html_display_name, fast_html_public_url, pick_html_attachment,
    AttachmentInfo, FAST_HTML_MAX_BYTES, FAST_HTML_WAIT_TIMEOUT,
};

/// 待ち受けメッセージのキャンセルボタンの custom_id。
const CANCEL_CUSTOM_ID: &str = "fast_html:cancel";
/// 結果メッセージの「リンクを無効化」ボタンの custom_id。
pub const DISABLE_CUSTOM_ID: &str = "fast_html:disable";
/// 既定の公開 URL ベース（環境変数 FASTHTML_PUBLIC_BASE_URL が優先）。
const DEFAULT_PUBLIC_BASE: &str = "https://fast.agobot.app";

// ------------------------------------------------------------
// 実行時状態 (Data.fast_html)
// ------------------------------------------------------------

/// 発行済みリンクの無効化に必要な情報（FastHtmlResultView の保持情報）。
pub struct FastHtmlResult {
    pub owner_id: u64,
    /// 元の投稿（添付メッセージ）のあるチャンネル ID。
    pub source_channel_id: u64,
    /// 元の投稿メッセージ ID（無効化時に削除を試みる）。
    pub source_message_id: u64,
    /// View の timeout 到達時刻（単調時計）。これを過ぎた結果は
    /// FastHtmlResultView の timeout=TTL と同じく自動無効化される。
    pub expires_at_mono: f64,
}

/// fastHTML 配線の実行時状態（Python 版 Cog の _fast_html_waits /
/// _fast_html_last_issue に対応）。
#[derive(Default)]
pub struct FastHtmlFeature {
    /// ファイル待ち中の (チャンネル ID, ユーザー ID)。
    pub waits: HashSet<(u64, u64)>,
    /// ユーザーごとの最終発行時刻（単調時計）。
    pub last_issue: HashMap<u64, f64>,
    /// 結果メッセージ ID → 無効化情報。
    pub results: HashMap<u64, FastHtmlResult>,
}

impl FastHtmlFeature {
    pub fn new() -> Self {
        Self::default()
    }

    /// 期限切れの結果レコードを落とす（View の timeout 到達相当）。
    pub fn purge_expired(&mut self, now: f64) {
        self.results
            .retain(|_, result| result.expires_at_mono > now);
    }
}

// ------------------------------------------------------------
// 環境変数
// ------------------------------------------------------------

/// 公開 URL ベースの決定（FASTHTML_PUBLIC_BASE_URL、未設定・空なら
/// 既定値。末尾の "/" は Python 版 rstrip("/") に合わせて落とす）。
fn resolve_public_base(value: Option<&str>) -> String {
    match value {
        Some(base) if !base.is_empty() => base.trim_end_matches('/').to_string(),
        _ => DEFAULT_PUBLIC_BASE.to_string(),
    }
}

fn public_base() -> String {
    resolve_public_base(std::env::var("FASTHTML_PUBLIC_BASE_URL").ok().as_deref())
}

/// 署名鍵（BOT_API_KEY）。未設定なら None。
fn signing_key() -> Option<Vec<u8>> {
    bgcut_signing_key(std::env::var("BOT_API_KEY").ok().as_deref())
}

// ------------------------------------------------------------
// 添付待ち（attachment_wait.py の配線版）
// ------------------------------------------------------------

/// メッセージの添付に HTML らしいものが1つでもあるか（check 関数）。
fn has_html_attachment(msg: &Message) -> bool {
    let infos: Vec<AttachmentInfo> = msg
        .attachments
        .iter()
        .map(|att| AttachmentInfo {
            filename: att.filename.clone(),
            size: att.size as i64,
        })
        .collect();
    pick_html_attachment(&infos).is_some()
}

/// 待ち受けメッセージへの返信（mention_author=False 相当）。
async fn reply_text(http: &serenity::Context, msg: &Message, content: &str) {
    let _ = msg
        .channel_id
        .send_message(
            http,
            CreateMessage::new()
                .content(content)
                .reference_message(msg)
                .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await;
}

/// 待ち受けメッセージの文面差し替え（edit_original_response_quietly 相当。
/// 失敗しても待ち処理は止めない）。
async fn edit_prompt(http: &serenity::Context, prompt: &Message, content: &str) {
    let _ = prompt
        .channel_id
        .edit_message(
            http,
            prompt.id,
            EditMessage::new().content(content).components(Vec::new()),
        )
        .await;
}

/// 投稿待ちの結果。
enum PostWait {
    Message(Box<Message>),
    Cancelled,
    TimedOut,
}

/// メッセージ受信とキャンセルボタンを競合させる
/// （wait_for_attachment の配線版）。キャンセル成立時は待ち受け
/// メッセージを cancel_text に差し替えてから返す。
#[allow(clippy::too_many_arguments)]
async fn wait_for_post(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    prompt: &Message,
    owner: u64,
    channel_id: serenity::ChannelId,
    timeout: Duration,
    cancel_custom_id: &str,
    cancel_text: &str,
    pick: fn(&Message) -> bool,
) -> PostWait {
    let mut messages = serenity::collector::MessageCollector::new(shard)
        .author_id(serenity::UserId::new(owner))
        .channel_id(channel_id)
        .timeout(timeout + Duration::from_secs(30))
        .filter(pick)
        .stream();
    let mut actions = prompt
        .await_component_interactions(shard)
        .timeout(timeout + Duration::from_secs(30))
        .stream();
    let sleep = tokio::time::sleep(timeout);
    tokio::pin!(sleep);
    loop {
        tokio::select! {
            biased;
            _ = &mut sleep => return PostWait::TimedOut,
            Some(interaction) = actions.next() => {
                if interaction.user.id.get() != owner {
                    let _ = respond_ephemeral(http, &interaction, "これは他の人のパネルです。").await;
                    continue;
                }
                if interaction.data.custom_id != cancel_custom_id {
                    continue;
                }
                let _ = interaction
                    .create_response(
                        http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(cancel_text)
                                .components(Vec::new()),
                        ),
                    )
                    .await;
                return PostWait::Cancelled;
            }
            Some(msg) = messages.next() => return PostWait::Message(Box::new(msg)),
            else => return PostWait::TimedOut,
        }
    }
}

/// 競合の決定規則をロジック層と共有するための薄い変換
/// （wait_for_post の結果 → WaitOutcome）。
fn to_wait_outcome(wait: &PostWait) -> WaitOutcome {
    match wait {
        PostWait::Message(_) => WaitOutcome::Message,
        PostWait::Cancelled => WaitOutcome::Cancel,
        PostWait::TimedOut => WaitOutcome::Timeout,
    }
}

// ------------------------------------------------------------
// パネル入口 (_fast_html_start + _fast_html_wait_for_file)
// ------------------------------------------------------------

/// /general パネル dispatch 値 "fast_html" の入口。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let channel_id = interaction.channel_id;
    let key = (channel_id.get(), owner);

    // ガードを await の前に落とすため、先に拒否理由だけを決める。
    let blocked: Option<String> = {
        let feature = data.fast_html.lock().unwrap();
        if feature.waits.contains(&key) {
            Some("このチャンネルでは既にfastHTMLのファイル待ち中です。HTMLファイルを投稿するか、先にキャンセルしてください。".to_string())
        } else {
            let last = feature.last_issue.get(&owner).copied().unwrap_or(0.0);
            cooldown_wait_seconds(last, data.monotonic_now())
                .map(|wait| format!("発行が続いています。あと{wait}秒待ってからお試しください。"))
        }
    };
    if let Some(message) = blocked {
        respond_ephemeral(http, interaction, &message).await?;
        return Ok(());
    }

    data.fast_html.lock().unwrap().waits.insert(key);
    let result = start_and_wait(ctx, data, interaction, owner).await;
    data.fast_html.lock().unwrap().waits.remove(&key);
    result
}

async fn start_and_wait(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = http.shard.clone();
    let channel_id = interaction.channel_id;

    let prompt_text = format!(
        "このチャンネルに、公開したいHTMLファイル（.html / .htm、{}MBまで）を投稿してください（{}秒以内）。\n発行される一時URLは60分有効で、HTMLはあなたのブラウザで実行されます。",
        FAST_HTML_MAX_BYTES / (1024 * 1024),
        FAST_HTML_WAIT_TIMEOUT as i64,
    );
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(prompt_text)
                    .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                        CANCEL_CUSTOM_ID,
                    )
                    .label("キャンセル")
                    .style(ButtonStyle::Secondary)])]),
            ),
        )
        .await?;
    let prompt = interaction.get_response(http).await?;

    let wait = wait_for_post(
        http,
        &shard,
        &prompt,
        owner,
        channel_id,
        Duration::from_secs_f64(FAST_HTML_WAIT_TIMEOUT),
        CANCEL_CUSTOM_ID,
        "fastHTMLをキャンセルしました。",
        has_html_attachment,
    )
    .await;

    match to_wait_outcome(&wait) {
        WaitOutcome::Cancel => Ok(()), // キャンセルボタン側で案内済み
        WaitOutcome::Timeout => {
            edit_prompt(http, &prompt, "時間切れのためfastHTMLを終了しました。").await;
            Ok(())
        }
        WaitOutcome::Message => {
            let PostWait::Message(msg) = wait else {
                unreachable!()
            };
            issue(http, data, &prompt, &msg, owner).await
        }
    }
}

/// 添付を受けてトークンを発行し、結果を返信する
/// （_fast_html_wait_for_file の後半）。
async fn issue(
    http: &serenity::Context,
    data: &Data,
    prompt: &Message,
    msg: &Message,
    owner: u64,
) -> Result<(), Error> {
    let infos: Vec<AttachmentInfo> = msg
        .attachments
        .iter()
        .map(|att| AttachmentInfo {
            filename: att.filename.clone(),
            size: att.size as i64,
        })
        .collect();
    let Some(att_info) = pick_html_attachment(&infos) else {
        return Ok(());
    };
    let Some(att) = msg
        .attachments
        .iter()
        .find(|att| att.filename == att_info.filename)
    else {
        return Ok(());
    };
    if let Some(error) = fast_html_attachment_error(att_info) {
        reply_text(http, msg, &format!("{error}fastHTMLを終了しました。")).await;
        return Ok(());
    }
    // 実体はダウンロードしない。Discord CDN 上の添付 URL を
    // 署名付きトークンに包むだけ（サーバーは実体を保存しない）。
    if !fast_html_cdn_url_ok(&att.url) {
        reply_text(
            http,
            msg,
            "一時URLを発行できませんでした。時間をおいてお試しください。",
        )
        .await;
        return Ok(());
    }
    let created =
        signing_key().and_then(|key| create_fast_html_token(Some(&key), &att.url, now_epoch()));
    let Some((token, expires_at)) = created else {
        reply_text(
            http,
            msg,
            "一時URLの発行基盤が未設定のため、今は利用できません。",
        )
        .await;
        return Ok(());
    };
    data.fast_html
        .lock()
        .unwrap()
        .last_issue
        .insert(owner, data.monotonic_now());

    let url = fast_html_public_url(&public_base(), &token);
    let embed = CreateEmbed::new()
        .title("fastHTML")
        .color(0xFFFFFF)
        .field("ファイル", fast_html_display_name(&att.filename), false)
        .field("有効期限", format!("<t:{expires_at}:R>（60分）"), false)
        .footer(CreateEmbedFooter::new(
            "リンクを知っている人は開けます。HTMLは開いた人のブラウザで実行されます。",
        ));
    let components = vec![CreateActionRow::Buttons(vec![
        CreateButton::new_link(url).label("開く"),
        CreateButton::new(DISABLE_CUSTOM_ID)
            .label("リンクを無効化")
            .style(ButtonStyle::Danger),
    ])];
    let sent = msg
        .channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(embed)
                .components(components)
                .reference_message(msg)
                .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?;
    data.fast_html.lock().unwrap().results.insert(
        sent.id.get(),
        FastHtmlResult {
            owner_id: owner,
            source_channel_id: msg.channel_id.get(),
            source_message_id: msg.id.get(),
            expires_at_mono: data.monotonic_now()
                + crate::logic::general::fast_html::FAST_HTML_TTL_SECONDS as f64,
        },
    );
    edit_prompt(http, prompt, "fastHTMLを発行しました。").await;
    Ok(())
}

// ------------------------------------------------------------
// 結果の無効化 (FastHtmlResultView.delete)
// ------------------------------------------------------------

/// 永続コンポーネントの受け口（main.rs の InteractionCreate から
/// custom_id 接頭辞 "fast_html:" のときに呼ばれる想定）。
/// 処理したら true、対象外なら false を返す。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    component: &serenity::ComponentInteraction,
) -> bool {
    if component.data.custom_id != DISABLE_CUSTOM_ID {
        return false;
    }
    // TTL 到達済みの結果は View の timeout と同じく自動無効化済み。
    data.fast_html
        .lock()
        .unwrap()
        .purge_expired(data.monotonic_now());
    let result = data
        .fast_html
        .lock()
        .unwrap()
        .results
        .remove(&component.message.id.get());
    let Some(result) = result else {
        let _ = respond_ephemeral(ctx, component, "このリンクは既に無効化されています。").await;
        return true;
    };
    if component.user.id.get() != result.owner_id {
        // 本人でなければレコードを戻して案内する。
        data.fast_html
            .lock()
            .unwrap()
            .results
            .insert(component.message.id.get(), result);
        let _ = respond_ephemeral(ctx, component, "アップロードした本人だけ無効化できます。").await;
        return true;
    }
    let _ = component
        .create_response(
            ctx,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .content("このリンクは無効化されました。")
                    .components(Vec::new()),
            ),
        )
        .await;
    // 元の投稿を消せば CDN 実体も消え、中継は 404 になる。
    // 削除権限が無くても例外にはしない。
    let channel = serenity::ChannelId::new(result.source_channel_id);
    if channel
        .delete_message(ctx, result.source_message_id)
        .await
        .is_err()
    {
        tracing::debug!("fastHTML: 元の投稿メッセージを削除できませんでした");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_base_resolution() {
        assert_eq!(resolve_public_base(None), "https://fast.agobot.app");
        assert_eq!(resolve_public_base(Some("")), "https://fast.agobot.app");
        assert_eq!(
            resolve_public_base(Some("https://example.com/")),
            "https://example.com"
        );
        assert_eq!(
            resolve_public_base(Some("https://example.com")),
            "https://example.com"
        );
    }

    #[test]
    fn wait_outcome_mapping() {
        assert_eq!(to_wait_outcome(&PostWait::Cancelled), WaitOutcome::Cancel);
        assert_eq!(to_wait_outcome(&PostWait::TimedOut), WaitOutcome::Timeout);
    }

    #[test]
    fn feature_waits_and_results() {
        let mut feature = FastHtmlFeature::new();
        let key = (10u64, 20u64);
        assert!(!feature.waits.contains(&key));
        feature.waits.insert(key);
        assert!(feature.waits.contains(&key));
        feature.waits.remove(&key);
        assert!(!feature.waits.contains(&key));
        feature.results.insert(
            99,
            FastHtmlResult {
                owner_id: 20,
                source_channel_id: 10,
                source_message_id: 30,
                expires_at_mono: 100.0,
            },
        );
        // TTL 内は残り、過ぎたら purge で落ちる。
        feature.purge_expired(50.0);
        assert!(feature.results.contains_key(&99));
        feature.purge_expired(100.0);
        assert!(!feature.results.contains_key(&99));
        feature.results.insert(
            99,
            FastHtmlResult {
                owner_id: 20,
                source_channel_id: 10,
                source_message_id: 30,
                expires_at_mono: 100.0,
            },
        );
        let removed = feature.results.remove(&99).unwrap();
        assert_eq!(removed.owner_id, 20);
        assert_eq!(removed.source_message_id, 30);
        assert!(feature.results.remove(&99).is_none());
    }
}
