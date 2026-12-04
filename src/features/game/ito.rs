//! たとえナンバー（ito）の Discord 配線。
//! 元: core/game/ito/cog.py
//!
//! Python 版は /game ハブから `start_recruit` が呼ばれ、共通ロビー（60秒）
//! で集まった参加者で始める。ここでは `/ito` スラッシュコマンドから
//! 同じ進行を行う。各ラウンドはテーマに沿って数字（1〜100）を本人限定で
//! 配り、「自分の数字を見る」で確認しながら話し合い、小さいと思う人から
//! 「カードを出す」を押す（話し合い180秒）。全3テーマの成功数を競う
//! 協力ゲームのため、party_ranking への記録は Python 版どおり行わない。

use std::time::Duration;

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage,
};

use crate::features::{Context, Error};
use crate::logic::game::ito::{ItoSession, ROUNDS_DEFAULT, THEMES};

use super::lobby::respond_ephemeral;
use super::party::{names_of, recruit, run_guarded};

pub const GAME_ID: &str = "ito";
const RECRUIT_SECONDS: u64 = 60;
const ROUND_SECONDS: u64 = 180;
const MIN_PLAYERS: usize = 2;
const MAX_PLAYERS: usize = 10;

/// 出された順の公開テキスト。
pub fn revealed_text(session: &ItoSession) -> String {
    let revealed = session.revealed();
    if revealed.is_empty() {
        return "まだ誰も出していません。".to_string();
    }
    revealed
        .iter()
        .map(|(uid, n)| format!("<@{uid}> → **{n}**"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn round_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("ito:look")
            .label("自分の数字を見る")
            .style(ButtonStyle::Secondary),
        CreateButton::new("ito:play")
            .label("カードを出す")
            .style(ButtonStyle::Primary),
    ])]
}

/// たとえナンバーを始めます（元: Ito.start_recruit）
#[poise::command(slash_command, rename = "ito")]
pub async fn ito(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

/// ハブからの開始（元: Ito.start_recruit）
pub async fn start_from_hub(ctx: Context<'_>) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx)).await
}

async fn run_session(ctx: Context<'_>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let Some(members) = recruit(
        ctx,
        "🔢 たとえナンバー 参加者募集",
        "数字を言葉で例え合い、小さい順に出す協力ゲームです（2〜10名）。",
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?
    else {
        return Ok(());
    };
    let _names = names_of(&members);
    let ids: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let themes: Vec<String> = {
        let mut rng = rand::thread_rng();
        THEMES
            .choose_multiple(&mut rng, ROUNDS_DEFAULT)
            .map(|s| s.to_string())
            .collect()
    };
    let total_rounds = themes.len();
    let mut session = match ItoSession::new(&ids, &themes) {
        Ok(s) => s,
        Err(e) => {
            channel_id
                .send_message(http, CreateMessage::new().content(e))
                .await?;
            return Ok(());
        }
    };

    // ThreadRng は Send でないため、セッション用は StdRng を使う。
    let mut rng =
        rand::rngs::StdRng::from_rng(&mut rand::thread_rng()).expect("StdRng seed from thread_rng");
    while let Some(theme) = session.next_round(&mut rng) {
        let round_no = session.round_index + 1;
        let body = |session: &ItoSession| {
            format!(
                "テーマ: **{theme}**\n「自分の数字を見る」で自分の数字を確認し、テーマに沿って大きさを例え合ってください。\n小さいと思う人から「カードを出す」を押してください（話し合い {}分）。\n\n{}",
                ROUND_SECONDS / 60,
                revealed_text(session)
            )
        };
        let mut panel = channel_id
            .send_message(
                http,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!(
                                "🔢 たとえナンバー 第{round_no}テーマ / {total_rounds}"
                            ))
                            .description(body(&session)),
                    )
                    .components(round_components()),
            )
            .await?;
        {
            let mut stream = Box::pin(
                panel
                    .await_component_interactions(&shard)
                    .timeout(Duration::from_secs(ROUND_SECONDS))
                    .stream(),
            );
            while let Some(interaction) = stream.next().await {
                let uid = interaction.user.id.get();
                match interaction.data.custom_id.as_str() {
                    "ito:look" => match session.numbers.get(&uid) {
                        Some(n) => {
                            respond_ephemeral(
                                http,
                                &interaction,
                                &format!("あなたの数字は **{n}** です（テーマ: {theme}）。"),
                            )
                            .await?
                        }
                        None => {
                            respond_ephemeral(http, &interaction, "参加者だけが見られます。")
                                .await?
                        }
                    },
                    "ito:play" => {
                        if !ids.contains(&uid) {
                            respond_ephemeral(http, &interaction, "参加者だけが出せます。").await?;
                            continue;
                        }
                        if session.play(uid) {
                            super::board::defer_update(http, &interaction).await?;
                            panel
                                .edit(
                                    http,
                                    EditMessage::new()
                                        .embed(
                                            CreateEmbed::new()
                                                .title(format!(
                                                    "🔢 たとえナンバー 第{round_no}テーマ / {total_rounds}"
                                                ))
                                                .description(body(&session)),
                                        )
                                        .components(round_components()),
                                )
                                .await?;
                            if session.round_done() {
                                break;
                            }
                        } else {
                            respond_ephemeral(http, &interaction, "もう出しています。").await?;
                        }
                    }
                    _ => {}
                }
            }
        }
        let success = session.round_done() && session.round_success();
        panel
            .edit(
                http,
                EditMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!(
                                "🔢 第{round_no}テーマ 結果: {}",
                                if success { "成功！" } else { "失敗…" }
                            ))
                            .description(format!(
                                "テーマ: **{theme}**\n出された順:\n{}",
                                revealed_text(&session)
                            )),
                    )
                    .components(vec![]),
            )
            .await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
    }

    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("🔢 たとえナンバー 終了")
                    .description(format!(
                        "全{total_rounds}テーマ中、**{}テーマ成功**でした。おつかれさまでした！",
                        session.successes
                    )),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revealed_text_empty_and_ordered() {
        let mut s = ItoSession::new(&[1, 2], &["テーマ".to_string()]).unwrap();
        assert_eq!(revealed_text(&s), "まだ誰も出していません。");
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        s.next_round(&mut rng);
        let first = s.players[0];
        s.play(first);
        let text = revealed_text(&s);
        assert!(text.starts_with(&format!("<@{first}> → **")));
    }
}
