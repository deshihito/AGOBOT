//! 自分の結果を任意で公開するための小さなビューのロジック。
//! 元: core/support/public_share.py
//!
//! デフォルトは本人のみ（ephemeral）で表示し、本人が「公開で出す」を
//! 押したときだけ同じ内容をチャンネルへ公開する。Discord 送信は対象外で、
//! 操作可否の判定と送信計画だけを移植する。

/// ビューの既定タイムアウト（秒、原本の timeout=300）。
pub const DEFAULT_TIMEOUT_SECONDS: f64 = 300.0;
/// 「公開で出す」ボタンのラベル。
pub const SHARE_BUTTON_LABEL: &str = "公開で出す";
/// 公開できるチャンネルが無い場合の文言。
pub const NO_CHANNEL_MESSAGE: &str = "公開できるチャンネルがありません。";
/// 公開完了の文言。
pub const SHARED_MESSAGE: &str = "チャンネルに公開しました。";

/// 操作は実行した本人だけに限定する（Python 版 interaction_check）。
pub fn can_interact(owner_id: u64, user_id: u64) -> bool {
    user_id == owner_id
}

/// 「公開で出す」を押したときの送信計画（Python 版 share の分岐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharePlan {
    /// チャンネルが無く、公開できない（ephemeral で知らせる）。
    NoChannel,
    /// 画像つき: embed とファイルをチャンネルへ送る。
    SendWithFile,
    /// embed のみをチャンネルへ送る。
    SendEmbedOnly,
}

pub fn plan_share(has_channel: bool, has_file_factory: bool) -> SharePlan {
    if !has_channel {
        SharePlan::NoChannel
    } else if has_file_factory {
        SharePlan::SendWithFile
    } else {
        SharePlan::SendEmbedOnly
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_owner_can_interact() {
        assert!(can_interact(10, 10));
        assert!(!can_interact(10, 11));
    }

    #[test]
    fn share_plan_branches() {
        assert_eq!(plan_share(false, false), SharePlan::NoChannel);
        assert_eq!(plan_share(false, true), SharePlan::NoChannel);
        assert_eq!(plan_share(true, true), SharePlan::SendWithFile);
        assert_eq!(plan_share(true, false), SharePlan::SendEmbedOnly);
    }

    #[test]
    fn messages_match_python() {
        assert_eq!(NO_CHANNEL_MESSAGE, "公開できるチャンネルがありません。");
        assert_eq!(SHARED_MESSAGE, "チャンネルに公開しました。");
        assert_eq!(SHARE_BUTTON_LABEL, "公開で出す");
        assert_eq!(DEFAULT_TIMEOUT_SECONDS, 300.0);
    }
}
