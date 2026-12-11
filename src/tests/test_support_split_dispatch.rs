//! 機能数再編（support 55→81）の dispatch・preset・互換の固定テスト。

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_support_split_dispatch.py:4:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support_split_dispatch.py:5:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_support_split_dispatch.py:7:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, SUPPORT_GENRES, SupportCog (tests/test_support_split_dispatch.py:13:0)

// UNIMPLEMENTED: return type of `make_interaction` cannot be determined uniquely from its return statements (tests/test_support_split_dispatch.py:30:0)

// UNIMPLEMENTED: function `make_cog` has unannotated parameter(s): cogs (tests/test_support_split_dispatch.py:46:0)

// UNIMPLEMENTED: class RegistryShapeTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:51:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support_split_dispatch.py:81:0)

// UNIMPLEMENTED: class PresetUnitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_support_split_dispatch.py:200:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    let mut NEW_VALUES = std::collections::HashSet::from([
        "bumprta_bump".to_string(),
        "bumprta_up".to_string(),
        "bumprta_vote".to_string(),
        "bumprta_takasumi".to_string(),
        "bumprta_dicoall".to_string(),
        "bumprta_dcafe".to_string(),
        "bumprta_sharkbot".to_string(),
        "bumprta_settings".to_string(),
        "sns_youtube".to_string(),
        "sns_x".to_string(),
        "sns_github".to_string(),
        "sns_rss".to_string(),
        "sns_youtube_live".to_string(),
        "bot_fixer_bots".to_string(),
        "bot_fixer_rates".to_string(),
        "muted_settings".to_string(),
        "ticket_types".to_string(),
        "ticket_transcript".to_string(),
        "ticket_assign".to_string(),
        "auth_questions".to_string(),
        "assist_reminder".to_string(),
        "assist_goodbye".to_string(),
        "globalchat_mod".to_string(),
        "tempvoice_panel".to_string(),
        "assist_embed_templates".to_string(),
        "assist_warning_escalation".to_string(),
        "assist_application_review".to_string(),
        "assist_events_link".to_string(),
        "levelup_card_theme".to_string(),
        "binjou_custom".to_string(),
        "quest_manual".to_string(),
        "news_notify".to_string(),
        "sokunuke_settings".to_string(),
        "worldbox_link".to_string(),
        "commentgacha".to_string(),
    ]);
    let mut REMOVED_VALUES = std::collections::HashSet::from([
        "bumprta_status".to_string(),
        "bumprta_on".to_string(),
        "bumprta_off".to_string(),
        "bumprta_role".to_string(),
        "sns_notify".to_string(),
        "sokunuke_status".to_string(),
        "sokunuke_on".to_string(),
        "sokunuke_off".to_string(),
        "sokunuke_vc_on".to_string(),
        "sokunuke_vc_off".to_string(),
    ]);
    unittest.main();
}
