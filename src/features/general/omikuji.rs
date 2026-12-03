//! おみくじの Discord 配線。
//! 元: core/general/omikuji/cog.py
//!
//! 呼び出し形態は Python 版に合わせる:
//! - メッセージ発動: 日本語設定のサーバーで通常発言に「おみくじ」が
//!   含まれていれば、その人の今日のおみくじを返す（Bot・Webhook・DM は対象外）。
//! - スラッシュコマンド `/omikuji`: /general パネルの入口の代替。
//!   結果は公開投稿で、言語設定に関係なく引ける。
//!
//! 結果は (ギルド, ユーザー, JST日付) の決定的抽選で固定され、保存ストアが
//! 無くても同日内は同じ結果になる（ロジック側 `seeded_rng`）。
//! 再表示には 30 秒のクールダウンが付き、対象外ユーザーは毎回新規抽選で
//! クールダウンも適用しない（Python 版 store/cog の仕様どおり）。
//!
//! TODO(未移植への依存):
//! - 結果画像（render.py の PNG/GIF 描画）が未移植のため、Embed テキストで代替する。
//! - guild_locale は言語設定ストア（guild_settings）未配線のため、Python 版の
//!   既定値である "ja" として扱う（未設定サーバーでは Python 版も ja で発動する）。
//! - BOT fixer のコマンド制限（command_control.guard_message、アクション
//!   general:omikuji）は command_control の配線待ち。制限中でも発動し得る。

use poise::serenity_prelude as serenity;
use serenity::{CreateEmbed, CreateMessage};

use crate::features::{Context, Data, Error};
use crate::logic::general::omikuji::{
    draw_fortune, is_unlimited_user, seeded_rng, Fortune, TRIGGER_PHRASE,
};

/// JST の今日を 'YYYY-MM-DD' で返す（Python 版 store.jst_day）。
pub fn jst_today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 9 * 3600;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// 日数（1970-01-01 起算）→ (年, 月, 日)。Howard Hinnant の civil 変換。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// その人の今日のおみくじを引く（Python 版 store.get_or_draw の抽選部分）。
/// 対象外ユーザーは保存せず毎回まっさらから抽選する。
pub fn draw_for(guild_id: u64, user_id: u64, day: &str) -> Fortune {
    if is_unlimited_user(user_id) {
        let mut rng = rand::thread_rng();
        draw_fortune(&mut rng)
    } else {
        draw_fortune(&mut seeded_rng(guild_id, user_id, day))
    }
}

/// 投稿してよいか判定し、許可する場合は投稿を記録する。
/// Python 版 cog の分岐どおり: 対象外ユーザーは常に許可（記録もしない）、
/// それ以外はクールダウン中なら不許可、許可時は先に記録してから投稿する。
pub fn check_and_mark(data: &Data, guild_id: u64, user_id: u64) -> bool {
    if is_unlimited_user(user_id) {
        return true;
    }
    let now = data.monotonic_now();
    let mut tracker = data.omikuji_cooldowns.lock().unwrap();
    if tracker.cooldown_left(guild_id, user_id, now) > 0.0 {
        return false;
    }
    tracker.mark_posted(guild_id, user_id, now);
    true
}

/// 結果の Embed（Python 版は画像のみのため、テキスト表現は配線側で組み立てる）。
/// タイトルはパネル版の投稿文「{display_name} のおみくじ」に合わせる。
pub fn fortune_embed(fortune: &Fortune, display_name: &str) -> CreateEmbed {
    let items = fortune
        .items
        .iter()
        .map(|(name, text)| format!("{name}：{text}"))
        .collect::<Vec<_>>()
        .join("\n");
    CreateEmbed::new()
        .title(format!("{display_name} のおみくじ"))
        .description(format!(
            "第{}番 **{}**\n{}",
            fortune.number, fortune.rank, fortune.summary
        ))
        .field(
            "和歌",
            format!("{}\n{}", fortune.waka.0, fortune.waka.1),
            false,
        )
        .field("項目別運勢", items, false)
}

/// メッセージ発動（Python 版 OmikujiCog.on_message）。
/// 発動しない条件では無言で終わる（制限・クールダウンも無言）。
pub async fn handle_message(
    ctx: &serenity::Context,
    msg: &serenity::Message,
    data: &Data,
) -> Result<(), Error> {
    let Some(guild_id) = msg.guild_id else {
        return Ok(());
    };
    if msg.author.bot || msg.webhook_id.is_some() {
        return Ok(());
    }
    if !msg.content.contains(TRIGGER_PHRASE) {
        return Ok(());
    }
    // TODO: guild_locale は設定ストア未配線のため既定の "ja" 扱い（常に発動側）。
    if !check_and_mark(data, guild_id.get(), msg.author.id.get()) {
        return Ok(());
    }
    let fortune = draw_for(guild_id.get(), msg.author.id.get(), &jst_today());
    let name = msg
        .member
        .as_ref()
        .and_then(|m| m.nick.clone())
        .unwrap_or_else(|| msg.author.display_name().to_string());
    let message = CreateMessage::new()
        .reference_message(msg)
        .allowed_mentions(serenity::CreateAllowedMentions::new())
        .embed(fortune_embed(&fortune, &name));
    msg.channel_id.send_message(ctx, message).await?;
    Ok(())
}

/// 今日の運勢を占います（Python 版 /general パネルの入口に相当）。
#[poise::command(slash_command, rename = "omikuji")]
pub async fn omikuji(ctx: Context<'_>) -> Result<(), Error> {
    let Some(guild_id) = ctx.guild_id() else {
        ctx.send(
            poise::CreateReply::default()
                .content("サーバー内でのみ使えます。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let author = ctx.author();
    if !check_and_mark(ctx.data(), guild_id.get(), author.id.get()) {
        ctx.send(
            poise::CreateReply::default()
                .content("今日のおみくじは表示済みです（結果は一日同じです）。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let fortune = draw_for(guild_id.get(), author.id.get(), &jst_today());
    let name = match ctx.author_member().await {
        Some(member) => member.display_name().to_string(),
        None => author.display_name().to_string(),
    };
    ctx.send(poise::CreateReply::default().embed(fortune_embed(&fortune, &name)))
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_from_days_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_089), (2025, 1, 1));
        // うるう日
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }

    #[test]
    fn draw_is_deterministic_per_day() {
        let a = draw_for(111, 222, "2026-12-04");
        let b = draw_for(111, 222, "2026-12-04");
        assert_eq!(a, b);
        // 別日では（少なくとも番号・札構成のどこかが）変わり得るが、
        // 決定的であることだけを確認する
        let c = draw_for(111, 222, "2026-12-05");
        assert_eq!(c, draw_for(111, 222, "2026-12-05"));
    }

    #[test]
    fn cooldown_gate_follows_python() {
        let data = Data::new();
        // 初回は許可され、直後はクールダウンで不許可
        assert!(check_and_mark(&data, 1, 2));
        assert!(!check_and_mark(&data, 1, 2));
        // 別ユーザー・別ギルドは独立
        assert!(check_and_mark(&data, 1, 3));
        assert!(check_and_mark(&data, 2, 2));
        // 対象外ユーザーは常時許可
        let unlimited = crate::logic::general::omikuji::UNLIMITED_USER_IDS[0];
        assert!(check_and_mark(&data, 1, unlimited));
        assert!(check_and_mark(&data, 1, unlimited));
    }
}
