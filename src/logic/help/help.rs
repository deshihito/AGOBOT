//! /help のコマンドカタログと表示組み立ての純粋ロジック。
//! 元: core/help/help/cog.py / core/help/help/command_catalog.py /
//!     core/help/help/command_meta.py
//!
//! 対象外: Bot へ登録されたコマンドの読み取り（discord.py の tree /
//! checks の introspection）と View の配線。ここでは人が決める情報
//! （command_meta）の保持、カタログの組み立て（メタ適用・分類・並び替え）、
//! 検索、形式検証、/help の表示データ組み立てを移植する。
//!
//! Python 版との差分:
//! - validate_catalog の問題文に埋め込む dict 表現は Rust の Debug 形式
//!   （Python の repr とは細部が異なる）。文の骨格と判定は同一。
//! - generated_at の ISO 8601 判定は代表形式の範囲で近似する
//!   （datetime.fromisoformat の完全再現ではない）。
//! - discord_markdown の見出し変換は病的な入力（"##" だけの行など）で
//!   正規表現のバックトラックと細部が異なり得る。
//! - panel_action_lines はレジストリの spec 一覧を引数で受ける
//!   （レジストリ読み込み失敗時は呼び出し側が空を渡す）。

// ---------------------------------------------------------------------
// 定数（cog.py）
// ---------------------------------------------------------------------

pub const EMBED_TITLE: usize = 256;
pub const EMBED_DESCRIPTION: usize = 4096;
pub const FIELD_VALUE: usize = 1024;
pub const FIELD_NAME: usize = 256;
pub const MAX_FIELDS: usize = 25;
pub const SELECT_OPTIONS: usize = 25;
pub const OPTION_TEXT: usize = 100;
pub const CHOICES: usize = 25;
pub const CHOICE_TEXT: usize = 100;
pub const PAGE_BUDGET: usize = 3500;
pub const COLOR: u32 = 0xFFFFFF;
pub const VIEW_TIMEOUT: u64 = 600;

/// ガイド選択でカテゴリ自体の説明を指す値。
pub const CATEGORY_GUIDE: &str = "__category__";

pub const HIDDEN_FEATURE_LINE: &str =
    "隠し機能: チャンネルで「今北産業」と送ると、直近の会話を最大3行で要約します。";

/// パネルアクションの対象（root, genre）。genre が None はそのルート全件。
pub type ActionTargets = &'static [(&'static str, Option<&'static str>)];

/// /help のカテゴリとパネルアクション（root, genre）の対応表。
pub const ACTION_CATEGORY_MAP: &[(&str, ActionTargets)] = &[
    (
        "support",
        &[
            ("general", Some("survival")),
            ("support", Some("automation")),
            ("support", Some("notices")),
            ("support", Some("analysis")),
        ],
    ),
    (
        "economy",
        &[
            ("general", Some("money")),
            ("general", Some("trade_craft")),
            ("general", Some("play")),
            ("general", Some("rta")),
            ("general", Some("boardnotify_rta")),
        ],
    ),
    ("game", &[("game", None)]),
    ("voice", &[("vc", None)]),
    (
        "fun",
        &[
            ("general", Some("custom")),
            ("general", Some("zeta")),
            ("general", Some("make_image")),
            ("general", Some("exp")),
            ("general", Some("garden")),
            ("general", Some("fortune")),
            ("general", Some("utility")),
        ],
    ),
    (
        "admin",
        &[
            ("support", Some("moderation")),
            ("support", Some("roles")),
            ("support", Some("logs")),
            ("support", Some("boardnotify")),
            ("support", Some("sns")),
        ],
    ),
];

// ---------------------------------------------------------------------
// command_meta
// ---------------------------------------------------------------------

/// カテゴリ定義（command_meta.CATEGORIES の 1 件）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryDef {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub guide: Option<&'static str>,
}

/// 人が決めるコマンド情報（command_meta.COMMAND_META の 1 件）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandMeta {
    pub category: Option<&'static str>,
    pub summary: Option<&'static str>,
    pub usage: Option<&'static str>,
    pub options: &'static [(&'static str, &'static str)],
    pub permissions: &'static [&'static str],
    /// None は「メタにキーが無い」（エントリ側の既定を保つ）。
    pub hidden: Option<bool>,
    pub guild_only: bool,
    pub guide: Option<&'static str>,
    pub guide_key: Option<&'static str>,
}

/// コマンドカテゴリ（原本 CATEGORIES と同順）。
pub const CATEGORIES: &[CategoryDef] = &[
    CategoryDef {
        id: "support",
        label: "サポート",
        description: "ヘルプ、サーバーをまたぐグローバルチャット、匿名のつぶやき、fujo statusなど、サーバー生活を便利にする機能です。",
        guide: Some("## はじめに\n`/help` でカテゴリごとのコマンド一覧を見られます。`/help command:` にコマンド名を入れると、そのコマンドの使い方だけを表示します。\n\n## グローバルチャット\nつないだチャンネルの発言が、ほかのサーバーの接続先へ届きます。チャンネルの接続・解除と荒らし対策（NG ワード・ブロック）は `/support` の「グローバルチャット」から設定します。通話のルームの作成・参加は `/vc` の「グローバルVCルーム」から行います。\n\n## 隠し機能: 今北産業\n会話の途中で「今北産業」と送ると、直近の会話を最大3行で要約します。"),
    },
    CategoryDef {
        id: "economy",
        label: "コイン",
        description: "サーバー共通のコイン（AGO）を稼ぎ、使い、増やすための機能です。",
        guide: Some("## コインのしくみ\nはじめて `/general` の「プレイヤー状況」を使うと 10 AGO もらえます。残高の確認、ほかの人への送金、保有ランキングは、すべて `/general` の「マネー」から行います。\n\n## コインの使い道\n「マネー」では、アゴトークンを市場で売買したり、アイテムや宝箱の売買、工房での生産と合成ができます。採掘や宝くじで増やすこともできますが、宝くじは外れると賭けた分を失います。ほかの人から盗む機能もありますが、失敗すると罰金があるので注意してください。\n\n## 数字当て\n`/game` の「数字当て」は 1〜3 の数字を当てるゲームです。当たると賭け額の 2.8 倍がもらえ、外れると 1.5 倍が引かれます。負けても残高がマイナスにならない額までしか賭けられません。"),
    },
    CategoryDef {
        id: "game",
        label: "パーティーゲーム",
        description: "人狼・ワードウルフ・UNO・ダウト・NGワード・お題しりとり・じゃんけん・Wordle・神経衰弱・ババ抜き・大富豪など、チャンネルのみんなで遊べるゲームです。",
        guide: Some("## 遊び方\nそれぞれのゲームのコマンドを実行すると参加者の募集が始まり、ボタンで参加できます。ルールは各コマンドの「ガイド」で確認できます。\n\n## 人数の目安\n人狼は 5 人以上、ワードウルフとダウトは 3 人以上、UNO は 2 人以上で遊べます。"),
    },
    CategoryDef {
        id: "voice",
        label: "ボイス・音楽",
        description: "ボイスチャンネルでの音楽再生と、録音・文字起こし・ボイスチェンジャー・他サーバーとの通話など、`/vc` の機能です。",
        guide: Some("## はじめに\n先に自分がボイスチャンネルに入ってから `/vc` を実行してください。音楽の再生は `/vc` の「音楽」にある音楽操作パネルから行い、URL・検索語・音声ファイルの再生、一時停止・キュー・音響設定・プレイリスト操作まで実行できます。パネルの自動再生を ON にすると、キューが尽きたときに VC にいる人のリクエスト履歴などから自動で曲を補充します。録音・やまびこ・文字起こし・カラオケ、ボイスチェンジャー、読み上げ、ランダム通話・グローバルVCも、すべて `/vc` のジャンルから選べます。\n\n## 注意\n音楽とボイスの機能は、どれも Bot の接続を 1 つ使います。ほかの機能が使用中のときは断られるので、`/vc` の「VC接続」にある「状態」で何が使っているかを確かめ、終わってから（または「退出」してから）実行してください。録音を始めると、チャンネルに「録音を開始しました」と表示されます。誰もいない状態が 3 分続くと Bot は自動で退出します。"),
    },
    CategoryDef {
        id: "fun",
        label: "おたのしみ・AI",
        description: "画像生成、AI との会話、チャンネルの雰囲気分析、検索リンク、暗算・ダンジョンなどのひとりで遊べる機能です。",
        guide: None,
    },
    CategoryDef {
        id: "admin",
        label: "サーバー管理",
        description: "認証パネル、メッセージの一括削除、ミュートなど、管理者向けの機能です。多くは管理用の権限が必要です。",
        guide: Some("## はじめに\nサーバー設定ウィザード（`/setup`）は廃止されました。グローバルチャットの接続・解除と荒らし対策は `/support` の「グローバルチャット」から設定できます。認証等は、既存の設定がある場合に限り引き続き動作します。"),
    },
];

/// 環境によっては読み込まれないコマンド（原本 OPTIONAL_COMMANDS）。
pub const OPTIONAL_COMMANDS: &[(&str, &str)] = &[
    (
        "/judge",
        "needle3 が入っている環境（ラズパイ）でだけ読み込まれる",
    ),
    ("/game", "パーティーゲームの入口"),
];

/// 人が決めるコマンド情報（原本 COMMAND_META）。
pub const COMMAND_META: &[(&str, CommandMeta)] = &[
    (
        "/help",
        CommandMeta {
            category: Some("support"),
            summary: None,
            usage: None,
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!help",
        CommandMeta {
            category: Some("support"),
            summary: Some("コマンドの一覧と使い方を表示します（詳しくは /help）"),
            usage: None,
            options: &[("command", "使い方を見たいコマンド名")],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "/support",
        CommandMeta {
            category: Some("support"),
            summary: None,
            usage: Some("/support（操作パネルを表示）"),
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: true,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "/quick",
        CommandMeta {
            category: Some("support"),
            summary: Some("全機能から検索して直接実行します（クイックパレット）"),
            usage: Some("/quick action:<機能名>"),
            options: &[("action", "実行する機能（入力すると候補が出ます）")],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "/general",
        CommandMeta {
            category: Some("economy"),
            summary: None,
            usage: Some("/general（操作パネルを表示）"),
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!coin",
        CommandMeta {
            category: Some("economy"),
            summary: Some("管理者が自分の残高を直接設定します"),
            usage: None,
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "/game",
        CommandMeta {
            category: Some("game"),
            summary: None,
            usage: None,
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!doubt",
        CommandMeta {
            category: Some("game"),
            summary: Some("ダウトの参加者を募集して始めます（3人以上）"),
            usage: None,
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: true,
            guide: None,
            guide_key: Some("doubt"),
        },
    ),
    (
        "/vc",
        CommandMeta {
            category: Some("voice"),
            summary: None,
            usage: Some("/vc（操作パネルを表示）"),
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!ffversion",
        CommandMeta {
            category: Some("voice"),
            summary: None,
            usage: None,
            options: &[],
            permissions: &[],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!gvcperm",
        CommandMeta {
            category: Some("voice"),
            summary: Some("常設グローバルVCルームを作成します"),
            usage: None,
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "/judge",
        CommandMeta {
            category: Some("fun"),
            summary: None,
            usage: None,
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!ai",
        CommandMeta {
            category: Some("fun"),
            summary: None,
            usage: None,
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!mood",
        CommandMeta {
            category: Some("fun"),
            summary: Some("このチャンネルの直近3週間の雰囲気を AI が分析します"),
            usage: None,
            options: &[],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!ggrks",
        CommandMeta {
            category: Some("fun"),
            summary: None,
            usage: None,
            options: &[("keyword", "検索する言葉")],
            permissions: &[],
            hidden: None,
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!logs",
        CommandMeta {
            category: Some("admin"),
            summary: Some("サーバー側のログを取得します"),
            usage: Some("!logs [行数] [重要度]"),
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!usage_stats",
        CommandMeta {
            category: Some("admin"),
            summary: Some("コマンドと機能の利用統計を表示します"),
            usage: Some("!usage_stats [reset]"),
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!check_api",
        CommandMeta {
            category: Some("admin"),
            summary: Some("入っているライブラリの一覧を表示します"),
            usage: None,
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!d1ping",
        CommandMeta {
            category: Some("admin"),
            summary: Some("d1 サーバーの応答を確かめ、止まっていれば起動します"),
            usage: None,
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!all_stats",
        CommandMeta {
            category: Some("admin"),
            summary: Some("Bot とサーバーの状態を表示します"),
            usage: None,
            options: &[],
            permissions: &[],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!wbstate",
        CommandMeta {
            category: Some("admin"),
            summary: Some("プレイヤーの WORLD BOX 状態を表示します"),
            usage: Some("!wbstate <ユーザーID>"),
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!terminal",
        CommandMeta {
            category: Some("admin"),
            summary: Some("持ち主専用の操作パネルを表示します"),
            usage: None,
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
    (
        "!guild",
        CommandMeta {
            category: Some("admin"),
            summary: Some("Bot が入っているサーバーの一覧を表示します"),
            usage: None,
            options: &[],
            permissions: &["bot_admin"],
            hidden: Some(true),
            guild_only: false,
            guide: None,
            guide_key: None,
        },
    ),
];

/// キー（"/名前" / "!名前"）からメタを引く。
pub fn command_meta(key: &str) -> Option<&'static CommandMeta> {
    COMMAND_META.iter().find(|(k, _)| *k == key).map(|(_, m)| m)
}

/// ガイドの解決（直接の guide → guide_key 経由のゲームガイド）。
/// game_guides は (キー, ガイド本文) の一覧として受ける。
pub fn resolve_guide(meta: &CommandMeta, game_guides: &[(&str, Option<&str>)]) -> Option<String> {
    if let Some(guide) = meta.guide {
        if !guide.is_empty() {
            return Some(guide.to_string());
        }
    }
    if let Some(key) = meta.guide_key {
        for (guide_key, guide) in game_guides {
            if guide_key == &key {
                if let Some(guide) = guide {
                    if !guide.is_empty() {
                        return Some(guide.to_string());
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------
// カタログ（command_catalog）
// ---------------------------------------------------------------------

pub const KINDS: &[&str] = &["slash", "prefix"];
pub const PREFIX: &str = "!";

/// カテゴリ未定のコマンドの受け皿。
pub fn other_category() -> CatalogCategory {
    CatalogCategory {
        id: "other".to_string(),
        label: "その他".to_string(),
        description: "まだカテゴリが決まっていないコマンドです。".to_string(),
        guide: None,
    }
}

/// 権限名 → 日本語ラベル。
pub fn permission_label(name: &str) -> &str {
    match name {
        "administrator" => "管理者",
        "manage_guild" => "サーバー管理",
        "manage_channels" => "チャンネルの管理",
        "manage_messages" => "メッセージの管理",
        "manage_roles" => "ロールの管理",
        "manage_webhooks" => "ウェブフックの管理",
        "moderate_members" => "メンバーをタイムアウト",
        "kick_members" => "メンバーをキック",
        "ban_members" => "メンバーをBAN",
        "view_channel" => "チャンネルを見る",
        "send_messages" => "メッセージの送信",
        "embed_links" => "埋め込みリンク",
        "attach_files" => "ファイルの添付",
        "add_reactions" => "リアクションの追加",
        "read_message_history" => "メッセージ履歴を読む",
        "connect" => "ボイスチャンネルに接続",
        "speak" => "ボイスチャンネルで発言",
        "owner" => "Bot の持ち主",
        "bot_admin" => "Bot の管理者",
        other => other,
    }
}

/// オプションの型名 → 日本語ラベル（usage の表示用）。
pub fn type_label(type_name: &str) -> &str {
    match type_name {
        "string" => "文字",
        "integer" => "整数",
        "number" => "数値",
        "boolean" => "はい/いいえ",
        "user" => "ユーザー",
        "channel" => "チャンネル",
        "role" => "ロール",
        "mentionable" => "ユーザー/ロール",
        "attachment" => "ファイル",
        "flags" => "オプション",
        other => other,
    }
}

/// command_meta で使うキー（"/wallet" や "!gvc join"）。
pub fn command_key(kind: &str, name: &str) -> String {
    let prefix = if kind == "slash" { "/" } else { PREFIX };
    format!("{prefix}{name}")
}

/// 説明文の掃除（"…" / "..." は空にする）。
pub fn clean_description(text: Option<&str>) -> String {
    let text = text.unwrap_or("").trim();
    if text == "…" || text == "..." {
        String::new()
    } else {
        text.to_string()
    }
}

/// 重複なしで順序を保って結合する。
pub fn merge_unique(lists: &[&[String]]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for items in lists {
        for item in *items {
            if !out.contains(item) {
                out.push(item.clone());
            }
        }
    }
    out
}

/// Python の f"{value:g}" の再現（6 桁の有効数字）。
pub fn py_g(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if !value.is_finite() {
        return format!("{value}");
    }
    let exp = value.abs().log10().floor() as i32;
    if (-4..6).contains(&exp) {
        let decimals = (5 - exp).max(0) as usize;
        let mut s = format!("{:.*}", decimals, value);
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
        s
    } else {
        let mantissa = value / 10f64.powi(exp);
        let mut m = format!("{mantissa:.5}");
        if m.contains('.') {
            while m.ends_with('0') {
                m.pop();
            }
            if m.ends_with('.') {
                m.pop();
            }
        }
        format!("{m}e{exp:+03}")
    }
}

/// スラッシュコマンドのオプション入力（_slash_option の入力）。
#[derive(Debug, Clone, PartialEq)]
pub struct SlashParam {
    pub display_name: String,
    pub type_name: String,
    pub required: bool,
    pub description: Option<String>,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub choices: Vec<String>,
}

/// カタログのオプション 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOption {
    pub name: String,
    pub type_name: String,
    pub required: bool,
    pub description: String,
}

/// _slash_option: 範囲と選択肢を説明文へ畳み込む。
pub fn slash_option(param: &SlashParam) -> CommandOption {
    let mut description = clean_description(param.description.as_deref());
    let mut extras: Vec<String> = Vec::new();
    if param.min_value.is_some() || param.max_value.is_some() {
        let low = param.min_value.map(py_g).unwrap_or_default();
        let high = param.max_value.map(py_g).unwrap_or_default();
        let range = format!("{low}〜{high}");
        if !description.contains(&range) {
            extras.push(range);
        }
    }
    if !param.choices.is_empty() {
        extras.push(format!("選択肢: {}", param.choices.join(" / ")));
    }
    if !extras.is_empty() {
        if description.is_empty() {
            description = extras.join("、");
        } else {
            description = format!("{}（{}）", description, extras.join("、"));
        }
    }
    CommandOption {
        name: param.display_name.clone(),
        type_name: param.type_name.clone(),
        required: param.required,
        description,
    }
}

/// _slash_usage: "/name 引数:<型>" の並び（任意引数は [] で囲む）。
pub fn slash_usage(name: &str, options: &[CommandOption]) -> String {
    let mut parts = vec![format!("/{name}")];
    for option in options {
        let label = format!("{}:<{}>", option.name, type_label(&option.type_name));
        if option.required {
            parts.push(label);
        } else {
            parts.push(format!("[{label}]"));
        }
    }
    parts.join(" ")
}

/// プレフィックスコマンドの概要（brief → short_doc → description の
/// 最初の非空テキストの 1 行目）。
pub fn prefix_summary(
    brief: Option<&str>,
    short_doc: Option<&str>,
    description: Option<&str>,
) -> String {
    for text in [brief, short_doc, description] {
        let text = text.unwrap_or("").trim();
        if !text.is_empty() {
            return text.lines().next().unwrap_or("").to_string();
        }
    }
    String::new()
}

/// カタログのカテゴリ 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogCategory {
    pub id: String,
    pub label: String,
    pub description: String,
    pub guide: Option<String>,
}

/// カタログのコマンド 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogCommand {
    pub name: String,
    pub kind: String,
    pub category: Option<String>,
    pub summary: String,
    pub usage: String,
    pub options: Vec<CommandOption>,
    pub permissions: Vec<String>,
    pub guild_only: bool,
    pub aliases: Vec<String>,
    pub hidden: bool,
    pub guide: Option<String>,
}

/// コマンドカタログ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub generated_at: String,
    pub categories: Vec<CatalogCategory>,
    pub commands: Vec<CatalogCommand>,
}

/// メタをエントリへ適用する（_apply_meta）。game_guides は
/// resolve_guide 用の (キー, ガイド本文) 一覧。
pub fn apply_meta(
    entry: &mut CatalogCommand,
    meta: Option<&CommandMeta>,
    game_guides: &[(&str, Option<&str>)],
) {
    let meta = match meta {
        Some(m) => m,
        None => {
            entry.category = None;
            entry.guide = None;
            return;
        }
    };
    if let Some(summary) = meta.summary {
        if !summary.is_empty() {
            entry.summary = summary.to_string();
        }
    }
    if let Some(usage) = meta.usage {
        if !usage.is_empty() {
            entry.usage = usage.to_string();
        }
    }
    for option in &mut entry.options {
        if option.description.is_empty() {
            if let Some((_, note)) = meta.options.iter().find(|(name, _)| *name == option.name) {
                option.description = note.to_string();
            }
        }
    }
    let meta_perms: Vec<String> = meta.permissions.iter().map(|s| s.to_string()).collect();
    entry.permissions = merge_unique(&[&entry.permissions, &meta_perms]);
    if meta.guild_only {
        entry.guild_only = true;
    }
    // Python: entry["hidden"] = bool(meta.get("hidden", entry["hidden"]))
    entry.hidden = meta.hidden.unwrap_or(entry.hidden);
    entry.category = meta.category.map(str::to_string);
    entry.guide = resolve_guide(meta, game_guides);
}

/// カタログを組み立てる（build_catalog）。entries は登録コマンドから
/// 作った生エントリ（カテゴリ未定）、meta はキー → メタの対応、
/// generated_at は ISO 8601 文字列。
pub fn build_catalog(
    mut entries: Vec<CatalogCommand>,
    meta_for: &dyn Fn(&str) -> Option<&'static CommandMeta>,
    categories: Vec<CatalogCategory>,
    generated_at: &str,
    game_guides: &[(&str, Option<&str>)],
) -> Catalog {
    let mut categories = categories;
    for category in &mut categories {
        if category.guide.as_deref() == Some("") {
            category.guide = None;
        }
    }
    let mut category_ids: Vec<String> = categories.iter().map(|c| c.id.clone()).collect();
    for entry in &mut entries {
        let key = command_key(&entry.kind, &entry.name);
        apply_meta(entry, meta_for(&key), game_guides);
        if !category_ids
            .iter()
            .any(|id| Some(id) == entry.category.as_ref())
        {
            entry.category = Some("other".to_string());
        }
    }
    if entries
        .iter()
        .any(|e| e.category.as_deref() == Some("other"))
        && !category_ids.iter().any(|id| id == "other")
    {
        categories.push(other_category());
        category_ids.push("other".to_string());
    }
    let order = |entry: &CatalogCommand| {
        category_ids
            .iter()
            .position(|id| Some(id) == entry.category.as_ref())
            .unwrap_or(usize::MAX)
    };
    entries.sort_by(|a, b| {
        order(a)
            .cmp(&order(b))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| {
                let ka = KINDS
                    .iter()
                    .position(|k| *k == a.kind)
                    .unwrap_or(usize::MAX);
                let kb = KINDS
                    .iter()
                    .position(|k| *k == b.kind)
                    .unwrap_or(usize::MAX);
                ka.cmp(&kb)
            })
    });
    Catalog {
        generated_at: generated_at.to_string(),
        categories,
        commands: entries,
    }
}

/// 既定のカテゴリ一覧（CATEGORIES から）。
pub fn default_categories() -> Vec<CatalogCategory> {
    CATEGORIES
        .iter()
        .map(|c| CatalogCategory {
            id: c.id.to_string(),
            label: c.label.to_string(),
            description: c.description.to_string(),
            guide: c.guide.map(str::to_string),
        })
        .collect()
}

/// 非表示でないコマンド（カテゴリ指定時はそのカテゴリのみ）。
pub fn visible_commands<'a>(
    catalog: &'a Catalog,
    category: Option<&str>,
) -> Vec<&'a CatalogCommand> {
    catalog
        .commands
        .iter()
        .filter(|c| !c.hidden && (category.is_none() || c.category.as_deref() == category))
        .collect()
}

/// コマンドを探す（完全一致だけ）。"/wallet"・"!gvc join"・"wallet" の
/// ような文字から探す。
pub fn find_command<'a>(
    catalog: &'a Catalog,
    query: &str,
    include_hidden: bool,
) -> Option<&'a CatalogCommand> {
    let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
    if query.is_empty() {
        return None;
    }
    let pool: Vec<&CatalogCommand> = if include_hidden {
        catalog.commands.iter().collect()
    } else {
        visible_commands(catalog, None)
    };
    for command in &pool {
        if command_key(&command.kind, &command.name) == query {
            return Some(command);
        }
    }
    let bare = query.trim_start_matches(['/', '!']).trim();
    let kinds: &[&str] = if query.starts_with('/') {
        &["slash"]
    } else if query.starts_with('!') {
        &["prefix"]
    } else {
        KINDS
    };
    let mut matches: Vec<&CatalogCommand> = pool
        .iter()
        .filter(|c| c.name == bare && kinds.contains(&c.kind.as_str()))
        .copied()
        .collect();
    matches.sort_by_key(|c| {
        KINDS
            .iter()
            .position(|k| *k == c.kind)
            .unwrap_or(usize::MAX)
    });
    matches.into_iter().next()
}

/// ISO 8601 として読める日時の近似判定（validate_catalog 用）。
fn is_iso8601(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() < 10 {
        return false;
    }
    let digit = |i: usize| bytes.get(i).map(|b| b.is_ascii_digit()).unwrap_or(false);
    if !(digit(0)
        && digit(1)
        && digit(2)
        && digit(3)
        && bytes.get(4) == Some(&b'-')
        && digit(5)
        && digit(6)
        && bytes.get(7) == Some(&b'-')
        && digit(8)
        && digit(9))
    {
        return false;
    }
    let month: u32 = text[5..7].parse().unwrap_or(0);
    let day: u32 = text[8..10].parse().unwrap_or(0);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return false;
    }
    if bytes.len() == 10 {
        return true;
    }
    // 時刻部: T または空白の後に HH:MM があること
    if bytes.get(10) != Some(&b'T') && bytes.get(10) != Some(&b' ') {
        return false;
    }
    if bytes.len() < 16 {
        return false;
    }
    let hour: u32 = text[11..13].parse().unwrap_or(99);
    let minute: u32 = text[14..16].parse().unwrap_or(99);
    hour < 24 && minute < 60 && bytes.get(13) == Some(&b':')
}

/// 形式に合っているかを調べて、問題点の一覧を返す（空なら合格）。
/// Python 版 validate_catalog の判定を再現する（問題文に埋め込む値の
/// 表記は Rust の Debug 形式）。
pub fn validate_catalog(catalog: &Catalog) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    fn expect(problems: &mut Vec<String>, condition: bool, message: String) {
        if !condition {
            problems.push(message);
        }
    }
    if !is_iso8601(&catalog.generated_at) {
        problems.push("generated_at が ISO 8601 ではありません".to_string());
    }
    let mut ids: Vec<String> = Vec::new();
    for category in &catalog.categories {
        expect(
            &mut problems,
            !category.id.is_empty(),
            format!("カテゴリ id が空です: {category:?}"),
        );
        expect(
            &mut problems,
            !category.label.is_empty(),
            format!("label が空です: {}", category.id),
        );
        ids.push(category.id.clone());
    }
    let mut unique_ids = ids.clone();
    unique_ids.sort();
    unique_ids.dedup();
    expect(
        &mut problems,
        ids.len() == unique_ids.len(),
        format!("カテゴリ id が重複しています: {ids:?}"),
    );
    let mut seen: Vec<(String, String)> = Vec::new();
    for command in &catalog.commands {
        let label = format!("{}:{}", command.kind, command.name);
        expect(
            &mut problems,
            KINDS.contains(&command.kind.as_str()),
            format!("{label}: kind が不正です"),
        );
        expect(
            &mut problems,
            !command.name.is_empty(),
            format!("{label}: name が空です"),
        );
        let category_repr = match &command.category {
            Some(c) => format!("'{c}'"),
            None => "None".to_string(),
        };
        expect(
            &mut problems,
            command
                .category
                .as_ref()
                .map(|c| ids.contains(c))
                .unwrap_or(false),
            format!("{label}: category {category_repr} がありません"),
        );
        expect(
            &mut problems,
            !seen.contains(&(command.kind.clone(), command.name.clone())),
            format!("{label}: 重複しています"),
        );
        seen.push((command.kind.clone(), command.name.clone()));
    }
    problems
}

// ---------------------------------------------------------------------
// 表示組み立て（cog.py）
// ---------------------------------------------------------------------

/// テキストを limit 文字に丸める（Python 版 clip）。
pub fn clip(text: Option<&str>, limit: usize) -> String {
    let text = text.unwrap_or("");
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let keep = limit.saturating_sub(1);
    format!("{}…", text.chars().take(keep).collect::<String>())
}

/// Markdown の見出し（## など）を太字に置き換える。
pub fn discord_markdown(text: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    for line in text.lines() {
        out_lines.push(markdown_line(line));
    }
    out_lines.join("\n").trim().to_string()
}

fn markdown_line(line: &str) -> String {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 {
        return line.to_string();
    }
    let consumed = hashes.min(6);
    let rest: String = line.chars().skip(consumed).collect();
    let group = rest.trim();
    if group.is_empty() {
        return line.to_string();
    }
    format!("**{group}**")
}

/// 権限の注記（"（要: 管理者・…）"）。
pub fn permission_note(entry: &CatalogCommand) -> String {
    if entry.permissions.is_empty() {
        return String::new();
    }
    let labels: Vec<&str> = entry
        .permissions
        .iter()
        .map(|p| permission_label(p))
        .collect();
    format!("（要: {}）", labels.join("・"))
}

/// 一覧の 1 コマンド分の行。book はガイドありを示す絵文字文字列
/// （原本は core/support/emojis.py の BOOK）。
pub fn entry_line(entry: &CatalogCommand, book: &str) -> String {
    let guide = if entry.guide.is_some() {
        format!(" {book}")
    } else {
        String::new()
    };
    format!(
        "`{}`{}\n{}{}",
        clip(Some(&entry.usage), 150),
        guide,
        clip(Some(&entry.summary), 200),
        permission_note(entry)
    )
}

/// Embed の表示データ（title / description / fields / footer）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbedData {
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: u32,
    pub fields: Vec<(String, String, bool)>,
    pub footer: Option<String>,
}

/// overview_embed の組み立て。
pub fn overview_embed(catalog: &Catalog, book: &str) -> EmbedData {
    let description = format!(
        "`/help command:` にコマンド名を入れると詳しい説明が表示されます。\n\
         パネル機能は `/quick` で名前から検索して直接実行できます。\n\
         {book} はガイド（くわしい説明）があるコマンドです\n\n{HIDDEN_FEATURE_LINE}"
    );
    let mut fields = Vec::new();
    for category in catalog.categories.iter().take(MAX_FIELDS) {
        let count = visible_commands(catalog, Some(&category.id)).len();
        if count == 0 {
            continue;
        }
        fields.push((
            clip(
                Some(&format!("{}（{}）", category.label, count)),
                FIELD_NAME,
            ),
            clip(
                Some(if category.description.is_empty() {
                    "—"
                } else {
                    &category.description
                }),
                FIELD_VALUE,
            ),
            false,
        ));
    }
    EmbedData {
        title: Some("コマンド一覧".to_string()),
        description: Some(description),
        color: COLOR,
        fields,
        footer: None,
    }
}

/// カテゴリのページ一覧（category_pages）。panel_lines は
/// panel_action_lines の結果を渡す。
pub fn category_pages(
    catalog: &Catalog,
    category_id: &str,
    panel_lines: &[String],
    book: &str,
) -> Vec<EmbedData> {
    let category = match catalog.categories.iter().find(|c| c.id == category_id) {
        None => {
            return vec![EmbedData {
                title: Some("カテゴリが見つかりません".to_string()),
                description: None,
                color: COLOR,
                fields: vec![],
                footer: None,
            }]
        }
        Some(c) => c,
    };
    let mut header = clip(Some(&category.description), 500);
    if category.guide.is_some() {
        header.push_str("\n「このカテゴリの説明」でくわしい案内を読めます。");
    }
    let mut lines: Vec<String> = visible_commands(catalog, Some(category_id))
        .iter()
        .map(|e| entry_line(e, book))
        .collect();
    if !panel_lines.is_empty() {
        lines.push("**パネル機能**（/quick で名前から直接実行できます）".to_string());
        lines.extend(panel_lines.iter().cloned());
    }
    let mut pages: Vec<Vec<String>> = vec![Vec::new()];
    let mut size = header.chars().count();
    for line in lines {
        let line_len = line.chars().count();
        if !pages.last().unwrap().is_empty() && size + line_len + 2 > PAGE_BUDGET {
            pages.push(Vec::new());
            size = header.chars().count();
        }
        pages.last_mut().unwrap().push(line);
        size += line_len + 2;
    }
    let total = pages.len();
    pages
        .into_iter()
        .enumerate()
        .map(|(index, page)| {
            let title = if total > 1 {
                format!("{}（{}/{}）", category.label, index + 1, total)
            } else {
                category.label.clone()
            };
            let body = format!(
                "{}\n\n{}",
                header,
                if page.is_empty() {
                    "表示できるコマンドはありません。".to_string()
                } else {
                    page.join("\n\n")
                }
            );
            EmbedData {
                title: Some(clip(Some(&title), EMBED_TITLE)),
                description: Some(clip(Some(&body), EMBED_DESCRIPTION)),
                color: COLOR,
                fields: vec![],
                footer: None,
            }
        })
        .collect()
}

/// ガイドありを示す BOOK 絵文字（原本 core/support/emojis.py の BOOK）。
pub const BOOK: &str = "<:book:1564624329889681418>";

/// command_embed の組み立て。
pub fn command_embed(entry: &CatalogCommand, catalog: Option<&Catalog>, book: &str) -> EmbedData {
    let key = command_key(&entry.kind, &entry.name);
    let mut fields: Vec<(String, String, bool)> = Vec::new();
    fields.push((
        "使い方".to_string(),
        clip(Some(&format!("`{}`", entry.usage)), FIELD_VALUE),
        false,
    ));
    if !entry.options.is_empty() {
        let lines: Vec<String> = entry
            .options
            .iter()
            .map(|option| {
                let need = if option.required {
                    "必須"
                } else {
                    "省略可"
                };
                let mut text = format!("`{}`（{}）", option.name, need);
                if !option.description.is_empty() {
                    text.push_str(&format!(" {}", option.description));
                }
                text
            })
            .collect();
        fields.push((
            "オプション".to_string(),
            clip(Some(&lines.join("\n")), FIELD_VALUE),
            false,
        ));
    }
    if !entry.permissions.is_empty() {
        let labels: Vec<&str> = entry
            .permissions
            .iter()
            .map(|p| permission_label(p))
            .collect();
        fields.push((
            "必要な権限".to_string(),
            clip(Some(&labels.join("・")), FIELD_VALUE),
            true,
        ));
    }
    if !entry.aliases.is_empty() {
        let aliases: Vec<String> = entry.aliases.iter().map(|a| format!("`!{a}`")).collect();
        fields.push((
            "別名".to_string(),
            clip(Some(&aliases.join(" ")), FIELD_VALUE),
            true,
        ));
    }
    if entry.guild_only {
        fields.push(("使える場所".to_string(), "サーバー内のみ".to_string(), true));
    }
    let footer = catalog.and_then(|catalog| {
        catalog
            .categories
            .iter()
            .find(|c| Some(&c.id) == entry.category.as_ref())
            .map(|category| {
                let mut text = format!("カテゴリ: {}", category.label);
                if entry.guide.is_some() {
                    text.push_str(&format!("\u{3000}{book} ガイドあり"));
                }
                text
            })
    });
    EmbedData {
        title: Some(clip(Some(&key), EMBED_TITLE)),
        description: Some(clip(
            Some(if entry.summary.is_empty() {
                "—"
            } else {
                &entry.summary
            }),
            EMBED_DESCRIPTION,
        )),
        color: COLOR,
        fields,
        footer,
    }
}

/// guide_embed の組み立て。
pub fn guide_embed(title: &str, guide: &str) -> EmbedData {
    EmbedData {
        title: Some(clip(Some(title), EMBED_TITLE)),
        description: Some(clip(Some(&discord_markdown(guide)), EMBED_DESCRIPTION)),
        color: COLOR,
        fields: vec![],
        footer: None,
    }
}

/// パネル機能の行（panel_action_lines）。specs はレジストリの
/// (root, genre, genre_label, label) 一覧。
pub struct PanelSpec {
    pub root: String,
    pub genre: String,
    pub genre_label: String,
    pub label: String,
}

pub fn panel_action_lines(category_id: &str, specs: &[PanelSpec]) -> Vec<String> {
    let targets = match ACTION_CATEGORY_MAP
        .iter()
        .find(|(id, _)| *id == category_id)
    {
        Some((_, targets)) => *targets,
        None => &[],
    };
    let mut lines = Vec::new();
    for (root, genre) in targets {
        for spec in specs {
            if spec.root != *root {
                continue;
            }
            if let Some(genre) = genre {
                if spec.genre != *genre {
                    continue;
                }
            }
            let route = if spec.root == "game" || spec.root == "vc" {
                format!("/{}", spec.root)
            } else {
                format!("/{} → {}", spec.root, spec.genre_label)
            };
            lines.push(format!("・{}（{}）", spec.label, route));
        }
    }
    lines
}

/// オートコンプリート候補（command_choices）。戻り値は (表示名, 値)。
pub fn command_choices(catalog: &Catalog, current: &str) -> Vec<(String, String)> {
    let query = current
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let bare = query.trim_start_matches(['/', '!']);
    let mut ranked: Vec<(i64, String, &CatalogCommand)> = Vec::new();
    for entry in visible_commands(catalog, None) {
        let key = command_key(&entry.kind, &entry.name);
        let name = entry.name.to_lowercase();
        let rank =
            if query.is_empty() || key.to_lowercase().starts_with(&query) || name.starts_with(bare)
            {
                0
            } else if name.contains(bare) {
                1
            } else if entry.summary.to_lowercase().contains(&query) {
                2
            } else {
                continue;
            };
        ranked.push((rank, key, entry));
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    ranked
        .into_iter()
        .take(CHOICES)
        .map(|(_, key, entry)| {
            (
                clip(Some(&format!("{key} — {}", entry.summary)), CHOICE_TEXT),
                key.chars().take(CHOICE_TEXT).collect(),
            )
        })
        .collect()
}

/// コマンドが見つからないときの文（command_not_found）。
pub fn command_not_found_message(query: &str) -> String {
    format!(
        "「{}」というコマンドは見つかりませんでした。`/help` で一覧を確認してください。",
        clip(Some(query), 50)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// オラクルのフェイク Bot（原本 build_catalog の入力）に対応する
    /// 生エントリ。プレフィックスコマンドは hidden=True が既定。
    fn raw_entry(name: &str, kind: &str) -> CatalogCommand {
        CatalogCommand {
            name: name.to_string(),
            kind: kind.to_string(),
            category: None,
            summary: String::new(),
            usage: String::new(),
            options: vec![],
            permissions: vec![],
            guild_only: false,
            aliases: vec![],
            hidden: kind == "prefix",
            guide: None,
        }
    }

    fn oracle_catalog() -> Catalog {
        let mut help = raw_entry("help", "slash");
        help.summary = "コマンドの一覧と使い方を表示します".to_string();
        help.usage = slash_usage("help", &[]);
        let mut support = raw_entry("support", "slash");
        support.usage = slash_usage("support", &[]);
        support.guild_only = true;
        let mut coin = raw_entry("coin", "prefix");
        coin.summary = prefix_summary(Some("残高設定"), None, None);
        coin.usage = "!coin <amount>".to_string();
        let mut ggrks = raw_entry("ggrks", "prefix");
        ggrks.summary = prefix_summary(None, Some("検索します\n2行目"), None);
        ggrks.usage = "!ggrks".to_string();
        ggrks.options = vec![CommandOption {
            name: "keyword".to_string(),
            type_name: "string".to_string(),
            required: true,
            description: String::new(),
        }];
        let mut unknown = raw_entry("unknowncmd", "slash");
        unknown.summary = "未分類コマンド".to_string();
        unknown.usage = slash_usage("unknowncmd", &[]);
        let amount = CommandOption {
            name: "amount".to_string(),
            type_name: "integer".to_string(),
            required: true,
            description: "金額".to_string(),
        };
        let mut wallet = raw_entry("wallet", "slash");
        wallet.summary = "残高".to_string();
        wallet.usage = slash_usage("wallet", std::slice::from_ref(&amount));
        wallet.options = vec![amount];
        build_catalog(
            vec![help, support, unknown, wallet, coin, ggrks],
            &command_meta,
            default_categories(),
            "2026-10-12T03:00:00+00:00",
            &[],
        )
    }

    #[test]
    fn meta_tables_match_python() {
        assert_eq!(CATEGORIES.len(), 6);
        assert_eq!(CATEGORIES[0].id, "support");
        assert_eq!(CATEGORIES[0].label, "サポート");
        assert_eq!(CATEGORIES[1].label, "コイン");
        assert!(CATEGORIES[0].guide.is_some());
        assert_eq!(OPTIONAL_COMMANDS.len(), 2);
        assert_eq!(COMMAND_META.len(), 23);
        // "/wallet" はメタに無い（実コマンドがあっても other 行き）
        assert_eq!(command_meta("/wallet"), None);
        let support = command_meta("/support").unwrap();
        assert_eq!(support.usage, Some("/support（操作パネルを表示）"));
        assert!(support.guild_only);
        let coin = command_meta("!coin").unwrap();
        assert_eq!(coin.category, Some("economy"));
        assert_eq!(coin.summary, Some("管理者が自分の残高を直接設定します"));
        assert_eq!(coin.permissions, ["bot_admin"]);
        assert_eq!(coin.hidden, Some(true));
        assert_eq!(command_meta("!ggrks").unwrap().hidden, None);
        assert_eq!(
            command_meta("!ggrks").unwrap().options,
            [("keyword", "検索する言葉")]
        );
        assert_eq!(command_meta("!doubt").unwrap().guide_key, Some("doubt"));
        // ガイド解決: guide_key だけでは（ゲームガイド未読なら）引けない
        let doubt = command_meta("!doubt").unwrap();
        assert_eq!(resolve_guide(doubt, &[]), None);
        assert_eq!(
            resolve_guide(doubt, &[("doubt", Some("ダウトの遊び方"))]).as_deref(),
            Some("ダウトの遊び方")
        );
    }

    #[test]
    fn catalog_build_matches_oracle() {
        let catalog = oracle_catalog();
        assert_eq!(catalog.generated_at, "2026-10-12T03:00:00+00:00");
        assert_eq!(catalog.categories.len(), 7);
        assert_eq!(catalog.categories[6].id, "other");
        let names: Vec<(&str, &str, Option<&str>, bool)> = catalog
            .commands
            .iter()
            .map(|c| {
                (
                    c.name.as_str(),
                    c.kind.as_str(),
                    c.category.as_deref(),
                    c.hidden,
                )
            })
            .collect();
        assert_eq!(
            names,
            [
                ("help", "slash", Some("support"), false),
                ("support", "slash", Some("support"), false),
                ("coin", "prefix", Some("economy"), true),
                ("ggrks", "prefix", Some("fun"), true),
                ("unknowncmd", "slash", Some("other"), false),
                ("wallet", "slash", Some("other"), false),
            ]
        );
        let support = &catalog.commands[1];
        assert_eq!(support.usage, "/support（操作パネルを表示）");
        assert_eq!(support.summary, "");
        assert!(support.guild_only);
        let coin = &catalog.commands[2];
        assert_eq!(coin.summary, "管理者が自分の残高を直接設定します");
        assert_eq!(coin.permissions, ["bot_admin"]);
        let ggrks = &catalog.commands[3];
        assert_eq!(ggrks.summary, "検索します");
        assert_eq!(ggrks.options[0].description, "検索する言葉");
        // メタに hidden キーが無いのでプレフィックス既定（非表示）のまま
        assert!(ggrks.hidden);
        let wallet = &catalog.commands[5];
        assert_eq!(wallet.usage, "/wallet amount:<整数>");
        assert_eq!(validate_catalog(&catalog), Vec::<String>::new());
        // 表示対象
        let visible: Vec<&str> = visible_commands(&catalog, None)
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(visible, ["help", "support", "unknowncmd", "wallet"]);
        let support_visible: Vec<&str> = visible_commands(&catalog, Some("support"))
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(support_visible, ["help", "support"]);
        assert!(visible_commands(&catalog, Some("economy")).is_empty());
    }

    #[test]
    fn find_command_matches_oracle() {
        let catalog = oracle_catalog();
        let find = |q: &str| find_command(&catalog, q, false).map(|c| c.name.as_str());
        assert_eq!(find("/help"), Some("help"));
        assert_eq!(find("help"), Some("help"));
        assert_eq!(find("wallet"), Some("wallet"));
        // 非表示は既定で引けない。"/" 始まりはスラッシュのみが対象
        assert_eq!(find("!coin"), None);
        assert_eq!(find("coin"), None);
        assert_eq!(find("/coin"), None);
        assert_eq!(find("!help"), None);
        assert_eq!(find(""), None);
        assert_eq!(find("  "), None);
        assert_eq!(find("nope"), None);
        assert_eq!(find("/HELP"), None);
        let find_h = |q: &str| find_command(&catalog, q, true).map(|c| c.name.as_str());
        assert_eq!(find_h("!coin"), Some("coin"));
        assert_eq!(find_h("coin"), Some("coin"));
    }

    #[test]
    fn validate_catalog_flags_problems() {
        // 空カタログ + 不正な日時 → 日時の問題だけ
        let empty = Catalog {
            generated_at: "not-a-date".to_string(),
            categories: vec![],
            commands: vec![],
        };
        assert_eq!(
            validate_catalog(&empty),
            ["generated_at が ISO 8601 ではありません"]
        );
        // kind 不正 + カテゴリ id 空（support が ids から消える）
        let mut broken = oracle_catalog();
        broken.categories[0].id = String::new();
        broken.commands[0].kind = "weird".to_string();
        let problems = validate_catalog(&broken);
        assert!(
            problems
                .iter()
                .any(|p| p.starts_with("カテゴリ id が空です: ")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|p| p == "weird:help: kind が不正です"),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p == "weird:help: category 'support' がありません"),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p == "slash:support: category 'support' がありません"),
            "{problems:?}"
        );
        assert_eq!(problems.len(), 4);
    }

    #[test]
    fn option_and_usage_helpers_match_python() {
        let param = |name: &str, ty: &str, req: bool, desc: &str| SlashParam {
            display_name: name.to_string(),
            type_name: ty.to_string(),
            required: req,
            description: Some(desc.to_string()),
            min_value: None,
            max_value: None,
            choices: vec![],
        };
        assert_eq!(
            slash_option(&param("amount", "integer", true, "金額")).description,
            "金額"
        );
        let mut p = param("n", "integer", false, "");
        p.min_value = Some(1.0);
        p.max_value = Some(10.0);
        assert_eq!(slash_option(&p).description, "1〜10");
        let mut p = param("n", "integer", false, "1〜10 の範囲");
        p.min_value = Some(1.0);
        p.max_value = Some(10.0);
        assert_eq!(slash_option(&p).description, "1〜10 の範囲");
        let mut p = param("n", "number", false, "説明");
        p.min_value = Some(2.5);
        assert_eq!(slash_option(&p).description, "説明（2.5〜）");
        let mut p = param("mode", "string", true, "モード");
        p.choices = vec!["on".to_string(), "off".to_string()];
        assert_eq!(slash_option(&p).description, "モード（選択肢: on / off）");
        assert_eq!(
            slash_option(&param("x", "string", false, "…")).description,
            ""
        );
        let mut p = param("x", "integer", true, "");
        p.min_value = Some(0.0);
        p.max_value = Some(5.0);
        p.choices = vec!["a".to_string()];
        assert_eq!(slash_option(&p).description, "0〜5、選択肢: a");

        assert_eq!(slash_usage("help", &[]), "/help");
        let options = vec![
            CommandOption {
                name: "amount".into(),
                type_name: "integer".into(),
                required: true,
                description: String::new(),
            },
            CommandOption {
                name: "memo".into(),
                type_name: "string".into(),
                required: false,
                description: String::new(),
            },
            CommandOption {
                name: "target".into(),
                type_name: "mystery".into(),
                required: true,
                description: String::new(),
            },
        ];
        assert_eq!(
            slash_usage("wallet history", &options),
            "/wallet history amount:<整数> [memo:<文字>] target:<mystery>"
        );
        assert_eq!(clean_description(Some("…")), "");
        assert_eq!(clean_description(Some("...")), "");
        assert_eq!(clean_description(Some("  説明  ")), "説明");
        assert_eq!(clean_description(Some("……")), "……");
        assert_eq!(clean_description(None), "");
        assert_eq!(
            prefix_summary(None, Some("検索します\n2行目"), None),
            "検索します"
        );
        assert_eq!(command_key("slash", "wallet"), "/wallet");
        assert_eq!(command_key("prefix", "gvc join"), "!gvc join");
        assert_eq!(permission_label("bot_admin"), "Bot の管理者");
        assert_eq!(permission_label("unknown_perm"), "unknown_perm");
        assert_eq!(
            merge_unique(&[
                &["a".to_string(), "b".to_string()],
                &["b".to_string(), "c".to_string()],
                &["a".to_string(), "d".to_string()]
            ]),
            ["a", "b", "c", "d"]
        );
    }

    #[test]
    fn clip_and_markdown_match_python() {
        assert_eq!(clip(Some("abcdef"), 5), "abcd…");
        assert_eq!(clip(Some("abcde"), 5), "abcde");
        assert_eq!(clip(Some("abc"), 5), "abc");
        assert_eq!(clip(Some("abcdef"), 1), "…");
        assert_eq!(clip(Some("abcdef"), 0), "…");
        assert_eq!(clip(Some("あいうえお"), 3), "あい…");
        assert_eq!(clip(None, 5), "");
        assert_eq!(
            discord_markdown("## 見出し\n本文です"),
            "**見出し**\n本文です"
        );
        assert_eq!(discord_markdown("# A\n###### B"), "**A**\n**B**");
        assert_eq!(
            discord_markdown("ただの文\n#x は見出しでない"),
            "ただの文\n**x は見出しでない**"
        );
        assert_eq!(discord_markdown("## 見出し   \n"), "**見出し**");
        assert_eq!(discord_markdown(""), "");
        assert_eq!(
            discord_markdown("前文\n## 中見出し\n後文"),
            "前文\n**中見出し**\n後文"
        );
        // #{1,6} は 6 個まで貪欲に食うので 7 個でも変換される
        assert_eq!(discord_markdown("####### 7つ"), "**# 7つ**");
    }

    #[test]
    fn entry_line_and_note_match_oracle() {
        let catalog = oracle_catalog();
        let help = find_command(&catalog, "/help", false).unwrap().clone();
        let mut sample = help.clone();
        sample.summary = "一覧を表示".to_string();
        assert_eq!(entry_line(&sample, "<:book:2>"), "`/help`\n一覧を表示");
        let mut guided = sample.clone();
        guided.guide = Some("ガイド本文".to_string());
        guided.permissions = vec!["administrator".to_string(), "manage_guild".to_string()];
        assert_eq!(
            entry_line(&guided, "<:book:2>"),
            "`/help` <:book:2>\n一覧を表示（要: 管理者・サーバー管理）"
        );
        let mut long = sample.clone();
        long.usage = "u".repeat(200);
        long.summary = "s".repeat(300);
        let line = entry_line(&long, "<:book:2>");
        let mut parts = line.splitn(2, '\n');
        assert_eq!(parts.next().unwrap().chars().count(), 152); // ` + 149u + … + `
        assert_eq!(parts.next().unwrap().chars().count(), 200); // 199s + …
        assert_eq!(permission_note(&sample), "");
        let mut owned = sample.clone();
        owned.permissions = vec!["owner".to_string(), "unknown_x".to_string()];
        assert_eq!(permission_note(&owned), "（要: Bot の持ち主・unknown_x）");
    }

    #[test]
    fn embeds_match_oracle() {
        let catalog = oracle_catalog();
        let book = "<:book:2>";
        let overview = overview_embed(&catalog, book);
        assert_eq!(overview.title.as_deref(), Some("コマンド一覧"));
        assert_eq!(
            overview.description.as_deref(),
            Some("`/help command:` にコマンド名を入れると詳しい説明が表示されます。\nパネル機能は `/quick` で名前から検索して直接実行できます。\n<:book:2> はガイド（くわしい説明）があるコマンドです\n\n隠し機能: チャンネルで「今北産業」と送ると、直近の会話を最大3行で要約します。")
        );
        let field_names: Vec<&str> = overview.fields.iter().map(|(n, _, _)| n.as_str()).collect();
        assert_eq!(field_names, ["サポート（2）", "その他（2）"]);
        assert_eq!(
            overview.fields[0].1,
            "ヘルプ、サーバーをまたぐグローバルチャット、匿名のつぶやき、fujo statusなど、サーバー生活を便利にする機能です。"
        );

        let pages = category_pages(&catalog, "support", &[], book);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].title.as_deref(), Some("サポート"));
        assert_eq!(
            pages[0].description.as_deref(),
            Some("ヘルプ、サーバーをまたぐグローバルチャット、匿名のつぶやき、fujo statusなど、サーバー生活を便利にする機能です。\n「このカテゴリの説明」でくわしい案内を読めます。\n\n`/help`\nコマンドの一覧と使い方を表示します\n\n`/support（操作パネルを表示）`\n")
        );
        let missing = category_pages(&catalog, "nope", &[], book);
        assert_eq!(missing.len(), 1);
        assert_eq!(
            missing[0].title.as_deref(),
            Some("カテゴリが見つかりません")
        );
        assert_eq!(missing[0].description, None);
        let game = category_pages(&catalog, "game", &[], book);
        assert!(game[0]
            .description
            .as_deref()
            .unwrap()
            .ends_with("表示できるコマンドはありません。"));

        let help = find_command(&catalog, "/help", false).unwrap();
        let embed = command_embed(help, Some(&catalog), book);
        assert_eq!(embed.title.as_deref(), Some("/help"));
        assert_eq!(
            embed.description.as_deref(),
            Some("コマンドの一覧と使い方を表示します")
        );
        assert_eq!(embed.fields.len(), 1);
        assert_eq!(
            embed.fields[0],
            ("使い方".to_string(), "`/help`".to_string(), false)
        );
        assert_eq!(embed.footer.as_deref(), Some("カテゴリ: サポート"));

        // リッチなエントリ（原本 command_embed_rich）
        let rich = CatalogCommand {
            name: "coin".to_string(),
            kind: "prefix".to_string(),
            category: Some("economy".to_string()),
            summary: "残高設定".to_string(),
            usage: "!coin <amount>".to_string(),
            options: vec![
                CommandOption {
                    name: "amount".into(),
                    type_name: "integer".into(),
                    required: true,
                    description: "金額".into(),
                },
                CommandOption {
                    name: "memo".into(),
                    type_name: "string".into(),
                    required: false,
                    description: String::new(),
                },
            ],
            permissions: vec!["bot_admin".to_string()],
            guild_only: true,
            aliases: vec!["c".to_string()],
            hidden: true,
            guide: Some("ガイド".to_string()),
        };
        let embed = command_embed(&rich, Some(&catalog), book);
        assert_eq!(embed.title.as_deref(), Some("!coin"));
        let field_pairs: Vec<(&str, &str, bool)> = embed
            .fields
            .iter()
            .map(|(n, v, i)| (n.as_str(), v.as_str(), *i))
            .collect();
        assert_eq!(
            field_pairs,
            [
                ("使い方", "`!coin <amount>`", false),
                (
                    "オプション",
                    "`amount`（必須） 金額\n`memo`（省略可）",
                    false
                ),
                ("必要な権限", "Bot の管理者", true),
                ("別名", "`!c`", true),
                ("使える場所", "サーバー内のみ", true),
            ]
        );
        assert_eq!(
            embed.footer.as_deref(),
            Some("カテゴリ: コイン　<:book:2> ガイドあり")
        );
        assert_eq!(command_embed(&rich, None, book).footer, None);

        let guide = guide_embed("タイトル", "## 見出し\n本文");
        assert_eq!(guide.title.as_deref(), Some("タイトル"));
        assert_eq!(guide.description.as_deref(), Some("**見出し**\n本文"));
    }

    #[test]
    fn choices_match_oracle() {
        let catalog = oracle_catalog();
        assert_eq!(
            command_choices(&catalog, ""),
            [
                (
                    "/help — コマンドの一覧と使い方を表示します".to_string(),
                    "/help".to_string()
                ),
                ("/support — ".to_string(), "/support".to_string()),
                (
                    "/unknowncmd — 未分類コマンド".to_string(),
                    "/unknowncmd".to_string()
                ),
                ("/wallet — 残高".to_string(), "/wallet".to_string()),
            ]
        );
        assert_eq!(
            command_choices(&catalog, "help"),
            [(
                "/help — コマンドの一覧と使い方を表示します".to_string(),
                "/help".to_string()
            )]
        );
        assert_eq!(
            command_choices(&catalog, "残高"),
            [("/wallet — 残高".to_string(), "/wallet".to_string())]
        );
        assert_eq!(
            command_choices(&catalog, "zzz"),
            Vec::<(String, String)>::new()
        );
        assert_eq!(
            command_not_found_message("xyz"),
            "「xyz」というコマンドは見つかりませんでした。`/help` で一覧を確認してください。"
        );
    }

    #[test]
    fn panel_action_lines_match_python() {
        let specs = vec![
            PanelSpec {
                root: "general".to_string(),
                genre: "survival".to_string(),
                genre_label: "生活".to_string(),
                label: "プロフィール".to_string(),
            },
            PanelSpec {
                root: "game".to_string(),
                genre: "jinrou".to_string(),
                genre_label: "人狼".to_string(),
                label: "人狼".to_string(),
            },
            PanelSpec {
                root: "support".to_string(),
                genre: "moderation".to_string(),
                genre_label: "モデレーション".to_string(),
                label: "ミュート".to_string(),
            },
        ];
        assert_eq!(
            panel_action_lines("support", &specs),
            ["・プロフィール（/general → 生活）"]
        );
        assert_eq!(panel_action_lines("game", &specs), ["・人狼（/game）"]);
        assert_eq!(
            panel_action_lines("admin", &specs),
            ["・ミュート（/support → モデレーション）"]
        );
        assert_eq!(panel_action_lines("other", &specs), Vec::<String>::new());
        // レジストリが読めない場合は空（原本のフォールバック）
        assert_eq!(panel_action_lines("support", &[]), Vec::<String>::new());
    }
}
