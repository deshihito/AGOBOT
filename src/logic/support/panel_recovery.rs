//! 再起動で死んだ操作パネルの再表示フォールバックの判定ロジック。
//! 元: core/support/panel_recovery/cog.py
//!
//! 対象外: パネル View の構築（build_panel）と interaction への再表示送信
//! （Discord 配線）。ここでは custom_id からの root 切り出し、生存中
//! callback の有無判定、待機ポーリングの要否、エラー種別ごとの扱いを
//! 移植する。
//!
//! Python 版との差分:
//! - ViewStore の内部構造は型付きのスナップショット（ViewStoreSnapshot）で
//!   受け、動的アイテムのテンプレート一致は呼び出し側が真偽値で渡す。
//!   Python 版は「判定材料が欠ける・想定外の構造では True（待つ側）」に
//!   倒すが、型付きモデルではその分岐は表現しない。

/// パネル部品の custom_id 接頭辞。
pub const CUSTOM_ID_PREFIX: &str = "panel:";

/// 再表示対象のルート。
pub const KNOWN_ROOTS: &[&str] = &["general", "vc", "support", "game", "help"];

/// 再表示できないときの案内文。
pub const FALLBACK_MESSAGE: &str =
    "パネルを再表示できませんでした。お手数ですが、コマンドをもう一度実行してください。";

/// 生存中 callback の応答をポーリングする間隔（秒）。
pub const RECOVERY_POLL_INTERVAL_SECONDS: f64 = 0.05;

/// 生存中 callback の応答を待つ上限（秒）。原本 cogs/support.py の
/// RECOVERY_WAIT_SECONDS。
pub const RECOVERY_WAIT_SECONDS: f64 = 1.5;

/// interaction 自体が失効していることを示す Discord エラーコード。
pub const UNKNOWN_INTERACTION_CODE: i64 = 10062;

/// 応答が既に記録されていることを示す Discord エラーコード。
pub const ALREADY_ACKNOWLEDGED_CODE: i64 = 40060;

/// custom_id がパネル部品のものか。
pub fn is_panel_custom_id(custom_id: &str) -> bool {
    custom_id.starts_with(CUSTOM_ID_PREFIX)
}

/// custom_id からルートを取り出す（対象外なら None）。
pub fn panel_root(custom_id: &str) -> Option<&str> {
    let rest = custom_id.strip_prefix(CUSTOM_ID_PREFIX)?;
    let root = rest.split(':').next().unwrap_or("");
    if KNOWN_ROOTS.contains(&root) {
        Some(KNOWN_ROOTS.iter().find(|r| **r == root)?)
    } else {
        None
    }
}

/// ViewStore 内の 1 アイテムの状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewItem {
    /// item.view が存在するか（None の場合は誰も応答しない）。
    pub has_view: bool,
    /// View が終了済みか。
    pub view_finished: bool,
}

/// ViewStore のスナップショット（判定に必要な部分だけ）。
#[derive(Debug, Clone, PartialEq)]
pub struct ViewStoreSnapshot {
    /// (message_id, component_type, custom_id) → アイテム。
    /// message_id が None のものは永続 View のバケット。
    pub items: Vec<(Option<u64>, Option<i64>, String, ViewItem)>,
    /// DynamicItem のテンプレートに custom_id が一致したか。
    pub dynamic_match: bool,
}

impl ViewStoreSnapshot {
    fn find(
        &self,
        message_id: Option<u64>,
        component_type: Option<i64>,
        custom_id: &str,
    ) -> Option<&ViewItem> {
        self.items
            .iter()
            .find(|(mid, ctype, cid, _)| {
                *mid == message_id && *ctype == component_type && cid == custom_id
            })
            .map(|(_, _, _, item)| item)
    }
}

/// 生存中の View の callback がこの interaction に応答する見込みがあるか
/// （Python 版 _live_callback_expected）。
pub fn live_callback_expected(
    store: &ViewStoreSnapshot,
    component_type: Option<i64>,
    custom_id: &str,
    message_id: Option<u64>,
) -> bool {
    if store.dynamic_match {
        return true;
    }
    let mut item = None;
    if message_id.is_some() {
        item = store.find(message_id, component_type, custom_id);
    }
    if item.is_none() {
        item = store.find(None, component_type, custom_id);
    }
    let item = match item {
        None => return false,
        Some(item) => item,
    };
    item.has_view && !item.view_finished
}

/// 再表示処理で起きた失敗の種別（Python 版の except 分岐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryFailure {
    /// 待機中に生存中の View が応答した競合（InteractionResponded）。
    Responded,
    /// interaction が失効（NotFound + 10062）。案内文も届かない。
    UnknownInteraction,
    /// 応答は Discord 側に受理済み（HTTPException + 40060）。
    AlreadyAcknowledged,
    /// その他の失敗。
    Other,
}

/// 失敗時に案内文（FALLBACK_MESSAGE）の送信を試みるか。
pub fn should_send_fallback(failure: RecoveryFailure) -> bool {
    matches!(failure, RecoveryFailure::Other)
}

/// HTTP 系エラーコードから失敗種別を決める（not_found = NotFound のとき）。
pub fn classify_http_failure(not_found: bool, code: Option<i64>) -> RecoveryFailure {
    if not_found && code == Some(UNKNOWN_INTERACTION_CODE) {
        return RecoveryFailure::UnknownInteraction;
    }
    if !not_found && code == Some(ALREADY_ACKNOWLEDGED_CODE) {
        return RecoveryFailure::AlreadyAcknowledged;
    }
    RecoveryFailure::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(has_view: bool, view_finished: bool) -> ViewItem {
        ViewItem {
            has_view,
            view_finished,
        }
    }

    fn store(
        items: Vec<(Option<u64>, Option<i64>, String, ViewItem)>,
        dynamic_match: bool,
    ) -> ViewStoreSnapshot {
        ViewStoreSnapshot {
            items,
            dynamic_match,
        }
    }

    const CID: &str = "panel:general:genre";

    #[test]
    fn constants_match_python() {
        assert_eq!(CUSTOM_ID_PREFIX, "panel:");
        assert_eq!(KNOWN_ROOTS.len(), 5);
        assert_eq!(RECOVERY_POLL_INTERVAL_SECONDS, 0.05);
        assert_eq!(RECOVERY_WAIT_SECONDS, 1.5);
        assert_eq!(UNKNOWN_INTERACTION_CODE, 10062);
        assert_eq!(ALREADY_ACKNOWLEDGED_CODE, 40060);
    }

    #[test]
    fn panel_root_matches_python() {
        assert_eq!(panel_root("panel:general:genre"), Some("general"));
        assert_eq!(panel_root("panel:help"), Some("help"));
        assert_eq!(panel_root("panel:vc:x:y"), Some("vc"));
        assert_eq!(panel_root("panel:unknown:z"), None);
        assert_eq!(panel_root("other:general"), None);
        assert_eq!(panel_root("panel:"), None);
        assert_eq!(panel_root("panel:game"), Some("game"));
        assert!(is_panel_custom_id("panel:general:genre"));
        assert!(!is_panel_custom_id("other:general"));
    }

    #[test]
    fn live_callback_expected_matches_python() {
        let alive = item(true, false);
        // アイテムが無い → 誰も応答しない
        assert!(!live_callback_expected(
            &store(vec![], false),
            Some(3),
            CID,
            Some(777)
        ));
        // メッセージのバケットに生存中の View がある
        assert!(live_callback_expected(
            &store(vec![(Some(777), Some(3), CID.to_string(), alive)], false),
            Some(3),
            CID,
            Some(777)
        ));
        // View が終了済み
        assert!(!live_callback_expected(
            &store(
                vec![(Some(777), Some(3), CID.to_string(), item(true, true))],
                false
            ),
            Some(3),
            CID,
            Some(777)
        ));
        // item.view が None
        assert!(!live_callback_expected(
            &store(
                vec![(Some(777), Some(3), CID.to_string(), item(false, false))],
                false
            ),
            Some(3),
            CID,
            Some(777)
        ));
        // 永続 View のバケット
        assert!(live_callback_expected(
            &store(vec![(None, Some(3), CID.to_string(), alive)], false),
            Some(3),
            CID,
            Some(777)
        ));
        // メッセージ自体が無い場合も永続バケットを見る
        assert!(live_callback_expected(
            &store(vec![(None, Some(3), CID.to_string(), alive)], false),
            Some(3),
            CID,
            None
        ));
        // 動的アイテムのテンプレート一致
        assert!(live_callback_expected(
            &store(vec![], true),
            Some(3),
            CID,
            Some(777)
        ));
        assert!(!live_callback_expected(
            &store(vec![], false),
            Some(3),
            CID,
            Some(777)
        ));
        // 別の custom_id のアイテムは引けない
        assert!(!live_callback_expected(
            &store(
                vec![(Some(777), Some(3), "panel:vc:x".to_string(), alive)],
                false
            ),
            Some(3),
            CID,
            Some(777)
        ));
    }

    #[test]
    fn failure_classification_matches_python() {
        assert!(!should_send_fallback(RecoveryFailure::Responded));
        assert!(!should_send_fallback(RecoveryFailure::UnknownInteraction));
        assert!(!should_send_fallback(RecoveryFailure::AlreadyAcknowledged));
        assert!(should_send_fallback(RecoveryFailure::Other));
        assert_eq!(
            classify_http_failure(true, Some(10062)),
            RecoveryFailure::UnknownInteraction
        );
        assert_eq!(
            classify_http_failure(true, Some(10008)),
            RecoveryFailure::Other
        );
        assert_eq!(
            classify_http_failure(false, Some(40060)),
            RecoveryFailure::AlreadyAcknowledged
        );
        assert_eq!(classify_http_failure(false, None), RecoveryFailure::Other);
    }
}
