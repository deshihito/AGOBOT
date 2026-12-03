//! アクションレジストリ: AGO BOT の全機能（アクション）定義の単一の真実。
//! 元: core/general/action_registry.py
//!
//! ここでは次を移植する:
//! - ParamSpec / ActionSpec の生成時検証（__post_init__ 相当）
//! - make_action（AI tools 向け risk / surfaces の単一規則）
//! - ActionRegistry（重複登録エラー・root/surface 別抽出）
//! - ルート別ビルダ（general / vc / game / support / help）
//! - build_shortcut_roots（SHORTCUT_ROOTS と同形状の生成）
//!
//! ParamSpec / ActionSpec / ParamValue の型と validate_params /
//! convert_param_input は quick.rs 側に移植済みのため、ここでは
//! それらを再利用する（型の二重定義はしない）。
//!
//! Python 版との差分:
//! - ActionSpec に executor フィールドは無い（quick.rs の型に合わせた。
//!   Python 版の既定値は "" で、ロジック側では未使用）。
//! - by_id は KeyError の代わりに Option を返す。
//! - support ビルダのサーバーアシスト説明文は discover_features() の
//!   実行結果を引数（assist_descriptions）で受ける形にした。
//! - default_action_specs / default_registry は cogs 側の正リスト
//!   （SUPPORT_ACTIONS 等、support 側の移植が前提）に依存するため、
//!   ここでは general 分の default_general_specs だけを用意する。

use std::collections::BTreeMap;

use super::common::{GENERAL_ACTIONS, GENERAL_GENRES};
use super::quick::{ActionSpec, ParamSpec, ParamValue};

pub const PARAM_TYPES: &[&str] = &[
    "text", "int", "number", "bool", "choice", "member", "user", "channel", "role", "duration",
];
pub const SURFACE_NAMES: &[&str] = &["panel", "shortcut", "aitools", "palette"];
pub const RISK_LEVELS: &[&str] = &["safe", "confirm", "blocked"];

pub const ROOT_ORDER: &[&str] = &["general", "vc", "game", "support", "help"];

/// ルートの表示名（ROOT_LABELS）。
pub fn root_label(root: &str) -> Option<&'static str> {
    match root {
        "general" => Some("/general"),
        "vc" => Some("/vc"),
        "game" => Some("/game"),
        "support" => Some("/support"),
        "help" => Some("/help"),
        _ => None,
    }
}

/// 全 surfaces（ALL_SURFACES）。
pub fn all_surfaces() -> Vec<String> {
    SURFACE_NAMES.iter().map(|s| s.to_string()).collect()
}

/// AI tools の代理実行対象外（旧 core/ai_tools_router.BLOCKED_ACTIONS と
/// 同じ集合）。権限操作、削除・送金系、個人設定の変更、録音・文字起こし
/// 開始（プライバシー）は明示操作に限定する。
pub const AI_BLOCKED_IDS: &[&str] = &[
    "general:pay",
    "general:token_buy",
    "general:token_sell",
    "general:item_buy",
    "general:item_use",
    "general:box_open",
    "general:machine_buy",
    "general:workshop_claim",
    "general:craft",
    "general:mining",
    "general:lottery_buy",
    "general:steal",
    "general:slot",
    "general:double",
    "general:blackjack",
    "general:dice",
    "general:bj_duel",
    "general:daily_report",
    "general:gacha",
    "general:fujo_register",
    "general:fujo_freeze",
    "general:fujo_panic_disable",
    "general:shortcut_manage",
    "general:ai_default",
    "general:reasoning_default",
    "general:optout_settings",
    "general:translation_settings",
    "general:zeta_reset",
    "general:status",
    "general:miq_settings",
    "general:meme_create",
    "general:story54",
    "general:fast_html",
    "general:bg_cutout",
    "general:item_sell",
    "general:starter_claim",
    "general:daily_bonus_claim",
    "general:craft_commission",
    "general:miq_refuse",
    "general:miq_create",
    "general:ai_chat",
    "general:role_shop_manage",
    "general:gacha_party",
    "support:clear",
    "support:role_bulk",
    "support:muted",
    "support:ticket",
    "support:honeypot",
    "support:whisper",
    "support:binjou",
    "support:message_log",
    "support:moderation_log",
    "vc:record_start",
    "vc:transcribe_start",
];

/// メッセージ経由ショートカットでは実行しない集合。
/// ephemeral 前提の応答（個人設定パネル・残高/所持/自分のステータス等の
/// 個人情報表示）を公開送信に反転させないためのもの。
pub const MESSAGE_SHORTCUT_BLOCKED_IDS: &[&str] = &[
    "general:miq_settings",
    "general:ai_default",
    "general:reasoning_default",
    "general:translation_settings",
    "general:optout_settings",
    "general:exp_status",
    "general:status",
    "general:garden",
    "general:items",
    "general:workshop",
    "general:money_panel",
    "general:starter_claim",
    "general:daily_bonus_claim",
    "general:jailbreak",
    "general:miq_refuse",
    "general:fujo_status",
    "general:daily_report",
];

/// AI tools で「確認ビュー付きなら代理実行可」（risk="confirm"）とする集合。
pub const AI_CONFIRM_IDS: &[&str] = &[
    "vc:echo_start",
    "vc:karaoke_start",
    "vc:global_start",
    "vc:match_start",
    "vc:changer_start",
];

/// /support のうちショートカット候補へ入れるが AI tools の代理実行範囲
/// には広げない設定・モデレーション系パネルの値。
pub const SUPPORT_AI_EXCLUDED_VALUES: &[&str] = &[
    "sticky",
    "giveaway",
    "auth_panel",
    "role_panel",
    "language",
    "auto_react",
    "sns_notify",
    "quest_notify",
    "levelup_notify",
    "voice_trigger",
    "vc_auto_start",
    "globalchat",
    "bot_fixer",
    "sokunuke_settings",
    "person_analysis",
    "server_analytics",
    "bumprta_settings",
    "sns_youtube",
    "sns_x",
    "sns_github",
    "sns_rss",
    "sns_youtube_live",
    "earthquake",
    "bot_fixer_bots",
    "bot_fixer_rates",
    "muted_settings",
    "ticket_types",
    "ticket_transcript",
    "ticket_assign",
    "auth_questions",
    "globalchat_mod",
    "worldbox_link",
    "tempvoice_panel",
    "levelup_card_theme",
    "binjou_custom",
    "quest_manual",
    "commentgacha",
];

// ---------------------------------------------------------------------------
// 生成時検証（__post_init__ 相当）
// ---------------------------------------------------------------------------

/// ParamSpec の整合性検証（Python 版 ParamSpec.__post_init__）。
pub fn validate_param_spec(param: &ParamSpec) -> Result<(), String> {
    let name = &param.name;
    if !PARAM_TYPES.contains(&param.param_type.as_str()) {
        return Err(format!(
            "ParamSpec '{name}': 未知の型 '{}'",
            param.param_type
        ));
    }
    let values: Vec<&str> = param.choices.iter().map(|(_, v)| v.as_str()).collect();
    let mut seen: Vec<&str> = Vec::new();
    for value in &values {
        if seen.contains(value) {
            return Err(format!("ParamSpec '{name}': choices の値が重複しています"));
        }
        seen.push(value);
    }
    if param.param_type == "choice" && param.choices.is_empty() {
        return Err(format!(
            "ParamSpec '{name}': choice 型には choices が必要です"
        ));
    }
    if !param.choices.is_empty() && param.param_type != "choice" {
        return Err(format!(
            "ParamSpec '{name}': choices は choice 型でのみ使えます"
        ));
    }
    if let (Some(min), Some(max)) = (param.min_value, param.max_value) {
        if min > max {
            return Err(format!(
                "ParamSpec '{name}': min_value が max_value を上回っています"
            ));
        }
    }
    if let Some(default) = &param.default {
        if param.param_type == "choice" {
            let ok = matches!(default, ParamValue::Text(text) if values.contains(&text.as_str()));
            if !ok {
                return Err(format!(
                    "ParamSpec '{name}': 既定値が choices に含まれていません"
                ));
            }
        }
        if matches!(param.param_type.as_str(), "int" | "number" | "duration") {
            let numeric = match default {
                ParamValue::Int(v) => Some(*v as f64),
                ParamValue::Number(v) => Some(*v),
                _ => None,
            };
            if let Some(value) = numeric {
                if let Some(min) = param.min_value {
                    if value < min {
                        return Err(format!("ParamSpec '{name}': 既定値が min_value 未満です"));
                    }
                }
                if let Some(max) = param.max_value {
                    if value > max {
                        return Err(format!(
                            "ParamSpec '{name}': 既定値が max_value を超えています"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// ActionSpec の整合性検証（Python 版 ActionSpec.__post_init__）。
pub fn validate_action_spec(spec: &ActionSpec) -> Result<(), String> {
    if spec.id != format!("{}:{}", spec.root, spec.value) {
        return Err(format!(
            "ActionSpec: id '{}' が root:value と一致しません",
            spec.id
        ));
    }
    if !RISK_LEVELS.contains(&spec.risk.as_str()) {
        return Err(format!(
            "ActionSpec '{}': 未知の risk '{}'",
            spec.id, spec.risk
        ));
    }
    let mut unknown: Vec<&str> = spec
        .surfaces
        .iter()
        .map(|s| s.as_str())
        .filter(|s| !SURFACE_NAMES.contains(s))
        .collect();
    if !unknown.is_empty() {
        unknown.sort();
        unknown.dedup();
        let rendered = unknown
            .iter()
            .map(|s| format!("'{s}'"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "ActionSpec '{}': 未知の surfaces [{}]",
            spec.id, rendered
        ));
    }
    if spec.surfaces.is_empty() {
        return Err(format!("ActionSpec '{}': surfaces が空です", spec.id));
    }
    let mut names: Vec<&str> = Vec::new();
    for param in &spec.params {
        if names.contains(&param.name.as_str()) {
            return Err(format!(
                "ActionSpec '{}': params の名前が重複しています",
                spec.id
            ));
        }
        names.push(param.name.as_str());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// make_action
// ---------------------------------------------------------------------------

/// make_action の任意引数（Python 版の **kwargs に対応）。
#[derive(Debug, Clone, Default)]
pub struct MakeActionOptions {
    pub description: String,
    pub keywords: Vec<String>,
    pub params: Vec<ParamSpec>,
    pub permission: Option<String>,
    pub risk: Option<String>,
    pub surfaces: Option<Vec<String>>,
}

/// id を root:value から組み立て、AI tools 向けの risk を単一の定義から
/// 付ける。blocked は surfaces から "aitools" も落とす。confirm は
/// surfaces を変えず risk だけを "confirm" にする。
/// 生成時に ParamSpec / ActionSpec の検証も行う（__post_init__ 相当）。
pub fn make_action(
    root: &str,
    value: &str,
    label: &str,
    genre: &str,
    genre_label: &str,
    options: MakeActionOptions,
) -> Result<ActionSpec, String> {
    for param in &options.params {
        validate_param_spec(param)?;
    }
    let action_id = format!("{root}:{value}");
    let mut risk = options.risk;
    let mut surfaces = options.surfaces;
    if AI_BLOCKED_IDS.contains(&action_id.as_str()) {
        if risk.is_none() {
            risk = Some("blocked".to_string());
        }
        let mut set = surfaces.unwrap_or_else(all_surfaces);
        set.retain(|s| s != "aitools");
        surfaces = Some(set);
    } else if AI_CONFIRM_IDS.contains(&action_id.as_str()) && risk.is_none() {
        risk = Some("confirm".to_string());
    }
    let spec = ActionSpec {
        id: action_id,
        root: root.to_string(),
        value: value.to_string(),
        label: label.to_string(),
        genre: genre.to_string(),
        genre_label: genre_label.to_string(),
        description: options.description,
        keywords: options.keywords,
        params: options.params,
        permission: options.permission,
        risk: risk.unwrap_or_else(|| "safe".to_string()),
        surfaces: surfaces.unwrap_or_else(all_surfaces),
    };
    validate_action_spec(&spec)?;
    Ok(spec)
}

// ---------------------------------------------------------------------------
// ActionRegistry
// ---------------------------------------------------------------------------

/// ActionSpec の集約。id の重複登録はエラーにする（黙って上書きしない）。
#[derive(Debug, Clone, Default)]
pub struct ActionRegistry {
    specs: Vec<ActionSpec>,
}

impl ActionRegistry {
    pub fn new(specs: Vec<ActionSpec>) -> Result<Self, String> {
        let mut registry = ActionRegistry { specs: Vec::new() };
        registry.register_many(specs)?;
        Ok(registry)
    }

    pub fn register(&mut self, spec: ActionSpec) -> Result<(), String> {
        if self.specs.iter().any(|s| s.id == spec.id) {
            return Err(format!("アクション id が重複しています: {}", spec.id));
        }
        self.specs.push(spec);
        Ok(())
    }

    pub fn register_many(&mut self, specs: Vec<ActionSpec>) -> Result<(), String> {
        for spec in specs {
            self.register(spec)?;
        }
        Ok(())
    }

    pub fn all(&self) -> &[ActionSpec] {
        &self.specs
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn contains(&self, action_id: &str) -> bool {
        self.specs.iter().any(|s| s.id == action_id)
    }

    /// id で引く（Python 版は KeyError。ここでは Option）。
    pub fn by_id(&self, action_id: &str) -> Option<&ActionSpec> {
        self.specs.iter().find(|s| s.id == action_id)
    }

    pub fn get(&self, action_id: &str) -> Option<&ActionSpec> {
        self.by_id(action_id)
    }

    pub fn by_root(&self, root: &str) -> Vec<&ActionSpec> {
        self.specs.iter().filter(|s| s.root == root).collect()
    }

    pub fn for_surface(&self, surface: &str) -> Vec<&ActionSpec> {
        self.specs
            .iter()
            .filter(|s| s.has_surface(surface))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// ルート別ビルダ（既存の正リストから導出する）
// ---------------------------------------------------------------------------

/// core/general/common.py の GENERAL_ACTIONS / GENERAL_GENRES から導出する。
pub fn build_general_actions(
    general_actions: &[(&str, &[(&str, &str)])],
    general_genres: &[(&str, (&str, &str))],
) -> Result<Vec<ActionSpec>, String> {
    let mut specs = Vec::new();
    for (genre, items) in general_actions {
        let (genre_label, genre_desc) = general_genres
            .iter()
            .find(|(value, _)| value == genre)
            .map(|(_, pair)| *pair)
            .unwrap_or(("", ""));
        for (label, value) in *items {
            let mut options = MakeActionOptions {
                description: genre_desc.to_string(),
                ..Default::default()
            };
            if *value == "shortcut_manage" {
                // ショートカット管理そのものはショートカット候補に入れない。
                options.surfaces = Some(vec!["panel".to_string()]);
            }
            if MESSAGE_SHORTCUT_BLOCKED_IDS.contains(&format!("general:{value}").as_str()) {
                // ephemeral 前提の個人向け応答は、ephemeral を捨てる
                // メッセージ経由ショートカットの候補に入れない。
                options.surfaces = Some(vec![
                    "panel".to_string(),
                    "palette".to_string(),
                    "aitools".to_string(),
                ]);
            }
            specs.push(make_action(
                "general",
                value,
                label,
                genre,
                genre_label,
                options,
            )?);
        }
    }
    Ok(specs)
}

/// general 分の既定スペック（common.rs の正リストから構築）。
pub fn default_general_specs() -> Result<Vec<ActionSpec>, String> {
    build_general_actions(GENERAL_ACTIONS, GENERAL_GENRES)
}

/// /vc のショートカット対象アクションの正リスト。
pub const VC_SHORTCUT_ACTIONS: &[(&str, &str)] = &[
    ("VC参加", "join"),
    ("VC退出", "leave"),
    ("VC状態", "status"),
    ("音楽操作パネル", "music_panel"),
    ("ラジオ", "radio_panel"),
    ("プレイリスト管理", "music_playlist"),
    ("立体音響設定", "music_spatial"),
    ("自動再生・再生履歴管理", "music_autoplay"),
    ("キュー表示", "music_queue"),
    ("楽曲検索・追加", "music_search"),
    ("音声ファイルID一覧", "music_files"),
    ("グロチャ自動接続設定", "gvc_auto_connect"),
    ("録音開始", "record_start"),
    ("録音停止", "record_stop"),
    ("やまびこ開始", "echo_start"),
    ("やまびこ停止", "echo_stop"),
    ("文字起こし開始", "transcribe_start"),
    ("文字起こし停止", "transcribe_stop"),
    ("カラオケ開始", "karaoke_start"),
    ("カラオケ停止", "karaoke_stop"),
    ("ランダム通話開始", "match_start"),
    ("ランダム通話終了", "match_stop"),
    ("グローバルVC開始", "global_start"),
    ("グローバルVC終了", "global_stop"),
    ("録音状態", "record_status"),
    ("録音音程解析", "record_pitch"),
    ("やまびこ状態", "echo_status"),
    ("カラオケ採点", "karaoke_score"),
    ("ボイスチェンジャー開始", "changer_start"),
    ("ボイスチェンジャー停止", "changer_stop"),
    ("ボイスチェンジャー状態", "changer_status"),
    ("グローバルVCルーム一覧", "gvc_room_list"),
    ("メンバー確認", "gvc_members"),
    ("グロチャ接続解除", "gvc_chat_disconnect"),
    ("グローバルVC言語設定", "gvc_lang_setting"),
    ("読み上げ停止", "tts_stop"),
    ("音声トリガー一覧・削除", "trigger_panel"),
    ("グローバルVCルーム作成", "gvc_room_create"),
    ("グローバルVC常設ルームテーマ変更", "gvc_room_theme"),
    ("グローバルVCルーム情報", "gvc_room_info"),
    ("グローバルVCルーム削除", "gvc_room_delete"),
    ("グロチャ接続", "gvc_chat_connect"),
    ("読み上げ開始", "tts_start"),
    ("読み上げ: 1回だけ読む", "tts_say"),
    ("読み上げ設定", "tts_config"),
    ("音声トリガー登録", "trigger_register"),
    ("やまびこ遅延変更", "echo_delay"),
];

/// M4 で登録したフォーム系アクション（AI tools 対象外にする集合）。
pub const VC_FORM_ACTION_VALUES: &[&str] = &[
    "gvc_room_create",
    "gvc_room_theme",
    "gvc_room_info",
    "gvc_room_delete",
    "gvc_lang_setting",
    "gvc_chat_connect",
    "tts_start",
    "tts_say",
    "tts_config",
    "trigger_register",
    "echo_delay",
    "music_search",
    "gvc_auto_connect",
];

fn param(
    name: &str,
    label: &str,
    param_type: &str,
    required: bool,
    min_value: Option<f64>,
    max_value: Option<f64>,
    help: &str,
) -> ParamSpec {
    ParamSpec {
        name: name.to_string(),
        label: label.to_string(),
        param_type: param_type.to_string(),
        required,
        default: None,
        choices: Vec::new(),
        min_value,
        max_value,
        help: help.to_string(),
    }
}

fn changer_params() -> Vec<ParamSpec> {
    vec![
        param(
            "pitch",
            "ピッチ（半音）",
            "number",
            false,
            Some(-24.0),
            Some(24.0),
            "声の高さのずらし幅",
        ),
        param(
            "buffer_ms",
            "目標バッファ（ms）",
            "number",
            false,
            Some(20.0),
            Some(2000.0),
            "",
        ),
        param(
            "max_ms",
            "上限バッファ（ms）",
            "number",
            false,
            Some(20.0),
            Some(4000.0),
            "",
        ),
    ]
}

/// /vc の ParamSpec（VC_ACTION_PARAMS）。対象外の値は空。
pub fn vc_action_params(value: &str) -> Vec<ParamSpec> {
    match value {
        "echo_start" => vec![param(
            "delay",
            "遅延（秒）",
            "number",
            false,
            Some(0.1),
            Some(30.0),
            "やまびこの遅延時間",
        )],
        "karaoke_start" => vec![param(
            "lyrics",
            "お題の歌詞",
            "text",
            true,
            None,
            None,
            "カラオケのお題にする歌詞",
        )],
        "changer_start" | "changer_status" => changer_params(),
        "echo_delay" => vec![param(
            "delay",
            "遅延（秒）",
            "number",
            true,
            Some(0.1),
            Some(30.0),
            "やまびこの遅延時間",
        )],
        "gvc_room_create" => vec![
            param("name", "ルーム名", "text", true, None, None, ""),
            param(
                "max_servers",
                "最大参加サーバー数（0=無制限）",
                "int",
                false,
                Some(0.0),
                Some(9999.0),
                "",
            ),
            param(
                "password",
                "パスワード",
                "text",
                false,
                None,
                None,
                "入力すると非公開ルーム",
            ),
            param("desc", "説明", "text", false, None, None, ""),
            param(
                "theme",
                "テーマ",
                "text",
                false,
                None,
                None,
                "話の話題（空欄でテーマなし）",
            ),
        ],
        "gvc_lang_setting" => vec![param(
            "lang",
            "表示言語",
            "text",
            false,
            None,
            None,
            "空欄=サーバーの言語設定と同じ / all=すべて表示 / ja・en・zh・ko・id・th・ar・hi",
        )],
        "gvc_room_theme" => vec![
            param("name", "ルーム名", "text", true, None, None, ""),
            param(
                "theme",
                "テーマ",
                "text",
                true,
                None,
                None,
                "「自動」で日替わり、「なし」でテーマなし、それ以外はそのテーマで固定",
            ),
        ],
        "gvc_room_info" | "gvc_room_delete" | "gvc_auto_connect" => {
            vec![param("name", "ルーム名", "text", true, None, None, "")]
        }
        "gvc_chat_connect" => vec![
            param("name", "ルーム名", "text", true, None, None, ""),
            param(
                "password",
                "パスワード",
                "text",
                false,
                None,
                None,
                "非公開ルームのみ",
            ),
        ],
        "global_start" => vec![
            param(
                "room",
                "ルーム名",
                "text",
                true,
                None,
                None,
                "参加するグローバルVCルーム名",
            ),
            param(
                "password",
                "パスワード",
                "text",
                false,
                None,
                None,
                "非公開ルームのパスワード",
            ),
        ],
        _ => Vec::new(),
    }
}

/// /vc 分のスペックを VC_SHORTCUT_ACTIONS から導出する。
pub fn build_vc_actions() -> Result<Vec<ActionSpec>, String> {
    let mut specs = Vec::new();
    for (label, value) in VC_SHORTCUT_ACTIONS {
        let mut options = MakeActionOptions {
            params: vc_action_params(value),
            ..Default::default()
        };
        if VC_FORM_ACTION_VALUES.contains(value) {
            options.surfaces = Some(vec![
                "panel".to_string(),
                "shortcut".to_string(),
                "palette".to_string(),
            ]);
        }
        specs.push(make_action("vc", value, label, "vc", "/vc", options)?);
    }
    Ok(specs)
}

/// ゲーム分のスペック。引数は (ゲームID, ガイド表示名) の並び
/// （GAME_ORDER と GAME_GUIDES[game]["name"] に対応）。
pub fn build_game_actions(games: &[(&str, &str)]) -> Result<Vec<ActionSpec>, String> {
    let mut specs = Vec::new();
    for (game, name) in games {
        specs.push(make_action(
            "game",
            &format!("game:{game}"),
            &format!("ゲーム開始: {name}"),
            "game",
            "/game",
            MakeActionOptions::default(),
        )?);
    }
    // 今月のゲーム王: GAME_ORDER 由来の導出に乗らないため手書き枠で足す。
    specs.push(make_action(
        "game",
        "game:monthly_king",
        "今月のゲーム王",
        "game",
        "/game",
        MakeActionOptions {
            description: "月間のゲーム勝利数ランキング".to_string(),
            ..Default::default()
        },
    )?);
    Ok(specs)
}

/// support の選択肢1件（SUPPORT_ACTIONS の app_commands.Choice に対応）。
#[derive(Debug, Clone, PartialEq)]
pub struct SupportChoice {
    pub name: String,
    pub value: String,
}

/// cogs/support.py の SUPPORT_ACTIONS（全件）から導出する。ジャンルは
/// SUPPORT_ACTIONS_BY_GENRE の逆引き、ラベルは SUPPORT_GENRES から取る。
/// assist_descriptions は "assist_<key>" -> 説明文 の対応
/// （discover_features() の結果を配線側が渡す）。
pub fn build_support_actions(
    support_actions: &[SupportChoice],
    actions_by_genre: &[(&str, &[(&str, &str)])],
    support_genres: &[(&str, (&str, &str))],
    assist_descriptions: &BTreeMap<String, String>,
) -> Result<Vec<ActionSpec>, String> {
    let mut genre_by_value: BTreeMap<&str, &str> = BTreeMap::new();
    for (genre, items) in actions_by_genre {
        for (_, value) in *items {
            genre_by_value.insert(value, genre);
        }
    }
    let mut specs = Vec::new();
    for choice in support_actions {
        let value = choice.value.as_str();
        let genre = genre_by_value.get(value).copied().unwrap_or("");
        let (genre_label, genre_desc) = support_genres
            .iter()
            .find(|(g, _)| *g == genre)
            .map(|(_, pair)| *pair)
            .unwrap_or(("", ""));
        let mut options = MakeActionOptions {
            description: genre_desc.to_string(),
            ..Default::default()
        };
        if SUPPORT_AI_EXCLUDED_VALUES.contains(&value) {
            // 設定・モデレーション系パネルは明示操作に限定する。
            options.surfaces = Some(vec![
                "panel".to_string(),
                "shortcut".to_string(),
                "palette".to_string(),
            ]);
        }
        if value.starts_with("assist_") {
            options.surfaces = Some(vec![
                "panel".to_string(),
                "shortcut".to_string(),
                "palette".to_string(),
            ]);
            if let Some(desc) = assist_descriptions.get(value) {
                options.description = desc.clone();
            }
        }
        specs.push(make_action(
            "support",
            value,
            &choice.name,
            genre,
            genre_label,
            options,
        )?);
    }
    Ok(specs)
}

/// help 分のスペック。/quick の候補からは外す（surfaces に palette を
/// 含めない）。
pub fn build_help_actions() -> Result<Vec<ActionSpec>, String> {
    Ok(vec![make_action(
        "help",
        "overview",
        "ヘルプを表示",
        "help",
        "/help",
        MakeActionOptions {
            surfaces: Some(vec![
                "panel".to_string(),
                "shortcut".to_string(),
                "aitools".to_string(),
            ]),
            ..Default::default()
        },
    )?])
}

/// SHORTCUT_ROOTS の1ルート分: (root, 表示名, [(label, value), ...])。
pub type ShortcutRoot = (String, String, Vec<(String, String)>);

/// SHORTCUT_ROOTS と同形状（root -> (表示名, [(label, value), ...])）を
/// 生成する。戻り値は ROOT_ORDER 順の列。
pub fn build_shortcut_roots(specs: &[ActionSpec]) -> Vec<ShortcutRoot> {
    ROOT_ORDER
        .iter()
        .map(|root| {
            let items = specs
                .iter()
                .filter(|spec| &spec.root == root && spec.has_surface("shortcut"))
                .map(|spec| (spec.label.clone(), spec.value.clone()))
                .collect();
            (
                root.to_string(),
                root_label(root).unwrap_or("").to_string(),
                items,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(values: &[String]) -> Vec<String> {
        let mut values = values.to_vec();
        values.sort();
        values
    }

    #[test]
    fn general_builder_matches_python() {
        // Python 原本の実測: general 73件。
        let specs = default_general_specs().unwrap();
        assert_eq!(specs.len(), 73);
        let by_id: BTreeMap<&str, &ActionSpec> = specs.iter().map(|s| (s.id.as_str(), s)).collect();
        // pay は AI blocked: risk=blocked で aitools が落ちる。
        assert_eq!(by_id["general:pay"].risk, "blocked");
        assert_eq!(
            sorted(&by_id["general:pay"].surfaces),
            ["palette", "panel", "shortcut"]
        );
        // status はメッセージ経由ブロックで surfaces が panel/palette/aitools、
        // かつ AI blocked で aitools が落ちて panel/palette のみ。
        assert_eq!(
            sorted(&by_id["general:status"].surfaces),
            ["palette", "panel"]
        );
        // shortcut_manage は panel のみ。
        assert_eq!(by_id["general:shortcut_manage"].surfaces, ["panel"]);
        // omikuji は safe で全 surfaces。
        assert_eq!(by_id["general:omikuji"].risk, "safe");
        assert_eq!(
            sorted(&by_id["general:omikuji"].surfaces),
            ["aitools", "palette", "panel", "shortcut"]
        );
    }

    #[test]
    fn vc_builder_matches_python() {
        // Python 原本の実測: vc 47件。
        let specs = build_vc_actions().unwrap();
        assert_eq!(specs.len(), 47);
        let by_id: BTreeMap<&str, &ActionSpec> = specs.iter().map(|s| (s.id.as_str(), s)).collect();
        // changer_start は AI confirm。
        assert_eq!(by_id["vc:changer_start"].risk, "confirm");
        assert_eq!(
            sorted(&by_id["vc:changer_start"].surfaces),
            ["aitools", "palette", "panel", "shortcut"]
        );
        // フォーム系は aitools を含まない。
        assert_eq!(
            sorted(&by_id["vc:gvc_room_create"].surfaces),
            ["palette", "panel", "shortcut"]
        );
        // ParamSpec の内容（Python 実測）。
        let echo = &by_id["vc:echo_start"].params;
        assert_eq!(echo.len(), 1);
        assert_eq!(echo[0].name, "delay");
        assert_eq!(echo[0].param_type, "number");
        assert_eq!(echo[0].min_value, Some(0.1));
        assert_eq!(echo[0].max_value, Some(30.0));
        assert!(!echo[0].required);
        let karaoke = &by_id["vc:karaoke_start"].params;
        assert_eq!(karaoke.len(), 1);
        assert_eq!(karaoke[0].param_type, "text");
        assert!(karaoke[0].required);
        let create = &by_id["vc:gvc_room_create"].params;
        assert_eq!(create.len(), 5);
        assert_eq!(create[1].name, "max_servers");
        assert_eq!(create[1].param_type, "int");
        assert_eq!(create[1].min_value, Some(0.0));
        assert_eq!(create[1].max_value, Some(9999.0));
    }

    #[test]
    fn game_and_help_builders() {
        let specs = build_game_actions(&[("dice", "ダイス"), ("jinrou", "人狼")]).unwrap();
        let got: Vec<(&str, &str)> = specs
            .iter()
            .map(|s| (s.id.as_str(), s.label.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("game:game:dice", "ゲーム開始: ダイス"),
                ("game:game:jinrou", "ゲーム開始: 人狼"),
                ("game:game:monthly_king", "今月のゲーム王"),
            ]
        );
        let help = build_help_actions().unwrap();
        assert_eq!(help.len(), 1);
        assert_eq!(sorted(&help[0].surfaces), ["aitools", "panel", "shortcut"]);
    }

    #[test]
    fn shortcut_roots_shape() {
        let mut specs = default_general_specs().unwrap();
        specs.extend(build_vc_actions().unwrap());
        specs.extend(build_game_actions(&[("dice", "ダイス"), ("jinrou", "人狼")]).unwrap());
        specs.extend(build_help_actions().unwrap());
        let roots = build_shortcut_roots(&specs);
        let counts: BTreeMap<&str, usize> = roots
            .iter()
            .map(|(root, _, items)| (root.as_str(), items.len()))
            .collect();
        // Python 原本の実測（general 55 / vc 47 / game 3 / support 0 / help 1）。
        assert_eq!(counts["general"], 55);
        assert_eq!(counts["vc"], 47);
        assert_eq!(counts["game"], 3);
        assert_eq!(counts["support"], 0);
        assert_eq!(counts["help"], 1);
        assert_eq!(roots[0].1, "/general");
    }

    #[test]
    fn support_builder_rules() {
        let choices = vec![
            SupportChoice {
                name: "スティッキー".to_string(),
                value: "sticky".to_string(),
            },
            SupportChoice {
                name: "アシスト".to_string(),
                value: "assist_poll".to_string(),
            },
            SupportChoice {
                name: "通常".to_string(),
                value: "plain".to_string(),
            },
        ];
        let by_genre: &[(&str, &[(&str, &str)])] =
            &[("settings", &[("スティッキー", "sticky"), ("通常", "plain")])];
        let genres: &[(&str, (&str, &str))] = &[("settings", ("設定", "設定系の説明"))];
        let mut assist = BTreeMap::new();
        assist.insert("assist_poll".to_string(), "投票機能の説明".to_string());
        let specs = build_support_actions(&choices, by_genre, genres, &assist).unwrap();
        assert_eq!(specs[0].genre, "settings");
        assert_eq!(specs[0].description, "設定系の説明");
        assert_eq!(sorted(&specs[0].surfaces), ["palette", "panel", "shortcut"]);
        assert_eq!(specs[1].description, "投票機能の説明");
        assert_eq!(specs[1].genre, "");
        assert_eq!(
            sorted(&specs[2].surfaces),
            ["aitools", "palette", "panel", "shortcut"]
        );
    }

    #[test]
    fn param_spec_validation_errors() {
        // Python 原本の実測メッセージ。
        let mut p = param("x", "x", "choice", false, None, None, "");
        assert_eq!(
            validate_param_spec(&p).unwrap_err(),
            "ParamSpec 'x': choice 型には choices が必要です"
        );
        p.param_type = "text".to_string();
        p.choices = vec![("a".to_string(), "a".to_string())];
        assert_eq!(
            validate_param_spec(&p).unwrap_err(),
            "ParamSpec 'x': choices は choice 型でのみ使えます"
        );
        let p2 = param("x", "x", "int", false, Some(5.0), Some(1.0), "");
        assert_eq!(
            validate_param_spec(&p2).unwrap_err(),
            "ParamSpec 'x': min_value が max_value を上回っています"
        );
        let p3 = param("x", "x", "bogus", false, None, None, "");
        assert_eq!(
            validate_param_spec(&p3).unwrap_err(),
            "ParamSpec 'x': 未知の型 'bogus'"
        );
        let mut p4 = param("x", "x", "choice", false, None, None, "");
        p4.choices = vec![
            ("A".to_string(), "a".to_string()),
            ("B".to_string(), "a".to_string()),
        ];
        assert_eq!(
            validate_param_spec(&p4).unwrap_err(),
            "ParamSpec 'x': choices の値が重複しています"
        );
    }

    #[test]
    fn action_spec_validation_and_registry() {
        let mut spec = make_action(
            "general",
            "omikuji",
            "おみくじ",
            "fortune",
            "占い",
            MakeActionOptions::default(),
        )
        .unwrap();
        spec.id = "general:wrong".to_string();
        assert_eq!(
            validate_action_spec(&spec).unwrap_err(),
            "ActionSpec: id 'general:wrong' が root:value と一致しません"
        );
        let mut registry = ActionRegistry::new(vec![]).unwrap();
        let ok = make_action(
            "general",
            "omikuji",
            "おみくじ",
            "fortune",
            "占い",
            MakeActionOptions::default(),
        )
        .unwrap();
        registry.register(ok.clone()).unwrap();
        assert_eq!(
            registry.register(ok).unwrap_err(),
            "アクション id が重複しています: general:omikuji"
        );
        assert!(registry.contains("general:omikuji"));
        assert_eq!(registry.by_root("general").len(), 1);
        assert_eq!(registry.for_surface("panel").len(), 1);
        assert!(registry.by_id("general:nope").is_none());
    }

    #[test]
    fn blocked_and_confirm_sets_counts() {
        // Python 原本の実測件数。
        assert_eq!(AI_BLOCKED_IDS.len(), 54);
        assert_eq!(MESSAGE_SHORTCUT_BLOCKED_IDS.len(), 17);
        assert_eq!(AI_CONFIRM_IDS.len(), 5);
        assert_eq!(SUPPORT_AI_EXCLUDED_VALUES.len(), 37);
        assert_eq!(VC_FORM_ACTION_VALUES.len(), 13);
    }
}
