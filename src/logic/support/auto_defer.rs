//! パネル操作の自動 ACK（defer）基盤の判定ロジック。
//! 元: core/support/auto_defer.py（_is_exempt / _watchdog /
//! _scheduled_task_with_auto_defer の振り分け）
//!
//! 対象外: BaseView / Modal へのモンキーパッチ（install_auto_defer）、
//! タイマーの実駆動、defer の実送信。ここでは「どの interaction に
//! ウォッチドッグを張るか」「免除か」「defer の種類」を移植する。

/// 自動 defer までの猶予（秒）。初回応答の制限（約3秒）と
/// panel_recovery の生存判定（1.5秒）の両方に間に合わせるための値。
pub const AUTO_DEFER_DELAY_SECONDS: f64 = 1.25;

/// interaction の種別（判定に使う分だけ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionKind {
    Component,
    ModalSubmit,
    Other,
}

/// View / item / callback の auto_defer 属性（None は属性なし=既定 True）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExemptFlags {
    pub view_auto_defer: Option<bool>,
    pub item_auto_defer: Option<bool>,
    pub callback_exempt: bool,
}

/// _is_exempt: View・item・callback のどれかで対象外なら true。
/// 属性が False のときだけ免除（getattr(..., True) is False の判定）。
pub fn is_exempt(flags: &ExemptFlags) -> bool {
    if flags.view_auto_defer == Some(false) {
        return true;
    }
    if flags.item_auto_defer == Some(false) {
        return true;
    }
    flags.callback_exempt
}

/// View のディスパッチにウォッチドッグを張るか
/// （_scheduled_task_with_auto_defer: component かつ非免除のときだけ）。
pub fn view_watchdog_armed(kind: InteractionKind, flags: &ExemptFlags) -> bool {
    kind == InteractionKind::Component && !is_exempt(flags)
}

/// Modal のディスパッチにウォッチドッグを張るか
/// （_modal_scheduled_task_with_auto_defer: modal_submit かつ
/// Modal 自身が auto_defer=False でないときだけ。item は無い）。
pub fn modal_watchdog_armed(kind: InteractionKind, modal_auto_defer: Option<bool>) -> bool {
    kind == InteractionKind::ModalSubmit && modal_auto_defer != Some(false)
}

/// defer の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferKind {
    /// component 用: deferred_message_update（無表示）。
    Plain,
    /// modal_submit 用: thinking 付き（deferred_channel_message）。
    Thinking,
}

/// _watchdog の発火判定: 免除でなければ、modal_submit は thinking 付き、
/// それ以外は無表示で ACK する。
pub fn watchdog_defer(kind: InteractionKind, flags: &ExemptFlags) -> Option<DeferKind> {
    if is_exempt(flags) {
        return None;
    }
    Some(match kind {
        InteractionKind::ModalSubmit => DeferKind::Thinking,
        _ => DeferKind::Plain,
    })
}

/// send_or_followup の振り分け: 応答済みなら followup、未応答なら
/// response.send_message（戻り値は followup を使うべきか）。
pub fn use_followup(response_done: bool) -> bool {
    response_done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(view: Option<bool>, item: Option<bool>, callback: bool) -> ExemptFlags {
        ExemptFlags {
            view_auto_defer: view,
            item_auto_defer: item,
            callback_exempt: callback,
        }
    }

    #[test]
    fn exempt_rules() {
        assert!(!is_exempt(&flags(None, None, false)));
        assert!(!is_exempt(&flags(Some(true), Some(true), false)));
        assert!(is_exempt(&flags(Some(false), None, false)));
        assert!(is_exempt(&flags(None, Some(false), false)));
        assert!(is_exempt(&flags(None, None, true)));
    }

    #[test]
    fn watchdog_arming() {
        let normal = flags(None, None, false);
        // View 側は component のときだけ張る
        assert!(view_watchdog_armed(InteractionKind::Component, &normal));
        assert!(!view_watchdog_armed(InteractionKind::ModalSubmit, &normal));
        assert!(!view_watchdog_armed(InteractionKind::Other, &normal));
        assert!(!view_watchdog_armed(
            InteractionKind::Component,
            &flags(Some(false), None, false)
        ));
        // Modal 側は modal_submit のときだけ張る
        assert!(modal_watchdog_armed(InteractionKind::ModalSubmit, None));
        assert!(modal_watchdog_armed(
            InteractionKind::ModalSubmit,
            Some(true)
        ));
        assert!(!modal_watchdog_armed(
            InteractionKind::ModalSubmit,
            Some(false)
        ));
        assert!(!modal_watchdog_armed(InteractionKind::Component, None));
    }

    #[test]
    fn defer_kind_selection() {
        let normal = flags(None, None, false);
        assert_eq!(
            watchdog_defer(InteractionKind::Component, &normal),
            Some(DeferKind::Plain)
        );
        assert_eq!(
            watchdog_defer(InteractionKind::ModalSubmit, &normal),
            Some(DeferKind::Thinking)
        );
        assert_eq!(
            watchdog_defer(InteractionKind::Component, &flags(None, None, true)),
            None
        );
        assert_eq!(AUTO_DEFER_DELAY_SECONDS, 1.25);
        assert!(use_followup(true));
        assert!(!use_followup(false));
    }
}
