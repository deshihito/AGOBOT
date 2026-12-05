//! ルートパネルの再表示・他パネルへの着地の共通入口
//! （元: core/support/panel_recovery/cog.py の build_panel と
//! core/panel_warps.py の build_warp_panel）。
//!
//! welcome ボタン・ジャンルワープ・panel_recovery の3経路が共有する。
//! 開いたパネルは状態駆動（Data の *_panels 台帳＋グローバル
//! ハンドラ）または設定画面の状態登録でそのまま操作を続けられる。

use poise::serenity_prelude as serenity;
use serenity::ComponentInteraction;

use super::{Data, Error};

/// 対象ルートのパネルを ephemeral で開き直す。開けたら true
/// （Python 版 build_panel が None の場合は false を返し、呼び出し
/// 側がコマンド案内文を出す）。
pub async fn open_root_panel(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    root: &str,
    genre: Option<&str>,
) -> Result<bool, Error> {
    let owner = interaction.user.id.get();
    match root {
        "general" => Ok(crate::features::general::panel::open_panel_ephemeral_state(
            http,
            data,
            interaction,
            genre,
            owner,
        )
        .await),
        "support" => {
            let mut state = crate::features::support::panel::state_for(data, 0, owner);
            state.genre = genre.map(str::to_string);
            state.history = crate::features::support::panel::history_options(
                data,
                interaction.guild_id.map(|g| g.get() as i64).unwrap_or(0),
                owner as i64,
            );
            let message = crate::features::panel_v2::respond_panel_ephemeral(
                http,
                interaction,
                &crate::features::support::panel::panel_embed(),
                &crate::features::support::panel::panel_components(&state),
            )
            .await;
            match message {
                Some(message) => {
                    crate::features::support::panel::save_state(data, message.id.get(), state);
                    Ok(true)
                }
                None => Ok(false),
            }
        }
        "help" => Ok(crate::features::help::open_panel_ephemeral(http, data, interaction).await),
        "game" => Ok(crate::features::game::hub::open_hub_ephemeral_state(
            http,
            data,
            interaction,
            owner,
        )
        .await),
        "vc" => Ok(crate::features::vc::voice::open_panel_ephemeral_state(
            http,
            data,
            interaction,
            genre,
            owner,
        )
        .await),
        _ => Ok(false),
    }
}

/// ジャンルワープの着地（Python 版 build_warp_panel）。
/// 現在のメッセージを対象ルートのパネルへ編集で差し替え、対象側の
/// 状態を台帳へ登録する。以後の操作は対象ルートの状態駆動ハンドラ
/// （または設定画面の状態）が受ける。
pub async fn land_warp(
    http: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    to_root: &str,
    to_genre: Option<&str>,
) {
    let owner = interaction.user.id.get();
    let message_id = interaction.message.id.get();
    match to_root {
        "general" => {
            let mut state =
                crate::logic::general::panel::GeneralPanelState::new(to_genre, None, None, false);
            state.owner_id = owner;
            let (embed, rows) = (
                crate::features::general::panel::panel_embed(&state),
                crate::features::general::panel::panel_components(&state),
            );
            if crate::shared::cv2::respond_update(
                &http.http,
                interaction,
                &crate::shared::cv2::panel_edit_data(&embed, &rows),
            )
            .await
            .is_ok()
            {
                crate::features::general::panel::save_panel_state(data, message_id, state);
            }
        }
        "support" => {
            let mut state = crate::features::support::panel::state_for(data, 0, owner);
            state.genre = to_genre.map(str::to_string);
            state.history = crate::features::support::panel::history_options(
                data,
                interaction.guild_id.map(|g| g.get() as i64).unwrap_or(0),
                owner as i64,
            );
            let embed = crate::features::support::panel::panel_embed();
            let rows = crate::features::support::panel::panel_components(&state);
            if crate::shared::cv2::respond_update(
                &http.http,
                interaction,
                &crate::shared::cv2::panel_edit_data(&embed, &rows),
            )
            .await
            .is_ok()
            {
                crate::features::support::panel::save_state(data, message_id, state);
            }
        }
        "vc" => {
            crate::features::vc::voice::land_panel_on_message(
                http,
                data,
                interaction,
                to_genre,
                owner,
            )
            .await;
        }
        "game" => {
            crate::features::game::hub::land_hub_on_message(http, data, interaction, owner).await;
        }
        _ => {}
    }
}
