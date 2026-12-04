//! 背景透過・絵文字/スタンプ化の Discord 配線。
//! 元: core/general/bg_cutout.py（BgCutoutMixin._bgcut_start /
//!     _bgcut_choose / _bgcut_result_poll /
//!     _bgcut_post_pending_results、BgCutoutStartView /
//!     BgCutoutLinkView）。
//!
//! 呼び出し形態は Python 版に合わせる:
//! - /general パネル dispatch 値 "bg_cutout" から open_panel で起動し、
//!   用途（絵文字用／スタンプ用）を選ぶ開始パネルを公開で出す。
//! - 選ぶと署名付き一時リンク（TTL 60分）を発行し、リンク自体は
//!   エフェメラルな followup で発行者本人だけに見せる。パネル側には
//!   「リンクを発行した」旨だけを公開表示する。
//! - 処理はユーザーのブラウザ側（Web の /bgcut ページ）。結果は Web が
//!   bot_kv の bgcut_results 名前空間へ書き、Bot は 30 秒ポーリング
//!   （spawn_result_poll）で拾って発行元チャンネルへ公開投稿し、
//!   投稿後にレコードを消す。
//!
//! Python 版との主な差分:
//! - 署名鍵は BOT_API_KEY 環境変数を発行のたびに読む（Python 版と同じ。
//!   解釈はロジック層 bgcut_signing_key）。
//! - KV は shared::kv::KvStore を名前空間ごとに生成する。Rust 版
//!   KvStore は遠隔バックエンド未設定のため、現状はローカルファイル
//!   （bot_kv.json）が Web と Bot の受け渡し媒体になる。Web 側が自前
//!   API 経由で書く運用では、KvStore へのバックエンド注入が別途必要
//!   （統合時の TODO）。
//! - 結果レコードの数値フィールドはロジック層の計画関数が f64 で
//!   扱うが、投稿先チャンネル ID とメンション先ユーザー ID は精度を
//!   落とさないよう JSON の整数値から直接読む。

use std::collections::HashMap;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateAttachment, CreateButton,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    CreateMessage,
};

use super::econ::{disable_components, now_epoch, wait_owner_action};
use crate::features::game::lobby::respond_ephemeral;
use crate::features::{Context, Data, Error};
use crate::logic::general::bg_cutout::{
    bgcut_cooldown_notice, bgcut_public_url_with, bgcut_result_post_plan, bgcut_result_text,
    bgcut_signing_key, create_bgcut_token, BgcutResultMeta, BgcutResultRecord,
    BG_CUTOUT_DEFAULT_PUBLIC_BASE, BG_CUTOUT_POLL_SECONDS, BG_CUTOUT_PURPOSES,
    BG_CUTOUT_RESULTS_NAMESPACE,
};
use crate::logic::support::common::Json;
use crate::shared::kv::KvStore;

const PANEL_TIMEOUT: Duration = Duration::from_secs(180);
const EMOJI_CUSTOM_ID: &str = "bg_cutout:emoji";
const STICKER_CUSTOM_ID: &str = "bg_cutout:sticker";
const CANCEL_CUSTOM_ID: &str = "bg_cutout:cancel";

// ------------------------------------------------------------
// 実行時状態 (Data.bg_cutout)
// ------------------------------------------------------------

/// 背景透過配線の実行時状態（Python 版 Cog の _bgcut_last_issue）。
#[derive(Default)]
pub struct BgCutoutFeature {
    /// ユーザーごとの最終発行時刻（単調時計）。
    pub last_issue: HashMap<u64, f64>,
}

impl BgCutoutFeature {
    pub fn new() -> Self {
        Self::default()
    }
}

// ------------------------------------------------------------
// 環境変数
// ------------------------------------------------------------

/// 公開 URL ベースの決定（BGCUT_PUBLIC_BASE_URL、未設定・空なら
/// 既定値。末尾の "/" は落とす）。
fn resolve_public_base(value: Option<&str>) -> String {
    match value {
        Some(base) if !base.is_empty() => base.trim_end_matches('/').to_string(),
        _ => BG_CUTOUT_DEFAULT_PUBLIC_BASE.to_string(),
    }
}

fn public_base() -> String {
    resolve_public_base(std::env::var("BGCUT_PUBLIC_BASE_URL").ok().as_deref())
}

/// 署名鍵（BOT_API_KEY）。未設定なら None。
fn signing_key() -> Option<Vec<u8>> {
    bgcut_signing_key(std::env::var("BOT_API_KEY").ok().as_deref())
}

/// ユーザーの表示名（Member は nick 優先。miq の user_display_name と同じ規則）。
fn display_name(interaction: &ComponentInteraction) -> String {
    if let Some(member) = &interaction.member {
        if let Some(nick) = &member.nick {
            if !nick.is_empty() {
                return nick.clone();
            }
        }
    }
    interaction
        .user
        .global_name
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| interaction.user.name.clone())
}

// ------------------------------------------------------------
// パネル入口 (_bgcut_start / _bgcut_choose)
// ------------------------------------------------------------

/// /general パネル dispatch 値 "bg_cutout" の入口。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = http.shard.clone();

    // ガードを await の前に落とすため、先にクールダウンだけを判定する。
    let cooldown_wait = {
        let feature = data.bg_cutout.lock().unwrap();
        let last = feature.last_issue.get(&owner).copied().unwrap_or(0.0);
        bgcut_cooldown_notice(last, data.monotonic_now())
    };
    if let Some(wait) = cooldown_wait {
        respond_ephemeral(
            http,
            interaction,
            &format!("リンク発行が続いています。あと{wait}秒待ってからお試しください。"),
        )
        .await?;
        return Ok(());
    }

    let components = vec![CreateActionRow::Buttons(vec![
        CreateButton::new(EMOJI_CUSTOM_ID)
            .label("絵文字用")
            .style(ButtonStyle::Primary),
        CreateButton::new(STICKER_CUSTOM_ID)
            .label("スタンプ用")
            .style(ButtonStyle::Primary),
        CreateButton::new(CANCEL_CUSTOM_ID)
            .label("キャンセル")
            .style(ButtonStyle::Secondary),
    ])];
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(
                        "画像やGIFの背景を透過して、Discordの絵文字／スタンプとして使えるサイズに変換します。\n処理はあなたのブラウザの中で行われます。まず用途を選んでください。選ぶと、あなただけに見える処理ページへのリンク（60分有効）を表示します。",
                    )
                    .components(components),
            ),
        )
        .await?;
    let message = interaction.get_response(http).await?;

    let Some(action) = wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await else {
        disable_components(http, &message).await;
        return Ok(());
    };
    match action.data.custom_id.as_str() {
        EMOJI_CUSTOM_ID => choose(ctx, data, &action, owner, "emoji").await,
        STICKER_CUSTOM_ID => choose(ctx, data, &action, owner, "sticker").await,
        CANCEL_CUSTOM_ID => {
            action
                .create_response(
                    http,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .content("背景透過をキャンセルしました。")
                            .components(Vec::new()),
                    ),
                )
                .await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// 用途が選ばれたら署名付きリンクを発行する（_bgcut_choose）。
async fn choose(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
    purpose: &str,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let purpose_label = BG_CUTOUT_PURPOSES
        .iter()
        .find(|(key, _)| *key == purpose)
        .map(|(_, label)| *label)
        .unwrap_or(purpose);

    let created = signing_key().map(|key| {
        let mut rng = rand::thread_rng();
        create_bgcut_token(
            &key,
            owner as i64,
            purpose,
            interaction.guild_id.map(|g| g.get()).unwrap_or(0) as i64,
            interaction.channel_id.get() as i64,
            now_epoch(),
            None,
            &mut rng,
        )
    });
    let Some((token, _expires_at)) = created else {
        tracing::warn!("背景透過: BOT_API_KEY 未設定のためリンクを発行できません");
        interaction
            .create_response(
                http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .content("背景透過リンクを発行できませんでした。")
                        .components(Vec::new()),
                ),
            )
            .await?;
        interaction
            .create_followup(
                http,
                CreateInteractionResponseFollowup::new()
                    .content(
                        "リンク発行の基盤（BOT_API_KEY）が未設定のため、この環境では利用できません。",
                    )
                    .ephemeral(true),
            )
            .await?;
        return Ok(());
    };

    let url = bgcut_public_url_with(&public_base(), &token);
    data.bg_cutout
        .lock()
        .unwrap()
        .last_issue
        .insert(owner, data.monotonic_now());
    interaction
        .create_response(
            http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .content(format!(
                        "{} さんが背景透過リンクを発行しました（用途：{}）。\nリンクは発行した本人にだけ表示しています（有効期限60分）。",
                        display_name(interaction),
                        purpose_label,
                    ))
                    .components(Vec::new()),
            ),
        )
        .await?;
    interaction
        .create_followup(
            http,
            CreateInteractionResponseFollowup::new()
                .content(format!(
                    "背景透過の処理ページです（有効期限：60分）。\n`{url}`\n開いて画像やGIFを入れると、ブラウザの中で背景透過と圧縮を行います。完了後、そのままダウンロードするか、このチャンネルへ投稿できます。"
                ))
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new_link(url).label("背景透過ページを開く"),
                ])])
                .ephemeral(true),
        )
        .await?;
    Ok(())
}

// ------------------------------------------------------------
// 結果の受け取り（Web → bot_kv → 発行元チャンネルへ公開投稿）
// ------------------------------------------------------------

/// 標準 base64（Web 側 STANDARD エンコード）のデコード。
/// Python 版 base64.b64decode(validate=True) 相当で、不正な文字や
/// パディング位置があれば None。
fn b64_standard_decode(text: &str) -> Option<Vec<u8>> {
    fn value_of(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some((byte - b'A') as u32),
            b'a'..=b'z' => Some((byte - b'a') as u32 + 26),
            b'0'..=b'9' => Some((byte - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let chunks: Vec<&[u8]> = bytes.chunks(4).collect();
    for (index, chunk) in chunks.iter().enumerate() {
        let last = index + 1 == chunks.len();
        let mut values = [0u32; 4];
        let mut padding = 0usize;
        for (i, byte) in chunk.iter().enumerate() {
            if *byte == b'=' {
                if !last || i < 2 {
                    return None;
                }
                padding += 1;
            } else {
                if padding > 0 {
                    return None;
                }
                values[i] = value_of(*byte)?;
            }
        }
        if padding > 2 {
            return None;
        }
        let n = (values[0] << 18) | (values[1] << 12) | (values[2] << 6) | values[3];
        out.push((n >> 16) as u8);
        if padding < 2 {
            out.push((n >> 8) as u8);
        }
        if padding < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// JSON の数値を f64 で読む（Python 版 isinstance(int/float) 検証の
/// 対象だけを通す。bool は Json::Bool なので自然に落ちる）。
fn json_num(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Int(n)) => Some(*n as f64),
        Some(Json::Num(n)) => Some(*n),
        _ => None,
    }
}

/// JSON の整数値を i64 で読む（ID の精度保持用）。
fn json_id(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

fn json_str(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// KV の JSON レコードをロジック層のレコード型 + 表示用メタへ変換する。
fn record_from_json(value: &Json) -> (BgcutResultRecord, BgcutResultMeta) {
    let get = |key: &str| value.get(key);
    let record = BgcutResultRecord {
        status: json_str(get("status")),
        purpose: json_str(get("purpose")),
        format: json_str(get("format")),
        filename: json_str(get("filename")),
        data_b64: json_str(get("data_b64")),
        created_at: json_num(get("created_at")),
        user_id: json_num(get("user_id")),
        channel_id: json_num(get("channel_id")),
        width: json_num(get("width")),
        height: json_num(get("height")),
        out_bytes: json_num(get("out_bytes")),
        in_bytes: json_num(get("in_bytes")),
        in_width: json_num(get("in_width")),
        in_height: json_num(get("in_height")),
    };
    let notes = match get("notes") {
        Some(Json::Arr(items)) => items
            .iter()
            .filter_map(|item| match item {
                Json::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let as_i64 = |v: Option<f64>| v.unwrap_or(0.0) as i64;
    let meta = BgcutResultMeta {
        purpose: record.purpose.clone().unwrap_or_default(),
        format: record.format.clone().unwrap_or_default(),
        in_bytes: as_i64(record.in_bytes),
        in_width: as_i64(record.in_width),
        in_height: as_i64(record.in_height),
        out_bytes: as_i64(record.out_bytes),
        width: as_i64(record.width),
        height: as_i64(record.height),
        notes,
    };
    (record, meta)
}

/// 結果ポーリングのドライバ（Python 版 tasks.loop(seconds=30) 相当）。
/// main.rs の setup から serenity Context を渡して起動する想定。
pub fn spawn_result_poll(http: serenity::Context) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(BG_CUTOUT_POLL_SECONDS as u64)).await;
            if let Err(error) = post_pending_results(&http).await {
                tracing::warn!("背景透過: 結果ポーリングに失敗しました: {error}");
            }
        }
    });
}

/// pending な結果レコードを発行元チャンネルへ投稿する
/// （_bgcut_post_pending_results）。
pub async fn post_pending_results(http: &serenity::Context) -> Result<(), Error> {
    let mut kv = KvStore::new(BG_CUTOUT_RESULTS_NAMESPACE);
    let raw = kv.load_all()?;
    if raw.is_empty() {
        return Ok(());
    }
    let raw_by_key: HashMap<String, Json> = raw.clone().into_iter().collect();
    let records: std::collections::BTreeMap<String, BgcutResultRecord> = raw
        .iter()
        .map(|(key, value)| (key.clone(), record_from_json(value).0))
        .collect();
    let (posts, discards) = bgcut_result_post_plan(&records, now_epoch());
    for key in &discards {
        if let Err(error) = kv.delete(key) {
            tracing::debug!("背景透過: 結果レコード {key} の破棄に失敗: {error}");
        }
    }
    for (key, record) in &posts {
        let Some(raw_record) = raw_by_key.get(key) else {
            continue;
        };
        let (_, meta) = record_from_json(raw_record);
        let data_b64 = record.data_b64.clone().unwrap_or_default();
        let Some(bytes) = b64_standard_decode(&data_b64) else {
            tracing::warn!("背景透過: 結果レコード {key} の画像が壊れています");
            let _ = kv.delete(key);
            continue;
        };
        // ID は f64 経由だと精度が落ちるため JSON の整数から直接読む。
        let (Some(user_id), Some(channel_id)) = (
            json_id(raw_record.get("user_id")),
            json_id(raw_record.get("channel_id")),
        ) else {
            continue;
        };
        let channel = serenity::ChannelId::new(channel_id as u64);
        let filename = record.filename.clone().unwrap_or_default();
        let content = format!("<@{user_id}>\n{}", bgcut_result_text(&meta));
        let sent = channel
            .send_message(
                http,
                CreateMessage::new()
                    .content(content)
                    .add_file(CreateAttachment::bytes(bytes, filename)),
            )
            .await;
        if let Err(error) = sent {
            // 投稿できない場合は次のポーリングで再試行する
            // （TTL で最終的に破棄される）。
            tracing::warn!("背景透過: 結果の投稿に失敗しました（レコード {key}）: {error}");
            continue;
        }
        let _ = kv.delete(key);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_base_resolution() {
        assert_eq!(resolve_public_base(None), "https://agobot.app");
        assert_eq!(resolve_public_base(Some("")), "https://agobot.app");
        assert_eq!(
            resolve_public_base(Some("https://example.com/")),
            "https://example.com"
        );
    }

    #[test]
    fn b64_standard_decode_cases() {
        assert_eq!(b64_standard_decode("").unwrap(), Vec::<u8>::new());
        assert_eq!(b64_standard_decode("YWI=").unwrap(), b"ab");
        assert_eq!(b64_standard_decode("YQ==").unwrap(), b"a");
        assert_eq!(b64_standard_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(b64_standard_decode("+/+/").unwrap(), [0xfb, 0xff, 0xbf]);
        // urlsafe の文字・長さ不正・途中パディングは弾く。
        assert!(b64_standard_decode("aGVsbG8_").is_none());
        assert!(b64_standard_decode("YWI").is_none());
        assert!(b64_standard_decode("Y=Q=").is_none());
        assert!(b64_standard_decode("YQ==YQ==").is_none());
    }

    #[test]
    fn record_conversion_and_plan() {
        let value = Json::Obj(vec![
            ("status".to_string(), Json::Str("pending".to_string())),
            ("purpose".to_string(), Json::Str("emoji".to_string())),
            ("format".to_string(), Json::Str("PNG".to_string())),
            ("filename".to_string(), Json::Str("emoji.png".to_string())),
            ("data_b64".to_string(), Json::Str("YWI=".to_string())),
            ("created_at".to_string(), Json::Int(1000)),
            ("user_id".to_string(), Json::Int(123456789012345678)),
            ("channel_id".to_string(), Json::Int(111222333444555666)),
            ("width".to_string(), Json::Int(128)),
            ("height".to_string(), Json::Int(128)),
            ("out_bytes".to_string(), Json::Int(100)),
            ("in_bytes".to_string(), Json::Int(200)),
            ("in_width".to_string(), Json::Int(640)),
            ("in_height".to_string(), Json::Int(480)),
            (
                "notes".to_string(),
                Json::Arr(vec![Json::Str("ok".to_string())]),
            ),
        ]);
        let (record, meta) = record_from_json(&value);
        assert_eq!(record.status.as_deref(), Some("pending"));
        assert_eq!(meta.notes, vec!["ok".to_string()]);
        assert_eq!(meta.width, 128);
        // ID は整数のまま読める（f64 経由では末尾が丸まる値で確認）。
        assert_eq!(json_id(value.get("user_id")), Some(123456789012345678));
        assert_eq!(json_id(value.get("channel_id")), Some(111222333444555666));

        let mut records = std::collections::BTreeMap::new();
        records.insert("job1".to_string(), record);
        let (posts, discards) = bgcut_result_post_plan(&records, 1000.0);
        assert_eq!(posts.len(), 1);
        assert!(discards.is_empty());
        let text = bgcut_result_text(&meta);
        assert!(text.starts_with("背景透過が完了しました（絵文字用・PNG）"));
    }

    #[test]
    fn record_conversion_rejects_bool_numbers() {
        let value = Json::Obj(vec![
            ("status".to_string(), Json::Str("pending".to_string())),
            ("created_at".to_string(), Json::Bool(true)),
        ]);
        let (record, _) = record_from_json(&value);
        assert_eq!(record.created_at, None);
        assert!(!crate::logic::general::bg_cutout::result_record_ok(&record));
    }
}
