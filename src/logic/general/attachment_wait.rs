//! 「添付ファイル/画像の投稿待ち」フローの競合解決。
//! 元: core/general/attachment_wait.py
//!
//! asyncio のタスク競合そのものは対象外。受信 vs キャンセルの
//! どちらが勝ったかの決定規則と、キャンセルボタンの操作可否だけを
//! 移植する（検証と発行処理は各機能側に残る）。

/// 待ちの結果（Python 版 wait_for_attachment の戻り値の第1要素）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitOutcome {
    Message,
    Cancel,
    Timeout,
}

/// 競合の決定規則（Python 版 wait_for_attachment）。
/// キャンセルタスクが完了していればキャンセル優先。次にメッセージ
/// タスクが完了していれば受信。どちらも完了していなければ
/// タイムアウト（asyncio.wait の timeout 切れ）。
pub fn race_outcome(cancel_done: bool, message_done: bool) -> WaitOutcome {
    if cancel_done {
        WaitOutcome::Cancel
    } else if !message_done {
        WaitOutcome::Timeout
    } else {
        WaitOutcome::Message
    }
}

/// キャンセルボタンを押せるのは待ちの本人だけ（Python 版
/// AttachmentWaitCancelView.interaction_check）。
pub fn can_cancel(owner_user_id: u64, actor_user_id: u64) -> bool {
    actor_user_id == owner_user_id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn race_outcome_priority() {
        // キャンセルが完了していれば、メッセージ同時完了でもキャンセル。
        assert_eq!(race_outcome(true, true), WaitOutcome::Cancel);
        assert_eq!(race_outcome(true, false), WaitOutcome::Cancel);
        assert_eq!(race_outcome(false, true), WaitOutcome::Message);
        assert_eq!(race_outcome(false, false), WaitOutcome::Timeout);
    }

    #[test]
    fn only_owner_can_cancel() {
        assert!(can_cancel(7, 7));
        assert!(!can_cancel(7, 8));
    }
}
