//! 音声トリガー設定パネルの表示・選択肢ロジック。
//! 元: core/support/voice_trigger.py（UI の文面と選択肢の組み立て部）
//!
//! トリガーの登録・削除の実行や設定保存は対象外。パネル文面、削除
//! 選択肢の組み立て、操作可否の判定だけを移植する（トリガー単語の
//! 検証・照合そのものは vc/trigger 側の移植が正）。

/// ギルドあたりの登録上限（パネル見出しの表記どおり）。
pub const MAX_TRIGGERS: usize = 10;
/// 削除選択肢の表示上限（Select の options 上限、原本の [:25]）。
pub const DELETE_OPTIONS_LIMIT: usize = 25;
/// 選択肢ラベル/値の最大文字数（原本の w[:100]）。
pub const OPTION_TEXT_LIMIT: usize = 100;
/// 「登録なし」選択肢の値。
pub const NONE_VALUE: &str = "__none__";

/// パネルの見出し（原本 _build の head）。
pub fn panel_head(notice: Option<&str>) -> String {
    let head = "## 🎤 音声トリガー登録\nテキストのトリガー単語で登録済み音声を再生します。（5秒まで・ギルドあたり10個）";
    match notice {
        Some(notice) => format!("{notice}\n\n{head}"),
        None => head.to_string(),
    }
}

/// 登録済み一覧の文面（原本 _build の TextDisplay）。
pub fn registered_text(triggers: &[String]) -> String {
    let rows = if triggers.is_empty() {
        "登録なし".to_string()
    } else {
        triggers
            .iter()
            .map(|w| format!("• `{w}`"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!("### 登録済み ({}/{MAX_TRIGGERS})\n{rows}", triggers.len())
}

/// 権限選択の選択肢 (ラベル, 値, 既定で選択か)。
pub fn permission_options(current: &str) -> [(&'static str, &'static str, bool); 2] {
    [
        ("管理者のみ", "admin", current == "admin"),
        ("ギルド内の全ユーザー", "everyone", current == "everyone"),
    ]
}

/// パネルを操作できるか（Python 版 interaction_check）。
/// permission == "admin" のときは管理者だけ。それ以外は全員可。
pub fn can_operate(permission: &str, is_administrator: bool) -> bool {
    permission != "admin" || is_administrator
}

/// 削除選択肢 (ラベル, 値) の組み立て（Python 版 DeleteSelect）。
/// 先頭25件まで、ラベルと値は先頭100文字。空なら「登録なし」1件。
pub fn delete_options(triggers: &[String]) -> Vec<(String, String)> {
    let options: Vec<(String, String)> = triggers
        .iter()
        .take(DELETE_OPTIONS_LIMIT)
        .map(|w| {
            let truncated: String = w.chars().take(OPTION_TEXT_LIMIT).collect();
            (truncated.clone(), truncated)
        })
        .collect();
    if options.is_empty() {
        vec![("登録なし".to_string(), NONE_VALUE.to_string())]
    } else {
        options
    }
}

/// 削除選択で「登録なし」が選ばれたかどうか。
pub fn is_none_selection(value: &str) -> bool {
    value == NONE_VALUE
}

/// パネルのアクセント色（原本の accent_colour）。
pub const ACCENT_COLOUR: u32 = 0xF1C40F;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_text_matches_python() {
        assert_eq!(registered_text(&[]), "### 登録済み (0/10)\n登録なし");
        let triggers = vec!["ガッ".to_string(), "ぬるぽ".to_string()];
        assert_eq!(
            registered_text(&triggers),
            "### 登録済み (2/10)\n• `ガッ`\n• `ぬるぽ`"
        );
    }

    #[test]
    fn delete_options_truncate_and_limit() {
        assert_eq!(
            delete_options(&[]),
            vec![("登録なし".to_string(), "__none__".to_string())]
        );
        let long = "あ".repeat(150);
        let options = delete_options(&[long]);
        assert_eq!(options[0].0.chars().count(), 100);
        assert_eq!(options[0].0, options[0].1);
        let many: Vec<String> = (0..30).map(|i| format!("w{i}")).collect();
        assert_eq!(delete_options(&many).len(), 25);
        assert!(is_none_selection("__none__"));
        assert!(!is_none_selection("ガッ"));
    }

    #[test]
    fn permission_rules() {
        assert_eq!(
            permission_options("admin"),
            [
                ("管理者のみ", "admin", true),
                ("ギルド内の全ユーザー", "everyone", false)
            ]
        );
        assert!(permission_options("everyone")[1].2);
        assert!(can_operate("everyone", false));
        assert!(can_operate("admin", true));
        assert!(!can_operate("admin", false));
    }

    #[test]
    fn head_and_accent() {
        assert!(panel_head(None).contains("（5秒まで・ギルドあたり10個）"));
        assert!(panel_head(Some("更新しました")).starts_with("更新しました\n\n## 🎤"));
        assert_eq!(ACCENT_COLOUR, 0xF1C40F);
        assert_eq!(MAX_TRIGGERS, 10);
    }
}
