//! BOT fixer ①: AGO コマンド制限（command_control）の執行部。
//! 元: core/support/command_control.py の `guard` / `guard_message`。
//!
//! 各ルートの dispatch 入口が共通ヘルパーを呼ぶ形は Python 版と同じで、
//! このバッチでは /support パネルの dispatch に組み込む（general / game
//! 等の他ルート入口は各配線側の TODO）。メッセージ発動の3機能
//! （おみくじ／今北産業／コメントガチャ）のうち、配線済みのおみくじは
//! main.rs のメッセージフックから `guard_message` を呼ぶ。
//!
//! ロックアウト防止（Python 版と同じ）:
//! - 設定アクション自身（support:bot_fixer 系）は常に対象外。
//! - ギルド管理者（administrator / manage_guild）は対象外。
//! - 設定の読み込みに失敗しても通常処理は止めない（制限なしとして通す）。

use poise::serenity_prelude as serenity;
use serenity::ComponentInteraction;

use crate::features::Data;
use crate::logic::support::command_control::{
    check, format_retry_after, normalize_settings, CommandControlSettings, COMMAND_CONTROL_SECTION,
    RESTRICTED_MESSAGE,
};
use crate::logic::support::common::Json as CommonJson;

/// メンバーがギルド管理者か（administrator / manage_guild）。
pub fn is_manager(member: Option<&serenity::Member>) -> bool {
    let perms = crate::features::support::support_permissions(member);
    perms.administrator || perms.manage_guild
}

/// ギルドの制限設定を読む（未設定・読めない場合は既定＝制限なし）。
pub fn load_settings(data: &Data, guild_id: i64) -> CommandControlSettings {
    let raw = data
        .guild_settings
        .get_raw_section(guild_id, COMMAND_CONTROL_SECTION);
    normalize_settings(&raw)
}

/// 判定の共通部。制限中なら通知文を返す（None は実行可）。
/// レートカウンタはメモリ内（再起動でリセット、Python 版と同じ）。
pub fn verdict_message(
    data: &Data,
    guild_id: i64,
    user_id: i64,
    manager: bool,
    action_id: &str,
) -> Option<String> {
    let settings = load_settings(data, guild_id);
    if settings.mode == crate::logic::support::command_control::MODE_OFF
        && settings.rates.is_empty()
    {
        return None;
    }
    let now = data.monotonic_now();
    let mut counter = data.support_ops.rate_counter.lock().unwrap();
    let verdict = check(
        &settings,
        action_id,
        guild_id,
        user_id,
        manager,
        &mut counter,
        now,
    );
    if verdict.allowed {
        return None;
    }
    if verdict.reason == Some("rate") {
        if let Some(retry) = verdict.retry_after {
            return Some(format!(
                "{RESTRICTED_MESSAGE}（目安: {}後に再試行できます）",
                format_retry_after(retry)
            ));
        }
    }
    Some(RESTRICTED_MESSAGE.to_string())
}

/// dispatch 入口用ガード（コンポーネント操作）。実行可なら true。
/// 制限中は本人へ ephemeral で通知して false を返す。
pub async fn guard_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
    action_id: &str,
) -> bool {
    let Some(guild_id) = interaction.guild_id else {
        return true;
    };
    if is_manager(interaction.member.as_ref()) {
        return true;
    }
    let Some(message) = verdict_message(
        data,
        guild_id.get() as i64,
        interaction.user.id.get() as i64,
        false,
        action_id,
    ) else {
        return true;
    };
    let _ = crate::features::support::respond_ephemeral(ctx, interaction, &message).await;
    false
}

/// dispatch 入口用ガード（実行委譲の起点共通、バッチ BT）。
/// Python 版 dispatch_general は ShortcutMessageInteraction でも
/// 同じ guard を通すため、起点を問わずこの形で判定する。
/// 制限中は起点へ ephemeral（メッセージ起点では公開送信）で通知する。
pub async fn guard_source(
    ctx: &serenity::Context,
    data: &Data,
    source: &crate::features::action_source::ActionSource<'_>,
    action_id: &str,
) -> bool {
    let Some(guild_id) = source.guild_id() else {
        return true;
    };
    if is_manager(source.member()) {
        return true;
    }
    let Some(message) = verdict_message(
        data,
        guild_id.get() as i64,
        source.user_id() as i64,
        false,
        action_id,
    ) else {
        return true;
    };
    let _ = source.respond_ephemeral(ctx, &message).await;
    false
}

/// メッセージ発動機能用ガード。実行可なら true（制限中でも通知しない）。
pub fn guard_message(
    data: &Data,
    guild_id: Option<i64>,
    user_id: u64,
    member: Option<&serenity::Member>,
    action_id: &str,
) -> bool {
    let Some(guild_id) = guild_id else {
        return true;
    };
    if is_manager(member) {
        return true;
    }
    verdict_message(data, guild_id, user_id as i64, false, action_id).is_none()
}

/// 設定の保存（bot_fixer 画面から）。values は command_control
/// セクションへの差分（None は項目削除）。
pub fn save_settings(
    data: &Data,
    guild_id: i64,
    values: &[(String, Option<CommonJson>)],
) -> CommandControlSettings {
    let section = data.guild_settings.update_raw_section(
        guild_id,
        COMMAND_CONTROL_SECTION,
        values,
        data.monotonic_now(),
    );
    normalize_settings(&section)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::support::command_control::{MODE_ALLOW, MODE_DENY, MODE_OFF};

    #[test]
    fn settings_default_is_off() {
        let settings = normalize_settings(&CommonJson::Obj(Vec::new()));
        assert_eq!(settings.mode, MODE_OFF);
        assert!(settings.actions.is_empty());
        assert!(settings.rates.is_empty());
    }

    #[test]
    fn mode_variants_parse() {
        let raw = CommonJson::Obj(vec![
            ("mode".into(), CommonJson::Str("deny".into())),
            (
                "actions".into(),
                CommonJson::Arr(vec![CommonJson::Str("general:ai".into())]),
            ),
        ]);
        let settings = normalize_settings(&raw);
        assert_eq!(settings.mode, MODE_DENY);
        assert_eq!(settings.actions, vec!["general:ai".to_string()]);
        let raw = CommonJson::Obj(vec![("mode".into(), CommonJson::Str("allow".into()))]);
        assert_eq!(normalize_settings(&raw).mode, MODE_ALLOW);
    }
}
