//! VC パネル（VoiceHub）の振り分けとパネル状態解決の純粋ロジック。
//! 元: core/vc/hub.py の VoiceHub.VOICE_ACTIONS / voice_studio の
//! 検証表 / dispatch_voice_action の振り分け順 / VoicePanelView.__init__
//! のジャンル解決 / status_embed のフィールド組み立て
//!
//! 対象外: 各 cog の `_xxx_impl` 呼び出し、View/Modal の構築、
//! コマンド制限ガードと利用履歴の記録（入口の副作用）。
//!
//! Python 版との差分:
//! - 振り分け結果は Route 列挙型で返す（実際の呼び出しは配線側）。
//! - status は Embed ではなくフィールドの組で返す。

use super::common::{actions_of_genre, resolve_genre_alias, vc_genre_for_action, Choice};
use super::voice_session::{feature_label, stop_hint};

/// /vc コマンドのアクション選択肢（VoiceHub.VOICE_ACTIONS）。
pub const VOICE_ACTIONS: &[Choice] = &[
    ("VC参加", "join"),
    ("VC退出", "leave"),
    ("VC状態", "status"),
    ("音楽操作パネル", "music_panel"),
    ("ラジオ", "radio_panel"),
    ("録音: 開始", "record_start"),
    ("録音: 停止", "record_stop"),
    ("録音: 状態", "record_status"),
    ("録音: 音程解析", "record_pitch"),
    ("やまびこ: 開始", "echo_start"),
    ("やまびこ: 停止", "echo_stop"),
    ("やまびこ: 遅延変更", "echo_delay"),
    ("文字起こし: 開始", "transcribe_start"),
    ("文字起こし: 停止", "transcribe_stop"),
    ("カラオケ: 開始", "karaoke_start"),
    ("カラオケ: 停止", "karaoke_stop"),
    ("カラオケ: 採点", "karaoke_score"),
    ("ボイスチェンジャー: 開始", "changer_start"),
    ("ボイスチェンジャー: 停止", "changer_stop"),
    ("ボイスチェンジャー: 状態/設定", "changer_status"),
    ("ランダム通話: 開始/参加", "match_start"),
    ("ランダム通話: 終了/退出", "match_stop"),
    ("グローバルVC: 開始/参加", "global_start"),
    ("グローバルVC: 終了/退出", "global_stop"),
];

/// voice_studio の「機能 × 操作」検証表。
pub fn is_valid_studio_action(feature: &str, action: &str) -> bool {
    let valid: &[&str] = match feature {
        "record" => &["start", "stop", "status", "pitch"],
        "echo" => &["start", "stop", "delay", "status"],
        "transcribe" => &["start", "stop"],
        "karaoke" => &["start", "stop", "score"],
        _ => return false,
    };
    valid.contains(&action)
}

/// voice_studio が実際に呼ぶ cog のキー（echo は record cog が担当）。
pub fn studio_cog_key(feature: &str) -> &str {
    if feature == "echo" {
        "record"
    } else {
        feature
    }
}

/// dispatch_voice_action の振り分け結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    MusicPanel,
    RadioPanel,
    /// キーワードを聞くモーダルを出す。
    MusicSearch,
    /// 音楽パネル本体に同居する各機能（music_playlist 等、値そのまま）。
    MusicSub(String),
    /// GVC ルーム操作（値は GVC_ROOM_ACTIONS のいずれか）。
    GvcRoom(String),
    /// join / leave / status。
    Connection(String),
    Studio {
        feature: String,
        action: String,
    },
    Tts(String),
    Changer(String),
    Trigger(String),
    /// ランダム通話 / グローバルVC（キーと操作）。
    Community {
        network: String,
        action: String,
    },
    /// 「この操作は利用できません。」
    Invalid,
}

/// アクション値を dispatch_voice_action と同じ順序で振り分ける。
pub fn dispatch_route(value: &str) -> Route {
    match value {
        "music_panel" => return Route::MusicPanel,
        "radio_panel" => return Route::RadioPanel,
        "music_search" => return Route::MusicSearch,
        "music_playlist" | "music_spatial" | "music_autoplay" | "music_queue" | "music_files" => {
            return Route::MusicSub(value.to_string())
        }
        _ => {}
    }
    if super::common::is_gvc_room_action(value) {
        return Route::GvcRoom(value.to_string());
    }
    if matches!(value, "join" | "leave" | "status") {
        return Route::Connection(value.to_string());
    }
    let Some((key, operation)) = value.rsplit_once('_') else {
        return Route::Invalid;
    };
    match key {
        "record" | "echo" | "transcribe" | "karaoke" => Route::Studio {
            feature: key.to_string(),
            action: operation.to_string(),
        },
        "tts" => Route::Tts(operation.to_string()),
        "changer" => Route::Changer(operation.to_string()),
        "trigger" => Route::Trigger(operation.to_string()),
        _ => Route::Community {
            network: key.to_string(),
            action: operation.to_string(),
        },
    }
}

/// voice_community の操作変換: ランダム通話は start/stop、
/// グローバルVC は join/leave へ寄せる（start 以外は終了側）。
pub fn community_mapped_action(network: &str, action: &str) -> &'static str {
    if network == "match" {
        if action == "start" {
            "start"
        } else {
            "stop"
        }
    } else if action == "start" {
        "join"
    } else {
        "leave"
    }
}

/// パネルの初期状態（VoicePanelView.__init__ のジャンル解決）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelState {
    pub genre: Option<String>,
    pub action: Option<String>,
}

/// 保存済みショートカットとジャンル引数から、パネルが最初に開く
/// ジャンル/アクションを決める。
///
/// - ジャンルは引数優先、無ければ保存値。どちらにもエイリアスを適用する。
/// - 保存アクションが現行の別ジャンルへ移っていたら、ジャンルを
///   アクションから再導出する（導線最適化 U3）。
pub fn resolve_panel_state(
    genre_arg: Option<&str>,
    saved_genre: Option<&str>,
    saved_action: Option<&str>,
) -> PanelState {
    // Python の `genre or saved_genre`（空文字も未指定扱い）。
    let picked = match genre_arg {
        Some(g) if !g.is_empty() => Some(g),
        _ => saved_genre.filter(|g| !g.is_empty()),
    };
    let mut genre: Option<String> = picked.map(|g| resolve_genre_alias(g).to_string());
    let action: Option<String> = saved_action.map(str::to_string);
    if let Some(action_value) = &action {
        if let Some(current) = vc_genre_for_action(action_value) {
            let genre_ok = match &genre {
                Some(g) => actions_of_genre(g)
                    .map(|items| items.iter().any(|(_, v)| v == action_value))
                    .unwrap_or(false),
                None => false,
            };
            if !genre_ok {
                genre = Some(current.to_string());
            }
        }
    }
    PanelState { genre, action }
}

/// ジャンル選択肢の説明文（「○個の機能」）。
pub fn genre_option_description(genre: &str) -> Option<String> {
    actions_of_genre(genre).map(|items| format!("{}個の機能", items.len()))
}

/// status_embed の「機能を個別に停止」フィールドの文面。
/// 稼働中の機能（持ち主→リース順）ごとに 1 行。
pub fn status_stop_hints(active_features: &[&str]) -> String {
    active_features
        .iter()
        .map(|f| format!("{}: `{}`", feature_label(f), stop_hint(f)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// status_embed の「機能」フィールドの文面。
pub fn status_feature_labels(active_features: &[&str]) -> String {
    active_features
        .iter()
        .map(|f| feature_label(f))
        .collect::<Vec<_>>()
        .join("、")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_actions_table() {
        assert_eq!(VOICE_ACTIONS.len(), 24);
        assert_eq!(VOICE_ACTIONS[0], ("VC参加", "join"));
        assert_eq!(
            VOICE_ACTIONS[23],
            ("グローバルVC: 終了/退出", "global_stop")
        );
    }

    #[test]
    fn studio_validation() {
        assert!(is_valid_studio_action("record", "pitch"));
        assert!(!is_valid_studio_action("record", "delay"));
        assert!(is_valid_studio_action("echo", "delay"));
        assert!(!is_valid_studio_action("transcribe", "score"));
        assert!(is_valid_studio_action("karaoke", "score"));
        assert!(!is_valid_studio_action("music", "start"));
        assert_eq!(studio_cog_key("echo"), "record");
        assert_eq!(studio_cog_key("karaoke"), "karaoke");
    }

    #[test]
    fn dispatch_routes() {
        assert_eq!(dispatch_route("music_panel"), Route::MusicPanel);
        assert_eq!(dispatch_route("radio_panel"), Route::RadioPanel);
        assert_eq!(dispatch_route("music_search"), Route::MusicSearch);
        assert_eq!(
            dispatch_route("music_queue"),
            Route::MusicSub("music_queue".into())
        );
        assert_eq!(
            dispatch_route("gvc_room_info"),
            Route::GvcRoom("gvc_room_info".into())
        );
        assert_eq!(dispatch_route("join"), Route::Connection("join".into()));
        assert_eq!(
            dispatch_route("echo_delay"),
            Route::Studio {
                feature: "echo".into(),
                action: "delay".into()
            }
        );
        assert_eq!(
            dispatch_route("record_pitch"),
            Route::Studio {
                feature: "record".into(),
                action: "pitch".into()
            }
        );
        assert_eq!(dispatch_route("tts_config"), Route::Tts("config".into()));
        assert_eq!(
            dispatch_route("changer_status"),
            Route::Changer("status".into())
        );
        assert_eq!(
            dispatch_route("trigger_register"),
            Route::Trigger("register".into())
        );
        assert_eq!(
            dispatch_route("global_start"),
            Route::Community {
                network: "global".into(),
                action: "start".into()
            }
        );
        assert_eq!(
            dispatch_route("match_stop"),
            Route::Community {
                network: "match".into(),
                action: "stop".into()
            }
        );
        // "_" が無い値と、未知の接頭辞の扱い。
        assert_eq!(dispatch_route("bogus"), Route::Invalid);
        assert_eq!(
            dispatch_route("foo_bar"),
            Route::Community {
                network: "foo".into(),
                action: "bar".into()
            }
        );
        // rsplit: 最後の "_" で割る。
        assert_eq!(
            dispatch_route("transcribe_start"),
            Route::Studio {
                feature: "transcribe".into(),
                action: "start".into()
            }
        );
    }

    #[test]
    fn community_mapping() {
        assert_eq!(community_mapped_action("match", "start"), "start");
        assert_eq!(community_mapped_action("match", "stop"), "stop");
        assert_eq!(community_mapped_action("match", "other"), "stop");
        assert_eq!(community_mapped_action("global", "start"), "join");
        assert_eq!(community_mapped_action("global", "stop"), "leave");
    }

    #[test]
    fn panel_state_resolution() {
        // 引数も保存も無し。
        assert_eq!(
            resolve_panel_state(None, None, None),
            PanelState {
                genre: None,
                action: None
            }
        );
        // 旧ジャンル community は gvc_rooms へ。
        assert_eq!(
            resolve_panel_state(None, Some("community"), None)
                .genre
                .as_deref(),
            Some("gvc_rooms")
        );
        // 引数が優先される。
        assert_eq!(
            resolve_panel_state(Some("music"), Some("studio"), None)
                .genre
                .as_deref(),
            Some("music")
        );
        // 保存アクションが別ジャンルへ移っていたら再導出する。
        let state = resolve_panel_state(None, Some("community"), Some("match_start"));
        assert_eq!(state.genre.as_deref(), Some("gvc_rooms"));
        assert_eq!(state.action.as_deref(), Some("match_start"));
        // 保存ジャンル内にアクションがある場合はそのまま。
        let state = resolve_panel_state(None, Some("studio"), Some("echo_delay"));
        assert_eq!(state.genre.as_deref(), Some("studio"));
        // ジャンル未保存でもアクションから導出する。
        let state = resolve_panel_state(None, None, Some("tts_say"));
        assert_eq!(state.genre.as_deref(), Some("tts"));
    }

    #[test]
    fn status_texts() {
        assert_eq!(
            genre_option_description("music").as_deref(),
            Some("8個の機能")
        );
        assert_eq!(genre_option_description("nope"), None);
        assert_eq!(
            status_stop_hints(&["music", "radio"]),
            "音楽再生: `/vc の音楽操作パネルから停止`\nラジオ: `/vc のラジオパネルから停止`"
        );
        assert_eq!(
            status_feature_labels(&["music", "radio"]),
            "音楽再生、ラジオ"
        );
    }
}
