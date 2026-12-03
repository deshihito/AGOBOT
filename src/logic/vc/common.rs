//! VC 共通の選択肢テーブル・ジャンル定義・経過時間整形の純粋ロジック。
//! 元: core/vc/common.py の CONNECTION_ACTIONS / STUDIO_FEATURES /
//! STUDIO_ACTIONS / EFFECT_ACTIONS / COMMUNITY_NETWORKS / COMMUNITY_ACTIONS /
//! VOICE_GENRES / VOICE_ACTIONS_BY_GENRE / VC_GENRE_ALIASES /
//! vc_genre_for_action / GVC_ROOM_FORMS / GVC_ROOM_ACTIONS /
//! LAZY_EXTENSIONS / COGS / format_elapsed
//!
//! 対象外: VOICE_TRIGGER_AVAILABLE（encodec/torch の import 可否という
//! 実行環境の状態）と、それに依存する重い依存の読み込み。
//!
//! Python 版との差分:
//! - app_commands.Choice の列は (name, value) の組で保持する。
//! - GVC_ROOM_FORMS のフィールドは (キー, ラベル, 最大文字数, 必須, 初期値)。

/// (表示名, 値) の選択肢。
pub type Choice = (&'static str, &'static str);

pub const CONNECTION_ACTIONS: &[Choice] =
    &[("参加", "join"), ("退出", "leave"), ("状態", "status")];

pub const STUDIO_FEATURES: &[Choice] = &[
    ("録音", "record"),
    ("やまびこ", "echo"),
    ("文字起こし", "transcribe"),
    ("カラオケ", "karaoke"),
];

pub const STUDIO_ACTIONS: &[Choice] = &[
    ("開始", "start"),
    ("停止/終了", "stop"),
    ("状態", "status"),
    ("音程解析", "pitch"),
    ("遅延変更", "delay"),
    ("採点", "score"),
];

pub const EFFECT_ACTIONS: &[Choice] = &[
    ("開始", "start"),
    ("停止", "stop"),
    ("状態/設定変更", "status"),
];

pub const COMMUNITY_NETWORKS: &[Choice] = &[("ランダム通話", "match"), ("グローバルVC", "global")];

pub const COMMUNITY_ACTIONS: &[Choice] = &[("開始/参加", "start"), ("終了/退出", "stop")];

/// ジャンル: (キー, ラベル, 説明)。説明はラベルや配下の機能名から
/// 読み取れない情報がある場合だけ書く（空文字 = 説明なし）。
pub const VOICE_GENRES: &[(&str, &str, &str)] = &[
    ("connection", "VC接続", ""),
    ("music", "音楽", ""),
    ("tts", "読み上げ", "VOICEVOXによるテキスト読み上げ"),
    ("studio", "録音・音声制作", ""),
    ("effects", "音声加工", "ボイスチェンジャー"),
    ("trigger", "音声トリガー", ""),
    ("gvc_rooms", "グローバルVC", ""),
];

/// ジャンルキー → そのジャンルの (ラベル, アクション値) 一覧。
/// 並びは Python の dict の挿入順そのまま。
pub const VOICE_ACTIONS_BY_GENRE: &[(&str, &[Choice])] = &[
    (
        "connection",
        &[("参加", "join"), ("退出", "leave"), ("状態", "status")],
    ),
    (
        "music",
        &[
            ("音楽操作パネル", "music_panel"),
            ("プレイリスト管理", "music_playlist"),
            ("立体音響設定", "music_spatial"),
            ("自動再生・再生履歴管理", "music_autoplay"),
            ("キュー表示", "music_queue"),
            ("楽曲検索・追加", "music_search"),
            ("音声ファイルID一覧", "music_files"),
            ("ラジオ", "radio_panel"),
        ],
    ),
    (
        "studio",
        &[
            ("録音: 開始", "record_start"),
            ("録音: 停止", "record_stop"),
            ("録音: 状態", "record_status"),
            ("録音: 音程解析", "record_pitch"),
            ("やまびこ: 開始", "echo_start"),
            ("やまびこ: 停止", "echo_stop"),
            ("やまびこ: 状態", "echo_status"),
            ("やまびこ: 遅延変更", "echo_delay"),
            ("文字起こし: 開始", "transcribe_start"),
            ("文字起こし: 停止", "transcribe_stop"),
            ("カラオケ: 開始", "karaoke_start"),
            ("カラオケ: 停止", "karaoke_stop"),
            ("カラオケ: 採点", "karaoke_score"),
        ],
    ),
    (
        "effects",
        &[
            ("開始", "changer_start"),
            ("停止", "changer_stop"),
            ("状態/設定", "changer_status"),
        ],
    ),
    (
        "gvc_rooms",
        &[
            ("グローバルVC: 開始/参加", "global_start"),
            ("グローバルVC: 終了/退出", "global_stop"),
            ("ルーム一覧（参加ボタン付き）", "gvc_room_list"),
            ("メンバー確認", "gvc_members"),
            ("ルーム作成", "gvc_room_create"),
            ("常設ルームのテーマ変更", "gvc_room_theme"),
            ("ルーム情報", "gvc_room_info"),
            ("ルーム削除", "gvc_room_delete"),
            ("言語設定", "gvc_lang_setting"),
            ("グロチャ: 接続（このチャンネル）", "gvc_chat_connect"),
            (
                "グロチャ: 接続解除（このチャンネル）",
                "gvc_chat_disconnect",
            ),
            ("グロチャ自動接続設定", "gvc_auto_connect"),
            // 導線最適化 U3: ランダム通話もグローバルVCの入口に一本化
            ("ランダム通話: 開始/参加", "match_start"),
            ("ランダム通話: 終了/退出", "match_stop"),
        ],
    ),
    (
        "tts",
        &[
            ("読み上げ: 開始（このチャンネルを読む）", "tts_start"),
            ("読み上げ: 停止", "tts_stop"),
            ("読み上げ: 話者・ピッチ・話速の設定", "tts_config"),
            ("読み上げ: 1回だけ読む", "tts_say"),
        ],
    ),
    (
        "trigger",
        &[
            (
                "トリガー登録（このチャンネルの音声から選ぶ）",
                "trigger_register",
            ),
            ("トリガー一覧・削除", "trigger_panel"),
        ],
    ),
];

/// ジャンルのアクション一覧を返す。
pub fn actions_of_genre(genre: &str) -> Option<&'static [Choice]> {
    VOICE_ACTIONS_BY_GENRE
        .iter()
        .find(|(key, _)| *key == genre)
        .map(|(_, items)| *items)
}

/// 旧バージョンで保存されたショートカットを新しいジャンルへ移行する対応表。
/// "community" は gvc_rooms へ吸収された。
pub const VC_GENRE_ALIASES: &[(&str, &str)] = &[("community", "gvc_rooms")];

/// ジャンル名にエイリアスを適用する（Python の
/// `VC_GENRE_ALIASES.get(genre, genre)`）。
pub fn resolve_genre_alias(genre: &str) -> &str {
    VC_GENRE_ALIASES
        .iter()
        .find(|(key, _)| *key == genre)
        .map(|(_, value)| *value)
        .unwrap_or(genre)
}

/// アクション値が属する現行ジャンルを返す（旧ジャンルで保存された
/// ショートカットを開くときの再導出用）。
pub fn vc_genre_for_action(value: &str) -> Option<&'static str> {
    for (genre, items) in VOICE_ACTIONS_BY_GENRE {
        if items.iter().any(|(_, item_value)| *item_value == value) {
            return Some(genre);
        }
    }
    None
}

/// GVC ルーム操作の入力フォームのフィールド:
/// (キー, ラベル, 最大文字数, 必須, 初期値)。
pub type RoomFormField = (&'static str, &'static str, u32, bool, &'static str);

/// アクション値 → (フォームのタイトル, フィールド一覧)。
pub const GVC_ROOM_FORMS: &[(&str, &str, &[RoomFormField])] = &[
    (
        "gvc_room_create",
        "グローバルVCルームを作成",
        &[
            ("name", "ルーム名", 100, true, ""),
            ("max", "最大参加サーバー数（0=無制限）", 4, false, "0"),
            ("password", "パスワード（入力すると非公開）", 100, false, ""),
            ("desc", "説明（任意）", 200, false, ""),
            ("theme", "テーマ（任意・空欄でテーマなし）", 100, false, ""),
        ],
    ),
    // 常設ルームの作成はジャンル（パネル）に置かず、!gvcperm コマンドだけから行う。
    (
        "gvc_room_theme",
        "常設ルームのテーマ変更（Bot管理者用）",
        &[
            ("name", "ルーム名", 100, true, ""),
            (
                "theme",
                "テーマ（「自動」で日替わり・「なし」でテーマなし）",
                100,
                true,
                "",
            ),
        ],
    ),
    (
        "gvc_room_info",
        "ルーム情報を表示",
        &[("name", "ルーム名", 100, true, "")],
    ),
    (
        "gvc_room_delete",
        "ルームを削除",
        &[("name", "ルーム名", 100, true, "")],
    ),
    (
        "gvc_lang_setting",
        "GVCの表示言語",
        &[("lang", "表示言語", 10, false, "")],
    ),
    (
        "gvc_chat_connect",
        "グロチャに接続（このチャンネル）",
        &[
            ("name", "ルーム名", 100, true, ""),
            ("password", "パスワード（非公開ルームのみ）", 100, false, ""),
        ],
    ),
    // ルーム名だけ聞き、切り替え自体はトグル View（作成者だけ操作可）で行う。
    (
        "gvc_auto_connect",
        "グロチャ自動接続設定",
        &[("name", "ルーム名", 100, true, "")],
    ),
];

/// アクションの入力フォーム定義を返す。
pub fn gvc_room_form(action: &str) -> Option<(&'static str, &'static [RoomFormField])> {
    GVC_ROOM_FORMS
        .iter()
        .find(|(key, _, _)| *key == action)
        .map(|(_, title, fields)| (*title, *fields))
}

/// 入力なしでパネルから直接実行できる操作も含む、GVC ルーム操作の集合。
pub fn is_gvc_room_action(value: &str) -> bool {
    matches!(
        value,
        "gvc_room_list" | "gvc_members" | "gvc_chat_disconnect"
    ) || gvc_room_form(value).is_some()
}

/// 起動時のロード一覧に漏れていても、初回利用時に読み込み直せる拡張
/// （機能キー -> モジュール名）。
pub const LAZY_EXTENSIONS: &[(&str, &str)] = &[
    ("transcribe", "vc"), // cogs/vc.py（VC統合入口）
    ("radio", "vc"),
];

/// 機能キー → Cog クラス名。
pub const COGS: &[(&str, &str)] = &[
    ("music", "VoiceCog"),
    ("record", "RecordingCog"),
    ("transcribe", "TranscriptionCog"),
    ("karaoke", "KaraokeCog"),
    ("changer", "VoiceChangerCog"),
    ("match", "SaitoRelay"),
    ("global", "GlobalVCCog"),
    ("tts", "TTSCog"),
    ("radio", "RadioCog"),
];

/// 機能キーに対応する Cog クラス名を返す。
pub fn cog_name(key: &str) -> Option<&'static str> {
    COGS.iter().find(|(k, _)| *k == key).map(|(_, name)| *name)
}

/// 経過秒数を「○時間○分」「○分○秒」「○秒」に整形する。
/// Python の `max(0, int(seconds))`（0方向への切り捨て→負は 0）と同じ。
pub fn format_elapsed(seconds: f64) -> String {
    let seconds = (seconds as i64).max(0);
    let hours = seconds / 3600;
    let rest = seconds % 3600;
    let minutes = rest / 60;
    let secs = rest % 60;
    if hours > 0 {
        format!("{hours}時間{minutes}分")
    } else if minutes > 0 {
        format!("{minutes}分{secs}秒")
    } else {
        format!("{secs}秒")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // オラクル: Python 原本 common.py を AST 抽出して実行した実測値。
    #[test]
    fn elapsed_formatting_matches_python() {
        let cases: &[(f64, &str)] = &[
            (0.0, "0秒"),
            (1.0, "1秒"),
            (59.0, "59秒"),
            (60.0, "1分0秒"),
            (61.0, "1分1秒"),
            (599.0, "9分59秒"),
            (3600.0, "1時間0分"),
            (3661.0, "1時間1分"),
            (7200.0, "2時間0分"),
            (90061.0, "25時間1分"),
            (-5.0, "0秒"),
            (59.9, "59秒"),
            (3600.7, "1時間0分"),
        ];
        for (input, expected) in cases {
            assert_eq!(&format_elapsed(*input), expected, "input={input}");
        }
    }

    #[test]
    fn genre_for_action_matches_python() {
        let cases: &[(&str, Option<&str>)] = &[
            ("join", Some("connection")),
            ("music_panel", Some("music")),
            ("radio_panel", Some("music")),
            ("record_start", Some("studio")),
            ("echo_delay", Some("studio")),
            ("transcribe_start", Some("studio")),
            ("karaoke_score", Some("studio")),
            ("changer_start", Some("effects")),
            ("global_start", Some("gvc_rooms")),
            ("gvc_room_list", Some("gvc_rooms")),
            ("match_start", Some("gvc_rooms")),
            ("tts_say", Some("tts")),
            ("trigger_register", Some("trigger")),
            ("nonexistent", None),
            ("community", None),
        ];
        for (value, expected) in cases {
            assert_eq!(vc_genre_for_action(value), *expected, "value={value}");
        }
    }

    #[test]
    fn genre_tables_shape() {
        // Python 実測のジャンル別件数。
        let counts: &[(&str, usize)] = &[
            ("connection", 3),
            ("music", 8),
            ("studio", 13),
            ("effects", 3),
            ("gvc_rooms", 14),
            ("tts", 4),
            ("trigger", 2),
        ];
        for (genre, count) in counts {
            assert_eq!(actions_of_genre(genre).map(<[_]>::len), Some(*count));
        }
        assert_eq!(VOICE_GENRES.len(), 7);
        assert_eq!(resolve_genre_alias("community"), "gvc_rooms");
        assert_eq!(resolve_genre_alias("music"), "music");
    }

    #[test]
    fn gvc_room_actions_and_forms() {
        // Python 実測の GVC_ROOM_ACTIONS（フォーム分＋直接実行分）。
        for value in [
            "gvc_room_list",
            "gvc_members",
            "gvc_chat_disconnect",
            "gvc_room_create",
            "gvc_room_theme",
            "gvc_room_info",
            "gvc_room_delete",
            "gvc_lang_setting",
            "gvc_chat_connect",
            "gvc_auto_connect",
        ] {
            assert!(is_gvc_room_action(value), "{value}");
        }
        assert!(!is_gvc_room_action("join"));
        let (title, fields) = gvc_room_form("gvc_room_create").unwrap();
        assert_eq!(title, "グローバルVCルームを作成");
        assert_eq!(fields.len(), 5);
        assert_eq!(
            fields[1],
            ("max", "最大参加サーバー数（0=無制限）", 4, false, "0")
        );
        assert!(gvc_room_form("gvc_room_list").is_none());
        assert_eq!(cog_name("match"), Some("SaitoRelay"));
        assert_eq!(cog_name("nope"), None);
    }
}
