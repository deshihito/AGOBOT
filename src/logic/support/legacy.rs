//! スラッシュコマンドとプレフィックスコマンドの返信の違いを吸収する部品
//! の判定ロジック。
//! 元: core/support/legacy.py
//!
//! 対象外: Responder.send の実際の送信（Discord 配線）。ここでは
//! interaction 判定、各プロパティの解決規則、送信経路の決定
//! （どの経路で・delete_after をどう扱うか）を移植する。

/// 一時的なステータスログの自動削除までの秒数。
pub const TRANSIENT_LOG_DELETE_AFTER_SECONDS: f64 = 15.0;

/// source が interaction か（response と followup の両属性を持つか）。
pub fn is_interaction(has_response: bool, has_followup: bool) -> bool {
    has_response && has_followup
}

/// Responder のプロパティ解決に必要な入力（呼び出し側が source から読む）。
#[derive(Debug, Clone, PartialEq)]
pub struct ResponderSource {
    pub is_interaction: bool,
    /// source.guild.id（guild が無ければ None）。
    pub guild_id: Option<i64>,
    /// source.guild_id（guild が無い場合の fallback）。
    pub source_guild_id: Option<i64>,
    /// interaction なら source.user、そうでなければ source.author の ID。
    pub user_id: Option<i64>,
    pub channel_id: Option<i64>,
    /// guild に voice_client があるか。
    pub has_voice_client: bool,
    /// source.message.attachments（interaction では使わない）。
    pub message_attachments: Vec<String>,
    /// interaction.response.is_done()。
    pub response_done: bool,
}

/// guild_id の解決（guild があればその id、無ければ source.guild_id）。
pub fn resolve_guild_id(source: &ResponderSource) -> Option<i64> {
    source.guild_id.or(source.source_guild_id)
}

/// attachments の解決（interaction のときは常に空）。
pub fn resolve_attachments(source: &ResponderSource) -> Vec<String> {
    if source.is_interaction {
        Vec::new()
    } else {
        source.message_attachments.clone()
    }
}

/// is_done（interaction かつ応答済みのときだけ真）。
pub fn resolve_is_done(source: &ResponderSource) -> bool {
    source.is_interaction && source.response_done
}

/// 送信経路の決定（Responder.send の分岐）。
#[derive(Debug, Clone, PartialEq)]
pub enum SendPlan {
    /// プレフィックスコマンド: ctx.send（delete_after はそのまま渡す）。
    ContextSend { delete_after: Option<f64> },
    /// 応答済み interaction: followup.send。delete_after は Webhook 非対応の
    /// ため送信後に手動削除する（manual_delete_after）。
    Followup {
        wait: bool,
        manual_delete_after: Option<f64>,
    },
    /// 未応答 interaction: response.send_message。want_message のときは
    /// 送信後に original_response を取得する。
    InitialResponse {
        delete_after: Option<f64>,
        fetch_original: bool,
    },
}

/// Responder.send の送信経路を決める。want_message は送信メッセージを
/// 返す必要があるか。
pub fn send_plan(
    source: &ResponderSource,
    delete_after: Option<f64>,
    want_message: bool,
) -> SendPlan {
    if !source.is_interaction {
        return SendPlan::ContextSend { delete_after };
    }
    if source.response_done {
        if let Some(delay) = delete_after {
            // Webhook.send は delete_after 非対応。送ってから手動で消す。
            // この経路は wait=True で常にメッセージを取得する。
            return SendPlan::Followup {
                wait: true,
                manual_delete_after: Some(delay),
            };
        }
        return SendPlan::Followup {
            wait: want_message,
            manual_delete_after: None,
        };
    }
    SendPlan::InitialResponse {
        delete_after,
        fetch_original: want_message,
    }
}

/// defer すべきか（interaction かつ未応答のときだけ）。
pub fn should_defer(source: &ResponderSource) -> bool {
    source.is_interaction && !source.response_done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_source() -> ResponderSource {
        ResponderSource {
            is_interaction: false,
            guild_id: Some(55),
            source_guild_id: None,
            user_id: Some(1),
            channel_id: Some(2),
            has_voice_client: true,
            message_attachments: vec!["a1".to_string(), "a2".to_string()],
            response_done: false,
        }
    }

    fn interaction_source() -> ResponderSource {
        ResponderSource {
            is_interaction: true,
            guild_id: None,
            source_guild_id: Some(777),
            user_id: Some(3),
            channel_id: Some(4),
            has_voice_client: false,
            message_attachments: vec!["ignored".to_string()],
            response_done: true,
        }
    }

    #[test]
    fn is_interaction_matches_python() {
        assert!(!is_interaction(false, false));
        assert!(!is_interaction(true, false));
        assert!(!is_interaction(false, true));
        assert!(is_interaction(true, true));
        assert_eq!(TRANSIENT_LOG_DELETE_AFTER_SECONDS, 15.0);
    }

    #[test]
    fn responder_properties_match_python() {
        let ctx = ctx_source();
        assert_eq!(resolve_guild_id(&ctx), Some(55));
        assert_eq!(resolve_attachments(&ctx), ["a1", "a2"]);
        assert!(!resolve_is_done(&ctx));

        let inter = interaction_source();
        assert_eq!(resolve_guild_id(&inter), Some(777));
        assert_eq!(resolve_attachments(&inter), Vec::<String>::new());
        assert!(resolve_is_done(&inter));

        let bare = ResponderSource {
            is_interaction: false,
            guild_id: None,
            source_guild_id: None,
            user_id: None,
            channel_id: None,
            has_voice_client: false,
            message_attachments: vec![],
            response_done: false,
        };
        assert_eq!(resolve_guild_id(&bare), None);
        assert_eq!(resolve_attachments(&bare), Vec::<String>::new());
        assert!(!resolve_is_done(&bare));
    }

    #[test]
    fn send_plan_matches_python_branches() {
        let ctx = ctx_source();
        assert_eq!(
            send_plan(&ctx, Some(15.0), false),
            SendPlan::ContextSend {
                delete_after: Some(15.0)
            }
        );
        let mut inter = interaction_source();
        // 応答済み + delete_after → followup(wait=True) + 手動削除
        assert_eq!(
            send_plan(&inter, Some(15.0), false),
            SendPlan::Followup {
                wait: true,
                manual_delete_after: Some(15.0)
            }
        );
        // 応答済み、delete_after なし → wait は want_message 依存
        assert_eq!(
            send_plan(&inter, None, true),
            SendPlan::Followup {
                wait: true,
                manual_delete_after: None
            }
        );
        assert_eq!(
            send_plan(&inter, None, false),
            SendPlan::Followup {
                wait: false,
                manual_delete_after: None
            }
        );
        // 未応答 → 初回応答
        inter.response_done = false;
        assert_eq!(
            send_plan(&inter, None, true),
            SendPlan::InitialResponse {
                delete_after: None,
                fetch_original: true
            }
        );
        assert!(should_defer(&inter));
        inter.response_done = true;
        assert!(!should_defer(&inter));
        assert!(!should_defer(&ctx));
    }
}
