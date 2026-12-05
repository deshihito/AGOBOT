//! Components V2 送信基盤。
//! 元: core/support/panel_v2.py（PanelLayoutView / EmbedLayoutView /
//! edit_panel_v2 / edit_message_v2）と core/game/hub/game_v2.py
//! （GamePanelView / board_image_panel）。
//!
//! Python 版のパネルはほぼ全て Components V2 で送られている:
//! - 既存の Embed＋ボタン/セレクト系パネルは PanelLayoutView が
//!   1つの Container に包む（Embed は TextDisplay 用 Markdown へ変換、
//!   画像は MediaGallery、操作部品は build_rows の規則で ActionRow へ
//!   再配置、Container の accent_colour は Embed の色）。
//! - ゲームの募集/進行パネルは GamePanelView（タイトル＋本文の
//!   TextDisplay を持つ Container の外に ActionRow を並べる形）。
//! - 操作部品のない Embed メッセージは EmbedLayoutView（Container のみ）。
//!
//! serenity 0.12 には Components V2 の型が無いため、ここでは
//! ペイロードを serde_json で組み立て、Http の汎用経路
//! （create_interaction_response の map 引数 / Http::fire の raw
//! Request）で送る。custom_id は従来どおりなので、インタラクションの
//! 振り分け（コレクタ / main.rs のルーティング）は無変更で受けられる。
//!
//! 変換規則は panel_v2.py の実物に合わせる:
//! - embed_text: タイトルは `## `、フィールドは `**名前**\n値`、
//!   フッターは `-# ` にし、空なら「(表示内容がありません)」。
//!   4,000字を超えたら末尾に省略マーカーを付けて切り詰める。
//! - MediaGallery: Embed の image → thumbnail の順（重複除去）。
//! - build_rows: セレクトは必ず1行に1つ、ボタン等は5つまで詰める。

use poise::serenity_prelude as serenity;
use serde_json::{json, Map, Value};
use serenity::builder::{CreateActionRow, CreateAttachment, CreateEmbed};
use serenity::http::{Http, LightMethod, Multipart, MultipartUpload, Request, Route};
use serenity::model::application::ComponentInteraction;
use serenity::model::channel::Message;
use serenity::model::id::{ChannelId, MessageId};

/// IS_COMPONENTS_V2 メッセージフラグ（Python 版 LayoutView 送信時に
/// discord.py が自動で立てるもの）。
pub const IS_COMPONENTS_V2: u64 = 1 << 15;
/// EPHEMERAL メッセージフラグ。
pub const EPHEMERAL: u64 = 1 << 6;

/// TextDisplay の上限（panel_v2.TEXT_DISPLAY_LIMIT）。
const TEXT_DISPLAY_LIMIT: usize = 4000;
/// 省略時に末尾へ付けるマーカー（panel_v2.TRUNCATION_MARKER）。
const TRUNCATION_MARKER: &str = "-# ⚠️ 表示が長いため、一部が省略されました";
/// 本文が空の Embed の代替文（panel_v2.embed_text）。
const EMPTY_TEXT: &str = "(表示内容がありません)";

/// Embed を TextDisplay 用 Markdown へ変換する（panel_v2.embed_text）。
///
/// author / timestamp は Python 版でも保持されない（画像だけは
/// MediaGallery 側で保持する）。
pub fn embed_text(embed: &CreateEmbed) -> String {
    embed_text_json(&serde_json::to_value(embed).unwrap_or(Value::Null))
}

/// [`embed_text`] の JSON 入力版（変換規則の本体）。
pub fn embed_text_json(embed: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(title) = embed.get("title").and_then(Value::as_str) {
        if !title.is_empty() {
            parts.push(format!("## {title}"));
        }
    }
    if let Some(description) = embed.get("description").and_then(Value::as_str) {
        if !description.is_empty() {
            parts.push(description.to_string());
        }
    }
    if let Some(fields) = embed.get("fields").and_then(Value::as_array) {
        for field in fields {
            let name = field.get("name").and_then(Value::as_str).unwrap_or("");
            let value = field.get("value").and_then(Value::as_str).unwrap_or("");
            parts.push(format!("**{name}**\n{value}"));
        }
    }
    if let Some(footer_text) = embed
        .get("footer")
        .and_then(|footer| footer.get("text"))
        .and_then(Value::as_str)
    {
        if !footer_text.is_empty() {
            parts.push(format!("-# {footer_text}"));
        }
    }
    let mut text = parts.join("\n\n");
    if text.chars().count() > TEXT_DISPLAY_LIMIT {
        let keep = TEXT_DISPLAY_LIMIT - TRUNCATION_MARKER.chars().count() - 2;
        let truncated: String = text.chars().take(keep).collect();
        text = format!("{truncated}\n\n{TRUNCATION_MARKER}");
    }
    if text.is_empty() {
        EMPTY_TEXT.to_string()
    } else {
        text
    }
}

/// Embed の image / thumbnail を MediaGallery にする
/// （panel_v2.embed_media_gallery）。URL が無ければ None。
fn media_gallery_json(embed: &Value) -> Option<Value> {
    let mut urls: Vec<&str> = Vec::new();
    for key in ["image", "thumbnail"] {
        if let Some(url) = embed
            .get(key)
            .and_then(|holder| holder.get("url"))
            .and_then(Value::as_str)
        {
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
    }
    if urls.is_empty() {
        return None;
    }
    let items: Vec<Value> = urls
        .iter()
        .map(|url| json!({ "media": { "url": url } }))
        .collect();
    Some(json!({ "type": 12, "items": items }))
}

/// セレクト系コンポーネントか（build_rows の Select 判定）。
/// 文字列/ユーザー/ロール/メンション可能/チャンネルの各セレクト。
fn is_select(component: &Value) -> bool {
    matches!(
        component.get("type").and_then(Value::as_u64),
        Some(3 | 5 | 6 | 7 | 8)
    )
}

/// ActionRow 群を panel_v2.build_rows の規則で再配置する。
///
/// Rust 側の既存行は「明示 row 属性」を持たないため、全項目を
/// 1グループとして扱う（明示 row はセレクトに付けるのが通例で、
/// セレクトはどのみち単独行になるため結果は一致する）。
/// セレクトは単独行、それ以外は5つずつ詰める。
pub fn repack_action_rows(rows: &[CreateActionRow]) -> Vec<Value> {
    let mut items: Vec<Value> = Vec::new();
    for row in rows {
        let row_json = serde_json::to_value(row).unwrap_or(Value::Null);
        if let Some(components) = row_json.get("components").and_then(Value::as_array) {
            items.extend(components.iter().cloned());
        }
    }
    pack_items(items)
}

/// 項目列を build_rows の規則で ActionRow JSON へ詰める。
fn pack_items(items: Vec<Value>) -> Vec<Value> {
    let mut rows: Vec<Value> = Vec::new();
    let mut buffer: Vec<Value> = Vec::new();
    for item in items {
        if is_select(&item) {
            if !buffer.is_empty() {
                rows.push(json!({ "type": 1, "components": std::mem::take(&mut buffer) }));
            }
            rows.push(json!({ "type": 1, "components": [item] }));
        } else {
            buffer.push(item);
            if buffer.len() >= 5 {
                rows.push(json!({ "type": 1, "components": std::mem::take(&mut buffer) }));
            }
        }
    }
    if !buffer.is_empty() {
        rows.push(json!({ "type": 1, "components": buffer }));
    }
    rows
}

/// 行をそのまま ActionRow JSON にする（GamePanelView は add_row の
/// 行をそのまま並べるため、再配置しない）。
fn rows_as_json(rows: &[CreateActionRow]) -> Vec<Value> {
    rows.iter()
        .map(|row| serde_json::to_value(row).unwrap_or(Value::Null))
        .collect()
}

/// PanelLayoutView の components（Container 1つ）。
/// 元: panel_v2.PanelLayoutView._sync。
pub fn panel_components(embed: &CreateEmbed, rows: &[CreateActionRow]) -> Vec<Value> {
    let embed_json = serde_json::to_value(embed).unwrap_or(Value::Null);
    let mut items: Vec<Value> = vec![json!({
        "type": 10,
        "content": embed_text_json(&embed_json),
    })];
    if let Some(gallery) = media_gallery_json(&embed_json) {
        items.push(gallery);
    }
    items.extend(repack_action_rows(rows));
    vec![container_json(&embed_json, items, true)]
}

/// EmbedLayoutView の components（操作部品なしの表示専用）。
/// 元: panel_v2.EmbedLayoutView。
pub fn display_components(embed: &CreateEmbed) -> Vec<Value> {
    let embed_json = serde_json::to_value(embed).unwrap_or(Value::Null);
    let mut items: Vec<Value> = vec![json!({
        "type": 10,
        "content": embed_text_json(&embed_json),
    })];
    if let Some(gallery) = media_gallery_json(&embed_json) {
        items.push(gallery);
    }
    vec![container_json(&embed_json, items, true)]
}

/// GamePanelView の本文テキスト。タイトルがあれば `## タイトル` の
/// 次行に本文を置く（game_v2.GamePanelView._rebuild）。
/// Embed のフィールドは本文の後ろへ `**名前**\n値` で連ねる
/// （ロビー/盤面の Embed は通常フィールドを持たない）。
fn game_text(embed_json: &Value) -> String {
    let title = embed_json
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("");
    let mut body = embed_json
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if let Some(fields) = embed_json.get("fields").and_then(Value::as_array) {
        for field in fields {
            let name = field.get("name").and_then(Value::as_str).unwrap_or("");
            let value = field.get("value").and_then(Value::as_str).unwrap_or("");
            if !body.is_empty() {
                body.push_str("\n\n");
            }
            body.push_str(&format!("**{name}**\n{value}"));
        }
    }
    let text = if title.is_empty() {
        body
    } else {
        format!("## {title}\n{body}")
    };
    if text.is_empty() {
        "\u{200b}".to_string()
    } else {
        text
    }
}

/// GamePanelView の components。TextDisplay と MediaGallery を
/// Container に入れ、ActionRow は Container の外（トップレベル）に
/// 並べる。accent_colour は付けない（game_v2 の Container どおり）。
/// 元: game_v2.GamePanelView._rebuild / board_image_panel。
pub fn game_panel_components(embed: &CreateEmbed, rows: &[CreateActionRow]) -> Vec<Value> {
    let embed_json = serde_json::to_value(embed).unwrap_or(Value::Null);
    let mut items: Vec<Value> = vec![json!({
        "type": 10,
        "content": game_text(&embed_json),
    })];
    if let Some(gallery) = media_gallery_json(&embed_json) {
        items.push(gallery);
    }
    let mut components = vec![container_json(&embed_json, items, false)];
    components.extend(rows_as_json(rows));
    components
}

/// Container JSON。`with_accent` のとき Embed の色を accent_color に
/// する（panel_v2 系のみ。game_v2 の Container は色なし）。
fn container_json(embed_json: &Value, items: Vec<Value>, with_accent: bool) -> Value {
    let mut container = Map::new();
    container.insert("type".to_string(), json!(17));
    if with_accent {
        if let Some(color) = embed_json.get("color") {
            if !color.is_null() {
                container.insert("accent_color".to_string(), color.clone());
            }
        }
    }
    container.insert("components".to_string(), Value::Array(items));
    Value::Object(container)
}

/// 送信/応答用の message data（PanelLayoutView 形）。
pub fn panel_data(embed: &CreateEmbed, rows: &[CreateActionRow]) -> Value {
    json!({
        "flags": IS_COMPONENTS_V2,
        "components": panel_components(embed, rows),
    })
}

/// 送信/応答用の message data（EmbedLayoutView 形、表示専用）。
pub fn display_data(embed: &CreateEmbed) -> Value {
    json!({
        "flags": IS_COMPONENTS_V2,
        "components": display_components(embed),
    })
}

/// 送信/応答用の message data（GamePanelView 形）。
pub fn game_data(embed: &CreateEmbed, rows: &[CreateActionRow]) -> Value {
    json!({
        "flags": IS_COMPONENTS_V2,
        "components": game_panel_components(embed, rows),
    })
}

/// 編集用の message data。V1 の content / embeds / attachments を
/// 明示的に消してから V2 ペイロードに置き換える
/// （panel_v2.edit_panel_v2 / game_v2.refresh_panel と同じ作法）。
fn edit_data(mut data: Value, attachments: Option<Value>) -> Value {
    let object = data.as_object_mut().expect("data は object");
    object.insert("content".to_string(), json!(""));
    object.insert("embeds".to_string(), json!([]));
    object.insert(
        "attachments".to_string(),
        attachments.unwrap_or_else(|| json!([])),
    );
    data
}

/// パネル編集用の data（PanelLayoutView 形）。
pub fn panel_edit_data(embed: &CreateEmbed, rows: &[CreateActionRow]) -> Value {
    edit_data(panel_data(embed, rows), None)
}

/// パネル編集用の data（PanelLayoutView 形）だが、行内のボタンだけを
/// disabled にする（Python 版 View.on_timeout のボタン無効化に相当。
/// セレクトメニューは Python 版でも無効化されない）。
pub fn panel_edit_data_disabled_buttons(embed: &CreateEmbed, rows: &[CreateActionRow]) -> Value {
    fn disable_in(value: &mut Value) {
        match value {
            Value::Object(map) => {
                if map.get("type").and_then(Value::as_u64) == Some(2) {
                    map.insert("disabled".to_string(), Value::Bool(true));
                }
                for child in map.values_mut() {
                    disable_in(child);
                }
            }
            Value::Array(items) => {
                for item in items {
                    disable_in(item);
                }
            }
            _ => {}
        }
    }
    let mut data = panel_edit_data(embed, rows);
    if let Some(components) = data.get_mut("components") {
        disable_in(components);
    }
    data
}

/// パネル編集用の data（GamePanelView 形、添付なし）。
pub fn game_edit_data(embed: &CreateEmbed, rows: &[CreateActionRow]) -> Value {
    edit_data(game_data(embed, rows), None)
}

/// 添付メタデータ（編集で新規ファイルを登録するための attachments）。
fn attachments_meta(files: &[CreateAttachment]) -> Value {
    Value::Array(
        files
            .iter()
            .enumerate()
            .map(|(index, file)| json!({ "id": index, "filename": file.filename }))
            .collect(),
    )
}

/// チャンネルへ V2 メッセージを新規送信する。
pub async fn send_message(
    http: &Http,
    channel_id: ChannelId,
    data: &Value,
) -> serenity::Result<Message> {
    http.fire(
        Request::new(Route::ChannelMessages { channel_id }, LightMethod::Post)
            .body(Some(serde_json::to_vec(data)?)),
    )
    .await
}

/// チャンネルへ V2 メッセージをファイル付きで新規送信する。
pub async fn send_message_with_files(
    http: &Http,
    channel_id: ChannelId,
    data: &Value,
    files: Vec<CreateAttachment>,
) -> serenity::Result<Message> {
    let mut data = data.clone();
    if let Some(object) = data.as_object_mut() {
        object.insert("attachments".to_string(), attachments_meta(&files));
    }
    http.fire(
        Request::new(Route::ChannelMessages { channel_id }, LightMethod::Post).multipart(Some(
            Multipart {
                upload: MultipartUpload::Attachments(files),
                payload_json: Some(serde_json::to_string(&data)?),
                fields: vec![],
            },
        )),
    )
    .await
}

/// 既存メッセージを V2 ペイロードへ編集する（添付なし）。
pub async fn edit_message(
    http: &Http,
    channel_id: ChannelId,
    message_id: MessageId,
    data: &Value,
) -> serenity::Result<Message> {
    http.fire(
        Request::new(
            Route::ChannelMessage {
                channel_id,
                message_id,
            },
            LightMethod::Patch,
        )
        .body(Some(serde_json::to_vec(data)?)),
    )
    .await
}

/// 既存メッセージを V2 ペイロードへファイル付きで編集する
/// （盤面画像の差し替え用。ファイルは再供給する）。
pub async fn edit_message_with_files(
    http: &Http,
    channel_id: ChannelId,
    message_id: MessageId,
    data: &Value,
    files: Vec<CreateAttachment>,
) -> serenity::Result<Message> {
    let mut data = data.clone();
    if let Some(object) = data.as_object_mut() {
        object.insert("attachments".to_string(), attachments_meta(&files));
    }
    http.fire(
        Request::new(
            Route::ChannelMessage {
                channel_id,
                message_id,
            },
            LightMethod::Patch,
        )
        .multipart(Some(Multipart {
            upload: MultipartUpload::Attachments(files),
            payload_json: Some(serde_json::to_string(&data)?),
            fields: vec![],
        })),
    )
    .await
}

/// コンポーネント操作へ「その場でメッセージ更新」で応答する
/// （interaction.response.edit_message 相当、type 7）。
pub async fn respond_update(
    http: &Http,
    interaction: &ComponentInteraction,
    data: &Value,
) -> serenity::Result<()> {
    let payload = json!({ "type": 7, "data": data });
    http.create_interaction_response(interaction.id, &interaction.token, &payload, vec![])
        .await
}

/// コンポーネント操作へファイル付きで「その場でメッセージ更新」で応答する
/// （type 7、パネル画像の差し替え用）。data には attachments メタを差し込む。
pub async fn respond_update_with_files(
    http: &Http,
    interaction: &ComponentInteraction,
    data: &Value,
    files: Vec<CreateAttachment>,
) -> serenity::Result<()> {
    let mut data = data.clone();
    if let Some(object) = data.as_object_mut() {
        object.insert("attachments".to_string(), attachments_meta(&files));
    }
    let payload = json!({ "type": 7, "data": data });
    http.create_interaction_response(interaction.id, &interaction.token, &payload, files)
        .await
}

/// モーダル送信へ「その場でメッセージ更新」で応答する（type 7）。
/// 設定画面のモーダル送信後リフレッシュ用（modal_refresh）。
pub async fn respond_update_modal(
    http: &Http,
    interaction: &serenity::model::application::ModalInteraction,
    data: &Value,
) -> serenity::Result<()> {
    let payload = json!({ "type": 7, "data": data });
    http.create_interaction_response(interaction.id, &interaction.token, &payload, vec![])
        .await
}

/// コンポーネント操作へファイル付きで新規メッセージで応答する
/// （type 4、パネル画像の同梱用）。data には attachments メタを差し込む。
pub async fn respond_message_with_files(
    http: &Http,
    interaction: &ComponentInteraction,
    data: &Value,
    ephemeral: bool,
    files: Vec<CreateAttachment>,
) -> serenity::Result<()> {
    let mut data = data.clone();
    if let Some(object) = data.as_object_mut() {
        object.insert("attachments".to_string(), attachments_meta(&files));
        if ephemeral {
            let flags = object.get("flags").and_then(Value::as_u64).unwrap_or(0);
            object.insert("flags".to_string(), json!(flags | EPHEMERAL));
        }
    }
    let payload = json!({ "type": 4, "data": data });
    http.create_interaction_response(interaction.id, &interaction.token, &payload, files)
        .await
}

/// コンポーネント操作へ新規メッセージで応答する（type 4）。
/// `ephemeral` のときは data の flags に EPHEMERAL を足す。
pub async fn respond_message(
    http: &Http,
    interaction: &ComponentInteraction,
    data: &Value,
    ephemeral: bool,
) -> serenity::Result<()> {
    let mut data = data.clone();
    if ephemeral {
        if let Some(object) = data.as_object_mut() {
            let flags = object.get("flags").and_then(Value::as_u64).unwrap_or(0);
            object.insert("flags".to_string(), json!(flags | EPHEMERAL));
        }
    }
    let payload = json!({ "type": 4, "data": data });
    http.create_interaction_response(interaction.id, &interaction.token, &payload, vec![])
        .await
}

/// スラッシュコマンドへパネルを初期応答し、そのメッセージを返す
/// （interaction.response.send_message(view=...) 相当、type 4）。
pub async fn respond_initial(
    http: &Http,
    interaction: &serenity::model::application::CommandInteraction,
    data: &Value,
    ephemeral: bool,
) -> serenity::Result<Message> {
    let mut data = data.clone();
    if ephemeral {
        if let Some(object) = data.as_object_mut() {
            let flags = object.get("flags").and_then(Value::as_u64).unwrap_or(0);
            object.insert("flags".to_string(), json!(flags | EPHEMERAL));
        }
    }
    let payload = json!({ "type": 4, "data": data });
    http.create_interaction_response(interaction.id, &interaction.token, &payload, vec![])
        .await?;
    interaction.get_response(http).await
}

/// スラッシュコマンドへファイル付きでパネルを初期応答し、そのメッセージを
/// 返す（type 4、パネル画像の同梱用）。data には attachments メタを差し込む。
pub async fn respond_initial_with_files(
    http: &Http,
    interaction: &serenity::model::application::CommandInteraction,
    data: &Value,
    ephemeral: bool,
    files: Vec<CreateAttachment>,
) -> serenity::Result<Message> {
    let mut data = data.clone();
    if let Some(object) = data.as_object_mut() {
        object.insert("attachments".to_string(), attachments_meta(&files));
        if ephemeral {
            let flags = object.get("flags").and_then(Value::as_u64).unwrap_or(0);
            object.insert("flags".to_string(), json!(flags | EPHEMERAL));
        }
    }
    let payload = json!({ "type": 4, "data": data });
    http.create_interaction_response(interaction.id, &interaction.token, &payload, files)
        .await?;
    interaction.get_response(http).await
}

/// 初期応答（original response）を V2 ペイロードへ編集する
/// （edit_panel_v2 の is_done 側）。
pub async fn edit_original(
    http: &Http,
    interaction_token: &str,
    data: &Value,
    files: Vec<CreateAttachment>,
) -> serenity::Result<Message> {
    http.edit_original_interaction_response(interaction_token, data, files)
        .await
}

/// フォローアップとして V2 メッセージを送る。
pub async fn create_followup(
    http: &Http,
    interaction_token: &str,
    data: &Value,
    files: Vec<CreateAttachment>,
) -> serenity::Result<Message> {
    http.create_followup_message(interaction_token, data, files)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serenity::builder::{
        CreateButton, CreateEmbedFooter, CreateSelectMenu, CreateSelectMenuKind,
        CreateSelectMenuOption,
    };
    use serenity::model::application::ButtonStyle;

    fn embed_json(value: Value) -> Value {
        value
    }

    #[test]
    fn embed_text_full() {
        let embed = embed_json(json!({
            "title": "タイトル",
            "description": "本文です",
            "fields": [
                { "name": "項目1", "value": "値1", "inline": true },
                { "name": "項目2", "value": "値2" }
            ],
            "footer": { "text": "フッター" },
            "color": 0xFF0000
        }));
        assert_eq!(
            embed_text_json(&embed),
            "## タイトル\n\n本文です\n\n**項目1**\n値1\n\n**項目2**\n値2\n\n-# フッター"
        );
    }

    #[test]
    fn embed_text_empty() {
        assert_eq!(embed_text_json(&json!({})), "(表示内容がありません)");
        assert_eq!(
            embed_text_json(&json!({ "title": "", "description": "" })),
            "(表示内容がありません)"
        );
    }

    #[test]
    fn embed_text_truncation() {
        let long = "あ".repeat(TEXT_DISPLAY_LIMIT + 100);
        let embed = embed_json(json!({ "description": long }));
        let text = embed_text_json(&embed);
        assert_eq!(text.chars().count(), TEXT_DISPLAY_LIMIT);
        assert!(text.ends_with(TRUNCATION_MARKER));
    }

    #[test]
    fn panel_components_shape() {
        let embed = CreateEmbed::new()
            .title("ハブ")
            .description("選んでください")
            .color(0x00FF00)
            .image("https://example.com/a.png")
            .thumbnail("https://example.com/a.png");
        let rows = vec![
            CreateActionRow::SelectMenu(CreateSelectMenu::new(
                "s1",
                CreateSelectMenuKind::String {
                    options: vec![CreateSelectMenuOption::new("A", "a")],
                },
            )),
            CreateActionRow::Buttons(vec![
                CreateButton::new("b1").label("1"),
                CreateButton::new("b2").label("2"),
            ]),
        ];
        let components = panel_components(&embed, &rows);
        assert_eq!(components.len(), 1);
        let container = &components[0];
        assert_eq!(container["type"], 17);
        assert_eq!(container["accent_color"], 0x00FF00);
        let items = container["components"].as_array().unwrap();
        // TextDisplay + MediaGallery(重複URLは1件) + ActionRow x2
        assert_eq!(items.len(), 4);
        assert_eq!(items[0]["type"], 10);
        assert_eq!(items[0]["content"], "## ハブ\n\n選んでください");
        assert_eq!(items[1]["type"], 12);
        assert_eq!(items[1]["items"].as_array().unwrap().len(), 1);
        assert_eq!(items[2]["components"].as_array().unwrap().len(), 1);
        assert_eq!(items[3]["components"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn repack_packs_buttons_five_per_row() {
        let buttons: Vec<CreateButton> = (0..7)
            .map(|i| CreateButton::new(format!("b{i}")).label(format!("{i}")))
            .collect();
        let rows = vec![
            CreateActionRow::Buttons(buttons[..3].to_vec()),
            CreateActionRow::Buttons(buttons[3..].to_vec()),
            CreateActionRow::SelectMenu(CreateSelectMenu::new(
                "s",
                CreateSelectMenuKind::String {
                    options: vec![CreateSelectMenuOption::new("A", "a")],
                },
            )),
            CreateActionRow::Buttons(vec![CreateButton::new("last").label("L")]),
        ];
        let packed = repack_action_rows(&rows);
        // 7ボタン → 5+2、セレクト単独、その後ボタン1
        assert_eq!(packed.len(), 4);
        assert_eq!(packed[0]["components"].as_array().unwrap().len(), 5);
        assert_eq!(packed[1]["components"].as_array().unwrap().len(), 2);
        assert_eq!(packed[2]["components"].as_array().unwrap().len(), 1);
        assert_eq!(packed[2]["components"][0]["type"], 3);
        assert_eq!(packed[3]["components"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn game_panel_components_shape() {
        let embed = CreateEmbed::new()
            .title("五目並べ")
            .description("あなたの番です")
            .image("attachment://board.png")
            .footer(CreateEmbedFooter::new("対局中"));
        let rows = vec![CreateActionRow::Buttons(vec![CreateButton::new("x")
            .label("打つ")
            .style(ButtonStyle::Primary)])];
        let components = game_panel_components(&embed, &rows);
        assert_eq!(components.len(), 2);
        let container = &components[0];
        assert_eq!(container["type"], 17);
        assert!(container.get("accent_color").is_none());
        let items = container["components"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["content"], "## 五目並べ\nあなたの番です");
        assert_eq!(items[1]["type"], 12);
        assert_eq!(
            items[1]["items"][0]["media"]["url"],
            "attachment://board.png"
        );
        // ActionRow は Container の外（トップレベル）
        assert_eq!(components[1]["type"], 1);
    }

    #[test]
    fn panel_data_has_v2_flag() {
        let embed = CreateEmbed::new().title("x");
        let data = panel_data(&embed, &[]);
        assert_eq!(data["flags"], IS_COMPONENTS_V2);
        let edit = panel_edit_data(&embed, &[]);
        assert_eq!(edit["content"], "");
        assert_eq!(edit["embeds"], json!([]));
        assert_eq!(edit["attachments"], json!([]));
        assert_eq!(edit["flags"], IS_COMPONENTS_V2);
    }
}
