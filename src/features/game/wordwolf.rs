//! ワードウルフの配線（元: core/game/wordwolf/cog.py）
//!
//! 進行は Python 版どおり:
//! - 開始は募集（60秒）→ ワード確認パネル（Components V2）を出す
//! - チャレンジはチャットで生存者が生存者をメンションする方式
//!   （Cog の on_message が拾う）
//! - 告知は notice 方式: 前の告知を消して最新1通だけを残す
//! - 60秒ごとに経過報告、制限時間（5分）切れでウルフの勝ち
//! - 外した指名者は脱落し、"muted" ロールがあれば付ける（終了時に回収）

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed, GuildId, Http,
    Message, RoleId,
};

use crate::features::game::party::recruit;
use crate::features::{Context, Data, Error};
use crate::logic::game::hub::party_ranking::PartyRanking;
use crate::logic::game::wordwolf::{
    ChallengeOutcome, GameResult, WordWolfSession, CHAT_MINUTES, MIN_PLAYERS, RECRUIT_SECONDS,
};
use crate::shared::cv2;

/// party_ranking のゲーム ID（Python 版 GAME_ID）。
pub const GAME_ID: &str = "wordwolf";

/// 募集の上限。Python 版のロビーは他ゲームと同じく最大99人。
const MAX_PLAYERS: usize = 99;
/// ワード確認ボタンの custom_id（main.rs の永続ルーティング対象）。
pub const LOOK_CUSTOM_ID: &str = "wordwolf:look";

/// チャンネル単位の進行中セッション表（Data と共有する形）。
pub type WordWolfSessions = Arc<Mutex<HashMap<u64, Arc<Mutex<WordWolfRuntime>>>>>;

/// 進行中セッションの実行時状態（元: sessions[channel_id] 相当）。
pub struct WordWolfRuntime {
    pub session: WordWolfSession,
    /// 表示名（参加順の列挙と生存者表示に使う）
    pub names: HashMap<u64, String>,
    pub guild_id: u64,
    /// 最新の告知メッセージ（notice 方式で1通だけ残す）
    pub notice_id: Option<u64>,
    /// ワード確認パネルのメッセージ
    pub panel_id: Option<u64>,
    /// 脱落者へ付ける "muted" ロール（無ければ None）
    pub muted_role: Option<RoleId>,
    pub ended: bool,
}

fn name_of(names: &HashMap<u64, String>, user_id: u64) -> String {
    names
        .get(&user_id)
        .cloned()
        .unwrap_or_else(|| format!("<@{user_id}>"))
}

/// 判定結果の文面（Python 版 execute_challenge の固定文どおり）。
pub fn challenge_text(
    outcome: &ChallengeOutcome,
    session: &WordWolfSession,
    names: &HashMap<u64, String>,
    challenger: u64,
    target: u64,
) -> String {
    match outcome {
        ChallengeOutcome::WolfSelfDestruct => format!(
"**ウルフの自爆！** <@{challenger}> はウルフでしたが、村人 <@{target}> を指名したため敗北しました。"
),
        ChallengeOutcome::WolfCaught => {
            format!("**チャレンジ成功！** <@{target}> はウルフでした！村人の勝利です。")
        }
        ChallengeOutcome::MissChallengesExhausted => {
            format!("**チャレンジ失敗！** <@{challenger}> は脱落。\nチャレンジ回数が尽きました...")
        }
        ChallengeOutcome::MissFewAlive => format!(
            "**チャレンジ失敗！** <@{challenger}> は脱落。\n**チャレンジ残り回数: {}回**",
            session.remaining_challenges
        ),
        ChallengeOutcome::MissContinue => {
            let alive: Vec<String> = session
                .alive_players
                .iter()
                .map(|id| name_of(names, *id))
                .collect();
            format!(
"**チャレンジ失敗！** <@{challenger}> は脱落。\n**チャレンジ残り回数: {}回**\n生存プレイヤー: {}",
session.remaining_challenges,
alive.join(", ")
)
        }
    }
}

/// 結果表示の文面（Python 版 end_game どおり）。
pub fn result_text(result: GameResult, wolf: Option<u64>) -> String {
    match result {
        GameResult::VillagerWin => "**村人チームの勝利です！**".to_string(),
        GameResult::WolfWin => match wolf {
            Some(wolf) => format!("**ウルフの勝利です！**\n正解は <@{wolf}> でした。"),
            None => "**ウルフの勝利です！**".to_string(),
        },
    }
}

/// ワードウルフを開始します（元: CustomWordWolf.wordwolf / start_recruit）
#[poise::command(slash_command, rename = "wordwolf")]
pub async fn wordwolf(
    ctx: Context<'_>,
    #[description = "ワードリスト（standard / starail / genshin）"] wordlist: Option<String>,
) -> Result<(), Error> {
    start_from_hub(ctx, wordlist.as_deref().unwrap_or("standard")).await
}

/// ハブからの開始。ワードリストはハブの詳細画面で選んだ値が反映される
/// （Python 版 start_game の wordlist 渡しどおり）。
pub async fn start_from_hub(ctx: Context<'_>, wordlist: &str) -> Result<(), Error> {
    let channel_id = ctx.channel_id().get();
    let runtime = Arc::new(Mutex::new(WordWolfRuntime {
        session: WordWolfSession::new(wordlist),
        names: HashMap::new(),
        guild_id: ctx.guild_id().map(|g| g.get()).unwrap_or(0),
        notice_id: None,
        panel_id: None,
        muted_role: None,
        ended: false,
    }));
    let already_running = {
        let mut sessions = ctx.data().wordwolf_sessions.lock().unwrap();
        match sessions.entry(channel_id) {
            std::collections::hash_map::Entry::Occupied(_) => true,
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(runtime.clone());
                false
            }
        }
    };
    if already_running {
        // Python 版 start_recruit の重複開始ガード。
        ctx.send(
            poise::CreateReply::default()
                .content("既にゲームが進行中です。")
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }
    let result = run_session(ctx, runtime.clone()).await;
    if result.is_err() {
        // 開始に失敗したら占有を解く（終了済みのものは end_game が除去済み）。
        let mut sessions = ctx.data().wordwolf_sessions.lock().unwrap();
        if let Some(current) = sessions.get(&channel_id) {
            if Arc::ptr_eq(current, &runtime) && !runtime.lock().unwrap().ended {
                sessions.remove(&channel_id);
            }
        }
    }
    result
}

async fn run_session(ctx: Context<'_>, runtime: Arc<Mutex<WordWolfRuntime>>) -> Result<(), Error> {
    let data = ctx.data();
    let http = ctx.serenity_context();
    let channel_id = ctx.channel_id();
    let list_name = runtime.lock().unwrap().session.list_name();
    let members = recruit(
        ctx,
        "ワードウルフ 参加者募集",
        &format!("リスト: **{list_name}**"),
        RECRUIT_SECONDS,
        MIN_PLAYERS,
        MAX_PLAYERS,
    )
    .await?;
    let Some(members) = members else {
        // 募集が成立しなかったら占有を解く（共通募集の不成立通知は送信済み）。
        data.wordwolf_sessions
            .lock()
            .unwrap()
            .remove(&channel_id.get());
        return Ok(());
    };

    let players: Vec<u64> = members.iter().map(|m| m.user_id).collect();
    let panel_body = {
        let mut rt = runtime.lock().unwrap();
        for member in &members {
            rt.names.insert(member.user_id, member.name.clone());
        }
        let mut rng = rand::rngs::StdRng::from_entropy();
        rt.session.begin(players.clone(), &mut rng);
        let names: Vec<String> = players.iter().map(|id| name_of(&rt.names, *id)).collect();
        format!(
"参加者: {}\nリスト: **{}** / 各自ボタンでワードを確認してください。\n**【ルール】メンションで判定（全体で残り {} 回まで）**",
names.join(", "),
rt.session.list_name(),
rt.session.remaining_challenges
)
    };

    // "muted" ロールがあれば控えておく（脱落者への付与用）。
    if let Some(guild_id) = ctx.guild_id() {
        if let Ok(roles) = guild_id.roles(http).await {
            let muted = roles.values().find(|r| r.name == "muted").map(|r| r.id);
            runtime.lock().unwrap().muted_role = muted;
        }
    }

    // ワード確認パネル（GamePanelView = CV2 Pattern B）。
    let embed = CreateEmbed::new()
        .title("ゲーム開始！")
        .description(panel_body);
    let rows = vec![CreateActionRow::Buttons(vec![CreateButton::new(
        LOOK_CUSTOM_ID,
    )
    .label("自分のワードを確認")
    .style(serenity::ButtonStyle::Primary)])];
    let panel = cv2::send_message(&http.http, channel_id, &cv2::game_data(&embed, &rows)).await?;
    runtime.lock().unwrap().panel_id = Some(panel.id.get());

    // 経過報告タイマー（Python 版 game_timer）。
    let timer_http = http.http.clone();
    let sessions = data.wordwolf_sessions.clone();
    let ranking = data.party_ranking.clone();
    tokio::spawn(async move {
        run_timer(timer_http, channel_id, runtime, sessions, ranking).await;
    });
    Ok(())
}

/// 60秒ごとの経過報告と時間切れ終了（Python 版 game_timer）。
async fn run_timer(
    http: Arc<Http>,
    channel_id: ChannelId,
    runtime: Arc<Mutex<WordWolfRuntime>>,
    sessions: WordWolfSessions,
    ranking: Arc<Mutex<PartyRanking>>,
) {
    let mut elapsed: u64 = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        elapsed += 1;
        let running = {
            let rt = runtime.lock().unwrap();
            rt.session.game_running && !rt.ended
        };
        if !running {
            return;
        }
        if elapsed < CHAT_MINUTES {
            let remaining = CHAT_MINUTES - elapsed;
            let body = {
                let rt = runtime.lock().unwrap();
                let alive: Vec<String> = rt
                    .session
                    .alive_players
                    .iter()
                    .map(|id| name_of(&rt.names, *id))
                    .collect();
                format!(
                    "**残り {remaining} 分** / **チャレンジ残り: {}回**\n生存者: {}",
                    rt.session.remaining_challenges,
                    alive.join(", ")
                )
            };
            post_notice(&http, channel_id, &runtime, "経過報告", &body).await;
        } else {
            end_game(
                &http,
                channel_id,
                &runtime,
                &sessions,
                &ranking,
                GameResult::WolfWin,
            )
            .await;
            return;
        }
    }
}

/// notice 方式の告知: 前の告知を消して新しいものを1通だけ残す。
async fn post_notice(
    http: &Http,
    channel_id: ChannelId,
    runtime: &Arc<Mutex<WordWolfRuntime>>,
    title: &str,
    body: &str,
) {
    let old = runtime.lock().unwrap().notice_id.take();
    if let Some(old_id) = old {
        let _ = channel_id.delete_message(http, old_id).await;
    }
    let embed = CreateEmbed::new().title(title).description(body);
    if let Ok(sent) = cv2::send_message(http, channel_id, &cv2::display_data(&embed)).await {
        runtime.lock().unwrap().notice_id = Some(sent.id.get());
    }
}

/// 終了処理（Python 版 end_game）: 勝者記録・パネル/告知の片付け・
/// muted ロールの回収・結果表示。
async fn end_game(
    http: &Http,
    channel_id: ChannelId,
    runtime: &Arc<Mutex<WordWolfRuntime>>,
    sessions: &WordWolfSessions,
    ranking: &Arc<Mutex<PartyRanking>>,
    result: GameResult,
) {
    let (winners, players, wolf, guild_id, muted_role, panel_id, notice_id) = {
        let mut rt = runtime.lock().unwrap();
        if rt.ended {
            return;
        }
        rt.ended = true;
        rt.session.game_running = false;
        (
            rt.session.winners(result),
            rt.session.players.clone(),
            rt.session.wolf,
            rt.guild_id,
            rt.muted_role,
            rt.panel_id.take(),
            rt.notice_id.take(),
        )
    };
    sessions.lock().unwrap().remove(&channel_id.get());
    if !winners.is_empty() && guild_id != 0 {
        let month = crate::features::game::current_month_key();
        let mut ranking = ranking.lock().unwrap();
        for winner in &winners {
            ranking.record_win(guild_id as i64, *winner as i64, GAME_ID, &month);
        }
    }
    if let Some(panel_id) = panel_id {
        let _ = channel_id.delete_message(http, panel_id).await;
    }
    if let Some(notice_id) = notice_id {
        let _ = channel_id.delete_message(http, notice_id).await;
    }
    if let Some(role_id) = muted_role {
        for player in &players {
            let _ = http
                .remove_member_role(
                    GuildId::new(guild_id),
                    serenity::UserId::new(*player),
                    role_id,
                    None,
                )
                .await;
        }
    }
    let embed = CreateEmbed::new()
        .title("ゲーム終了")
        .description(result_text(result, wolf));
    let _ = cv2::send_message(http, channel_id, &cv2::display_data(&embed)).await;
}

/// チャットメンション方式のチャレンジ判定（元: CustomWordWolf.on_message）。
/// main.rs のメッセージ hook から呼ばれる。
pub async fn handle_message(
    ctx: &serenity::Context,
    msg: &Message,
    data: &Data,
) -> Result<(), Error> {
    if msg.author.bot {
        return Ok(());
    }
    let runtime = data
        .wordwolf_sessions
        .lock()
        .unwrap()
        .get(&msg.channel_id.get())
        .cloned();
    let Some(runtime) = runtime else {
        return Ok(());
    };
    let Some(target) = msg.mentions.first() else {
        return Ok(());
    };
    let challenger = msg.author.id.get();
    let target_id = target.id.get();
    let (outcome, muted_target) = {
        let mut rt = runtime.lock().unwrap();
        if !rt.session.game_running || rt.ended {
            return Ok(());
        }
        if challenger == target_id
            || !rt.session.alive_players.contains(&challenger)
            || !rt.session.alive_players.contains(&target_id)
        {
            return Ok(());
        }
        let outcome = rt.session.execute_challenge(challenger, target_id);
        let text = challenge_text(&outcome, &rt.session, &rt.names, challenger, target_id);
        let muted = match outcome {
            ChallengeOutcome::MissContinue
            | ChallengeOutcome::MissChallengesExhausted
            | ChallengeOutcome::MissFewAlive => rt.muted_role.map(|role| (challenger, role)),
            _ => None,
        };
        (Some((outcome, text)), muted)
    };
    let Some((outcome, text)) = outcome else {
        return Ok(());
    };
    if let Some((user_id, role_id)) = muted_target {
        if let Some(guild_id) = msg.guild_id {
            let _ = ctx
                .http
                .add_member_role(guild_id, serenity::UserId::new(user_id), role_id, None)
                .await;
        }
    }
    post_notice(&ctx.http, msg.channel_id, &runtime, "判定", &text).await;
    if let Some(result) = outcome.game_result() {
        end_game(
            &ctx.http,
            msg.channel_id,
            &runtime,
            &data.wordwolf_sessions,
            &data.party_ranking,
            result,
        )
        .await;
    }
    Ok(())
}

/// ワード確認ボタン（wordwolf:look）。自分のワードを ephemeral で返す
/// （Python 版 check_word の text_panel 応答どおり）。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    component: &ComponentInteraction,
) -> Result<(), Error> {
    let runtime = data
        .wordwolf_sessions
        .lock()
        .unwrap()
        .get(&component.channel_id.get())
        .cloned();
    let body = match runtime {
        Some(runtime) => {
            let rt = runtime.lock().unwrap();
            match rt.session.word_of(component.user.id.get()) {
                Some(word) => format!("あなたのワードは【**{word}**】です。"),
                None => "プレイヤーではありません。".to_string(),
            }
        }
        None => "プレイヤーではありません。".to_string(),
    };
    let embed = CreateEmbed::new().description(body);
    cv2::respond_message(&ctx.http, component, &cv2::display_data(&embed), true).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_with(players: &[u64]) -> (WordWolfSession, HashMap<u64, String>) {
        let mut session = WordWolfSession::new("standard");
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        session.begin(players.to_vec(), &mut rng);
        let names: HashMap<u64, String> = players
            .iter()
            .map(|id| (*id, format!("user{id}")))
            .collect();
        (session, names)
    }

    #[test]
    fn challenge_text_matches_python_wording() {
        let (session, names) = session_with(&[1, 2, 3, 4]);
        let caught = challenge_text(&ChallengeOutcome::WolfCaught, &session, &names, 1, 2);
        assert_eq!(
            caught,
            "**チャレンジ成功！** <@2> はウルフでした！村人の勝利です。"
        );
        let self_destruct =
            challenge_text(&ChallengeOutcome::WolfSelfDestruct, &session, &names, 1, 2);
        assert!(self_destruct.starts_with("**ウルフの自爆！**"));
        let exhausted = challenge_text(
            &ChallengeOutcome::MissChallengesExhausted,
            &session,
            &names,
            1,
            2,
        );
        assert!(exhausted.contains("チャレンジ回数が尽きました..."));
        let cont = challenge_text(&ChallengeOutcome::MissContinue, &session, &names, 1, 2);
        assert!(cont.contains("**チャレンジ残り回数: 3回**"));
        assert!(cont.contains("生存プレイヤー: "));
    }

    #[test]
    fn result_text_variants() {
        assert_eq!(
            result_text(GameResult::VillagerWin, Some(9)),
            "**村人チームの勝利です！**"
        );
        assert_eq!(
            result_text(GameResult::WolfWin, Some(9)),
            "**ウルフの勝利です！**\n正解は <@9> でした。"
        );
    }
}
