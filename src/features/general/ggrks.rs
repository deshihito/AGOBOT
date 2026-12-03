//! ggrks（Google 検索リンク）の Discord 配線。
//! 元: core/general/ggrks/cog.py
//!
//! Python 版はプレフィックスコマンド `!ggrks <keyword>`。配線では
//! スラッシュコマンドも併用する。応答は白色 Embed で公開投稿。

use poise::serenity_prelude as serenity;
use serenity::CreateEmbed;

use crate::features::{Context, Error};
use crate::logic::general::ggrks::{embed_description, EMBED_COLOR};

/// 応答 Embed の中身（説明文, 色）。テスト用に Embed 構築と分離する。
pub fn reply_parts(keyword: &str) -> (String, u32) {
    (embed_description(keyword), EMBED_COLOR)
}

/// Embed を組み立てる。
pub fn reply_embed(keyword: &str) -> CreateEmbed {
    let (description, color) = reply_parts(keyword);
    CreateEmbed::new().description(description).color(color)
}

/// 指定されたワードの Google 検索リンクを表示します
#[poise::command(slash_command, prefix_command, rename = "ggrks")]
pub async fn ggrks(
    ctx: Context<'_>,
    #[rest]
    #[description = "検索ワード"]
    keyword: String,
) -> Result<(), Error> {
    ctx.send(poise::CreateReply::default().embed(reply_embed(&keyword)))
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_parts_match_python() {
        let (description, color) = reply_parts("猫 かわいい");
        assert_eq!(color, 0xFF_FF_FF);
        assert_eq!(
            description,
            "**ggrksを使用しました**\n[次からは自分でggrks](https://www.google.com/search?q=%E7%8C%AB%20%E3%81%8B%E3%82%8F%E3%81%84%E3%81%84)"
        );
    }
}
