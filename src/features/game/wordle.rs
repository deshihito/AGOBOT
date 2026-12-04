//! Wordle の Discord 配線。
//! 元: core/game/wordle/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction, mode)` が呼ばれ、
//! ロビーなしで即開始する（shared=全員で6回共有 / solo=開始者のみ /
//! daily=日替わり共通の答え）。ここでは `/wordle` スラッシュコマンドの
//! 引数 `mode` で同じモードを受ける。推理は「推理する」ボタン→モーダル。
//! 制限時間は GAME_SECONDS（600秒）。勝者は party_ranking へ記録し、
//! デイリーは参加者全員分を game_records に記録する。
//!
//! TODO(未移植への依存):
//! - 単語リスト（Assets/wordle/answers.txt / allowed.txt）は AGOBOT に
//!   未配置。実行時に `AGOBOT_ASSETS_DIR`（無ければ `./Assets`）配下の
//!   `wordle/answers.txt` / `wordle/allowed.txt` を読む。読めない場合は
//!   その旨を返して開始しない（原本の asset_path 解決と同じ場所）。
//! - 再起動復旧（restore_after_restart）は未配線。スナップショットの
//!   保存形式だけ Python 版に合わせる余地はあるが、本バッチでは保存も
//!   行わない（他ゲームの復旧配線時にあわせて追加する）。
//! - パネルは Components V2 の代替として Embed＋ボタンで送る。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use rand::seq::SliceRandom;
use serenity::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateMessage,
    CreateModal, EditMessage, InputTextStyle,
};

use crate::features::{Context, Error};
use crate::logic::game::wordle::{
    daily_answer, daily_key, Mark, Mode, WordleGame, GAME_SECONDS, MAX_GUESSES, WORD_LEN,
};

use super::lobby::respond_ephemeral;
use super::party::{modal_field, prompt_modal, record_wins, respond_modal_ephemeral, run_guarded};

pub const GAME_ID: &str = "wordle";
const MODAL_WAIT_SECONDS: u64 = 120;

/// 単語リストの配置ディレクトリ（原本 core/paths.py の asset_path 相当）。
fn wordle_asset(name: &str) -> PathBuf {
    let base = std::env::var_os("AGOBOT_ASSETS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("Assets"));
    base.join("wordle").join(name)
}

/// 単語リストを読む。(answers, answers∪allowed) を返す。
pub fn load_word_lists() -> Option<(Vec<String>, HashSet<String>)> {
    let read = |name: &str| -> Option<Vec<String>> {
        let text = std::fs::read_to_string(wordle_asset(name)).ok()?;
        Some(
            text.lines()
                .map(|l| l.trim().to_lowercase())
                .filter(|l| !l.is_empty())
                .collect(),
        )
    };
    let answers = read("answers.txt")?;
    if answers.is_empty() {
        return None;
    }
    let mut valid: HashSet<String> = answers.iter().cloned().collect();
    if let Some(allowed) = read("allowed.txt") {
        valid.extend(allowed);
    }
    Some((answers, valid))
}

/// JST の (年, 月, 日)。civil_from_days 方式（game::jst_year_month と同じ暦変換）。
pub fn jst_ymd(epoch_secs: f64) -> (i32, u32, u32) {
    let jst = epoch_secs as i64 + 9 * 3600;
    let days = jst.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (month, day) = if mp < 10 {
        (mp + 3, doy - (153 * mp + 2) / 5 + 1)
    } else {
        (mp - 9, doy - (153 * mp + 2) / 5 + 1)
    };
    let year = if month <= 2 { y + 1 } else { y };
    (year as i32, month as u32, day as u32)
}

fn mark_square(mark: Mark) -> &'static str {
    match mark {
        Mark::Green => "🟩",
        Mark::Yellow => "🟨",
        Mark::Gray => "⬛",
    }
}

/// 盤面本文（Python 版 board_body）。
pub fn board_body(game: &WordleGame, names: &HashMap<u64, String>, reveal: bool) -> String {
    let mut lines: Vec<String> = game
        .guesses
        .iter()
        .map(|g| {
            let cols: String = g.colors.iter().map(|m| mark_square(*m)).collect();
            format!(
                "{}　`{}`　{}",
                cols,
                g.word.to_uppercase(),
                names.get(&g.user_id).map(String::as_str).unwrap_or("")
            )
        })
        .collect();
    for _ in game.guesses.len()..MAX_GUESSES {
        lines.push("⬜⬜⬜⬜⬜".to_string());
    }
    let status = game.letter_status();
    let mut keys: Vec<char> = status.keys().cloned().collect();
    keys.sort_unstable();
    let used = if keys.is_empty() {
        "まだありません".to_string()
    } else {
        keys.iter()
            .map(|c| {
                format!(
                    "{}{}",
                    c.to_uppercase(),
                    mark_square(*status.get(c).unwrap())
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let used: String = used.chars().take(1024).collect();
    lines.push(format!("\n## 使った文字\n{used}"));
    if reveal {
        lines.push(format!("\n## 答え\n**{}**", game.answer.to_uppercase()));
    } else {
        lines.push(format!(
            "\n-# 「推理する」で英単語{WORD_LEN}文字を入力（残り {} 回）",
            MAX_GUESSES - game.guesses.len()
        ));
    }
    lines.join("\n")
}

fn board_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("wordle:guess")
            .label("推理する")
            .style(ButtonStyle::Success),
        CreateButton::new("wordle:giveup")
            .label("ギブアップ")
            .style(ButtonStyle::Secondary),
    ])]
}

fn panel_embed(game: &WordleGame, names: &HashMap<u64, String>, reveal: bool) -> CreateEmbed {
    CreateEmbed::new()
        .title("Wordle")
        .description(board_body(game, names, reveal))
}

/// Wordle を進行します（元: Wordle.start_recruit）
#[poise::command(slash_command, rename = "wordle")]
pub async fn wordle(
    ctx: Context<'_>,
    #[description = "モード: shared（みんなで）/ solo（ひとりで）/ daily（日替わり）"] mode: Option<
        String,
    >,
) -> Result<(), Error> {
    run_guarded(ctx, GAME_ID, run_session(ctx, mode)).await
}

async fn run_session(ctx: Context<'_>, mode: Option<String>) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let channel_id = ctx.channel_id();
    let guild_id = ctx.guild_id().map(|g| g.get()).unwrap_or(0);
    let host_id = ctx.author().id.get();
    let Some((answers, valid)) = load_word_lists() else {
        ctx.send(
            poise::CreateReply::default()
                .content(
                    "単語リスト（Assets/wordle/answers.txt）が配置されていないため、Wordle を開始できません。",
                )
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    };
    let mode_name = mode.as_deref().unwrap_or("shared");
    let is_daily = mode_name == "daily";
    let (mut game, date_key) = if is_daily {
        let (y, m, d) = jst_ymd(super::now_epoch());
        let key = daily_key(y, m, d);
        let Some(answer) = daily_answer(&answers, &key) else {
            return Ok(());
        };
        let mut g = WordleGame::new(channel_id.get(), guild_id, host_id, &answer, Mode::Shared);
        g.daily = true;
        g.date_key = Some(key.clone());
        (g, Some(key))
    } else {
        let answer = {
            let mut rng = rand::thread_rng();
            answers.choose(&mut rng).cloned().unwrap_or_default()
        };
        let mode = if mode_name == "solo" {
            Mode::Solo
        } else {
            Mode::Shared
        };
        (
            WordleGame::new(channel_id.get(), guild_id, host_id, &answer, mode),
            None,
        )
    };

    let mut names: HashMap<u64, String> = HashMap::new();
    names.insert(host_id, ctx.author().name.clone());
    let mut panel = channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(panel_embed(&game, &names, false))
                .components(board_components()),
        )
        .await?;
    let deadline = Instant::now() + Duration::from_secs(GAME_SECONDS);
    {
        let mut stream = Box::pin(panel.await_component_interactions(&shard).stream());
        loop {
            if game.over() {
                break;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            let next = tokio::time::timeout(remaining, stream.next()).await;
            let Ok(Some(interaction)) = next else {
                break;
            };
            let uid = interaction.user.id.get();
            match interaction.data.custom_id.as_str() {
                "wordle:guess" => {
                    if !game.can_guess(uid) {
                        respond_ephemeral(
                            http,
                            &interaction,
                            "ひとりで モードなので、始めた人だけが推理できます。",
                        )
                        .await?;
                        continue;
                    }
                    let modal = CreateModal::new("wordle:modal", "Wordle: 5文字の英単語")
                        .components(vec![CreateActionRow::InputText(
                            CreateInputText::new(InputTextStyle::Short, "推理する単語", "word")
                                .min_length(WORD_LEN as u16)
                                .max_length(WORD_LEN as u16)
                                .placeholder("crane"),
                        )]);
                    let Some(submit) = prompt_modal(
                        http,
                        &shard,
                        &interaction,
                        modal,
                        "wordle:modal",
                        uid,
                        MODAL_WAIT_SECONDS,
                    )
                    .await
                    else {
                        continue;
                    };
                    names.insert(uid, submit.user.name.clone());
                    let word = modal_field(&submit, "word");
                    match game.apply_guess(uid, &word, &valid) {
                        Ok(_) => {
                            respond_modal_ephemeral(http, &submit, "推理を受け付けました。")
                                .await?;
                        }
                        Err(e) => {
                            respond_modal_ephemeral(http, &submit, &e).await?;
                            continue;
                        }
                    }
                    panel
                        .edit(
                            http,
                            EditMessage::new()
                                .embed(panel_embed(&game, &names, false))
                                .components(board_components()),
                        )
                        .await?;
                }
                "wordle:giveup" => {
                    if uid != host_id {
                        respond_ephemeral(
                            http,
                            &interaction,
                            "ギブアップできるのは始めた人だけです。",
                        )
                        .await?;
                        continue;
                    }
                    respond_ephemeral(http, &interaction, "ギブアップしました。").await?;
                    break;
                }
                _ => {}
            }
        }
    }
    game.mark_finished();
    panel
        .edit(
            http,
            EditMessage::new()
                .embed(panel_embed(&game, &names, true))
                .components(vec![]),
        )
        .await?;
    let mut text = if let Some(winner) = game.winner {
        record_wins(ctx.data(), guild_id, GAME_ID, &[winner]);
        format!(
            "🏆 <@{winner}> さんが {}/{MAX_GUESSES} で正解！",
            game.guesses.len()
        )
    } else {
        "正解できませんでした。".to_string()
    };
    if let Some(key) = &date_key {
        text += &record_daily(ctx, &game, guild_id, key);
    }
    channel_id
        .send_message(
            http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("Wordle 終了")
                    .description(format!("{text}\n答え: **{}**", game.answer.to_uppercase())),
            ),
        )
        .await?;
    Ok(())
}

/// デイリー結果の記録と当日の比較表示（元: _record_daily）。
fn record_daily(ctx: Context<'_>, game: &WordleGame, guild_id: u64, date_key: &str) -> String {
    let attempts = game.guesses.len() as i64;
    let mut guessers: Vec<u64> = Vec::new();
    for g in &game.guesses {
        if !guessers.contains(&g.user_id) {
            guessers.push(g.user_id);
        }
    }
    let won = game.winner.is_some();
    let rows = {
        let mut records = ctx.data().game_records.lock().unwrap();
        for uid in &guessers {
            records.record_wordle_daily(
                *uid as i64,
                guild_id as i64,
                date_key,
                attempts,
                won,
                won && game.winner == Some(*uid),
            );
        }
        records.wordle_daily_for(date_key, Some(guild_id as i64))
    };
    if rows.is_empty() {
        return String::new();
    }
    let mut lines = vec![format!("\n📅 今日（{date_key}）のデイリー結果:")];
    for (uid, entry) in rows.iter().take(10) {
        let mark = if entry.won { "🏆" } else { "―" };
        lines.push(format!(
            "{mark} <@{uid}> — {}/{MAX_GUESSES}{}",
            entry.attempts,
            if entry.won { " 正解！" } else { "" }
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jst_ymd_epoch() {
        // 1970-01-01T00:00:00Z → JST 1970-01-01
        assert_eq!(jst_ymd(0.0), (1970, 1, 1));
        // 2024-12-31T15:00:00Z → JST 2025-01-01 00:00
        assert_eq!(jst_ymd(1_735_657_200.0), (2025, 1, 1));
        // 2025-06-15T14:59:59Z → JST 2025-06-15 23:59:59
        assert_eq!(jst_ymd(1_749_999_599.0), (2025, 6, 15));
    }

    #[test]
    fn board_body_empty() {
        let game = WordleGame::new(1, 2, 3, "crane", Mode::Shared);
        let body = board_body(&game, &HashMap::new(), false);
        assert!(body.starts_with("⬜⬜⬜⬜⬜"));
        assert!(body.contains("残り 6 回"));
    }
}
