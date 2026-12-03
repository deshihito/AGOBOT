//! 本人だけが操作できる確認/補完ビューの共通基底の状態規則。
//! 元: core/general/prompt_view.py（OwnerPromptView）
//!
//! pay 確認・/quick の引数補完・AI tools の確認/補完で共用される
//! 所有者チェックとタイムアウト後始末の決定だけを移植する。
//! View の構築・編集の実行は対象外。

/// タイムアウト時の既定文面（原本 timeout_text()）。
pub const DEFAULT_TIMEOUT_TEXT: &str = "時間切れのため実行しませんでした。";

/// プロンプトビューの状態（Python 版 OwnerPromptView の属性）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerPrompt {
    pub owner_id: u64,
    /// 応答メッセージが紐付いているか（原本 message is not None）。
    pub has_message: bool,
    /// 完了済みか（原本 finished）。
    pub finished: bool,
}

impl OwnerPrompt {
    pub fn new(owner_id: u64) -> Self {
        OwnerPrompt {
            owner_id,
            has_message: false,
            finished: false,
        }
    }
    /// 所有者だけが押せる（Python 版 interaction_check）。
    pub fn can_interact(&self, user_id: u64) -> bool {
        user_id == self.owner_id
    }
    /// タイムアウト時の後始末計画。完了済み・メッセージ無しなら
    /// 何もしない（None）。そうでなければ全ボタンを無効化して
    /// timeout_text で編集する。
    pub fn on_timeout_plan(&self, timeout_text: Option<&str>) -> Option<TimeoutPlan> {
        if self.finished || !self.has_message {
            return None;
        }
        Some(TimeoutPlan {
            disable_all: true,
            text: timeout_text.unwrap_or(DEFAULT_TIMEOUT_TEXT).to_string(),
        })
    }
}

/// タイムアウト後始末の内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeoutPlan {
    pub disable_all: bool,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_only() {
        let prompt = OwnerPrompt::new(42);
        assert!(prompt.can_interact(42));
        assert!(!prompt.can_interact(43));
        assert!(!prompt.finished);
        assert!(!prompt.has_message);
    }

    #[test]
    fn timeout_plan_branches() {
        // メッセージが無ければ何もしない。
        let prompt = OwnerPrompt::new(42);
        assert_eq!(prompt.on_timeout_plan(None), None);
        // 完了済みなら何もしない。
        let prompt = OwnerPrompt {
            has_message: true,
            finished: true,
            ..OwnerPrompt::new(42)
        };
        assert_eq!(prompt.on_timeout_plan(None), None);
        // 通常は既定文面で全無効化。
        let prompt = OwnerPrompt {
            has_message: true,
            ..OwnerPrompt::new(42)
        };
        let plan = prompt.on_timeout_plan(None).unwrap();
        assert!(plan.disable_all);
        assert_eq!(plan.text, "時間切れのため実行しませんでした。");
        // 機能側の文面で上書きできる。
        let plan = prompt.on_timeout_plan(Some("独自の文面")).unwrap();
        assert_eq!(plan.text, "独自の文面");
    }
}
