//! メッセージ一括削除コマンドの検証ロジック。
//! 元: core/support/clear/cog.py
//!
//! purge の実行は対象外。実行前チェック（順序と文言）と結果文面だけを
//! 移植する。default_permissions はサーバー側で変えられるため、
//! 実行時チェックが正という原本の前提をそのまま再現する。

/// 削除件数の上限（原本 MAX_CLEAR、app_commands.Range の上限でもある）。
pub const MAX_CLEAR: i64 = 100;

/// チャンネルの種別（purge 可能な種別だけを区別する）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearChannelKind {
    Text,
    Voice,
    Thread,
    Other,
}

/// 実行前チェックの入力。
#[derive(Debug, Clone, Copy)]
pub struct ClearRequest {
    pub in_guild: bool,
    pub user_manage_messages: bool,
    /// 件数。None は int でない入力（原本の isinstance チェック失敗）。
    pub amount: Option<i64>,
    pub channel: ClearChannelKind,
    pub bot_manage_messages: bool,
    pub bot_read_message_history: bool,
}

/// チェックを通れば Ok。落ちれば、その段階の文言を返す。
/// 判定順は原本どおり: サーバー内 → ユーザー権限 → 件数範囲 →
/// チャンネル種別 → Bot 権限。
pub fn validate_clear(req: &ClearRequest) -> Result<(), &'static str> {
    if !req.in_guild {
        return Err("このコマンドはサーバー内でのみ使えます。");
    }
    if !req.user_manage_messages {
        return Err("このコマンドを使うには「メッセージの管理」権限が必要です。");
    }
    match req.amount {
        Some(amount) if (1..=MAX_CLEAR).contains(&amount) => {}
        _ => return Err("削除する数は 1〜100 の範囲で指定してください。"),
    }
    if req.channel == ClearChannelKind::Other {
        return Err("このチャンネルでは実行できません。");
    }
    if !(req.bot_manage_messages && req.bot_read_message_history) {
        return Err("Bot にこのチャンネルの「メッセージの管理」と「メッセージ履歴を読む」権限がないため、削除できません。");
    }
    Ok(())
}

/// 削除完了の文面（Python 版の followup 文面）。
/// member_name は対象メンバーの表示名（None はメンバー指定なし）。
pub fn result_message(member_name: Option<&str>, deleted: usize) -> String {
    let target = member_name
        .map(|name| format!("{name} さんの"))
        .unwrap_or_default();
    format!("{target}メッセージを {deleted} 件削除しました。")
}

/// purge の失敗種別に対応する文面。
pub fn purge_error_message(forbidden: bool) -> &'static str {
    if forbidden {
        "Bot に必要な権限がないため、メッセージを削除できませんでした。"
    } else {
        "メッセージの削除中にエラーが発生しました。時間を置いて再度お試しください。"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok_request() -> ClearRequest {
        ClearRequest {
            in_guild: true,
            user_manage_messages: true,
            amount: Some(10),
            channel: ClearChannelKind::Text,
            bot_manage_messages: true,
            bot_read_message_history: true,
        }
    }

    #[test]
    fn valid_request_passes() {
        assert!(validate_clear(&ok_request()).is_ok());
        for kind in [ClearChannelKind::Voice, ClearChannelKind::Thread] {
            assert!(validate_clear(&ClearRequest {
                channel: kind,
                ..ok_request()
            })
            .is_ok());
        }
        for amount in [1, 100] {
            assert!(validate_clear(&ClearRequest {
                amount: Some(amount),
                ..ok_request()
            })
            .is_ok());
        }
    }

    #[test]
    fn checks_fire_in_python_order() {
        // サーバー外は他の条件より先に落ちる。
        let req = ClearRequest {
            in_guild: false,
            user_manage_messages: false,
            ..ok_request()
        };
        assert_eq!(
            validate_clear(&req),
            Err("このコマンドはサーバー内でのみ使えます。")
        );
        // 権限なし。
        let req = ClearRequest {
            user_manage_messages: false,
            amount: Some(0),
            ..ok_request()
        };
        assert_eq!(
            validate_clear(&req),
            Err("このコマンドを使うには「メッセージの管理」権限が必要です。")
        );
        // 件数範囲（0 / 101 / 非 int）。
        for amount in [Some(0), Some(101), None] {
            let req = ClearRequest {
                amount,
                ..ok_request()
            };
            assert_eq!(
                validate_clear(&req),
                Err("削除する数は 1〜100 の範囲で指定してください。")
            );
        }
        // チャンネル種別。
        let req = ClearRequest {
            channel: ClearChannelKind::Other,
            ..ok_request()
        };
        assert_eq!(
            validate_clear(&req),
            Err("このチャンネルでは実行できません。")
        );
        // Bot 権限（どちらか欠けても落ちる）。
        for (m, r) in [(false, true), (true, false), (false, false)] {
            let req = ClearRequest {
                bot_manage_messages: m,
                bot_read_message_history: r,
                ..ok_request()
            };
            assert_eq!(
                validate_clear(&req),
                Err("Bot にこのチャンネルの「メッセージの管理」と「メッセージ履歴を読む」権限がないため、削除できません。")
            );
        }
    }

    #[test]
    fn result_message_matches_python() {
        assert_eq!(result_message(None, 5), "メッセージを 5 件削除しました。");
        assert_eq!(
            result_message(Some("太郎"), 3),
            "太郎 さんのメッセージを 3 件削除しました。"
        );
        assert_eq!(MAX_CLEAR, 100);
    }
}
