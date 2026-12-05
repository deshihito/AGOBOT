//! 実行委譲の応答抽象（元: core/general/shortcuts.py の
//! ShortcutMessageInteraction と、それを受け取る各 dispatch）。
//!
//! Python 版の dispatch 群（dispatch_general / dispatch_voice_action /
//! SupportCog.dispatch / start_game）は Interaction を duck typing で
//! 受け取るため、通常のコンポーネント操作・スラッシュコマンド・
//! モーダル送信・メッセージ（ショートカット）のどれからでも同じ
//! dispatch を実行できる。Rust 版ではこの列挙型が応答面を担う:
//!
//! - `Component` / `Command` / `Modal`: 実物の Interaction 応答系を
//!   そのまま使う（defer / 初回応答 / followup / モーダル）。
//! - `Message`: Python 版 _MessageResponse / _MessageFollowup と同じ
//!   意味論。defer は無動作、応答と followup は ephemeral を捨てて
//!   チャンネルへ公開送信し、モーダルは出せないため案内文を送る。

use poise::serenity_prelude as serenity;
use serde_json::{json, Value};
use serenity::{
    ChannelId, CommandInteraction, ComponentInteraction, CreateActionRow, CreateAttachment,
    CreateEmbed, CreateInteractionResponse, CreateInteractionResponseFollowup,
    CreateInteractionResponseMessage, CreateMessage, CreateModal, GuildId, Member, Message,
    ModalInteraction, User,
};

use super::Error;

/// モーダルを出せない起点でモーダルが必要になったときの案内文
/// （Python 版 _MessageResponse.send_modal と同じ文面）。
pub const MODAL_REQUIRED_NOTICE: &str =
    "このショートカットは追加入力が必要なため、パネルから実行してください。";

/// dispatch への入力起点（応答面の抽象）。
#[derive(Clone, Copy)]
pub enum ActionSource<'a> {
    /// パネル内のコンポーネント操作。
    Component(&'a ComponentInteraction),
    /// スラッシュコマンド（/quick）。
    Command(&'a CommandInteraction),
    /// モーダル送信（/quick の引数補完フロー）。
    Modal(&'a ModalInteraction),
    /// 通常メッセージ（メッセージショートカット）。
    Message(&'a Message),
}

impl<'a> ActionSource<'a> {
    /// 起点がメッセージかどうか。
    pub fn is_message(&self) -> bool {
        matches!(self, ActionSource::Message(_))
    }

    /// 実行者のユーザー。
    pub fn user(&self) -> &User {
        match self {
            ActionSource::Component(i) => &i.user,
            ActionSource::Command(i) => &i.user,
            ActionSource::Modal(i) => &i.user,
            ActionSource::Message(m) => &m.author,
        }
    }

    /// 実行者のユーザー ID。
    pub fn user_id(&self) -> u64 {
        self.user().id.get()
    }

    /// 実行者の表示名（メンバー nick → ユーザー名。Python 版
    /// dispatch_general のおみくじ名解決と同じ順序）。
    pub fn display_name(&self) -> String {
        if let Some(nick) = self.member_nick() {
            return nick;
        }
        self.user().name.clone()
    }

    /// メンバーのニックネーム（取得できる場合）。
    pub fn member_nick(&self) -> Option<String> {
        match self {
            ActionSource::Component(i) => i.member.as_ref().and_then(|m| m.nick.clone()),
            ActionSource::Command(i) => i.member.as_ref().and_then(|m| m.nick.clone()),
            ActionSource::Modal(i) => i.member.as_ref().and_then(|m| m.nick.clone()),
            ActionSource::Message(m) => m.member.as_ref().and_then(|m| m.nick.clone()),
        }
    }

    /// メンバー情報（権限判定用。取得できる場合）。
    pub fn member(&self) -> Option<&Member> {
        match self {
            ActionSource::Component(i) => i.member.as_ref(),
            ActionSource::Command(i) => i.member.as_deref(),
            ActionSource::Modal(i) => i.member.as_ref(),
            ActionSource::Message(_) => None,
        }
    }

    /// 送信先チャンネル。
    pub fn channel_id(&self) -> ChannelId {
        match self {
            ActionSource::Component(i) => i.channel_id,
            ActionSource::Command(i) => i.channel_id,
            ActionSource::Modal(i) => i.channel_id,
            ActionSource::Message(m) => m.channel_id,
        }
    }

    /// ギルド（DM では None）。
    pub fn guild_id(&self) -> Option<GuildId> {
        match self {
            ActionSource::Component(i) => i.guild_id,
            ActionSource::Command(i) => i.guild_id,
            ActionSource::Modal(i) => i.guild_id,
            ActionSource::Message(m) => m.guild_id,
        }
    }

    /// Interaction トークン（メッセージ起点では None）。
    fn token(&self) -> Option<&str> {
        match self {
            ActionSource::Component(i) => Some(&i.token),
            ActionSource::Command(i) => Some(&i.token),
            ActionSource::Modal(i) => Some(&i.token),
            ActionSource::Message(_) => None,
        }
    }

    /// ACK 先行（Python 版 interaction.response.defer）。
    /// メッセージ起点では何もしない（Python 版も done フラグのみ）。
    pub async fn defer(&self, http: &serenity::Context) -> Result<(), Error> {
        match self {
            ActionSource::Component(i) => {
                i.create_response(
                    http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await?;
            }
            ActionSource::Command(i) => {
                i.create_response(
                    http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await?;
            }
            ActionSource::Modal(i) => {
                i.create_response(
                    http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await?;
            }
            ActionSource::Message(_) => {}
        }
        Ok(())
    }

    /// ephemeral な ACK 先行（Python 版 defer(ephemeral=True)）。
    /// メッセージ起点では何もしない。
    pub async fn defer_ephemeral(&self, http: &serenity::Context) -> Result<(), Error> {
        let builder = CreateInteractionResponseMessage::new().ephemeral(true);
        match self {
            ActionSource::Component(i) => {
                i.create_response(http, CreateInteractionResponse::Defer(builder))
                    .await?;
            }
            ActionSource::Command(i) => {
                i.create_response(http, CreateInteractionResponse::Defer(builder))
                    .await?;
            }
            ActionSource::Modal(i) => {
                i.create_response(http, CreateInteractionResponse::Defer(builder))
                    .await?;
            }
            ActionSource::Message(_) => {}
        }
        Ok(())
    }

    /// ephemeral テキスト応答（メッセージ起点では公開送信になる）。
    pub async fn respond_ephemeral(
        &self,
        http: &serenity::Context,
        text: &str,
    ) -> Result<(), Error> {
        self.respond_text(http, text, true).await
    }

    /// テキスト応答（Python 版 response.send_message 相当）。
    pub async fn respond_text(
        &self,
        http: &serenity::Context,
        text: &str,
        ephemeral: bool,
    ) -> Result<(), Error> {
        match self {
            ActionSource::Message(m) => {
                m.channel_id
                    .send_message(http, CreateMessage::new().content(text))
                    .await?;
            }
            _ => {
                let builder = CreateInteractionResponseMessage::new()
                    .content(text)
                    .ephemeral(ephemeral);
                self.create_response(http, builder).await?;
            }
        }
        Ok(())
    }

    /// 素の応答（content / embed / components / files）を送り、
    /// 送れたメッセージを返す。Python 版
    /// response.send_message(embed=..., view=..., file=...) 相当。
    #[allow(clippy::too_many_arguments)]
    pub async fn respond_with(
        &self,
        http: &serenity::Context,
        content: Option<String>,
        embed: Option<CreateEmbed>,
        components: Vec<CreateActionRow>,
        files: Vec<CreateAttachment>,
        ephemeral: bool,
    ) -> Option<Message> {
        match self {
            ActionSource::Message(m) => {
                let mut builder = CreateMessage::new();
                if let Some(content) = content {
                    builder = builder.content(content);
                }
                if let Some(embed) = embed {
                    builder = builder.embed(embed);
                }
                if !components.is_empty() {
                    builder = builder.components(components);
                }
                for file in files {
                    builder = builder.add_file(file);
                }
                m.channel_id.send_message(http, builder).await.ok()
            }
            _ => {
                let mut builder = CreateInteractionResponseMessage::new().ephemeral(ephemeral);
                if let Some(content) = content {
                    builder = builder.content(content);
                }
                if let Some(embed) = embed {
                    builder = builder.embed(embed);
                }
                if !components.is_empty() {
                    builder = builder.components(components);
                }
                for file in files {
                    builder = builder.add_file(file);
                }
                if self.create_response(http, builder).await.is_err() {
                    return None;
                }
                self.get_response(http).await
            }
        }
    }

    /// Components V2 ペイロードで応答し、送れたメッセージを返す
    /// （panel_v2 の send_message 相当）。
    pub async fn respond_cv2(
        &self,
        http: &serenity::Context,
        data: &Value,
        ephemeral: bool,
    ) -> Option<Message> {
        self.respond_cv2_with_files(http, data, ephemeral, Vec::new())
            .await
    }

    /// Components V2 ペイロード＋ファイルで応答する。
    pub async fn respond_cv2_with_files(
        &self,
        http: &serenity::Context,
        data: &Value,
        ephemeral: bool,
        files: Vec<CreateAttachment>,
    ) -> Option<Message> {
        match self {
            ActionSource::Message(m) => {
                if files.is_empty() {
                    crate::shared::cv2::send_message(&http.http, m.channel_id, data)
                        .await
                        .ok()
                } else {
                    crate::shared::cv2::send_message_with_files(
                        &http.http,
                        m.channel_id,
                        data,
                        files,
                    )
                    .await
                    .ok()
                }
            }
            ActionSource::Component(i) => {
                if files.is_empty() {
                    crate::shared::cv2::respond_message(&http.http, i, data, ephemeral)
                        .await
                        .ok()?;
                } else {
                    respond_with_files(&http.http, i.id, &i.token, data, ephemeral, files)
                        .await
                        .ok()?;
                }
                i.get_response(http).await.ok()
            }
            ActionSource::Command(i) => {
                if files.is_empty() {
                    crate::shared::cv2::respond_initial(&http.http, i, data, ephemeral)
                        .await
                        .ok()
                } else {
                    crate::shared::cv2::respond_initial_with_files(
                        &http.http, i, data, ephemeral, files,
                    )
                    .await
                    .ok()
                }
            }
            ActionSource::Modal(i) => {
                respond_with_files(&http.http, i.id, &i.token, data, ephemeral, files)
                    .await
                    .ok()?;
                i.get_response(http).await.ok()
            }
        }
    }

    /// followup テキスト（メッセージ起点では公開送信）。
    pub async fn followup_text(
        &self,
        http: &serenity::Context,
        text: &str,
        ephemeral: bool,
    ) -> Result<(), Error> {
        match self {
            ActionSource::Message(m) => {
                m.channel_id
                    .send_message(http, CreateMessage::new().content(text))
                    .await?;
            }
            _ => {
                let builder = CreateInteractionResponseFollowup::new()
                    .content(text)
                    .ephemeral(ephemeral);
                self.create_followup(http, builder).await?;
            }
        }
        Ok(())
    }

    /// Components V2 ペイロードの followup（+ファイル）。
    /// メッセージ起点ではチャンネル送信になる。
    pub async fn followup_cv2(
        &self,
        http: &serenity::Context,
        data: &Value,
        files: Vec<CreateAttachment>,
    ) -> Option<Message> {
        match self {
            ActionSource::Message(m) => {
                if files.is_empty() {
                    crate::shared::cv2::send_message(&http.http, m.channel_id, data)
                        .await
                        .ok()
                } else {
                    crate::shared::cv2::send_message_with_files(
                        &http.http,
                        m.channel_id,
                        data,
                        files,
                    )
                    .await
                    .ok()
                }
            }
            _ => {
                let token = self.token()?.to_string();
                crate::shared::cv2::create_followup(&http.http, &token, data, files)
                    .await
                    .ok()
            }
        }
    }

    /// 素の followup（content / embed / components / files）を送る。
    #[allow(clippy::too_many_arguments)]
    pub async fn followup_with(
        &self,
        http: &serenity::Context,
        content: Option<String>,
        embed: Option<CreateEmbed>,
        components: Vec<CreateActionRow>,
        files: Vec<CreateAttachment>,
        ephemeral: bool,
    ) -> Option<Message> {
        match self {
            ActionSource::Message(m) => {
                let mut builder = CreateMessage::new();
                if let Some(content) = content {
                    builder = builder.content(content);
                }
                if let Some(embed) = embed {
                    builder = builder.embed(embed);
                }
                if !components.is_empty() {
                    builder = builder.components(components);
                }
                for file in files {
                    builder = builder.add_file(file);
                }
                m.channel_id.send_message(http, builder).await.ok()
            }
            _ => {
                let mut builder = CreateInteractionResponseFollowup::new().ephemeral(ephemeral);
                if let Some(content) = content {
                    builder = builder.content(content);
                }
                if let Some(embed) = embed {
                    builder = builder.embed(embed);
                }
                if !components.is_empty() {
                    builder = builder.components(components);
                }
                for file in files {
                    builder = builder.add_file(file);
                }
                self.create_followup(http, builder).await.ok()
            }
        }
    }

    /// モーダルを開いて送信を待つ（Python 版 response.send_modal 相当）。
    /// メッセージ起点ではモーダルを出せないため案内文を送って None。
    /// モーダル送信起点でも同様（モーダルの上にモーダルは出せない）。
    pub async fn prompt_modal(
        &self,
        http: &serenity::Context,
        modal: CreateModal,
        custom_id: &str,
        timeout_seconds: u64,
    ) -> Option<ModalInteraction> {
        match self {
            ActionSource::Component(i) => {
                crate::features::game::party::prompt_modal(
                    http,
                    &http.shard,
                    i,
                    modal,
                    custom_id,
                    self.user_id(),
                    timeout_seconds,
                )
                .await
            }
            ActionSource::Command(i) => {
                i.create_response(http, CreateInteractionResponse::Modal(modal))
                    .await
                    .ok()?;
                let custom_id = custom_id.to_string();
                serenity::collector::ModalInteractionCollector::new(&http.shard)
                    .author_id(serenity::UserId::new(self.user_id()))
                    .timeout(std::time::Duration::from_secs(timeout_seconds))
                    .filter(move |submit| submit.data.custom_id == custom_id)
                    .await
            }
            ActionSource::Modal(_) => {
                let _ = self.followup_text(http, MODAL_REQUIRED_NOTICE, true).await;
                None
            }
            ActionSource::Message(m) => {
                let _ = m
                    .channel_id
                    .send_message(http, CreateMessage::new().content(MODAL_REQUIRED_NOTICE))
                    .await;
                None
            }
        }
    }

    /// モーダルだけを開く（送信はグローバルなモーダル処理が受ける）。
    /// Python 版 response.send_modal の「開くだけ」の形。
    /// 開けたら true。メッセージ/モーダル起点では案内文を送って false。
    pub async fn open_modal(&self, http: &serenity::Context, modal: CreateModal) -> bool {
        match self {
            ActionSource::Component(i) => i
                .create_response(http, CreateInteractionResponse::Modal(modal))
                .await
                .is_ok(),
            ActionSource::Command(i) => i
                .create_response(http, CreateInteractionResponse::Modal(modal))
                .await
                .is_ok(),
            ActionSource::Modal(_) => {
                let _ = self.followup_text(http, MODAL_REQUIRED_NOTICE, true).await;
                false
            }
            ActionSource::Message(m) => {
                let _ = m
                    .channel_id
                    .send_message(http, CreateMessage::new().content(MODAL_REQUIRED_NOTICE))
                    .await;
                false
            }
        }
    }

    /// 初回応答（CreateInteractionResponse::Message）を送る共通部。
    /// メッセージ起点では呼ばれない（呼び出し側で分岐済み）。
    async fn create_response(
        &self,
        http: &serenity::Context,
        builder: CreateInteractionResponseMessage,
    ) -> Result<(), Error> {
        let response = CreateInteractionResponse::Message(builder);
        match self {
            ActionSource::Component(i) => i.create_response(http, response).await?,
            ActionSource::Command(i) => i.create_response(http, response).await?,
            ActionSource::Modal(i) => i.create_response(http, response).await?,
            ActionSource::Message(_) => return Err("message source has no response".into()),
        }
        Ok(())
    }

    /// followup を送る共通部（メッセージ起点では呼ばれない）。
    async fn create_followup(
        &self,
        http: &serenity::Context,
        builder: CreateInteractionResponseFollowup,
    ) -> Result<Message, Error> {
        let message = match self {
            ActionSource::Component(i) => i.create_followup(http, builder).await?,
            ActionSource::Command(i) => i.create_followup(http, builder).await?,
            ActionSource::Modal(i) => i.create_followup(http, builder).await?,
            ActionSource::Message(_) => return Err("message source has no followup".into()),
        };
        Ok(message)
    }

    /// 初回応答のメッセージを取得する（メッセージ起点では None）。
    async fn get_response(&self, http: &serenity::Context) -> Option<Message> {
        match self {
            ActionSource::Component(i) => i.get_response(http).await.ok(),
            ActionSource::Command(i) => i.get_response(http).await.ok(),
            ActionSource::Modal(i) => i.get_response(http).await.ok(),
            ActionSource::Message(_) => None,
        }
    }
}

/// 任意の Interaction（id + token）へ CV2 ペイロードを type 4 で応答する
/// （cv2::respond_message の id/token 版。モーダル送信起点用）。
async fn respond_with_files(
    http: &serenity::Http,
    id: serenity::InteractionId,
    token: &str,
    data: &Value,
    ephemeral: bool,
    files: Vec<CreateAttachment>,
) -> serenity::Result<()> {
    let mut data = data.clone();
    if let Some(object) = data.as_object_mut() {
        if !files.is_empty() {
            let meta: Vec<Value> = files
                .iter()
                .enumerate()
                .map(|(index, file)| json!({ "id": index, "filename": file.filename }))
                .collect();
            object.insert("attachments".to_string(), Value::Array(meta));
        }
        if ephemeral {
            let flags = object.get("flags").and_then(Value::as_u64).unwrap_or(0);
            object.insert(
                "flags".to_string(),
                json!(flags | crate::shared::cv2::EPHEMERAL),
            );
        }
    }
    let payload = json!({ "type": 4, "data": data });
    http.create_interaction_response(id, token, &payload, files)
        .await
}
