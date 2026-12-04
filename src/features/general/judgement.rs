//! 判定（発言ログの傾向判定）の Discord 配線。
//! 元: core/general/judgement/cog.py
//!
//! Python 版は /general パネルから `judge(interaction, target, type)` が
//! 呼ばれる。配線ではスラッシュコマンド `/judgement` として公開する。
//! 処理の流れは Python 版どおり: defer → エンジン確認 → サーバー全体の
//! テキストチャンネルから対象の発言を収集（最大500件）→ 30件サンプル →
//! 分類 → 平均スコアを Embed で返す。
//!
//! 分類エンジンについて: Python 版の Needle は HTTP サービスではなく
//! ローカルライブラリ（`needle.extract`、重み needle3.cact をローカル
//! 実行）で、接続先 URL は存在しない。Rust からは直接呼べないため、
//! バッチ AY で「Needle 相当の分類」を HTTP（OpenAI 互換 Chat
//! Completions）経由の LLM 分類に接続した。スキーマ（rate_message の
//! doc / level 説明文と enum の5段階）は原本どおりプロンプト化し、
//! 応答 JSON の level をスコア化する。エンジンが使えない（ルーター
//! 未設定かつ DeepAI Code キー無し）場合は Python 版の
//! NEEDLE_AVAILABLE=False と同じ利用不可メッセージを返す。

use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::{CreateEmbed, GetMessages, Permissions};

use crate::features::general::ai_client::{real_env, AiClients, AiFailure};
use crate::features::{Context, Error};
use crate::logic::general::ai::{cog as ai_cog, deepai_code, provider_router, Json};
use crate::logic::general::judgement::{
    average_score, clean_message, gradient_color, judge_type, level_score,
    rating_level_description, rating_tool_doc, sample_count, status_label, JudgeType,
    HISTORY_PER_CHANNEL, MAX_MESSAGES,
};

/// 判定項目の選択肢（ロジック側 JUDGE_TYPES のキーと対応）。
#[derive(Debug, Clone, Copy, poise::ChoiceParameter)]
pub enum JudgeKind {
    #[name = "安全度"]
    Safety,
    #[name = "変態度"]
    Hentai,
    #[name = "知性度"]
    Intelligent,
    #[name = "キチガイ度"]
    Kichigai,
    #[name = "ハゲ度"]
    Hage,
    #[name = "ボット度"]
    Bot,
    #[name = "キレ度"]
    Kire,
}

impl JudgeKind {
    /// ロジック側の判定項目キー。
    pub fn key(self) -> &'static str {
        match self {
            JudgeKind::Safety => "safety",
            JudgeKind::Hentai => "hentai",
            JudgeKind::Intelligent => "intelligent",
            JudgeKind::Kichigai => "kichigai",
            JudgeKind::Hage => "hage",
            JudgeKind::Bot => "bot",
            JudgeKind::Kire => "kire",
        }
    }
}

/// 分類エンジンが利用可能か（Python 版 `NEEDLE_AVAILABLE` 相当）。
/// HTTP 分類の経路（自動ルーター、または DeepAI Code）が1つでも
/// 設定されていれば利用可能とする。
fn engine_available() -> bool {
    provider_router::enabled(&real_env) || !deepai_code::api_key(&real_env).is_empty()
}

/// 分類呼び出しの直列化ロック（Python 版 JudgeCog._lock 相当。
/// Needle のエンジンが同時実行を想定しないためのもの）。
fn rate_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// 応答テキストから分類レベルを取り出す。JSON の level を優先し、
/// 読めなければレベル名の出現で救済する。無ければ None（= 何も
/// マッチしなかった発言として除外、Python 版 needle の None 相当）。
pub fn parse_level(text: &str) -> Option<&'static str> {
    if let Some(object) = ai_cog::first_json_object(text) {
        if let Some(Json::Str(level)) = object.get("level") {
            if let Some(found) = crate::logic::general::judgement::LEVELS
                .iter()
                .find(|candidate| **candidate == level.trim())
            {
                return Some(found);
            }
        }
    }
    // "low" / "high" が very_low / very_high の部分文字列になるため長い方から探す
    for candidate in ["very_high", "very_low", "medium", "high", "low"] {
        if text.contains(candidate) {
            return crate::logic::general::judgement::LEVELS
                .iter()
                .find(|level| **level == candidate)
                .copied();
        }
    }
    None
}

/// 1件の発言を HTTP 経由で分類する（Needle 相当）。
/// 経路は自動ルーター優先、無ければ DeepAI Code の既定モデル。
async fn classify_one(clients: &AiClients, info: &JudgeType, message: &str) -> Option<f64> {
    let system = format!(
        "{}\n{}\n出力は次の形式のJSONのみ（説明文やコードフェンスは付けない）: {{\"level\": \"very_low|low|medium|high|very_high\"}}",
        rating_tool_doc(info),
        rating_level_description(info)
    );
    let messages = vec![
        crate::logic::general::ai::obj(vec![
            ("role", Json::Str("system".to_string())),
            ("content", Json::Str(system)),
        ]),
        crate::logic::general::ai::obj(vec![
            ("role", Json::Str("user".to_string())),
            ("content", Json::Str(message.to_string())),
        ]),
    ];
    let text = if provider_router::enabled(&real_env) {
        clients
            .router_chat(&messages, 64)
            .await
            .map(|answer| answer.text)
    } else {
        clients
            .deepai_chat(
                &deepai_code::default_prefixed_model(&real_env),
                &messages,
                None,
            )
            .await
    };
    match text {
        Ok(text) => parse_level(&text).and_then(level_score),
        Err(AiFailure::Failed) | Err(_) => None,
    }
}

/// メッセージ列を分類して 0-100 のスコア列を返す（Python 版 `_rate_messages`）。
/// None は「何もマッチしなかった」発言で、埋めずに除外するのが Python 版の仕様。
async fn rate_messages(clients: &AiClients, info: &JudgeType, messages: &[String]) -> Vec<f64> {
    let mut scores = Vec::new();
    for message in messages {
        if let Some(score) = classify_one(clients, info, message).await {
            scores.push(score);
        }
    }
    scores
}

/// 結果 Embed の中身。Python 版 judge の Embed 構築部分に対応し、
/// テスト用に Embed 構築と分離する。
pub struct ResultEmbedParts {
    pub title: String,
    /// グラデーション色 (R, G, B)。
    pub color: (u8, u8, u8),
    /// (名前, 値, inline) のフィールド列。
    pub fields: Vec<(String, String, bool)>,
}

/// 結果 Embed の中身を組み立てる。
pub fn result_embed_parts(
    info: &JudgeType,
    display_name: &str,
    score: f64,
    judged: usize,
    sampled: usize,
) -> ResultEmbedParts {
    ResultEmbedParts {
        title: format!("{}判定結果: {}", info.name, display_name),
        color: gradient_color(score),
        fields: vec![
            (
                format!("{}スコア", info.name),
                format!("**{score:.1} / 100 点**"),
                false,
            ),
            (
                "抽出メッセージ数".to_string(),
                format!("{judged} / {sampled} 件判定 (サーバー全体より選出)"),
                true,
            ),
            (
                "評価ステータス".to_string(),
                status_label(score).to_string(),
                false,
            ),
        ],
    }
}

/// サーバー全体から対象ユーザーの発言を収集する（Python 版 judge の収集部）。
/// 閲覧権限の無いチャンネルは読めないため読み飛ばす。
async fn collect_messages(
    ctx: Context<'_>,
    guild_id: serenity::GuildId,
    target_id: serenity::UserId,
) -> Result<Vec<String>, Error> {
    let channels = guild_id.channels(ctx.serenity_context()).await?;
    let bot_id = ctx.framework().bot_id;
    // 権限判定はキャッシュ上の Guild / 自分の Member が要る。キャッシュ参照は
    // Send でないため、await の前に「読めるか」だけを抜き出して手放す。
    // 取れない場合は収集できない（Python 版でも履歴を読めないチャンネルは読み飛ばす）。
    let readable: std::collections::HashMap<serenity::ChannelId, bool> = {
        let Some(guild) = ctx.serenity_context().cache.guild(guild_id) else {
            return Ok(Vec::new());
        };
        let Some(bot_member) = guild.members.get(&bot_id) else {
            return Ok(Vec::new());
        };
        channels
            .values()
            .map(|channel| {
                let perms = guild.user_permissions_in(channel, bot_member);
                (
                    channel.id,
                    perms.contains(Permissions::VIEW_CHANNEL | Permissions::READ_MESSAGE_HISTORY),
                )
            })
            .collect()
    };
    let mut collected: Vec<String> = Vec::new();
    for channel in channels.values() {
        // 履歴を読めないチャンネルは対象外
        if !readable.get(&channel.id).copied().unwrap_or(false) {
            continue;
        }
        let Ok(messages) = channel
            .messages(
                ctx.serenity_context(),
                GetMessages::new().limit(HISTORY_PER_CHANNEL as u8),
            )
            .await
        else {
            continue;
        };
        for message in &messages {
            if message.author.id == target_id && !message.content.is_empty() {
                collected.push(clean_message(&message.content));
                if collected.len() >= MAX_MESSAGES {
                    return Ok(collected);
                }
            }
        }
    }
    Ok(collected)
}

/// メンバーの発言傾向を判定します
#[poise::command(slash_command, rename = "judgement")]
pub async fn judgement(
    ctx: Context<'_>,
    #[description = "判定するメンバー"] target: serenity::User,
    #[description = "判定項目"]
    #[rename = "type"]
    kind: JudgeKind,
) -> Result<(), Error> {
    ctx.defer().await?;

    if !engine_available() {
        ctx.say("判定エンジンが読み込まれていないため、この機能は現在利用できません。")
            .await?;
        return Ok(());
    }

    let (Some(info), Some(guild_id)) = (judge_type(kind.key()), ctx.guild_id()) else {
        ctx.say("無効な呼び出しです。").await?;
        return Ok(());
    };

    let messages = collect_messages(ctx, guild_id, target.id).await?;
    if messages.is_empty() {
        ctx.say(format!(
            "<@{}> 氏の過去ログが見つかりませんでした。",
            target.id.get()
        ))
        .await?;
        return Ok(());
    }

    let sampled = sample_count(messages.len());
    let mut pool = messages;
    let samples: Vec<String> = {
        let mut rng = rand::thread_rng();
        pool.partial_shuffle(&mut rng, sampled);
        pool.truncate(sampled);
        pool
    };

    let scores = {
        let _guard = rate_lock().lock().await;
        rate_messages(&ctx.data().ai.clients, info, &samples).await
    };
    let Some(score) = average_score(&scores) else {
        ctx.say(format!(
            "<@{}> 氏の発言から判定できるメッセージがありませんでした。",
            target.id.get()
        ))
        .await?;
        return Ok(());
    };

    let parts = result_embed_parts(info, target.display_name(), score, scores.len(), sampled);
    let (r, g, b) = parts.color;
    let mut embed = CreateEmbed::new()
        .title(parts.title)
        .color(serenity::Colour::from_rgb(r, g, b))
        .thumbnail(target.face());
    for (name, value, inline) in parts.fields {
        embed = embed.field(name, value, inline);
    }
    ctx.send(poise::CreateReply::default().embed(embed)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_keys_match_logic_bank() {
        for kind in [
            JudgeKind::Safety,
            JudgeKind::Hentai,
            JudgeKind::Intelligent,
            JudgeKind::Kichigai,
            JudgeKind::Hage,
            JudgeKind::Bot,
            JudgeKind::Kire,
        ] {
            assert!(judge_type(kind.key()).is_some());
        }
    }

    #[test]
    fn parse_level_from_json_and_text() {
        assert_eq!(parse_level(r#"{"level": "high"}"#), Some("high"));
        assert_eq!(parse_level(r#"{"level": "very_low"}"#), Some("very_low"));
        assert_eq!(parse_level("判定は medium です"), Some("medium"));
        assert_eq!(parse_level("very_high に該当"), Some("very_high"));
        assert_eq!(parse_level("分かりません"), None);
        assert_eq!(parse_level(r#"{"level": "unknown"}"#), None);
    }

    #[test]
    fn result_embed_parts_match_python() {
        let info = judge_type("safety").unwrap();
        let parts = result_embed_parts(info, "太郎", 85.04, 12, 30);
        assert_eq!(parts.title, "安全度判定結果: 太郎");
        // 85点: 緑側 (factor=(0.85-0.5)*2=0.7 → R=255*(1-0.7)=76)
        assert_eq!(parts.color, (76, 255, 0));
        assert_eq!(parts.fields[0].1, "**85.0 / 100 点**");
        assert_eq!(parts.fields[1].1, "12 / 30 件判定 (サーバー全体より選出)");
        assert_eq!(parts.fields[2].1, "極めて高い傾向が検出されました。");
    }
}
