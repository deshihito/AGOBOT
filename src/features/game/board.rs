//! 盤面ゲーム共通の配線ヘルパー（フォント読み込み・盤面パネルの
//! 編集・再起動復旧スナップショットの保存）。
//! 元: core/game/hub/board_image.py（フォント解決）／
//! core/game/hub/game_v2.py（パネル差し替え）／
//! core/game/hub/game_restore.py（save_session / clear_session /
//! member_ref）。
//!
//! パネルは Python 版の edit_panel_v2 と同じく、同じメッセージを
//! 編集して盤面画像（添付）ごと差し替える。スナップショットの保存
//! 形式は神経衰弱の配線と同じ（data/game_restore.json の
//! ゲーム別セクション）。復旧（restore_after_restart）自体は
//! 神経衰弱と同様に未配線で、保存だけを互換形式で行う。

use std::path::{Path, PathBuf};

use poise::serenity_prelude as serenity;
use serenity::{ComponentInteraction, CreateAttachment, CreateEmbed, Message};

use crate::features::{Error, RestoreCtx};
use crate::logic::support::common::Json;
use crate::shared::image::TextFont;

use super::now_epoch;

/// 盤面描画用フォントの候補（welcome カードと同じ候補順＋
/// core/paths.py の DEFAULT_FONT_PATH = font.ttf）。
fn font_candidates() -> Vec<PathBuf> {
    vec![
        PathBuf::from("assets/fonts/MPLUSRounded1c-Regular.ttf"),
        PathBuf::from("assets/fonts/HachiMaruPop-Regular.ttf"),
        PathBuf::from("assets/fonts/font.ttf"),
        PathBuf::from("font.ttf"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ]
}

/// 盤面描画用フォントを読む。1つも読めなければ None（呼び出し側は
/// 文字なしで描画する）。
pub fn load_board_font() -> Option<TextFont> {
    let owned = font_candidates();
    let candidates: Vec<&Path> = owned.iter().map(|p| p.as_path()).collect();
    TextFont::load_first(&candidates)
}

/// ボタン/セレクト応答を「更新なし」で受理する（盤面の差し替えは
/// メッセージ編集側で行う）。
pub async fn defer_update(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    interaction
        .create_response(http, serenity::CreateInteractionResponse::Acknowledge)
        .await?;
    Ok(())
}

/// 盤面パネルの初期送信（GamePanelView + board_image_panel 形の
/// Components V2。盤面画像は MediaGallery が attachment:// で参照し、
/// 実ファイルは添付として一緒に送る）。
pub async fn send_board_panel(
    http: &serenity::Context,
    channel_id: serenity::ChannelId,
    embed: CreateEmbed,
    components: Vec<serenity::CreateActionRow>,
    png: CreateAttachment,
) -> Result<Message, Error> {
    let data = crate::shared::cv2::game_data(&embed, &components);
    let message =
        crate::shared::cv2::send_message_with_files(&http.http, channel_id, &data, vec![png])
            .await?;
    Ok(message)
}

/// 盤面パネルを編集する（本文・コンポーネント・盤面画像の差し替え）。
/// Components V2（GamePanelView 形）で送り直す。`png` が None の
/// ときは添付を全て外す（テキストだけのパネル）。
pub async fn edit_board_panel(
    http: &serenity::Context,
    message: &mut Message,
    embed: CreateEmbed,
    components: Vec<serenity::CreateActionRow>,
    png: Option<CreateAttachment>,
) -> Result<(), Error> {
    let data = crate::shared::cv2::game_edit_data(&embed, &components);
    let edited = match png {
        Some(attachment) => {
            crate::shared::cv2::edit_message_with_files(
                &http.http,
                message.channel_id,
                message.id,
                &data,
                vec![attachment],
            )
            .await?
        }
        None => {
            crate::shared::cv2::edit_message(&http.http, message.channel_id, message.id, &data)
                .await?
        }
    };
    *message = edited;
    Ok(())
}

/// PNG バイト列を盤面添付にする。
pub fn board_attachment(bytes: Vec<u8>, filename: &str) -> CreateAttachment {
    CreateAttachment::bytes(bytes, filename.to_string())
}

/// 保存用のプレイヤー参照（元: game_restore.member_ref）。
pub fn member_ref_json(user_id: u64, name: &str) -> Json {
    Json::Obj(vec![
        ("id".to_string(), Json::Int(user_id as i64)),
        ("name".to_string(), Json::Str(name.to_string())),
    ])
}

/// セレクトメニューの選択値（先頭）を返す。ボタン等では None。
pub fn select_value(interaction: &ComponentInteraction) -> Option<String> {
    match &interaction.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => values.first().cloned(),
        _ => None,
    }
}

/// 対局スナップショットを保存する（元: game_restore.save_session）。
/// 神経衰弱の配線と同じエントリ形式で、ゲーム別セクションへ書く。
pub fn save_session(data: &RestoreCtx, game_id: &str, channel_id: u64, guild_id: u64, state: Json) {
    let entry = Json::Obj(vec![
        ("game".to_string(), Json::Str(game_id.to_string())),
        ("channel_id".to_string(), Json::Int(channel_id as i64)),
        ("guild_id".to_string(), Json::Int(guild_id as i64)),
        ("saved_at".to_string(), Json::Num(now_epoch())),
        ("state".to_string(), state),
    ]);
    let mut store = data.game_restore.lock().unwrap();
    store.update(|root| {
        if !matches!(root, Json::Obj(_)) {
            *root = Json::Obj(Vec::new());
        }
        let Json::Obj(sections) = root else { return };
        let pos = match sections.iter().position(|(k, _)| k == game_id) {
            Some(i) => i,
            None => {
                sections.push((game_id.to_string(), Json::Obj(Vec::new())));
                sections.len() - 1
            }
        };
        if let Json::Obj(entries) = &mut sections[pos].1 {
            let key = channel_id.to_string();
            if let Some((_, v)) = entries.iter_mut().find(|(k, _)| *k == key) {
                *v = entry;
            } else {
                entries.push((key, entry));
            }
        }
    });
}

/// 対局スナップショットを消す（元: game_restore.clear_session）。
pub fn clear_session(data: &RestoreCtx, game_id: &str, channel_id: u64) {
    let mut store = data.game_restore.lock().unwrap();
    store.update(|root| {
        if let Json::Obj(sections) = root {
            if let Some((_, Json::Obj(entries))) = sections.iter_mut().find(|(k, _)| k == game_id) {
                entries.retain(|(k, _)| *k != channel_id.to_string());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_ref_shape() {
        let value = member_ref_json(42, "名前");
        let Json::Obj(pairs) = value else {
            panic!("object expected");
        };
        assert_eq!(pairs[0], ("id".to_string(), Json::Int(42)));
        assert_eq!(
            pairs[1],
            ("name".to_string(), Json::Str("名前".to_string()))
        );
    }
}
